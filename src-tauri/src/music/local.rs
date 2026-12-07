//! Lokaler Musik-Player für einen Ordner (mp3, flac, ogg, wav).
//! Die Wiedergabe läuft in einem eigenen Thread. Die Oberfläche schickt Befehle
//! und bekommt den Zustand per Event "local-player".

use crate::settings::{data_dir, SettingsState};
use lofty::prelude::*;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

const EXTENSIONS: &[&str] = &["mp3", "flac", "ogg", "oga", "wav"];
const MAX_TRACKS: usize = 5000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub index: Option<usize>,
    pub track: Option<Track>,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub volume: f32,
    pub cover: Option<String>,
    pub error: Option<String>,
    pub scanning: bool,
    pub track_count: usize,
}

enum Cmd {
    Play(usize),
    Toggle,
    Next,
    Prev,
    Seek(f64),
    Volume(f32),
    Stop,
}

pub struct LocalPlayer {
    tx: Mutex<Option<Sender<Cmd>>>,
    playlist: Mutex<Vec<Track>>,
    state: Mutex<PlayerState>,
}

impl Default for LocalPlayer {
    fn default() -> Self {
        Self { tx: Mutex::new(None), playlist: Mutex::new(vec![]), state: Mutex::new(PlayerState::default()) }
    }
}

fn read_track(path: &Path) -> Track {
    let fallback = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut t = Track { path: path.to_string_lossy().into_owned(), title: fallback, artist: String::new(), album: String::new(), duration: 0.0 };
    if let Ok(file) = lofty::read_from_path(path) {
        t.duration = file.properties().duration().as_secs_f64();
        if let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) {
            if let Some(v) = tag.title().filter(|v| !v.trim().is_empty()) {
                t.title = v.to_string();
            }
            t.artist = tag.artist().map(|v| v.to_string()).unwrap_or_default();
            t.album = tag.album().map(|v| v.to_string()).unwrap_or_default();
        }
    }
    t
}

