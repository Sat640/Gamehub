//! Bibliothek: verbindet gefundene und manuell hinzugefügte Spiele mit den
//! Benutzerdaten (Favoriten, Ausgeblendet, eigene Namen/Cover, zuletzt gespielt).
//! Gespeichert in %APPDATA%\GameHub\library.json

use super::{covers, Game, Launch, Source};
use crate::settings::data_dir;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct ManualGame {
    pub id: String,
    pub name: String,
    pub exe: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct LibraryData {
    pub manual: Vec<ManualGame>,
    pub favorites: BTreeSet<String>,
    pub hidden: BTreeSet<String>,
    pub last_played: BTreeMap<String, u64>,
    /// Vom Benutzer geänderte Namen
    pub names: BTreeMap<String, String>,
    /// Eigene Cover (Pfad im covers-Ordner)
    pub custom_covers: BTreeMap<String, String>,
    /// Ergebnis der Steam-Namenssuche: Spiel-ID -> Steam-AppID (0 = nicht auf Steam)
    pub steam_lookup: BTreeMap<String, u32>,
}

#[derive(Default)]
pub struct LibraryState {
    data: Mutex<LibraryData>,
    games: Mutex<Vec<Game>>,
    loaded: AtomicBool,
    cover_job_running: AtomicBool,
    cover_job_again: AtomicBool,
    /// Downloads, die in dieser Sitzung schon fehlgeschlagen sind (nicht dauernd neu versuchen)
    failed: Mutex<HashSet<String>>,
}

fn library_file() -> PathBuf {
    data_dir().join("library.json")
}
pub fn covers_dir() -> PathBuf {
    data_dir().join("covers")
}
pub fn icons_dir() -> PathBuf {
    data_dir().join("icons")
}

/// "steam:730" -> "steam_730" (sicher als Dateiname)
fn safe_id(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn load_data() -> LibraryData {
    std::fs::read_to_string(library_file())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_data(data: &LibraryData) -> Result<(), String> {
    std::fs::create_dir_all(data_dir()).map_err(|e| e.to_string())?;
    let tmp = library_file().with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(data).map_err(|e| e.to_string())?)
        .map_err(|e| format!("Speichern fehlgeschlagen: {e}"))?;
    std::fs::rename(&tmp, library_file()).map_err(|e| format!("Speichern fehlgeschlagen: {e}"))
}

fn manual_to_game(m: &ManualGame) -> Game {
    let exe = PathBuf::from(&m.exe);
    Game {
        id: m.id.clone(),
        name: m.name.clone(),
        source: Source::Manual,
        install_dir: exe.parent().map(|p| p.to_string_lossy().into_owned()),
        exe: Some(m.exe.clone()),
        launch: Launch::Exe { path: m.exe.clone(), args: m.args.clone() },
        ..Default::default()
    }
}

/// Favoriten, Namen, Cover usw. auf die Spieleliste anwenden
fn apply(games: &mut [Game], data: &LibraryData) {
    for g in games.iter_mut() {
        g.favorite = data.favorites.contains(&g.id);
        g.hidden = data.hidden.contains(&g.id);
        g.last_played = data.last_played.get(&g.id).copied();
        if g.original_name.is_empty() {
            g.original_name = g.name.clone();
        }
        match data.names.get(&g.id) {
            Some(n) => {
                g.name = n.clone();
                g.renamed = true;
            }
            None => {
                g.name = g.original_name.clone();
                g.renamed = false;
            }
        }
        let safe = safe_id(&g.id);
        g.custom_cover = false;
        g.cover = None;
        if let Some(c) = data.custom_covers.get(&g.id).filter(|c| Path::new(c).exists()) {
            g.cover = Some(c.clone());
            g.custom_cover = true;
        } else {
            let p = covers_dir().join(format!("{safe}.jpg"));
            if p.exists() {
                g.cover = Some(p.to_string_lossy().into_owned());
            }
        }
        let icon = icons_dir().join(format!("{safe}.png"));
        g.icon = icon.exists().then(|| icon.to_string_lossy().into_owned());
        let hero = covers_dir().join(format!("{safe}_hero.jpg"));
        g.hero = hero.exists().then(|| hero.to_string_lossy().into_owned());
        let logo = covers_dir().join(format!("{safe}_logo.png"));
        g.logo = logo.exists().then(|| logo.to_string_lossy().into_owned());
    }
}

/// Komplett neu einlesen
fn rebuild(state: &LibraryState) -> Vec<Game> {
    if !state.loaded.swap(true, Ordering::SeqCst) {
        *state.data.lock().unwrap() = load_data();
    }
    let mut games = super::scan_installed();
    let data = state.data.lock().unwrap().clone();
    games.extend(data.manual.iter().map(manual_to_game));
    apply(&mut games, &data);
    games.sort_by_key(|g| g.name.to_lowercase());
    *state.games.lock().unwrap() = games.clone();
    games
}

/// Nur die Benutzerdaten neu anwenden (schnell, ohne Neu-Suche)
fn reapply(state: &LibraryState) -> Vec<Game> {
    let data = state.data.lock().unwrap().clone();
    let mut games = state.games.lock().unwrap();
    // Manuelle Spiele können hinzugekommen oder weggefallen sein
    games.retain(|g| g.source != Source::Manual || data.manual.iter().any(|m| m.id == g.id));
    for m in &data.manual {
        if !games.iter().any(|g| g.id == m.id) {
            games.push(manual_to_game(m));
        }
    }
    apply(&mut games, &data);
    games.sort_by_key(|g| g.name.to_lowercase());
    games.clone()
}

fn notify(app: &AppHandle) {
    let _ = app.emit("library-updated", ());
}

/// Lädt fehlende Cover und Symbole im Hintergrund.
fn start_cover_job(app: &AppHandle) {
    let state = app.state::<LibraryState>();
    if state.cover_job_running.swap(true, Ordering::SeqCst) {
        state.cover_job_again.store(true, Ordering::SeqCst);
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        #[cfg(windows)]
        unsafe {
            // Für das Auslesen von Symbolen braucht die Windows-Shell COM
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        }
        let state = app.state::<LibraryState>();
        let agent = covers::agent();
        loop {
            state.cover_job_again.store(false, Ordering::SeqCst);
            let games = state.games.lock().unwrap().clone();
            let mut changed = 0;
            for g in &games {
                let safe = safe_id(&g.id);

                // Symbol aus der .exe
                if g.icon.is_none() {
                    if let Some(exe) = &g.exe {
                        let out = icons_dir().join(format!("{safe}.png"));
                        let key = format!("icon:{}", g.id);
                        if !state.failed.lock().unwrap().contains(&key) {
                            match crate::icons::extract_exe_icon(Path::new(exe), &out, 64) {
                                Ok(()) => changed += 1,
                                Err(e) => {
                                    log::debug!("Symbol {}: {e}", g.name);
                                    state.failed.lock().unwrap().insert(key);
                                }
                            }
                        }
                    }
                }

                // Cover, Banner (Hero) und Logo von Steam
                let need_cover = g.cover.is_none() && !state.failed.lock().unwrap().contains(&g.id);
                let hero_key = format!("hero:{}", g.id);
                let need_hero = g.hero.is_none() && !state.failed.lock().unwrap().contains(&hero_key);
                if !need_cover && !need_hero {
                    continue;
                }
                let appid = match g.steam_app_id {
                    Some(id) => Some(id),
                    None => {
                        let cached = state.data.lock().unwrap().steam_lookup.get(&g.id).copied();
                        match cached {
                            Some(0) => None,
                            Some(id) => Some(id),
                            None => match covers::lookup_steam_appid(&agent, &g.original_name) {
                                Ok(found) => {
                                    let mut data = state.data.lock().unwrap();
                                    data.steam_lookup.insert(g.id.clone(), found.unwrap_or(0));
                                    let _ = save_data(&data);
                                    found
                                }
                                Err(()) => None, // Netzwerkfehler: beim nächsten Start nochmal
                            },
                        }
                    }
                };
                if need_cover {
                    let ok = appid
                        .map(|id| covers::download_steam_cover(&agent, id, &covers_dir().join(format!("{safe}.jpg"))))
                        .unwrap_or(false);
                    if ok {
                        changed += 1;
                    } else {
                        state.failed.lock().unwrap().insert(g.id.clone());
                    }
                }
                if need_hero {
                    let ok = appid
                        .map(|id| {
                            let hero = covers::download_steam_art(&agent, id, "library_hero.jpg", &covers_dir().join(format!("{safe}_hero.jpg")));
                            if hero {
                                covers::download_steam_art(&agent, id, "logo.png", &covers_dir().join(format!("{safe}_logo.png")));
                            }
                            hero
                        })
                        .unwrap_or(false);
                    if ok {
                        changed += 1;
                    } else {
                        state.failed.lock().unwrap().insert(hero_key);
                    }
                }
                // Zwischendurch die Oberfläche aktualisieren
                if changed >= 8 {
                    reapply(&state);
                    notify(&app);
                    changed = 0;
                }
            }
            if changed > 0 {
                reapply(&state);
                notify(&app);
            }
            if !state.cover_job_again.load(Ordering::SeqCst) {
                break;
            }
        }
        state.cover_job_running.store(false, Ordering::SeqCst);
    });
}

fn update_data<F: FnOnce(&mut LibraryData)>(app: &AppHandle, f: F) -> Result<Vec<Game>, String> {
    let state = app.state::<LibraryState>();
    {
        let mut data = state.data.lock().unwrap();
        f(&mut data);
        save_data(&data)?;
    }
    let games = reapply(&state);
    notify(app);
    Ok(games)
}

/* ---------------- Befehle für die Oberfläche ---------------- */

#[tauri::command]
pub async fn get_library(app: AppHandle) -> Vec<Game> {
    let state = app.state::<LibraryState>();
    let games = if state.loaded.load(Ordering::SeqCst) {
        state.games.lock().unwrap().clone()
    } else {
        let g = rebuild(&state);
        start_cover_job(&app);
        g
    };
    games
}

#[tauri::command]
pub async fn refresh_library(app: AppHandle) -> Vec<Game> {
    let state = app.state::<LibraryState>();
    state.failed.lock().unwrap().clear();
    let games = rebuild(&state);
    start_cover_job(&app);
    notify(&app);
    games
}

/// Absichtlich nicht `async`: läuft dadurch im Hauptthread, den die Windows-Shell zum Starten bevorzugt.
#[tauri::command]
pub fn launch_game(app: AppHandle, state: State<LibraryState>, id: String) -> Result<(), String> {
    let game = state
        .games
        .lock()
        .unwrap()
        .iter()
        .find(|g| g.id == id)
        .cloned()
        .ok_or("Spiel nicht gefunden")?;
    super::launch(&game.launch)?;
    update_data(&app, |d| {
        d.last_played.insert(id, now());
    })?;
    Ok(())
}

#[tauri::command]
pub fn set_favorite(app: AppHandle, id: String, favorite: bool) -> Result<Vec<Game>, String> {
    update_data(&app, |d| {
        if favorite {
            d.favorites.insert(id);
        } else {
            d.favorites.remove(&id);
        }
    })
}

#[tauri::command]
pub fn set_hidden(app: AppHandle, id: String, hidden: bool) -> Result<Vec<Game>, String> {
    update_data(&app, |d| {
        if hidden {
            d.hidden.insert(id);
        } else {
            d.hidden.remove(&id);
        }
    })
}

#[tauri::command]
pub fn rename_game(app: AppHandle, id: String, name: String) -> Result<Vec<Game>, String> {
    let name = name.trim().to_string();
    update_data(&app, |d| {
        if name.is_empty() {
            d.names.remove(&id);
        } else {
            d.names.insert(id, name);
        }
    })
}

#[tauri::command]
pub fn add_manual_game(app: AppHandle, path: String) -> Result<Vec<Game>, String> {
    let p = PathBuf::from(&path);
    let is_exe = p.extension().map(|e| e.eq_ignore_ascii_case("exe")).unwrap_or(false);
    if !is_exe || !p.exists() {
        return Err("Bitte eine .exe-Datei auswählen".into());
    }
    let state = app.state::<LibraryState>();
    if state.data.lock().unwrap().manual.iter().any(|m| m.exe.eq_ignore_ascii_case(&path)) {
        return Err("Dieses Spiel ist schon in der Liste".into());
    }
    let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let id = format!(
        "manual:{}",
        SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
    );
    let games = update_data(&app, |d| {
        d.manual.push(ManualGame { id, name, exe: path, args: vec![] });
    })?;
    start_cover_job(&app);
    Ok(games)
}

#[tauri::command]
pub fn remove_manual_game(app: AppHandle, id: String) -> Result<Vec<Game>, String> {
    if let Some(c) = app.state::<LibraryState>().data.lock().unwrap().custom_covers.get(&id) {
        let _ = std::fs::remove_file(c);
    }
    let safe = safe_id(&id);
    let _ = std::fs::remove_file(covers_dir().join(format!("{safe}.jpg")));
    let _ = std::fs::remove_file(icons_dir().join(format!("{safe}.png")));
    update_data(&app, |d| {
        d.manual.retain(|m| m.id != id);
        d.favorites.remove(&id);
        d.hidden.remove(&id);
        d.last_played.remove(&id);
        d.names.remove(&id);
        d.custom_covers.remove(&id);
        d.steam_lookup.remove(&id);
    })
}

#[tauri::command]
pub fn set_custom_cover(app: AppHandle, id: String, path: String) -> Result<Vec<Game>, String> {
    let src = PathBuf::from(&path);
    let ext = src
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .filter(|e| ["jpg", "jpeg", "png", "webp"].contains(&e.as_str()))
        .ok_or("Bitte ein Bild auswählen (jpg, png oder webp)")?;
    std::fs::create_dir_all(covers_dir()).map_err(|e| e.to_string())?;
    // Neuer Dateiname bei jeder Änderung, damit kein altes Bild aus dem Zwischenspeicher erscheint
    let dest = covers_dir().join(format!("custom_{}_{}.{ext}", safe_id(&id), now()));
    std::fs::copy(&src, &dest).map_err(|e| format!("Bild kopieren fehlgeschlagen: {e}"))?;
    let old = app.state::<LibraryState>().data.lock().unwrap().custom_covers.get(&id).cloned();
    if let Some(old) = old {
        let _ = std::fs::remove_file(old);
    }
    update_data(&app, |d| {
        d.custom_covers.insert(id, dest.to_string_lossy().into_owned());
    })
}

#[tauri::command]
pub fn reset_cover(app: AppHandle, id: String) -> Result<Vec<Game>, String> {
    let old = app.state::<LibraryState>().data.lock().unwrap().custom_covers.get(&id).cloned();
    if let Some(old) = old {
        let _ = std::fs::remove_file(old);
    }
    let games = update_data(&app, |d| {
        d.custom_covers.remove(&id);
    })?;
    start_cover_job(&app);
    Ok(games)
}

/// Findet das Spiel, zu dem eine laufende .exe gehört (für Clip-Dateinamen)
pub fn game_for_path(app: &AppHandle, exe: &Path) -> Option<String> {
    let state = app.state::<LibraryState>();
    if !state.loaded.load(Ordering::SeqCst) {
        rebuild(&state);
    }
    let exe_l = exe.to_string_lossy().to_lowercase();
    let games = state.games.lock().unwrap();
    games
        .iter()
        .filter_map(|g| {
            let exact = g.exe.as_ref().map(|e| e.to_lowercase() == exe_l).unwrap_or(false);
            let dir = g.install_dir.as_ref().map(|d| d.trim_end_matches(['\\', '/']).to_lowercase());
            let inside = dir.map(|d| !d.is_empty() && exe_l.starts_with(&(d + "\\"))).unwrap_or(false);
            if exact {
                Some((usize::MAX, g.name.clone()))
            } else if inside {
                Some((g.install_dir.as_ref().map(|d| d.len()).unwrap_or(0), g.name.clone()))
            } else {
                None
            }
        })
        .max_by_key(|(score, _)| *score)
        .map(|(_, n)| n)
}
