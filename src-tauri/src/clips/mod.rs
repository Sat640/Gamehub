//! Clipping: nimmt dauerhaft im Hintergrund auf und behält die letzten X Sekunden.
//! Per Hotkey wird daraus ein Clip (MKV mit 1 Video- und 3 Tonspuren).

pub mod audio;
pub mod editor;
pub mod gallery;
mod ring;
mod save;
mod sys;
pub mod video;

use crate::settings::{Settings, SettingsState};
use audio::{AudioConfig, AudioEngine, TrackStatus};
use save::SavedClip;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use video::{Caps, VideoConfig, VideoProcess};

/// Aktuelle Zeit des Windows-Hochleistungszählers in 100-ns-Einheiten (gemeinsame Zeitbasis)
#[cfg(windows)]
pub fn qpc_100ns() -> u64 {
    use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
    let (mut c, mut f) = (0i64, 0i64);
    unsafe {
        let _ = QueryPerformanceCounter(&mut c);
        let _ = QueryPerformanceFrequency(&mut f);
    }
    if f <= 0 {
        return 0;
    }
    (c as u128 * 10_000_000 / f as u128) as u64
}

#[cfg(not(windows))]
pub fn qpc_100ns() -> u64 {
    use std::sync::OnceLock;
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_nanos() as u64 / 100
}

struct Session {
    video: VideoProcess,
    audio: AudioEngine,
    seconds: u32,
    started: Instant,
    cpu_ffmpeg: sys::CpuMeter,
    cpu_app: sys::CpuMeter,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RecStatus {
    pub running: bool,
    pub starting: bool,
    pub saving: bool,
    pub error: Option<String>,
    pub warning: Option<String>,
    pub encoder: String,
    pub encoder_label: String,
    pub monitor: String,
    pub resolution: String,
    pub fps_target: u32,
    pub fps: f64,
    pub dropped: u64,
    pub cpu_ffmpeg: f64,
    pub cpu_app: f64,
    /// Wie viele Sekunden schon im Puffer sind (bis zur eingestellten Länge)
    pub buffered: f64,
    pub seconds: u32,
    pub tracks: Vec<TrackStatus>,
    pub process_loopback: bool,
    pub last_clip: Option<SavedClip>,
    /// Farbumwandlung läuft auf der Grafikkarte
    pub gpu_convert: bool,
}

#[derive(Default)]
pub struct Recorder {
    session: Mutex<Option<Session>>,
    status: Mutex<RecStatus>,
    caps: Mutex<Option<Caps>>,
    saving: AtomicBool,
    /// Wird bei jedem Start/Stopp erhöht, damit alte Überwachungs-Threads aufhören
    generation: AtomicU64,
    busy: Mutex<()>,
    /// Zeitpunkte der letzten Abbrüche (für den automatischen Neustart)
    crashes: Mutex<Vec<Instant>>,
    /// GPU-Farbumwandlung hat auf diesem PC nicht funktioniert -> nicht nochmal probieren
    gpu_convert_failed: AtomicBool,
}

impl Recorder {
    pub fn is_running(&self) -> bool {
        self.session.lock().unwrap().is_some()
    }
}

/// Ein-/Ausschalten und Einstellung merken (blockiert beim Einschalten einige Sekunden)
pub fn set_enabled_blocking(app: &AppHandle, enabled: bool) -> Result<(), String> {
    {
        let state = app.state::<SettingsState>();
        let mut s = state.0.lock().unwrap();
        s.replay_enabled = enabled;
        crate::settings::save(&s)?;
    }
    if enabled {
        start(app)
    } else {
        stop(app);
        Ok(())
    }
}

fn work_dir() -> PathBuf {
    std::env::temp_dir().join("GameHub")
}

pub fn default_clip_folder() -> PathBuf {
    dirs::video_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Videos")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("GameHub")
}

pub fn clip_folder(s: &Settings) -> PathBuf {
    if s.clip_folder.trim().is_empty() {
        default_clip_folder()
    } else {
        PathBuf::from(s.clip_folder.trim())
    }
}

fn emit_status(app: &AppHandle) {
    let st = app.state::<Recorder>().status.lock().unwrap().clone();
    let _ = app.emit("replay-status", st);
}

fn update<F: FnOnce(&mut RecStatus)>(app: &AppHandle, f: F) {
    f(&mut app.state::<Recorder>().status.lock().unwrap());
    emit_status(app);
}

fn any_window_visible(app: &AppHandle) -> bool {
    app.webview_windows().values().any(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false))
}

