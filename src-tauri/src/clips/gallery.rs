//! Clip-Galerie: alle Clips im Clip-Ordner mit Vorschaubild, Länge, Datum und Spiel.

use super::video::{command, ffmpeg_path};
use crate::settings::{data_dir, SettingsState};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipEntry {
    pub path: String,
    pub name: String,
    pub game: String,
    /// Unix-Zeit in Sekunden
    pub modified: u64,
    pub size: u64,
    pub duration: Option<f64>,
    pub thumb: Option<String>,
    /// Liegt im Unterordner "Exporte"
    pub exported: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CacheEntry {
    key: String,
    duration: f64,
    thumb: String,
}

#[derive(Default)]
pub struct GalleryState {
    cache: Mutex<Option<HashMap<String, CacheEntry>>>,
    job_running: AtomicBool,
}

pub fn thumbs_dir() -> PathBuf {
    data_dir().join("thumbs")
}

fn cache_file() -> PathBuf {
    data_dir().join("clips-cache.json")
}

pub fn exports_dir(app: &AppHandle) -> PathBuf {
    let s = app.state::<SettingsState>().0.lock().unwrap().clone();
    super::clip_folder(&s).join("Exporte")
}

/// "2026-12-07_21-14-03_Counter-Strike 2.mkv" -> "Counter-Strike 2"
fn game_from_name(stem: &str) -> String {
    let parts: Vec<&str> = stem.splitn(3, '_').collect();
    let looks_dated = parts.len() == 3 && parts[0].len() == 10 && parts[1].len() == 8 && parts[0].chars().nth(4) == Some('-');
    if looks_dated {
        // Endung "_2" bei doppelten Namen entfernen
        let g = parts[2];
        match g.rsplit_once('_') {
            Some((a, b)) if b.chars().all(|c| c.is_ascii_digit()) && !a.is_empty() => a.to_string(),
            _ => g.to_string(),
        }
    } else {
        stem.to_string()
    }
}

fn key_for(path: &Path, size: u64, modified: u64) -> String {
    format!("{}|{size}|{modified}", path.to_string_lossy().to_lowercase())
}

fn hash(s: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn load_cache(state: &GalleryState) -> HashMap<String, CacheEntry> {
    let mut c = state.cache.lock().unwrap();
    if c.is_none() {
        *c = Some(
            std::fs::read_to_string(cache_file())
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or_default(),
        );
    }
    c.clone().unwrap_or_default()
}

fn save_cache(state: &GalleryState, map: HashMap<String, CacheEntry>) {
    let _ = std::fs::create_dir_all(data_dir());
    if let Ok(t) = serde_json::to_string(&map) {
        let _ = std::fs::write(cache_file(), t);
    }
    *state.cache.lock().unwrap() = Some(map);
}

/// "Duration: 00:01:02.34" aus der FFmpeg-Ausgabe lesen
pub fn parse_duration(stderr: &str) -> Option<f64> {
    let i = stderr.find("Duration: ")?;
    let t = &stderr[i + 10..];
    let t = t.split(',').next()?.trim();
    let mut parts = t.split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let s: f64 = parts.next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + s)
}

/// Vorschaubild erzeugen und Länge auslesen (ein FFmpeg-Aufruf)
fn analyze(path: &Path, thumb: &Path) -> Option<f64> {
    let _ = std::fs::create_dir_all(thumbs_dir());
    let out = command(&ffmpeg_path())
        .args(["-hide_banner", "-ss", "1", "-i"])
        .arg(path)
        .args(["-frames:v", "1", "-vf", "scale=480:-2", "-q:v", "4", "-y"])
        .arg(thumb)
        .output()
        .ok()?;
    let err = String::from_utf8_lossy(&out.stderr);
    let d = parse_duration(&err);
    if !thumb.exists() {
        // Sehr kurzer Clip: erstes Bild nehmen
        let _ = command(&ffmpeg_path())
            .args(["-hide_banner", "-loglevel", "error", "-i"])
            .arg(path)
            .args(["-frames:v", "1", "-vf", "scale=480:-2", "-q:v", "4", "-y"])
            .arg(thumb)
            .output();
    }
    d
}

fn scan(app: &AppHandle) -> Vec<(PathBuf, u64, u64, bool)> {
    let s = app.state::<SettingsState>().0.lock().unwrap().clone();
    let base = super::clip_folder(&s);
    let mut out = Vec::new();
    for (dir, exported) in [(base.clone(), false), (base.join("Exporte"), true)] {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !["mkv", "mp4"].contains(&ext.as_str()) {
                continue;
            }
            let Ok(meta) = e.metadata() else { continue };
            let modified = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
            out.push((p, meta.len(), modified, exported));
        }
    }
    out.sort_by(|a, b| b.2.cmp(&a.2));
    out
}

