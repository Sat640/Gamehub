//! Programme-Schnellstartleiste. Gespeichert in %APPDATA%\GameHub\programs.json

use crate::settings::data_dir;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Program {
    pub id: String,
    pub name: String,
    pub path: String,
    pub args: String,
    /// Lokaler Pfad zum Symbol (wird beim Laden gesetzt, nicht gespeichert)
    #[serde(skip_deserializing)]
    pub icon: Option<String>,
    #[serde(skip_deserializing)]
    pub missing: bool,
}

#[derive(Default)]
pub struct ProgramsState {
    list: Mutex<Option<Vec<Program>>>,
}

fn file() -> PathBuf {
    data_dir().join("programs.json")
}

fn icon_path(id: &str) -> PathBuf {
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    crate::games::library::icons_dir().join(format!("prog_{safe}.png"))
}

fn decorate(list: &mut [Program]) {
    for p in list.iter_mut() {
        let ip = icon_path(&p.id);
        if !ip.exists() && Path::new(&p.path).exists() {
            let _ = crate::icons::extract_exe_icon(Path::new(&p.path), &ip, 64);
        }
        p.icon = ip.exists().then(|| ip.to_string_lossy().into_owned());
        p.missing = !Path::new(&p.path).exists();
    }
}

fn load(state: &ProgramsState) -> Vec<Program> {
    let mut guard = state.list.lock().unwrap();
    if guard.is_none() {
        let list: Vec<Program> = std::fs::read_to_string(file())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        *guard = Some(list);
    }
    guard.clone().unwrap_or_default()
}

fn store(app: &AppHandle, mut list: Vec<Program>) -> Result<Vec<Program>, String> {
    std::fs::create_dir_all(data_dir()).map_err(|e| e.to_string())?;
    let tmp = file().with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?)
        .map_err(|e| format!("Speichern fehlgeschlagen: {e}"))?;
    std::fs::rename(&tmp, file()).map_err(|e| format!("Speichern fehlgeschlagen: {e}"))?;
    decorate(&mut list);
    *app.state::<ProgramsState>().list.lock().unwrap() = Some(list.clone());
    let _ = app.emit("programs-updated", ());
    Ok(list)
}

#[tauri::command]
pub async fn get_programs(app: AppHandle) -> Vec<Program> {
    let state = app.state::<ProgramsState>();
    let mut list = load(&state);
    let needs_icons = list.iter().any(|p| p.icon.is_none());
    decorate(&mut list);
    if needs_icons {
        *state.list.lock().unwrap() = Some(list.clone());
    }
    list
}

#[tauri::command]
pub fn add_program(app: AppHandle, state: State<ProgramsState>, path: String) -> Result<Vec<Program>, String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err("Datei nicht gefunden".into());
    }
    let mut list = load(&state);
    if list.iter().any(|x| x.path.eq_ignore_ascii_case(&path)) {
        return Err("Dieses Programm ist schon in der Leiste".into());
    }
    let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let id = format!("p{}", SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0));
    list.push(Program { id, name, path, ..Default::default() });
    store(&app, list)
}

#[tauri::command]
pub fn update_program(
    app: AppHandle,
    state: State<ProgramsState>,
    id: String,
    name: String,
    args: String,
) -> Result<Vec<Program>, String> {
    let mut list = load(&state);
    let p = list.iter_mut().find(|p| p.id == id).ok_or("Programm nicht gefunden")?;
    if !name.trim().is_empty() {
        p.name = name.trim().to_string();
    }
    p.args = args.trim().to_string();
    store(&app, list)
}

#[tauri::command]
pub fn remove_program(app: AppHandle, state: State<ProgramsState>, id: String) -> Result<Vec<Program>, String> {
    let mut list = load(&state);
    list.retain(|p| p.id != id);
    let _ = std::fs::remove_file(icon_path(&id));
    store(&app, list)
}

/// `delta`: -1 = nach vorne, +1 = nach hinten
#[tauri::command]
pub fn move_program(app: AppHandle, state: State<ProgramsState>, id: String, delta: i32) -> Result<Vec<Program>, String> {
    let mut list = load(&state);
    let Some(i) = list.iter().position(|p| p.id == id) else { return Err("Programm nicht gefunden".into()) };
    let j = (i as i32 + delta).clamp(0, list.len() as i32 - 1) as usize;
    list.swap(i, j);
    store(&app, list)
}

#[tauri::command]
pub fn launch_program(state: State<ProgramsState>, id: String) -> Result<(), String> {
    let list = load(&state);
    let p = list.iter().find(|p| p.id == id).ok_or("Programm nicht gefunden")?;
    if !Path::new(&p.path).exists() {
        return Err(format!("Datei nicht gefunden: {}", p.path));
    }
    let dir = Path::new(&p.path).parent().map(|d| d.to_string_lossy().into_owned());
    crate::shell::open(&p.path, &p.args, dir.as_deref())
}