fn discord_pid(app: &AppHandle) -> Option<u32> {
    app.state::<crate::discord::DiscordState>().0.lock().unwrap().main_pid
}

fn loopback_supported() -> bool {
    crate::sysinfo::collect().process_loopback_supported
}

fn start_video(cfg: &VideoConfig, dir: &std::path::Path) -> Result<VideoProcess, String> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(|e| format!("Temp-Ordner: {e}"))?;
    let mut v = VideoProcess::start(cfg.clone(), dir.to_path_buf())?;
    // Bis zu 6 Sekunden warten: läuft FFmpeg stabil und kommen Bilder an?
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(6) {
        if !v.running() {
            return Err(v.last_error());
        }
        if v.stats.lock().unwrap().frames > (cfg.fps as u64) {
            return Ok(v);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if v.running() {
        Ok(v)
    } else {
        Err(v.last_error())
    }
}

/// Aufnahme starten (blockiert einige Sekunden -> im Hintergrund-Thread aufrufen)
pub fn start(app: &AppHandle) -> Result<(), String> {
    let rec = app.state::<Recorder>();
    let _busy = rec.busy.lock().unwrap();
    if rec.session.lock().unwrap().is_some() {
        return Ok(());
    }
    update(app, |s| {
        s.starting = true;
        s.error = None;
        s.warning = None;
    });
    let result = (|| -> Result<(Session, VideoConfig, Option<String>), String> {
        let caps = {
            let mut c = rec.caps.lock().unwrap();
            if c.is_none() {
                *c = Some(video::probe_caps()?);
            }
            c.clone().unwrap()
        };
        if !caps.ddagrab {
            return Err("Die mitgelieferte FFmpeg-Version kann keine Bildschirmaufnahme (ddagrab fehlt).".into());
        }
        let s = app.state::<SettingsState>().0.lock().unwrap().clone();
        let monitor = video::pick_monitor(&s.capture_monitor).ok_or("Kein Monitor gefunden")?;
        let mut warning = None;
        let wanted = match s.video_encoder.as_str() {
            e @ ("nvenc" | "amf" | "qsv" | "x264") => e.to_string(),
            _ => video::encoder_for_vendor(monitor.vendor_id).to_string(),
        };
        let available = |e: &str| match e {
            "nvenc" => caps.nvenc,
            "amf" => caps.amf,
            "qsv" => caps.qsv,
            _ => caps.x264,
        };
        let encoder = if available(&wanted) { wanted } else { "x264".to_string() };
        let seconds = s.replay_seconds.clamp(15, 120);
        let wanted_encoder = encoder.clone();
        let mut cfg = VideoConfig {
            monitor,
            fps: if s.capture_fps == 30 { 30 } else { 60 },
            height: s.capture_resolution.parse().unwrap_or(0),
            quality: s.capture_quality.clone(),
            encoder,
            segment_wrap: (seconds as f64 / video::SEGMENT_SECONDS).ceil() as u32 + 4,
            gpu_convert: false,
        };
        let dir = work_dir().join("replay");
        // Reihenfolge der Versuche: sparsamster Weg zuerst
        //   1. gewählter Encoder + Farbumwandlung auf der GPU
        //   2. gewählter Encoder ohne GPU-Umwandlung
        //   3. x264 (Prozessor) mit / ohne GPU-Umwandlung
        let gpu_ok = caps.scale_d3d11 && !rec.gpu_convert_failed.load(Ordering::SeqCst);
        let mut attempts: Vec<(String, bool)> = Vec::new();
        if gpu_ok {
            attempts.push((cfg.encoder.clone(), true));
        }
        attempts.push((cfg.encoder.clone(), false));
        if cfg.encoder != "x264" && caps.x264 {
            if gpu_ok {
                attempts.push(("x264".into(), true));
            }
            attempts.push(("x264".into(), false));
        }
        let mut last_err = String::new();
        let mut started = None;
        for (enc, gpu) in attempts {
            cfg.encoder = enc;
            cfg.gpu_convert = gpu;
            match start_video(&cfg, &dir) {
                Ok(v) => {
                    started = Some(v);
                    break;
                }
                Err(e) => {
                    log::warn!("Start mit {} (GPU-Umwandlung: {gpu}) fehlgeschlagen: {e}", cfg.encoder);
                    if gpu {
                        rec.gpu_convert_failed.store(true, Ordering::SeqCst);
                    }
                    last_err = e;
                }
            }
        }
        let video = started.ok_or_else(|| format!("Aufnahme konnte nicht gestartet werden: {last_err}"))?;
        if cfg.encoder != wanted_encoder {
            warning = Some(format!(
                "{} konnte nicht gestartet werden ({last_err}). Es wird x264 über den Prozessor benutzt, das kostet deutlich mehr CPU.",
                video::encoder_label(&wanted_encoder)
            ));
        }
        let audio = AudioEngine::start(
            &AudioConfig {
                mic_enabled: s.mic_enabled,
                mic_device: s.mic_device.clone(),
                discord_enabled: s.record_discord,
                system_enabled: s.record_system,
                output_device: s.output_device.clone(),
                process_loopback: loopback_supported(),
                buffer_seconds: seconds as u64 + 20,
            },
            discord_pid(app),
        );
        Ok((
            Session { video, audio, seconds, started: Instant::now(), cpu_ffmpeg: sys::CpuMeter::new(), cpu_app: sys::CpuMeter::new() },
            cfg,
            warning,
        ))
    })();

    match result {
        Ok((session, cfg, warning)) => {
            let (w, h) = if cfg.height > 0 && cfg.height < cfg.monitor.height {
                ((cfg.monitor.width as f64 * cfg.height as f64 / cfg.monitor.height as f64) as u32, cfg.height)
            } else {
                (cfg.monitor.width, cfg.monitor.height)
            };
            *rec.session.lock().unwrap() = Some(session);
            let gen = rec.generation.fetch_add(1, Ordering::SeqCst) + 1;
            update(app, |s| {
                s.running = true;
                s.starting = false;
                s.warning = warning;
                s.encoder = cfg.encoder.clone();
                s.encoder_label = video::encoder_label(&cfg.encoder).into();
                s.monitor = format!("{} ({})", cfg.monitor.name, cfg.monitor.gpu);
                s.resolution = format!("{w}×{h}");
                s.fps_target = cfg.fps;
                s.gpu_convert = cfg.gpu_convert;
                s.process_loopback = loopback_supported();
            });
            crate::tray::set_recording(app, true);
            spawn_watcher(app.clone(), gen);
            Ok(())
        }
        Err(e) => {
            update(app, |s| {
                s.starting = false;
                s.running = false;
                s.error = Some(e.clone());
            });
            Err(e)
        }
    }
}

pub fn stop(app: &AppHandle) {
    let rec = app.state::<Recorder>();
    let _busy = rec.busy.lock().unwrap();
    rec.generation.fetch_add(1, Ordering::SeqCst);
    let session = rec.session.lock().unwrap().take();
    if let Some(s) = session {
        s.video.stop();
        s.audio.stop();
    }
    let _ = std::fs::remove_dir_all(work_dir().join("replay"));
    update(app, |s| {
        s.running = false;
        s.starting = false;
        s.fps = 0.0;
        s.cpu_ffmpeg = 0.0;
        s.buffered = 0.0;
        s.tracks.clear();
    });
    crate::tray::set_recording(app, false);
}

pub fn restart_if_running(app: &AppHandle) {
    let running = app.state::<Recorder>().session.lock().unwrap().is_some();
    if running {
        let app = app.clone();
        std::thread::spawn(move || {
            stop(&app);
            let _ = start(&app);
        });
    }
}

/// Überwacht die laufende Aufnahme: Statistik, Abstürze, Discord-Neustarts
fn spawn_watcher(app: AppHandle, gen: u64) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        let rec = app.state::<Recorder>();
        if rec.generation.load(Ordering::SeqCst) != gen {
            break;
        }
        let pid = discord_pid(&app);
        let died;
        {
            let mut guard = rec.session.lock().unwrap();
            let Some(sess) = guard.as_mut() else { break };
            if !sess.video.running() {
                died = Some(sess.video.last_error());
            } else {
                sess.audio.set_discord(pid);
                let stats = sess.video.stats.lock().unwrap().clone();
                #[cfg(windows)]
                let handle = {
                    use std::os::windows::io::AsRawHandle;
                    Some(sess.video.child.as_raw_handle() as isize)
                };
                #[cfg(not(windows))]
                let handle = None;
                let cpu_f = sess.cpu_ffmpeg.sample(sys::process_busy_time(handle));
                let cpu_a = sess.cpu_app.sample(sys::process_busy_time(None));
                let tracks = sess.audio.status();
                let buffered = sess.started.elapsed().as_secs_f64().min(sess.seconds as f64);
                let seconds = sess.seconds;
                drop(guard);
                {
                    let mut s = rec.status.lock().unwrap();
                    s.fps = stats.fps;
                    s.dropped = stats.dropped;
                    s.cpu_ffmpeg = (cpu_f * 10.0).round() / 10.0;
                    s.cpu_app = (cpu_a * 10.0).round() / 10.0;
                    s.tracks = tracks;
                    s.buffered = buffered;
                    s.seconds = seconds;
                }
                // Nur melden, wenn jemand zuschaut (spart Arbeit, solange GameHub versteckt ist)
                if any_window_visible(&app) {
                    emit_status(&app);
                }
                continue;
            }
        }
        if let Some(err) = died {
            log::warn!("Aufnahme abgebrochen: {err}");
            stop(&app);
            // Häufige Ursache: Das Spiel hat die Auflösung gewechselt oder eine Windows-Abfrage (UAC)
            // war im Vordergrund. Dann einfach neu starten, aber höchstens 3-mal pro Minute.
            let recent = {
                let mut c = rec.crashes.lock().unwrap();
                c.retain(|t| t.elapsed() < Duration::from_secs(60));
                c.push(Instant::now());
                c.len()
            };
            let enabled = app.state::<SettingsState>().0.lock().unwrap().replay_enabled;
            if enabled && recent <= 3 {
                std::thread::sleep(Duration::from_secs(2));
                if start(&app).is_ok() {
                    update(&app, |s| {
                        s.warning = Some(format!("Die Aufnahme wurde automatisch neu gestartet ({err})."));
                    });
                }
            } else {
                update(&app, |s| s.error = Some(format!("Aufnahme wurde unterbrochen: {err}")));
            }
            break;
        }
    });
}

