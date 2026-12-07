//! Clip-Editor: Vorschau vorbereiten (Video als MP4, jede Tonspur als WAV)
//! und den geschnittenen Clip exportieren.

use super::gallery::parse_duration;
use super::video::{command, ffmpeg_path};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

#[derive(Default)]
pub struct EditorState {
    exporting: AtomicBool,
    cancel: AtomicBool,
    child: Mutex<Option<u32>>,
}

pub fn edit_dir() -> PathBuf {
    std::env::temp_dir().join("GameHub").join("edit")
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackInfo {
    pub title: String,
    pub wav: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorData {
    pub path: String,
    pub name: String,
    pub duration: f64,
    pub preview: String,
    pub tracks: Vec<TrackInfo>,
    pub width: u32,
    pub height: u32,
}

/// Infos aus "ffmpeg -i" lesen: Tonspuren (mit Titel) und Bildgröße
fn probe(path: &Path) -> Result<(f64, Vec<String>, u32, u32), String> {
    let out = command(&ffmpeg_path()).args(["-hide_banner", "-i"]).arg(path).output().map_err(|e| e.to_string())?;
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    let duration = parse_duration(&err).ok_or("Datei ist kein gültiges Video")?;
    let mut titles = Vec::new();
    let (mut w, mut h) = (0, 0);
    let lines: Vec<&str> = err.lines().collect();
    for (i, l) in lines.iter().enumerate() {
        if l.contains("Stream #") && l.contains("Audio:") {
            // Titel steht in den folgenden Metadaten-Zeilen
            let title = lines[i + 1..]
                .iter()
                .take_while(|n| !n.contains("Stream #"))
                .find_map(|n| n.trim().strip_prefix("title").map(|t| t.trim_start_matches([' ', ':']).trim().to_string()))
                .unwrap_or_else(|| format!("Tonspur {}", titles.len() + 1));
            titles.push(title);
        }
        if l.contains("Stream #") && l.contains("Video:") && w == 0 {
            // "..., 2560x1440 [SAR ..." oder "..., 1920x1080, ..."
            for part in l.split([',', ' ']) {
                if let Some((a, b)) = part.split_once('x') {
                    if let (Ok(a), Ok(b)) = (a.parse::<u32>(), b.parse::<u32>()) {
                        if a > 16 && b > 16 {
                            w = a;
                            h = b;
                            break;
                        }
                    }
                }
            }
        }
    }
    Ok((duration, titles, w, h))
}

fn hash(s: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    format!("{:016x}", h.finish())
}

#[tauri::command]
pub async fn editor_prepare(path: String) -> Result<EditorData, String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err("Clip nicht gefunden".into());
    }
    let (duration, titles, width, height) = probe(&p)?;
    let modified = p.metadata().and_then(|m| m.modified()).map(|t| format!("{t:?}")).unwrap_or_default();
    let dir = edit_dir().join(hash(&format!("{path}|{modified}")));
    let preview = dir.join("preview.mp4");
    let wavs: Vec<PathBuf> = (0..titles.len()).map(|i| dir.join(format!("track{i}.wav"))).collect();

    let ready = preview.exists() && wavs.iter().all(|w| w.exists());
    if !ready {
        // Alte Vorschauen löschen (nur die letzte behalten)
        let _ = std::fs::remove_dir_all(edit_dir());
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        // Ein Aufruf: Video ohne Neukodieren als MP4, jede Tonspur als WAV
        let mut cmd = command(&ffmpeg_path());
        cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-i"]).arg(&p);
        cmd.args(["-map", "0:v:0", "-c:v", "copy", "-an", "-movflags", "+faststart"]).arg(&preview);
        for (i, w) in wavs.iter().enumerate() {
            cmd.args(["-map", &format!("0:a:{i}"), "-ac", "2", "-ar", "48000", "-c:a", "pcm_s16le"]).arg(w);
        }
        let out = cmd.output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("Vorschau konnte nicht erstellt werden: {}", err.lines().last().unwrap_or("")));
        }
    }
    Ok(EditorData {
        name: p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        path,
        duration,
        preview: preview.to_string_lossy().into_owned(),
        tracks: titles.into_iter().zip(wavs).map(|(title, w)| TrackInfo { title, wav: w.to_string_lossy().into_owned() }).collect(),
        width,
        height,
    })
}