fn scan_folder(dir: &Path) -> Vec<Track> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
        for e in entries {
            if out.len() >= MAX_TRACKS {
                return;
            }
            let p = e.path();
            if p.is_dir() {
                if depth < 6 {
                    walk(&p, out, depth + 1);
                }
            } else if p
                .extension()
                .map(|x| EXTENSIONS.contains(&x.to_string_lossy().to_lowercase().as_str()))
                .unwrap_or(false)
            {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    walk(dir, &mut files, 0);
    files.iter().map(|p| read_track(p)).collect()
}

/// Cover aus den Tags in eine Datei schreiben (für die Anzeige)
fn extract_cover(track: &Path, n: u64) -> Option<String> {
    let file = lofty::read_from_path(track).ok()?;
    let tag = file.primary_tag().or_else(|| file.first_tag())?;
    let pic = tag.pictures().first()?;
    let ext = match pic.mime_type().map(|m| m.as_str()) {
        Some("image/png") => "png",
        _ => "jpg",
    };
    let dir = data_dir().join("music");
    let _ = std::fs::create_dir_all(&dir);
    // Alte Cover löschen
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.flatten() {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let out = dir.join(format!("cover_{n}.{ext}"));
    std::fs::write(&out, pic.data()).ok()?;
    Some(out.to_string_lossy().into_owned())
}

fn emit(app: &AppHandle) {
    let lp = app.state::<LocalPlayer>();
    let s = lp.state.lock().unwrap().clone();
    let _ = app.emit("local-player", s);
}

fn update<F: FnOnce(&mut PlayerState)>(app: &AppHandle, f: F) {
    let lp = app.state::<LocalPlayer>();
    f(&mut lp.state.lock().unwrap());
    emit(app);
}

/// Wiedergabe-Thread. Besitzt das Audiogerät (das darf den Thread nicht wechseln).
fn run(app: AppHandle, rx: std::sync::mpsc::Receiver<Cmd>, volume: f32) {
    let mut sink = match rodio::DeviceSinkBuilder::open_default_sink() {
        Ok(s) => s,
        Err(e) => {
            update(&app, |s| s.error = Some(format!("Kein Audiogerät gefunden: {e}")));
            return;
        }
    };
    sink.log_on_drop(false);
    let player = rodio::Player::connect_new(sink.mixer());
    player.set_volume(volume);
    let mut current: Option<usize> = None;
    let mut cover_counter = 0u64;

    let start = |idx: usize, current: &mut Option<usize>, cover_counter: &mut u64| {
        let lp = app.state::<LocalPlayer>();
        let track = lp.playlist.lock().unwrap().get(idx).cloned();
        let Some(track) = track else { return };
        player.clear();
        match std::fs::File::open(&track.path).map_err(|e| e.to_string()).and_then(|f| {
            rodio::Decoder::try_from(f).map_err(|e| e.to_string())
        }) {
            Ok(src) => {
                use rodio::Source;
                let dur = src.total_duration().map(|d| d.as_secs_f64()).unwrap_or(track.duration);
                player.append(src);
                player.play();
                *current = Some(idx);
                *cover_counter += 1;
                let cover = extract_cover(Path::new(&track.path), *cover_counter);
                update(&app, |s| {
                    s.index = Some(idx);
                    s.track = Some(track.clone());
                    s.playing = true;
                    s.position = 0.0;
                    s.duration = dur;
                    s.cover = cover;
                    s.error = None;
                });
            }
            Err(e) => {
                *current = Some(idx);
                update(&app, |s| {
                    s.index = Some(idx);
                    s.track = Some(track.clone());
                    s.playing = false;
                    s.error = Some(format!("{} kann nicht abgespielt werden: {e}", track.title));
                });
            }
        }
    };

    let count = || app.state::<LocalPlayer>().playlist.lock().unwrap().len();

    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(cmd) => match cmd {
                Cmd::Play(i) => start(i, &mut current, &mut cover_counter),
                Cmd::Toggle => match current {
                    None if count() > 0 => start(0, &mut current, &mut cover_counter),
                    None => {}
                    Some(_) if player.empty() => {
                        let i = current.unwrap_or(0);
                        start(i, &mut current, &mut cover_counter)
                    }
                    Some(_) => {
                        if player.is_paused() {
                            player.play();
                        } else {
                            player.pause();
                        }
                        let playing = !player.is_paused();
                        update(&app, |s| s.playing = playing);
                    }
                },
                Cmd::Next => {
                    let n = count();
                    if n > 0 {
                        start(current.map(|c| (c + 1) % n).unwrap_or(0), &mut current, &mut cover_counter);
                    }
                }
                Cmd::Prev => {
                    let n = count();
                    if n > 0 {
                        // Nach 3 Sekunden: Lied von vorne, sonst vorheriges Lied
                        if player.get_pos().as_secs_f64() > 3.0 && !player.empty() {
                            let _ = player.try_seek(Duration::ZERO);
                        } else {
                            start(current.map(|c| (c + n - 1) % n).unwrap_or(0), &mut current, &mut cover_counter);
                        }
                    }
                }
                Cmd::Seek(secs) => {
                    if let Err(e) = player.try_seek(Duration::from_secs_f64(secs.max(0.0))) {
                        log::debug!("Spulen: {e}");
                    }
                }
                Cmd::Volume(v) => player.set_volume(v.clamp(0.0, 1.0)),
                Cmd::Stop => {
                    player.clear();
                    current = None;
                    update(&app, |s| {
                        *s = PlayerState { volume: s.volume, track_count: s.track_count, ..Default::default() };
                    });
                }
            },
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }

        // Lied zu Ende -> nächstes
        if current.is_some() && player.empty() && !player.is_paused() {
            let playing = app.state::<LocalPlayer>().state.lock().unwrap().playing;
            if playing {
                let n = count();
                if n > 0 {
                    start((current.unwrap() + 1) % n, &mut current, &mut cover_counter);
                }
            }
        }
        if current.is_some() && !player.is_paused() && !player.empty() {
            let pos = player.get_pos().as_secs_f64();
            update(&app, |s| s.position = pos);
        }
    }
}

