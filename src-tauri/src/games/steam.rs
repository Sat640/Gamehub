//! Steam: Bibliotheksordner aus libraryfolders.vdf, Spiele aus appmanifest_*.acf

use super::vdf;
use super::{Game, Launch, Source};
use std::path::{Path, PathBuf};

/// Werkzeuge, die Steam wie Spiele installiert, die aber keine sind
const NOT_GAMES: &[u32] = &[
    228980,  // Steamworks Common Redistributables
    250820,  // SteamVR
    1070560, // Steam Linux Runtime
    1391110, // Steam Linux Runtime - Soldier
    1628350, // Steam Linux Runtime - Sniper
    1493710, // Proton Experimental
    1826330, // Proton EasyAntiCheat Runtime
    1161040, // Proton BattlEye Runtime
];

pub fn steam_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        use winreg::RegKey;
        if let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam") {
            if let Ok(p) = k.get_value::<String, _>("SteamPath") {
                let p = PathBuf::from(p.replace('/', "\\"));
                if p.exists() {
                    return Some(p);
                }
            }
        }
        if let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\WOW6432Node\Valve\Steam") {
            if let Ok(p) = k.get_value::<String, _>("InstallPath") {
                let p = PathBuf::from(p);
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    let fallback = PathBuf::from(r"C:\Program Files (x86)\Steam");
    fallback.exists().then_some(fallback)
}

fn library_folders(steam: &Path) -> Vec<PathBuf> {
    let mut out = vec![steam.to_path_buf()];
    let file = steam.join("steamapps").join("libraryfolders.vdf");
    if let Ok(text) = std::fs::read_to_string(file) {
        let root = vdf::parse(&text);
        if let Some(lf) = vdf::get(&root, "libraryfolders").and_then(|v| v.as_obj()) {
            for entry in lf.values() {
                // Neues Format: { "path" "..." }, altes Format: "1" "D:\\SteamLibrary"
                let path = match entry {
                    vdf::Value::Obj(o) => vdf::get_str(o, "path").map(str::to_string),
                    vdf::Value::Str(s) if s.contains(':') => Some(s.clone()),
                    _ => None,
                };
                if let Some(p) = path {
                    let p = PathBuf::from(p);
                    if !out.iter().any(|o| o.to_string_lossy().eq_ignore_ascii_case(&p.to_string_lossy())) {
                        out.push(p);
                    }
                }
            }
        }
    }
    out
}

pub fn scan() -> Vec<Game> {
    let Some(steam) = steam_dir() else { return vec![] };
    let mut games = Vec::new();
    for lib in library_folders(&steam) {
        let apps = lib.join("steamapps");
        let Ok(entries) = std::fs::read_dir(&apps) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(entry.path()) else { continue };
            let root = vdf::parse(&text);
            let Some(state) = vdf::get(&root, "AppState").and_then(|v| v.as_obj()) else { continue };
            let Some(appid) = vdf::get_str(state, "appid").and_then(|s| s.parse::<u32>().ok()) else { continue };
            let title = vdf::get_str(state, "name").unwrap_or_default().to_string();
            let flags: u32 = vdf::get_str(state, "StateFlags").and_then(|s| s.parse().ok()).unwrap_or(0);

            if NOT_GAMES.contains(&appid)
                || title.starts_with("Proton ")
                || title.starts_with("Steam Linux Runtime")
                || title.is_empty()
                || flags & 4 == 0
            // 4 = vollständig installiert
            {
                continue;
            }
            let install_dir = vdf::get_str(state, "installdir")
                .map(|d| apps.join("common").join(d))
                .filter(|p| p.exists());

            games.push(Game {
                id: format!("steam:{appid}"),
                name: title,
                source: Source::Steam,
                install_dir: install_dir.map(|p| p.to_string_lossy().into_owned()),
                exe: None,
                launch: Launch::Url(format!("steam://rungameid/{appid}")),
                steam_app_id: Some(appid),
                ..Default::default()
            });
        }
    }
    games
}