pub fn list(app: &AppHandle) -> Vec<ClipEntry> {
    let state = app.state::<GalleryState>();
    let cache = load_cache(&state);
    let mut missing = false;
    let list: Vec<ClipEntry> = scan(app)
        .into_iter()
        .map(|(p, size, modified, exported)| {
            let key = key_for(&p, size, modified);
            let cached = cache.get(&key);
            if cached.is_none() {
                missing = true;
            }
            let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            ClipEntry {
                name: p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
                game: game_from_name(&stem),
                path: p.to_string_lossy().into_owned(),
                modified,
                size,
                duration: cached.map(|c| c.duration).filter(|d| *d > 0.0),
                thumb: cached.map(|c| c.thumb.clone()).filter(|t| Path::new(t).exists()),
                exported,
            }
        })
        .collect();
    if missing {
        start_job(app);
    }
    list
}

/// Fehlende Vorschaubilder im Hintergrund erzeugen
fn start_job(app: &AppHandle) {
    let state = app.state::<GalleryState>();
    if state.job_running.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<GalleryState>();
        let mut cache = load_cache(&state);
        let mut done = 0;
        for (p, size, modified, _) in scan(&app) {
            let key = key_for(&p, size, modified);
            if cache.contains_key(&key) {
                continue;
            }
            let thumb = thumbs_dir().join(format!("{}.jpg", hash(&key)));
            let duration = analyze(&p, &thumb).unwrap_or(0.0);
            cache.insert(key, CacheEntry { key: String::new(), duration, thumb: thumb.to_string_lossy().into_owned() });
            done += 1;
            if done % 4 == 0 {
                save_cache(&state, cache.clone());
                let _ = app.emit("clips-updated", ());
            }
        }
        // Einträge zu gelöschten Clips aufräumen
        let existing: std::collections::HashSet<String> = scan(&app).iter().map(|(p, s, m, _)| key_for(p, *s, *m)).collect();
        cache.retain(|k, v| {
            let keep = existing.contains(k);
            if !keep {
                let _ = std::fs::remove_file(&v.thumb);
            }
            keep
        });
        save_cache(&state, cache);
        state.job_running.store(false, Ordering::SeqCst);
        let _ = app.emit("clips-updated", ());
    });
}

/* ---------------- Befehle ---------------- */

#[tauri::command]
pub async fn clips_list(app: AppHandle) -> Vec<ClipEntry> {
    list(&app)
}

fn check_inside_clip_folder(app: &AppHandle, path: &Path) -> Result<(), String> {
    let s = app.state::<SettingsState>().0.lock().unwrap().clone();
    let base = super::clip_folder(&s);
    let ok = path.parent().map(|p| p == base || p == base.join("Exporte")).unwrap_or(false);
    if ok { Ok(()) } else { Err("Nur Clips im Clip-Ordner können geändert werden".into()) }
}

#[tauri::command]
pub fn clips_rename(app: AppHandle, path: String, name: String) -> Result<String, String> {
    let p = PathBuf::from(&path);
    check_inside_clip_folder(&app, &p)?;
    let clean: String = name
        .trim()
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { ' ' } else { c })
        .collect();
    let clean = clean.trim();
    if clean.is_empty() {
        return Err("Bitte einen Namen eingeben".into());
    }
    let ext = p.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_else(|| "mkv".into());
    let target = p.with_file_name(format!("{clean}.{ext}"));
    if target.exists() && target != p {
        return Err("Es gibt schon einen Clip mit diesem Namen".into());
    }
    std::fs::rename(&p, &target).map_err(|e| format!("Umbenennen fehlgeschlagen: {e}"))?;
    let _ = app.emit("clips-updated", ());
    Ok(target.to_string_lossy().into_owned())
}

/// Löscht in den Papierkorb (lässt sich also wiederherstellen)
#[tauri::command]
pub fn clips_delete(app: AppHandle, path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    check_inside_clip_folder(&app, &p)?;
    trash::delete(&p).map_err(|e| format!("Löschen fehlgeschlagen: {e}"))?;
    let _ = app.emit("clips-updated", ());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names() {
        assert_eq!(game_from_name("2026-12-07_21-14-03_Counter-Strike 2"), "Counter-Strike 2");
        assert_eq!(game_from_name("2026-12-07_21-14-03_Valorant_2"), "Valorant");
        assert_eq!(game_from_name("Mein bester Clip"), "Mein bester Clip");
        assert_eq!(parse_duration("  Duration: 00:01:02.50, start: 0"), Some(62.5));
    }
}
