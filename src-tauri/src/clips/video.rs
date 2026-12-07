//! Bildschirmaufnahme mit FFmpeg (ddagrab = Windows Desktop Duplication, läuft auf der GPU).
//! FFmpeg schreibt laufend 2-Sekunden-Stücke (seg000.ts, seg001.ts, ...) und überschreibt
//! die ältesten wieder (Ringpuffer). Die Liste der fertigen Stücke steht in list.csv.

use serde::Serialize;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub const SEGMENT_SECONDS: f64 = 2.0;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Monitor {
    /// "Adapter:Ausgang", z. B. "0:1"
    pub id: String,
    pub adapter: u32,
    pub output: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
    pub vendor_id: u32,
    pub gpu: String,
}

#[cfg(windows)]
pub fn list_monitors() -> Vec<Monitor> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    let mut out = Vec::new();
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else { return out };
        let mut a = 0u32;
        while let Ok(adapter) = factory.EnumAdapters1(a) {
            let desc = adapter.GetDesc1().unwrap_or_default();
            let len = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
            let gpu = String::from_utf16_lossy(&desc.Description[..len]).trim().to_string();
            let mut o = 0u32;
            while let Ok(output) = adapter.EnumOutputs(o) {
                if let Ok(od) = output.GetDesc() {
                    if od.AttachedToDesktop.as_bool() {
                        let r = od.DesktopCoordinates;
                        let l = od.DeviceName.iter().position(|&c| c == 0).unwrap_or(od.DeviceName.len());
                        let dev = String::from_utf16_lossy(&od.DeviceName[..l]);
                        let short = dev.trim_start_matches(r"\\.\").replace("DISPLAY", "Monitor ");
                        out.push(Monitor {
                            id: format!("{a}:{o}"),
                            adapter: a,
                            output: o,
                            name: short,
                            width: (r.right - r.left) as u32,
                            height: (r.bottom - r.top) as u32,
                            primary: r.left == 0 && r.top == 0,
                            vendor_id: desc.VendorId,
                            gpu: gpu.clone(),
                        });
                    }
                }
                o += 1;
            }
            a += 1;
        }
    }
    out
}

#[cfg(not(windows))]
pub fn list_monitors() -> Vec<Monitor> {
    vec![]
}

pub fn pick_monitor(id: &str) -> Option<Monitor> {
    let all = list_monitors();
    all.iter()
        .find(|m| m.id == id)
        .or_else(|| all.iter().find(|m| m.primary))
        .or_else(|| all.first())
        .cloned()
}

pub fn ffmpeg_path() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.parent().map(|p| p.join("ffmpeg.exe")).unwrap_or_else(|| PathBuf::from("ffmpeg.exe"))
}

pub fn command(path: &Path) -> Command {
    let mut c = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

/// Was die mitgelieferte FFmpeg-Version kann
#[derive(Debug, Clone, Default)]
pub struct Caps {
    pub ddagrab: bool,
    pub nvenc: bool,
    pub amf: bool,
    pub qsv: bool,
    pub x264: bool,
    /// GPU-Skalierung/Farbumwandlung (ab FFmpeg 8)
    pub scale_d3d11: bool,
}

pub fn probe_caps() -> Result<Caps, String> {
    let path = ffmpeg_path();
    if !path.exists() {
        return Err(format!("ffmpeg.exe fehlt neben GameHub ({})", path.display()));
    }
    let run = |arg: &str| -> String {
        command(&path)
            .args(["-hide_banner", arg])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    };
    let enc = run("-encoders");
    let filters = run("-filters");
    Ok(Caps {
        ddagrab: filters.contains(" ddagrab "),
        nvenc: enc.contains("h264_nvenc"),
        amf: enc.contains("h264_amf"),
        qsv: enc.contains("h264_qsv"),
        x264: enc.contains("libx264"),
        scale_d3d11: filters.contains(" scale_d3d11 "),
    })
}

#[derive(Debug, Clone)]
pub struct VideoConfig {
    pub monitor: Monitor,
    pub fps: u32,
    /// Zielhöhe, 0 = Originalgröße
    pub height: u32,
    pub quality: String,
    /// "nvenc" | "amf" | "qsv" | "x264"
    pub encoder: String,
    pub segment_wrap: u32,
    /// Bild schon auf der Grafikkarte nach NV12 umwandeln (und ggf. verkleinern).
    /// Spart Speicherbandbreite und Rechenzeit, braucht scale_d3d11.
    pub gpu_convert: bool,
}

pub fn encoder_for_vendor(vendor: u32) -> &'static str {
    match vendor {
        0x10DE => "nvenc",
        0x1002 | 0x1022 => "amf",
        0x8086 => "qsv",
        _ => "x264",
    }
}

