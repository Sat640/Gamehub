//! Discord: prüft alle paar Sekunden, ob Discord läuft, und kann es starten.
//! Discord wird NICHT in GameHub eingebettet.

use crate::process::{self, ProcessInfo};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// Discord gibt es in drei Varianten
const VARIANTS: &[(&str, &str, &str)] = &[
    // (Prozessname, Ordner in %LOCALAPPDATA%, Anzeigename)
    ("Discord.exe", "Discord", "Discord"),
    ("DiscordPTB.exe", "DiscordPTB", "Discord PTB"),
    ("DiscordCanary.exe", "DiscordCanary", "Discord Canary"),
];

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct DiscordStatus {
    pub running: bool,
    /// "Discord", "Discord PTB" oder "Discord Canary"
    pub variant: Option<String>,
    /// Prozess-ID des Haupt-Prozesses (der oberste Discord-Prozess)
    pub main_pid: Option<u32>,
    /// Discord ist installiert (Update.exe gefunden)
    pub installed: bool,
}

#[derive(Default)]
pub struct DiscordState(pub Mutex<DiscordStatus>);

fn local_app_data() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default()
}

fn updater(folder: &str) -> PathBuf {
    local_app_data().join(folder).join("Update.exe")
}

/// Discord startet mehrere Prozesse. Der Haupt-Prozess ist der, dessen
/// Eltern-Prozess KEIN Discord-Prozess ist.
pub fn find_main_process(procs: &[ProcessInfo]) -> Option<(u32, &'static str)> {
    for (exe, _, label) in VARIANTS {
        let same: Vec<&ProcessInfo> = procs.iter().filter(|p| p.name.eq_ignore_ascii_case(exe)).collect();
        if let Some(main) = same.iter().find(|p| !same.iter().any(|o| o.pid == p.parent_pid)) {
            return Some((main.pid, label));
        }
    }
    None
}

pub fn current_status() -> DiscordStatus {
    let procs = process::list();
    let installed = VARIANTS.iter().any(|(_, folder, _)| updater(folder).exists());
    match find_main_process(&procs) {
        Some((pid, label)) => DiscordStatus {
            running: true,
            variant: Some(label.to_string()),
            main_pid: Some(pid),
            installed: true,
        },
        None => DiscordStatus { installed, ..Default::default() },
    }
}

/// Hintergrund-Thread: meldet Änderungen per Event "discord-status".
pub fn start_watcher(app: AppHandle) {
    std::thread::spawn(move || loop {
        let status = current_status();
        let state = app.state::<DiscordState>();
        let changed = {
            let mut cur = state.0.lock().unwrap();
            let changed = *cur != status;
            *cur = status.clone();
            changed
        };
        if changed {
            let _ = app.emit("discord-status", &status);
        }
        std::thread::sleep(Duration::from_secs(3));
    });
}

#[tauri::command]
pub fn get_discord_status(state: tauri::State<DiscordState>) -> DiscordStatus {
    state.0.lock().unwrap().clone()
}

/// Startet Discord. Läuft es schon, holt derselbe Aufruf das Fenster nach vorne.
#[tauri::command]
pub fn start_discord(state: tauri::State<DiscordState>) -> Result<(), String> {
    let running = state.0.lock().unwrap().variant.clone();
    // Zuerst die Variante, die gerade läuft, sonst die erste installierte
    let order: Vec<&(&str, &str, &str)> = VARIANTS
        .iter()
        .filter(|v| running.as_deref() == Some(v.2))
        .chain(VARIANTS.iter())
        .collect();
    for (exe, folder, _) in order {
        let up = updater(folder);
        if up.exists() {
            return crate::shell::open(&up.to_string_lossy(), &format!("--processStart {exe}"), None);
        }
    }
    Err("Discord ist nicht installiert. Download: discord.com".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_parent_process() {
        let p = |pid, parent_pid, name: &str| ProcessInfo { pid, parent_pid, name: name.into() };
        let procs = vec![p(1, 0, "explorer.exe"), p(10, 1, "Discord.exe"), p(11, 10, "Discord.exe"), p(12, 10, "Discord.exe")];
        assert_eq!(find_main_process(&procs), Some((10, "Discord")));
    }
}