/// Öffnet den Editor als eigenes, großes Fenster
#[tauri::command]
pub async fn open_editor(app: AppHandle, path: String) -> Result<(), String> {
    crate::overlay::hide(&app, false);
    let url = format!("index.html?clip={}", urlencode(&path));
    if let Some(w) = app.get_webview_window("editor") {
        let _ = w.destroy();
    }
    WebviewWindowBuilder::new(&app, "editor", WebviewUrl::App(url.into()))
        .title("Clip-Editor – GameHub")
        .inner_size(1240.0, 820.0)
        .min_inner_size(900.0, 600.0)
        .decorations(false)
        .center()
        .background_color(tauri::window::Color(17, 18, 20, 255))
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackMix {
    /// 0.0 bis 2.0 (1.0 = unverändert)
    pub volume: f64,
    pub muted: bool,
    /// dB, -12 bis +12
    pub bass: f64,
    pub treble: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    pub path: String,
    pub start: f64,
    pub end: f64,
    /// "mp4" = Tonspuren gemischt, "mkv" = Tonspuren getrennt
    pub format: String,
    /// "original" | "high" | "medium" | "low"
    pub quality: String,
    pub tracks: Vec<TrackMix>,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportDone {
    pub path: String,
    pub size: u64,
}

fn audio_filter(i: usize, t: &TrackMix) -> String {
    let vol = if t.muted { 0.0 } else { t.volume.clamp(0.0, 2.0) };
    let mut f = format!("[0:a:{i}]volume={vol:.3}");
    if t.bass.abs() > 0.1 {
        f.push_str(&format!(",bass=g={:.1}:f=110", t.bass.clamp(-12.0, 12.0)));
    }
    if t.treble.abs() > 0.1 {
        f.push_str(&format!(",treble=g={:.1}:f=5000", t.treble.clamp(-12.0, 12.0)));
    }
    f
}

fn video_args(encoder: &str, quality: &str, height: u32) -> Vec<String> {
    let scale = (height.max(720) as f64 / 1080.0).powf(1.5).max(0.6);
    let (mbps, crf) = match quality {
        "low" => (6.0, "27"),
        "medium" => (12.0, "23"),
        _ => (20.0, "19"),
    };
    let br = format!("{}k", (mbps * scale * 1000.0) as u32);
    let max = format!("{}k", (mbps * scale * 1500.0) as u32);
    let v: Vec<&str> = match encoder {
        "nvenc" => vec!["-c:v", "h264_nvenc", "-preset", "p5", "-rc", "vbr", "-b:v", &br, "-maxrate", &max],
        "amf" => vec!["-c:v", "h264_amf", "-quality", "balanced", "-rc", "vbr_peak", "-b:v", &br, "-maxrate", &max],
        "qsv" => vec!["-c:v", "h264_qsv", "-preset", "medium", "-b:v", &br, "-maxrate", &max],
        _ => vec!["-c:v", "libx264", "-preset", "fast", "-crf", crf],
    };
    let mut out: Vec<String> = v.into_iter().map(String::from).collect();
    out.extend(["-pix_fmt", "yuv420p"].map(String::from));
    out
}

fn build_export_args(req: &ExportRequest, out: &Path, encoder: &str, height: u32) -> Vec<String> {
    let dur = (req.end - req.start).max(0.1);
    let mut a: Vec<String> = vec!["-hide_banner".into(), "-loglevel".into(), "error".into(), "-y".into()];
    a.extend(["-ss".into(), format!("{:.3}", req.start.max(0.0)), "-t".into(), format!("{dur:.3}"), "-i".into()]);
    a.push(req.path.clone());

    let mut filters = Vec::new();
    let mut maps: Vec<String> = vec!["-map".into(), "0:v:0".into()];
    if req.format == "mp4" {
        let active: Vec<(usize, &TrackMix)> = req.tracks.iter().enumerate().filter(|(_, t)| !t.muted && t.volume > 0.0).collect();
        if active.is_empty() {
            maps.push("-an".into());
        } else {
            for (i, t) in &active {
                filters.push(format!("{}[a{i}]", audio_filter(*i, t)));
            }
            let inputs: String = active.iter().map(|(i, _)| format!("[a{i}]")).collect();
            filters.push(format!("{inputs}amix=inputs={}:normalize=0:duration=longest[aout]", active.len()));
            maps.extend(["-map".into(), "[aout]".into()]);
        }
    } else {
        for (i, t) in req.tracks.iter().enumerate() {
            filters.push(format!("{}[a{i}]", audio_filter(i, t)));
            maps.extend(["-map".into(), format!("[a{i}]")]);
        }
    }
    if !filters.is_empty() {
        a.extend(["-filter_complex".into(), filters.join(";")]);
    }
    a.extend(maps);
    if req.quality == "original" {
        a.extend(["-c:v".into(), "copy".into()]);
    } else {
        a.extend(video_args(encoder, &req.quality, height));
    }
    a.extend(["-c:a".into(), "aac".into(), "-b:a".into(), "192k".into()]);
    if req.format == "mkv" {
        for (i, title) in ["Mikrofon", "Discord", "PC-Ton"].iter().enumerate().take(req.tracks.len()) {
            a.push(format!("-metadata:s:a:{i}"));
            a.push(format!("title={title}"));
        }
    } else {
        a.extend(["-movflags".into(), "+faststart".into()]);
    }
    a.extend(["-progress".into(), "pipe:1".into(), "-nostats".into()]);
    a.push(out.to_string_lossy().into_owned());
    a
}

fn run_export(app: &AppHandle, args: &[String], duration: f64) -> Result<(), String> {
    let mut child = command(&ffmpeg_path())
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let state = app.state::<EditorState>();
    *state.child.lock().unwrap() = Some(child.id());
    let stderr = child.stderr.take();
    let err_thread = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(mut e) = stderr {
            use std::io::Read;
            let _ = e.read_to_string(&mut s);
        }
        s
    });
    if let Some(out) = child.stdout.take() {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if state.cancel.load(Ordering::SeqCst) {
                let _ = child.kill();
                break;
            }
            if let Some(v) = line.strip_prefix("out_time_us=") {
                if let Ok(us) = v.trim().parse::<f64>() {
                    let pct = (us / 1e6 / duration * 100.0).clamp(0.0, 99.0);
                    let _ = app.emit("export-progress", pct);
                }
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    *state.child.lock().unwrap() = None;
    let err = err_thread.join().unwrap_or_default();
    if state.cancel.load(Ordering::SeqCst) {
        return Err("Export abgebrochen".into());
    }
    if status.success() {
        Ok(())
    } else {
        Err(err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("unbekannter Fehler").to_string())
    }
}

#[tauri::command]
pub fn editor_export(app: AppHandle, req: ExportRequest) -> Result<(), String> {
    let state = app.state::<EditorState>();
    if state.exporting.swap(true, Ordering::SeqCst) {
        return Err("Es läuft schon ein Export".into());
    }
    state.cancel.store(false, Ordering::SeqCst);
    std::thread::spawn(move || {
        let result = (|| -> Result<ExportDone, String> {
            let folder = super::gallery::exports_dir(&app);
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            let base: String = req
                .name
                .trim()
                .chars()
                .map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { ' ' } else { c })
                .collect();
            let base = if base.trim().is_empty() { "Clip".to_string() } else { base.trim().to_string() };
            let ext = if req.format == "mp4" { "mp4" } else { "mkv" };
            let mut out = folder.join(format!("{base}.{ext}"));
            let mut n = 2;
            while out.exists() {
                out = folder.join(format!("{base} ({n}).{ext}"));
                n += 1;
            }
            let (_, _, _, height) = probe(Path::new(&req.path))?;
            // Encoder wie bei der Aufnahme; klappt er nicht, x264
            let s = app.state::<crate::settings::SettingsState>().0.lock().unwrap().clone();
            let enc = match s.video_encoder.as_str() {
                e @ ("nvenc" | "amf" | "qsv" | "x264") => e.to_string(),
                _ => crate::sysinfo::collect().recommended_encoder,
            };
            let dur = (req.end - req.start).max(0.1);
            let first = run_export(&app, &build_export_args(&req, &out, &enc, height), dur);
            if let Err(e) = first {
                if req.quality != "original" && enc != "x264" && !e.contains("abgebrochen") {
                    log::warn!("Export mit {enc} fehlgeschlagen ({e}), versuche x264");
                    run_export(&app, &build_export_args(&req, &out, "x264", height), dur)?;
                } else {
                    let _ = std::fs::remove_file(&out);
                    return Err(e);
                }
            }
            let size = out.metadata().map(|m| m.len()).unwrap_or(0);
            Ok(ExportDone { path: out.to_string_lossy().into_owned(), size })
        })();
        app.state::<EditorState>().exporting.store(false, Ordering::SeqCst);
        match result {
            Ok(done) => {
                let _ = app.emit("export-progress", 100.0);
                let _ = app.emit("export-done", &done);
                let _ = app.emit("clips-updated", ());
                crate::clips::after_clip_written(&app, Path::new(&done.path));
            }
            Err(e) => {
                let _ = app.emit("export-error", format!("Export fehlgeschlagen: {e}"));
            }
        }
    });
    Ok(())
}

#[tauri::command]
pub fn editor_cancel_export(app: AppHandle) {
    app.state::<EditorState>().cancel.store(true, Ordering::SeqCst);
}