pub fn encoder_label(e: &str) -> &'static str {
    match e {
        "nvenc" => "NVENC (Nvidia)",
        "amf" => "AMF (AMD)",
        "qsv" => "Quick Sync (Intel)",
        _ => "x264 (Prozessor)",
    }
}

/// Bitrate in kbit/s, abhängig von Auflösung, FPS und Qualität
fn bitrate_kbps(cfg: &VideoConfig) -> u32 {
    let (w, h) = output_size(cfg);
    let pixels = (w * h) as f64 / (1920.0 * 1080.0);
    let fps = (cfg.fps as f64 / 60.0).max(0.6);
    let base = match cfg.quality.as_str() {
        "low" => 6_000.0,
        "medium" => 10_000.0,
        _ => 16_000.0,
    };
    ((base * pixels.max(0.4) * fps) as u32).clamp(3_000, 80_000)
}

fn output_size(cfg: &VideoConfig) -> (u32, u32) {
    let m = &cfg.monitor;
    if cfg.height == 0 || cfg.height >= m.height {
        (m.width, m.height)
    } else {
        let w = (m.width as f64 * cfg.height as f64 / m.height as f64 / 2.0).round() as u32 * 2;
        (w, cfg.height)
    }
}

pub fn build_args(cfg: &VideoConfig, dir: &Path) -> Vec<String> {
    let scale = cfg.height > 0 && cfg.height < cfg.monitor.height;
    let gop = cfg.fps * 2;
    let br = bitrate_kbps(cfg);
    let mut filter = format!(
        "ddagrab=output_idx={}:framerate={}:draw_mouse=1,setpts=PTS-STARTPTS",
        cfg.monitor.output, cfg.fps
    );
    let (w, h) = output_size(cfg);
    if cfg.gpu_convert {
        // Umwandlung + Skalierung mit dem Video-Prozessor der Grafikkarte (sehr sparsam)
        filter.push_str(&format!(",scale_d3d11=width={w}:height={h}:format=nv12"));
        match cfg.encoder.as_str() {
            "x264" => filter.push_str(",hwdownload,format=nv12"),
            "qsv" => filter.push_str(",hwmap=derive_device=qsv,format=qsv"),
            _ => {} // NVENC/AMF nehmen die GPU-Bilder direkt
        }
    } else {
        // Ohne scale_d3d11: Skalieren geht nur über den Arbeitsspeicher (kostet CPU)
        let sw_scale = format!(",hwdownload,format=bgra,scale={w}:{h}:flags=bilinear,format=nv12");
        match cfg.encoder.as_str() {
            "x264" => {
                if scale {
                    filter.push_str(&sw_scale);
                } else {
                    filter.push_str(",hwdownload,format=bgra,format=yuv420p");
                }
            }
            "qsv" => {
                if scale {
                    filter.push_str(&sw_scale);
                } else {
                    filter.push_str(",hwmap=derive_device=qsv,format=qsv,vpp_qsv=format=nv12");
                }
            }
            _ => {
                if scale {
                    filter.push_str(&sw_scale);
                }
            }
        }
    }
    filter.push_str("[v]");

    let mut a: Vec<String> = vec![
        "-hide_banner".into(),
        "-loglevel".into(),
        "warning".into(),
        "-init_hw_device".into(),
        format!("d3d11va=dx:{}", cfg.monitor.adapter),
        "-filter_hw_device".into(),
        "dx".into(),
        "-filter_complex".into(),
        filter,
        "-map".into(),
        "[v]".into(),
        "-fps_mode".into(),
        "passthrough".into(),
    ];
    let rate = |a: &mut Vec<String>| {
        a.extend(["-b:v".into(), format!("{br}k"), "-maxrate".into(), format!("{}k", br * 3 / 2), "-bufsize".into(), format!("{}k", br * 2)]);
    };
    match cfg.encoder.as_str() {
        "nvenc" => {
            // p1 = schnellste Stufe, ull = geringste Verzögerung, keine Mehrfachdurchläufe
            a.extend(["-c:v", "h264_nvenc", "-preset", "p1", "-tune", "ull", "-multipass", "disabled", "-rc", "vbr", "-forced-idr", "1"].map(String::from));
            rate(&mut a);
        }
        "amf" => {
            a.extend(["-c:v", "h264_amf", "-usage", "ultralowlatency", "-quality", "speed", "-rc", "vbr_peak"].map(String::from));
            rate(&mut a);
        }
        "qsv" => {
            // low_power = fester Hardware-Encoder, belastet die Grafikeinheit kaum
            a.extend(["-c:v", "h264_qsv", "-preset", "veryfast", "-low_power", "1"].map(String::from));
            rate(&mut a);
        }
        _ => {
            let crf = match cfg.quality.as_str() {
                "low" => "27",
                "medium" => "24",
                _ => "21",
            };
            a.extend(["-c:v", "libx264", "-preset", "veryfast", "-crf", crf].map(String::from));
            a.extend(["-maxrate".into(), format!("{}k", br * 3 / 2), "-bufsize".into(), format!("{}k", br * 2)]);
        }
    }
    a.extend([
        "-bf".into(),
        "0".into(),
        "-g".into(),
        gop.to_string(),
        "-force_key_frames".into(),
        format!("expr:gte(t,n_forced*{SEGMENT_SECONDS})"),
        "-f".into(),
        "segment".into(),
        "-segment_time".into(),
        SEGMENT_SECONDS.to_string(),
        "-segment_wrap".into(),
        cfg.segment_wrap.to_string(),
        "-segment_list".into(),
        dir.join("list.csv").to_string_lossy().into_owned(),
        "-segment_list_type".into(),
        "csv".into(),
        "-segment_list_size".into(),
        cfg.segment_wrap.to_string(),
        "-segment_format".into(),
        "mpegts".into(),
        "-reset_timestamps".into(),
        "0".into(),
        "-progress".into(),
        "pipe:1".into(),
        "-stats_period".into(),
        "0.5".into(),
        "-nostats".into(),
        "-y".into(),
        dir.join("seg%03d.ts").to_string_lossy().into_owned(),
    ]);
    a
}