fn send(app: &AppHandle, cmd: Cmd) -> Result<(), String> {
    let lp = app.state::<LocalPlayer>();
    let mut tx = lp.tx.lock().unwrap();
    if tx.is_none() {
        let (t, rx) = channel();
        let volume = app.state::<SettingsState>().0.lock().unwrap().music_volume;
        let a = app.clone();
        std::thread::Builder::new()
            .name("gamehub-audio".into())
            .spawn(move || run(a, rx, volume))
            .map_err(|e| e.to_string())?;
        *tx = Some(t);
    }
    if tx.as_ref().unwrap().send(cmd).is_err() {
        *tx = None;
        return Err("Audio-Wiedergabe ist abgestürzt, bitte nochmal versuchen".into());
    }
    Ok(())
}

/// Ordner einlesen (im Hintergrund)
pub fn load_folder(app: &AppHandle, folder: String) {
    if folder.is_empty() {
        return;
    }
    update(app, |s| s.scanning = true);
    let app = app.clone();
    std::thread::spawn(move || {
        let tracks = scan_folder(Path::new(&folder));
        let n = tracks.len();
        let lp = app.state::<LocalPlayer>();
        *lp.playlist.lock().unwrap() = tracks;
        update(&app, |s| {
            s.scanning = false;
            s.track_count = n;
        });
        let _ = app.emit("local-playlist", ());
    });
}

pub fn init(app: &AppHandle) {
    let s = app.state::<SettingsState>().0.lock().unwrap().clone();
    app.state::<LocalPlayer>().state.lock().unwrap().volume = s.music_volume;
    load_folder(app, s.music_folder);
}

/* ---------------- Befehle ---------------- */

#[tauri::command]
pub fn local_get_state(lp: State<LocalPlayer>) -> PlayerState {
    lp.state.lock().unwrap().clone()
}

#[tauri::command]
pub fn local_get_playlist(lp: State<LocalPlayer>) -> Vec<Track> {
    lp.playlist.lock().unwrap().clone()
}

#[tauri::command]
pub fn local_set_folder(app: AppHandle, folder: String) -> Result<(), String> {
    if !Path::new(&folder).is_dir() {
        return Err("Ordner nicht gefunden".into());
    }
    let _ = send(&app, Cmd::Stop);
    {
        let state = app.state::<SettingsState>();
        let mut s = state.0.lock().unwrap();
        s.music_folder = folder.clone();
        crate::settings::save(&s)?;
    }
    load_folder(&app, folder);
    Ok(())
}

#[tauri::command]
pub fn local_rescan(app: AppHandle) {
    let folder = app.state::<SettingsState>().0.lock().unwrap().music_folder.clone();
    load_folder(&app, folder);
}

/// action: "play" (mit index), "toggle", "next", "prev", "seek" (mit value), "volume" (mit value), "stop"
#[tauri::command]
pub fn local_control(app: AppHandle, action: String, index: Option<usize>, value: Option<f64>) -> Result<(), String> {
    let cmd = match action.as_str() {
        "play" => Cmd::Play(index.unwrap_or(0)),
        "toggle" => Cmd::Toggle,
        "next" => Cmd::Next,
        "prev" => Cmd::Prev,
        "seek" => Cmd::Seek(value.unwrap_or(0.0)),
        "volume" => {
            let v = value.unwrap_or(0.6).clamp(0.0, 1.0) as f32;
            update(&app, |s| s.volume = v);
            let state = app.state::<SettingsState>();
            let mut s = state.0.lock().unwrap();
            s.music_volume = v;
            let _ = crate::settings::save(&s);
            Cmd::Volume(v)
        }
        "stop" => Cmd::Stop,
        _ => return Err(format!("Unbekannte Aktion {action}")),
    };
    send(&app, cmd)
}

pub fn music_dir() -> PathBuf {
    data_dir().join("music")
}
