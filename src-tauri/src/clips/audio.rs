//! Tonaufnahme über WASAPI, drei getrennte Spuren:
//!   0 = Mikrofon
//!   1 = nur Discord   (Process Loopback, INCLUDE_TARGET_PROCESS_TREE auf den Discord-Hauptprozess)
//!   2 = PC-Ton ohne Discord (Process Loopback, EXCLUDE_TARGET_PROCESS_TREE; ohne Discord: normaler Loopback)
//!
//! Jede Spur läuft in einem eigenen Thread und schreibt in ihren Ringpuffer.
//! Die Position im Puffer ergibt sich aus dem QPC-Zeitstempel jedes Audiopakets,
//! dadurch sind alle Spuren (und das Video) auf derselben Zeitachse.

use super::ring::{frame_at, Ring, CHANNELS, RATE};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

pub const TRACK_NAMES: [&str; 3] = ["Mikrofon", "Discord", "PC-Ton"];

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TrackStatus {
    pub name: String,
    /// Kurzer Zustandstext für die Oberfläche
    pub state: String,
    pub ok: bool,
    /// Pegel 0..1000 (Spitze der letzten ~100 ms)
    pub level: u32,
}

pub struct Shared {
    pub start_100ns: u64,
    pub rings: [Mutex<Ring>; 3],
    pub levels: [AtomicU32; 3],
    pub states: Mutex<[(String, bool); 3]>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Source {
    Off,
    Mic { device_id: String },
    /// Loopback eines Ausgabegeräts ("" = Windows-Standard)
    SystemLoopback { device_id: String },
    Process { pid: u32, include: bool },
}

struct Worker {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    source: Source,
}

impl Worker {
    fn spawn(shared: Arc<Shared>, track: usize, source: Source) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let s = stop.clone();
        let src = source.clone();
        let handle = std::thread::Builder::new()
            .name(format!("gamehub-audio-{track}"))
            .spawn(move || capture_thread(shared, track, src, s))
            .ok();
        Worker { stop, handle, source }
    }
    fn stop(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

pub struct AudioConfig {
    pub mic_enabled: bool,
    pub mic_device: String,
    pub discord_enabled: bool,
    pub system_enabled: bool,
    /// Ausgabegerät für den PC-Ton ("" = Windows-Standard, dann wird Discord herausgefiltert)
    pub output_device: String,
    /// Process Loopback möglich (Windows-Build >= 20348)
    pub process_loopback: bool,
    pub buffer_seconds: u64,
}

pub struct AudioEngine {
    pub shared: Arc<Shared>,
    workers: [Option<Worker>; 3],
    process_loopback: bool,
    discord_pid: Option<u32>,
    discord_enabled: bool,
    system_enabled: bool,
    output_device: String,
}

impl AudioEngine {
    pub fn start(cfg: &AudioConfig, discord_pid: Option<u32>) -> Self {
        let secs = cfg.buffer_seconds;
        let shared = Arc::new(Shared {
            start_100ns: super::qpc_100ns(),
            rings: [Mutex::new(Ring::new(secs)), Mutex::new(Ring::new(secs)), Mutex::new(Ring::new(secs))],
            levels: Default::default(),
            states: Mutex::new(Default::default()),
        });
        let mut engine = AudioEngine {
            shared,
            workers: [None, None, None],
            process_loopback: cfg.process_loopback,
            discord_pid: None,
            discord_enabled: cfg.discord_enabled,
            system_enabled: cfg.system_enabled,
            output_device: cfg.output_device.clone(),
        };
        let mic = if cfg.mic_enabled { Source::Mic { device_id: cfg.mic_device.clone() } } else { Source::Off };
        engine.set_source(0, mic, "aus");
        engine.discord_pid = discord_pid;
        engine.apply_discord();
        engine
    }

    fn set_source(&mut self, track: usize, source: Source, off_text: &str) {
        if self.workers[track].as_ref().map(|w| w.source == source).unwrap_or(false) {
            return;
        }
        if let Some(w) = self.workers[track].take() {
            w.stop();
        }
        self.shared.levels[track].store(0, Ordering::Relaxed);
        if source == Source::Off {
            set_state(&self.shared, track, off_text, off_text == "Discord läuft nicht");
            return;
        }
        self.workers[track] = Some(Worker::spawn(self.shared.clone(), track, source));
    }

    fn apply_discord(&mut self) {
        let pid = if self.process_loopback { self.discord_pid } else { None };
        // Spur 1: nur Discord
        match (self.discord_enabled, pid) {
            (false, _) => self.set_source(1, Source::Off, "aus"),
            (true, Some(pid)) => self.set_source(1, Source::Process { pid, include: true }, ""),
            (true, None) if !self.process_loopback => self.set_source(1, Source::Off, "nicht unterstützt (Windows zu alt)"),
            (true, None) => self.set_source(1, Source::Off, "Discord läuft nicht"),
        }
        // Spur 2: PC-Ton
        if !self.system_enabled {
            self.set_source(2, Source::Off, "aus");
        } else if !self.output_device.is_empty() {
            // Bestimmtes Ausgabegerät gewählt: Dort ist Discord nicht herausfilterbar
            self.set_source(2, Source::SystemLoopback { device_id: self.output_device.clone() }, "");
        } else if let Some(pid) = pid {
            self.set_source(2, Source::Process { pid, include: false }, "");
        } else {
            self.set_source(2, Source::SystemLoopback { device_id: String::new() }, "");
        }
    }

    /// Discord wurde gestartet, beendet oder neu gestartet
    pub fn set_discord(&mut self, pid: Option<u32>) {
        if self.discord_pid != pid {
            self.discord_pid = pid;
            self.apply_discord();
        }
    }

    pub fn read(&self, track: usize, start_frame: u64, frames: u64) -> Vec<i16> {
        self.shared.rings[track].lock().unwrap().read(start_frame, frames)
    }

    pub fn status(&self) -> Vec<TrackStatus> {
        let states = self.shared.states.lock().unwrap().clone();
        (0..3)
            .map(|i| TrackStatus {
                name: TRACK_NAMES[i].into(),
                state: states[i].0.clone(),
                ok: states[i].1,
                level: self.shared.levels[i].swap(0, Ordering::Relaxed),
            })
            .collect()
    }

    pub fn stop(mut self) {
        for w in self.workers.iter_mut() {
            if let Some(w) = w.take() {
                w.stop();
            }
        }
    }
}

fn set_state(shared: &Shared, track: usize, text: &str, ok: bool) {
    shared.states.lock().unwrap()[track] = (text.to_string(), ok);
}

/* ---------------- Umrechnung beliebiger Formate nach 48 kHz Stereo i16 ---------------- */

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SampleFmt {
    F32,
    I16,
    I24,
    I32,
}

pub struct Converter {
    fmt: SampleFmt,
    channels: usize,
    in_rate: u32,
    /// Position im Eingangsstrom für den Resampler (relativ zum aktuellen Paket)
    pos: f64,
    prev: [f32; 2],
}

impl Converter {
    pub fn new(fmt: SampleFmt, channels: usize, in_rate: u32) -> Self {
        Self { fmt, channels: channels.max(1), in_rate, pos: 0.0, prev: [0.0; 2] }
    }

    fn bytes_per_sample(&self) -> usize {
        match self.fmt {
            SampleFmt::F32 | SampleFmt::I32 => 4,
            SampleFmt::I16 => 2,
            SampleFmt::I24 => 3,
        }
    }

    fn sample(&self, b: &[u8]) -> f32 {
        match self.fmt {
            SampleFmt::F32 => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            SampleFmt::I16 => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
            SampleFmt::I24 => (((b[2] as i32) << 24 | (b[1] as i32) << 16 | (b[0] as i32) << 8) >> 8) as f32 / 8_388_608.0,
            SampleFmt::I32 => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
        }
    }

    /// Rohdaten -> Stereo f32 (Mono wird verdoppelt, mehr Kanäle: nur vorne links/rechts)
    fn to_stereo(&self, data: &[u8], frames: usize) -> Vec<[f32; 2]> {
        let bps = self.bytes_per_sample();
        let stride = bps * self.channels;
        (0..frames)
            .map(|i| {
                let f = &data[i * stride..];
                let l = self.sample(&f[..bps]);
                let r = if self.channels > 1 { self.sample(&f[bps..2 * bps]) } else { l };
                [l, r]
            })
            .collect()
    }

    pub fn convert(&mut self, data: &[u8], frames: usize) -> Vec<i16> {
        let input = self.to_stereo(data, frames);
        let to_i16 = |v: f32| (v.clamp(-1.0, 1.0) * 32767.0) as i16;
        if self.in_rate as u64 == RATE {
            return input.iter().flat_map(|s| [to_i16(s[0]), to_i16(s[1])]).collect();
        }
        if input.is_empty() {
            return vec![];
        }
        // Lineare Interpolation, Zustand bleibt über Paketgrenzen erhalten
        let step = self.in_rate as f64 / RATE as f64;
        let n = input.len() as f64;
        let mut out = Vec::with_capacity(((n / step) as usize + 2) * CHANNELS);
        let at = |i: isize, prev: [f32; 2]| if i < 0 { prev } else { input[i as usize] };
        while self.pos < n - 1.0 {
            let i = self.pos.floor() as isize;
            let f = (self.pos - i as f64) as f32;
            let a = at(i, self.prev);
            let b = at(i + 1, self.prev);
            out.push(to_i16(a[0] + (b[0] - a[0]) * f));
            out.push(to_i16(a[1] + (b[1] - a[1]) * f));
            self.pos += step;
        }
        self.pos -= n;
        self.prev = input[input.len() - 1];
        out
    }
}

fn peak(samples: &[i16]) -> u32 {
    samples.iter().map(|s| s.unsigned_abs() as u32).max().unwrap_or(0) * 1000 / 32768
}

/// Schreibt ein Paket in den Ring. Kleine Zeitstempel-Schwankungen werden geglättet,
/// damit keine Knackser durch winzige Lücken/Überlappungen entstehen.
struct Placer {
    next: Option<u64>,
}

impl Placer {
    fn place(&mut self, shared: &Shared, track: usize, qpc_100ns: u64, samples: &[i16]) {
        let by_time = frame_at(qpc_100ns, shared.start_100ns);
        let start = match self.next {
            Some(n) if by_time.abs_diff(n) < (RATE / 50) => n, // < 20 ms Abweichung: lückenlos anhängen
            _ => by_time,
        };
        let frames = (samples.len() / CHANNELS) as u64;
        shared.rings[track].lock().unwrap().write(start, samples);
        self.next = Some(start + frames);
        let p = peak(samples);
        shared.levels[track].fetch_max(p, Ordering::Relaxed);
    }
}

/* ---------------- WASAPI (nur Windows) ---------------- */

#[cfg(not(windows))]
fn capture_thread(shared: Arc<Shared>, track: usize, _source: Source, _stop: Arc<AtomicBool>) {
    set_state(&shared, track, "nur unter Windows", false);
}

#[cfg(windows)]
fn capture_thread(shared: Arc<Shared>, track: usize, source: Source, stop: Arc<AtomicBool>) {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut idx = 0u32;
        let _ = windows::Win32::System::Threading::AvSetMmThreadCharacteristicsW(windows::core::w!("Audio"), &mut idx);
    }
    while !stop.load(Ordering::SeqCst) {
        match unsafe { win::run_stream(&shared, track, &source, &stop) } {
            Ok(()) => {} // Gerät gewechselt o. Ä. -> neu öffnen
            Err(e) => {
                log::warn!("Audio {}: {e}", TRACK_NAMES[track]);
                set_state(&shared, track, &e, false);
                // 2 Sekunden warten, dann nochmal versuchen
                for _ in 0..20 {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            }
        }
    }
    unsafe { CoUninitialize() };
}

#[cfg(windows)]
pub mod win {
    use super::*;
    use std::time::{Duration, Instant};
    use windows::core::{implement, Interface, GUID, PCWSTR};
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::StructuredStorage::{PropVariantToStringAlloc, PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, BLOB, CLSCTX_ALL, STGM_READ};
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
    use windows::Win32::System::Variant::VT_BLOB;

    const FLOAT_GUID: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
    const BUFFER_100NS: i64 = 2_000_000; // 200 ms

    fn wave_format(float: bool) -> WAVEFORMATEX {
        let bits: u16 = if float { 32 } else { 16 };
        let align = 2 * bits / 8;
        WAVEFORMATEX {
            wFormatTag: if float { 3 } else { 1 }, // WAVE_FORMAT_IEEE_FLOAT / WAVE_FORMAT_PCM
            nChannels: 2,
            nSamplesPerSec: RATE as u32,
            nAvgBytesPerSec: RATE as u32 * align as u32,
            nBlockAlign: align,
            wBitsPerSample: bits,
            cbSize: 0,
        }
    }

    unsafe fn describe(fmt: *const WAVEFORMATEX) -> (SampleFmt, usize, u32) {
        let f = &*fmt;
        let tag = f.wFormatTag;
        let is_float = match tag {
            3 => true,
            0xFFFE => {
                let ext = &*(fmt as *const WAVEFORMATEXTENSIBLE);
                let sub = ext.SubFormat;
                sub == FLOAT_GUID
            }
            _ => false,
        };
        let sf = match (is_float, f.wBitsPerSample) {
            (true, _) => SampleFmt::F32,
            (false, 16) => SampleFmt::I16,
            (false, 24) => SampleFmt::I24,
            _ => SampleFmt::I32,
        };
        (sf, f.nChannels as usize, f.nSamplesPerSec)
    }

    pub unsafe fn device_name(device: &IMMDevice) -> String {
        let Ok(store) = device.OpenPropertyStore(STGM_READ) else { return String::new() };
        let Ok(value) = store.GetValue(&windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName) else {
            return String::new();
        };
        match PropVariantToStringAlloc(&value) {
            Ok(p) => {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const _));
                s
            }
            Err(_) => String::new(),
        }
    }