/// Laufender FFmpeg-Prozess mit Auswertung der Fortschrittsmeldungen
pub struct VideoProcess {
    pub child: Child,
    stdin: Option<ChildStdin>,
    pub stats: Arc<Mutex<VideoStats>>,
    pub log: Arc<Mutex<VecDeque<String>>>,
    /// Zuordnung Videozeit -> QPC: qpc_sekunden = videozeit + offset (als f64-Bits gespeichert)
    offset_bits: Arc<AtomicU64>,
    pub dir: PathBuf,
    pub config: VideoConfig,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoStats {
    pub fps: f64,
    pub frames: u64,
    pub dropped: u64,
    pub out_time: f64,
}

impl VideoProcess {
    pub fn start(cfg: VideoConfig, dir: PathBuf) -> Result<Self, String> {
        let args = build_args(&cfg, &dir);
        log::info!("ffmpeg {}", args.join(" "));
        let mut cmd = command(&ffmpeg_path());
        cmd.args(&args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            // Normale Priorität: Das Spiel hat Vorrang
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn().map_err(|e| format!("FFmpeg konnte nicht gestartet werden: {e}"))?;
        let stats = Arc::new(Mutex::new(VideoStats::default()));
        let log = Arc::new(Mutex::new(VecDeque::new()));
        let offset_bits = Arc::new(AtomicU64::new(f64::INFINITY.to_bits()));

        if let Some(out) = child.stdout.take() {
            let stats = stats.clone();
            let offset = offset_bits.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    let Some((k, v)) = line.split_once('=') else { continue };
                    let mut s = stats.lock().unwrap();
                    match k {
                        "fps" => s.fps = v.trim().parse().unwrap_or(0.0),
                        "frame" => s.frames = v.trim().parse().unwrap_or(0),
                        "drop_frames" => s.dropped = v.trim().parse().unwrap_or(0),
                        "out_time_us" => {
                            let Ok(us) = v.trim().parse::<i64>() else { continue };
                            if us <= 0 {
                                continue;
                            }
                            let o = us as f64 / 1e6;
                            s.out_time = o;
                            // Kleinster Wert von (Empfangszeit - Videozeit) = Zeitpunkt des ersten Bildes
                            let r = super::qpc_100ns() as f64 / 1e7;
                            let cand = r - o;
                            let cur = f64::from_bits(offset.load(Ordering::Relaxed));
                            if cand < cur {
                                offset.store(cand.to_bits(), Ordering::Relaxed);
                            }
                        }
                        _ => {}
                    }
                }
            });
        }
        if let Some(err) = child.stderr.take() {
            let log = log.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(err).lines().map_while(Result::ok) {
                    log::debug!("ffmpeg: {line}");
                    let mut l = log.lock().unwrap();
                    if l.len() > 40 {
                        l.pop_front();
                    }
                    l.push_back(line);
                }
            });
        }
        let stdin = child.stdin.take();
        Ok(Self { child, stdin, stats, log, offset_bits, dir, config: cfg })
    }

    /// QPC-Sekunden des ersten Videobilds (Videozeit 0), sobald bekannt
    pub fn offset(&self) -> Option<f64> {
        let v = f64::from_bits(self.offset_bits.load(Ordering::Relaxed));
        v.is_finite().then(|| v - 1.0 / self.config.fps as f64)
    }

    pub fn running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    pub fn last_error(&self) -> String {
        let l = self.log.lock().unwrap();
        l.iter()
            .rev()
            .find(|s| !s.trim().is_empty() && !s.contains("Past duration"))
            .cloned()
            .unwrap_or_else(|| "unbekannter Fehler".into())
    }

    pub fn stop(mut self) {
        if let Some(mut stdin) = self.stdin.take() {
            let _ = stdin.write_all(b"q");
            let _ = stdin.flush();
        }
        for _ in 0..30 {
            if !self.running() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Ein fertiges Stück aus list.csv
#[derive(Debug, Clone)]
pub struct Segment {
    pub file: String,
    pub start: f64,
    pub end: f64,
}

pub fn read_segment_list(dir: &Path) -> Vec<Segment> {
    // Die Datei wird von FFmpeg ständig neu geschrieben -> bei Bedarf kurz nochmal versuchen
    for _ in 0..5 {
        if let Ok(text) = std::fs::read_to_string(dir.join("list.csv")) {
            let segs: Vec<Segment> = text
                .lines()
                .filter_map(|l| {
                    let mut p = l.split(',');
                    let file = p.next()?.trim().trim_matches('"').to_string();
                    let start = p.next()?.trim().parse().ok()?;
                    let end = p.next()?.trim().parse().ok()?;
                    Some(Segment { file, start, end })
                })
                .collect();
            if !segs.is_empty() {
                return segs;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    vec![]
}

/// "seg007.ts" -> 7
pub fn segment_index(file: &str) -> Option<u32> {
    file.trim_start_matches("seg").trim_end_matches(".ts").parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn segment_names() {
        assert_eq!(segment_index("seg007.ts"), Some(7));
    }
}