/// Clip speichern. Läuft im Hintergrund, damit der Hotkey sofort zurückkehrt.
pub fn save_clip(app: &AppHandle) {
    let rec = app.state::<Recorder>();
    if rec.saving.swap(true, Ordering::SeqCst) {
        return; // Speichert gerade schon
    }
    // Spiel jetzt erkennen (solange es noch im Vordergrund ist)
    let game = sys::detect_game(app);
    let app = app.clone();
    std::thread::spawn(move || {
        let rec = app.state::<Recorder>();
        update(&app, |s| s.saving = true);
        let settings = app.state::<SettingsState>().0.lock().unwrap().clone();
        // Kurz warten, damit FFmpeg die letzten Bilder geschrieben hat
        std::thread::sleep(Duration::from_millis(400));
        let work = work_dir().join(format!("save_{}", qpc_100ns()));
        let prepared = {
            let guard = rec.session.lock().unwrap();
            match guard.as_ref() {
                Some(s) => save::prepare(&s.video, &s.audio, s.seconds, settings.av_offset_ms, &work),
                None => Err("Der Replay-Puffer ist aus. Schalte ihn zuerst ein.".into()),
            }
        };
        let result = prepared.and_then(|p| save::finish(p, &clip_folder(&settings), &game));
        rec.saving.store(false, Ordering::SeqCst);
        match result {
            Ok(clip) => {
                log::info!("Clip gespeichert: {}", clip.path);
                if settings.clip_sound {
                    sys::play_saved_sound();
                }
                if settings.clip_notification {
                    use tauri_plugin_notification::NotificationExt;
                    let _ = app
                        .notification()
                        .builder()
                        .title("Clip gespeichert")
                        .body(format!("{} · {:.0} s", clip.game, clip.seconds))
                        .show();
                }
                let _ = app.emit("clip-saved", &clip);
                after_clip_written(&app, std::path::Path::new(&clip.path));
                update(&app, |s| {
                    s.saving = false;
                    s.last_clip = Some(clip);
                });
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(&work);
                log::warn!("Clip: {e}");
                use tauri_plugin_notification::NotificationExt;
                let _ = app.notification().builder().title("Clip nicht gespeichert").body(&e).show();
                update(&app, |s| {
                    s.saving = false;
                    s.error = Some(e);
                });
            }
        }
    });
}