    unsafe fn device_id(device: &IMMDevice) -> String {
        match device.GetId() {
            Ok(p) => {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const _));
                s
            }
            Err(_) => String::new(),
        }
    }

    fn enumerator() -> windows::core::Result<IMMDeviceEnumerator> {
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
    }

    /// Alle aktiven Mikrofone: (ID, Name)
    pub fn list_capture_devices() -> Vec<(String, String)> {
        list_devices(eCapture)
    }

    /// Alle aktiven Ausgabegeräte (Lautsprecher, Kopfhörer): (ID, Name)
    pub fn list_render_devices() -> Vec<(String, String)> {
        list_devices(eRender)
    }

    fn list_devices(flow: EDataFlow) -> Vec<(String, String)> {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            let Ok(en) = enumerator() else { return vec![] };
            let Ok(coll) = en.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) else { return vec![] };
            let n = coll.GetCount().unwrap_or(0);
            (0..n)
                .filter_map(|i| coll.Item(i).ok())
                .map(|d| (device_id(&d), device_name(&d)))
                .collect()
        }
    }

    /* ---- Process Loopback aktivieren (asynchrone Windows-API) ---- */

    // Agil (IAgileObject) ist das Objekt automatisch, das verlangt Windows hier
    #[implement(IActivateAudioInterfaceCompletionHandler)]
    struct Completion {
        done: std::sync::mpsc::SyncSender<()>,
    }

    impl IActivateAudioInterfaceCompletionHandler_Impl for Completion_Impl {
        fn ActivateCompleted(&self, _op: windows::core::Ref<'_, IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> {
            let _ = self.done.try_send(());
            Ok(())
        }
    }

    unsafe fn activate_process_loopback(pid: u32, include: bool) -> Result<IAudioClient, String> {
        let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
                ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                    TargetProcessId: pid,
                    ProcessLoopbackMode: if include {
                        PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE
                    } else {
                        PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE
                    },
                },
            },
        };
        let prop = PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: std::mem::ManuallyDrop::new(PROPVARIANT_0_0 {
                    vt: VT_BLOB,
                    wReserved1: 0,
                    wReserved2: 0,
                    wReserved3: 0,
                    Anonymous: PROPVARIANT_0_0_0 {
                        blob: BLOB {
                            cbSize: std::mem::size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
                            pBlobData: &mut params as *mut _ as *mut u8,
                        },
                    },
                }),
            },
        };
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let handler: IActivateAudioInterfaceCompletionHandler = Completion { done: tx }.into();
        let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&prop), &handler)
            .map_err(|e| format!("Process Loopback nicht verfügbar: {e}"))?;
        rx.recv_timeout(Duration::from_secs(5)).map_err(|_| "Process Loopback antwortet nicht".to_string())?;
        let mut hr = windows::core::HRESULT(0);
        let mut unk: Option<windows::core::IUnknown> = None;
        op.GetActivateResult(&mut hr, &mut unk).map_err(|e| e.to_string())?;
        hr.ok().map_err(|e| format!("Process Loopback fehlgeschlagen: {e}"))?;
        unk.ok_or("Kein Audio-Client")?.cast::<IAudioClient>().map_err(|e| e.to_string())
    }

    /// Öffnet die Quelle und nimmt auf, bis `stop` gesetzt wird oder sich das
    /// Standardgerät ändert (dann Ok, und der Aufrufer öffnet neu).
    pub unsafe fn run_stream(shared: &Shared, track: usize, source: &Source, stop: &AtomicBool) -> Result<(), String> {
        let err = |e: windows::core::Error| e.message().to_string();
        let en = enumerator().map_err(err)?;

        // Gerät + Client öffnen
        let (client, label, default_flow, mut conv, event_driven) = match source {
            Source::Off => return Ok(()),
            Source::Mic { device_id } => {
                let device = if device_id.is_empty() {
                    en.GetDefaultAudioEndpoint(eCapture, eConsole).map_err(|_| "Kein Mikrofon gefunden".to_string())?
                } else {
                    let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
                    en.GetDevice(PCWSTR(wide.as_ptr())).map_err(|_| "Gewähltes Mikrofon nicht gefunden".to_string())?
                };
                let name = device_name(&device);
                let client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(err)?;
                let conv = init_shared(&client, 0)?;
                (client, name, if device_id.is_empty() { Some((eCapture, device_id_of(&en, eCapture))) } else { None }, conv, false)
            }
            Source::SystemLoopback { device_id } => {
                let device = if device_id.is_empty() {
                    en.GetDefaultAudioEndpoint(eRender, eConsole).map_err(|_| "Kein Ausgabegerät".to_string())?
                } else {
                    let wide: Vec<u16> = device_id.encode_utf16().chain(std::iter::once(0)).collect();
                    en.GetDevice(PCWSTR(wide.as_ptr())).map_err(|_| "Gewähltes Ausgabegerät nicht gefunden".to_string())?
                };
                let name = device_name(&device);
                let client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(err)?;
                let conv = init_shared(&client, AUDCLNT_STREAMFLAGS_LOOPBACK)?;
                if device_id.is_empty() {
                    (client, "gesamter PC-Ton".to_string(), Some((eRender, device_id_of(&en, eRender))), conv, false)
                } else {
                    (client, format!("{name} (inkl. Discord)"), None, conv, false)
                }
            }
            Source::Process { pid, include } => {
                let client = activate_process_loopback(*pid, *include)?;
                let fmt = wave_format(false);
                client
                    .Initialize(
                        AUDCLNT_SHAREMODE_SHARED,
                        AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
                        BUFFER_100NS,
                        0,
                        &fmt,
                        None,
                    )
                    .map_err(|e| format!("Process Loopback: {}", e.message()))?;
                let label = if *include { format!("verbunden (Prozess {pid})") } else { "ohne Discord".to_string() };
                (client, label, None, Converter::new(SampleFmt::I16, 2, RATE as u32), true)
            }
        };

        let capture: IAudioCaptureClient = client.GetService().map_err(err)?;
        let event = if event_driven {
            let ev = CreateEventW(None, false, false, None).map_err(err)?;
            client.SetEventHandle(ev).map_err(err)?;
            Some(ev)
        } else {
            None
        };
        client.Start().map_err(err)?;
        set_state(shared, track, &label, true);

        let mut placer = Placer { next: None };
        let mut last_check = Instant::now();
        let result = loop {
            if stop.load(Ordering::SeqCst) {
                break Ok(());
            }
            match event {
                Some(ev) => {
                    let _ = WaitForSingleObject(ev, 100) == WAIT_OBJECT_0;
                }
                None => std::thread::sleep(Duration::from_millis(20)),
            }
            // Alle wartenden Pakete abholen
            loop {
                let size = match capture.GetNextPacketSize() {
                    Ok(s) => s,
                    Err(e) => return finish(&client, event, Err(format!("Gerät getrennt: {}", e.message()))),
                };
                if size == 0 {
                    break;
                }
                let mut data: *mut u8 = std::ptr::null_mut();
                let mut frames = 0u32;
                let mut flags = 0u32;
                let mut qpc = 0u64;
                if let Err(e) = capture.GetBuffer(&mut data, &mut frames, &mut flags, None, Some(&mut qpc)) {
                    return finish(&client, event, Err(format!("Gerät getrennt: {}", e.message())));
                }
                let now = super::super::qpc_100ns();
                // Zeitstempel unbrauchbar -> aus der aktuellen Zeit schätzen
                let duration_100ns = frames as u64 * 10_000_000 / conv.in_rate.max(1) as u64;
                if qpc == 0 || flags & (AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32) != 0 || qpc > now {
                    qpc = now.saturating_sub(duration_100ns);
                }
                let samples = if flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data.is_null() {
                    let out_frames = (frames as u64 * RATE / conv.in_rate.max(1) as u64) as usize;
                    vec![0i16; out_frames * CHANNELS]
                } else {
                    let bytes = frames as usize * conv.channels * conv.bytes_per_sample();
                    conv.convert(std::slice::from_raw_parts(data, bytes), frames as usize)
                };
                let _ = capture.ReleaseBuffer(frames);
                placer.place(shared, track, qpc, &samples);
            }
            // Alle 3 Sekunden: Hat sich das Standardgerät geändert (z. B. Headset angesteckt)?
            if last_check.elapsed() > Duration::from_secs(3) {
                last_check = Instant::now();
                if let Some((flow, id)) = &default_flow {
                    if device_id_of(&en, *flow) != *id {
                        break Ok(());
                    }
                }
            }
        };
        finish(&client, event, result)
    }

    unsafe fn finish(client: &IAudioClient, event: Option<windows::Win32::Foundation::HANDLE>, r: Result<(), String>) -> Result<(), String> {
        let _ = client.Stop();
        if let Some(ev) = event {
            let _ = CloseHandle(ev);
        }
        r
    }

    unsafe fn device_id_of(en: &IMMDeviceEnumerator, flow: EDataFlow) -> String {
        en.GetDefaultAudioEndpoint(flow, eConsole).map(|d| device_id(&d)).unwrap_or_default()
    }

    /// Shared-Mode starten. Zuerst mit 48 kHz Stereo float und automatischer Umrechnung
    /// durch Windows; klappt das nicht, im Geräteformat und selbst umrechnen.
    unsafe fn init_shared(client: &IAudioClient, extra_flags: u32) -> Result<Converter, String> {
        let fmt = wave_format(true);
        let auto = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        if client.Initialize(AUDCLNT_SHAREMODE_SHARED, extra_flags | auto, BUFFER_100NS, 0, &fmt, None).is_ok() {
            return Ok(Converter::new(SampleFmt::F32, 2, RATE as u32));
        }
        let mix = client.GetMixFormat().map_err(|e| e.message().to_string())?;
        let (sf, ch, rate) = describe(mix);
        let r = client.Initialize(AUDCLNT_SHAREMODE_SHARED, extra_flags, BUFFER_100NS, 0, mix, None);
        CoTaskMemFree(Some(mix as *const _));
        r.map_err(|e| format!("Audio-Start fehlgeschlagen: {}", e.message()))?;
        Ok(Converter::new(sf, ch, rate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resample_44k_to_48k_length() {
        let mut c = Converter::new(SampleFmt::I16, 2, 44_100);
        let data = vec![0u8; 441 * 4]; // 10 ms
        let mut total = 0;
        for _ in 0..100 {
            total += c.convert(&data, 441).len() / 2;
        }
        // 1 Sekunde Eingang -> ca. 48000 Frames
        assert!((47_900..=48_100).contains(&total), "{total}");
    }
    #[test]
    fn mono_to_stereo() {
        let mut c = Converter::new(SampleFmt::I16, 1, 48_000);
        let data = 16384i16.to_le_bytes();
        assert_eq!(c.convert(&data, 1), vec![16383, 16383]);
    }
}
