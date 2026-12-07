//! Einstellungen: liegen als JSON in %APPDATA%\GameHub\settings.json
//!
//! Neue Felder bekommen über `#[serde(default)]` automatisch einen Standardwert,
//! damit alte Einstellungsdateien nach einem Update weiter funktionieren.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Mit Windows starten
    pub autostart: bool,
    /// Beim Autostart nur im Infobereich starten (kein Fenster)
    pub start_minimized: bool,
    /// X-Button versteckt das Fenster im Infobereich statt die App zu beenden
    pub close_to_tray: bool,
    /// Video-Encoder für Clips: "auto" | "nvenc" | "amf" | "qsv" | "x264".
    /// "auto" = passend zur Grafikkarte des aufgenommenen Monitors.
    pub video_encoder: String,
    /// Tastenkombination für das Overlay, z. B. "Alt+G". Leer = aus.
    pub overlay_hotkey: String,
    /// Ordner mit lokaler Musik
    pub music_folder: String,
    /// Lautstärke des lokalen Players, 0.0 bis 1.0
    pub music_volume: f32,
    /// Client-ID der eigenen Spotify-App (developer.spotify.com)
    pub spotify_client_id: String,

    // ---- Clipping ----
    /// Replay-Puffer läuft (wird beim Start von GameHub wieder eingeschaltet)
    pub replay_enabled: bool,
    /// Länge des Puffers in Sekunden (15–120)
    pub replay_seconds: u32,
    pub clip_hotkey: String,
    /// Leer = Videos\GameHub
    pub clip_folder: String,
    /// "Adapter:Ausgang", leer = Hauptmonitor
    pub capture_monitor: String,
    pub capture_fps: u32,
    /// Zielhöhe in Pixeln als Text ("1080"), "native" = Originalgröße
    pub capture_resolution: String,
    /// "high" | "medium" | "low"
    pub capture_quality: String,
    pub mic_enabled: bool,
    /// Leer = Standard-Mikrofon von Windows
    pub mic_device: String,
    /// Discord als eigene Spur aufnehmen
    pub record_discord: bool,
    /// PC-Ton aufnehmen
    pub record_system: bool,
    /// Ausgabegerät für den PC-Ton, leer = Windows-Standard
    pub output_device: String,
    /// Ton gegenüber dem Bild verschieben (ms, positiv = Ton später)
    pub av_offset_ms: i32,
    pub clip_sound: bool,
    pub clip_notification: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            autostart: false,
            start_minimized: true,
            close_to_tray: true,
            video_encoder: "auto".into(),
            overlay_hotkey: "Alt+G".into(),
            music_folder: String::new(),
            music_volume: 0.6,
            spotify_client_id: String::new(),
            replay_enabled: false,
            replay_seconds: 30,
            clip_hotkey: "Alt+F10".into(),
            clip_folder: String::new(),
            capture_monitor: String::new(),
            capture_fps: 60,
            capture_resolution: "native".into(),
            capture_quality: "high".into(),
            mic_enabled: true,
            mic_device: String::new(),
            record_discord: true,
            record_system: true,
            output_device: String::new(),
            av_offset_ms: 0,
            clip_sound: true,
            clip_notification: true,
        }
    }
}

pub struct SettingsState(pub Mutex<Settings>);

/// %APPDATA%\GameHub
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(dirs::config_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("GameHub")
}

pub fn settings_file() -> PathBuf {
    data_dir().join("settings.json")
}

pub fn load() -> Settings {
    let path = settings_file();
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
            // Kaputte Datei nicht überschreiben, sondern zur Seite legen
            log::warn!("settings.json ungültig ({e}), benutze Standardwerte");
            let _ = fs::rename(&path, path.with_extension("json.bak"));
            Settings::default()
        }),
        Err(_) => Settings::default(),
    }
}

pub fn save(settings: &Settings) -> Result<(), String> {
    let dir = data_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Ordner {dir:?} anlegen fehlgeschlagen: {e}"))?;
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    // Erst in eine Temp-Datei schreiben, dann umbenennen: so ist die Datei nie halb geschrieben.
    let tmp = dir.join("settings.json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("Speichern fehlgeschlagen: {e}"))?;
    fs::rename(&tmp, settings_file()).map_err(|e| format!("Speichern fehlgeschlagen: {e}"))?;
    Ok(())
}