/// Wird nach jedem neuen Clip/Export aufgerufen (Platz für den Cloud-Abgleich in Etappe 6)
pub fn after_clip_written(app: &AppHandle, _path: &std::path::Path) {
    let _ = app.emit("clips-updated", ());
}

pub fn init(app: &AppHandle) {
    let enabled = app.state::<SettingsState>().0.lock().unwrap().replay_enabled;
    if enabled {
        let app = app.clone();
        std::thread::spawn(move || {
            // Etwas warten, bis Windows nach dem Anmelden fertig ist
            std::thread::sleep(Duration::from_secs(3));
            let _ = start(&app);
        });
    }
}

/* ---------------- Befehle ---------------- */

#[tauri::command]
pub fn replay_status(rec: State<Recorder>) -> RecStatus {
    rec.status.lock().unwrap().clone()
}

#[tauri::command]
pub async fn replay_set_enabled(app: AppHandle, enabled: bool) -> Result<(), String> {
    set_enabled_blocking(&app, enabled)
}

#[tauri::command]
pub fn replay_save(app: AppHandle) {
    save_clip(&app);
}

#[tauri::command]
pub fn replay_monitors() -> Vec<video::Monitor> {
    video::list_monitors()
}

#[derive(Serialize)]
pub struct AudioDevice {
    id: String,
    name: String,
}

#[tauri::command]
pub async fn replay_mic_devices() -> Vec<AudioDevice> {
    #[cfg(windows)]
    {
        audio::win::list_capture_devices().into_iter().map(|(id, name)| AudioDevice { id, name }).collect()
    }
    #[cfg(not(windows))]
    {
        vec![]
    }
}

#[tauri::command]
pub async fn replay_output_devices() -> Vec<AudioDevice> {
    #[cfg(windows)]
    {
        audio::win::list_render_devices().into_iter().map(|(id, name)| AudioDevice { id, name }).collect()
    }
    #[cfg(not(windows))]
    {
        vec![]
    }
}

#[tauri::command]
pub fn open_clip_folder(app: AppHandle) -> Result<(), String> {
    let s = app.state::<SettingsState>().0.lock().unwrap().clone();
    let folder = clip_folder(&s);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    crate::shell::open(&folder.to_string_lossy(), "", None)
}

#[tauri::command]
pub fn clip_folder_path(app: AppHandle) -> String {
    let s = app.state::<SettingsState>().0.lock().unwrap().clone();
    clip_folder(&s).to_string_lossy().into_owned()
}
