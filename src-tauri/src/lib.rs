mod clips;
mod discord;
mod games;
mod hotkeys;
mod icons;
mod music;
mod process;
mod programs;
mod shell;
mod overlay;
mod settings;
mod sysinfo;
mod tray;

use settings::{Settings, SettingsState};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/// Dieses Argument hängt Windows beim Autostart an. So wissen wir,
/// ob die App vom Benutzer oder automatisch gestartet wurde.
const AUTOSTART_ARG: &str = "--autostart";

/// Bereiche, die man als eigenes kleines Fenster ablösen kann.
const DETACHABLE: &[&str] = &["games", "music", "discord", "programs", "clips"];

#[tauri::command]
fn get_settings(app: AppHandle, state: State<SettingsState>) -> Settings {
    let mut s = state.0.lock().unwrap().clone();
    // Den echten Zustand aus Windows lesen (falls jemand ihn im Task-Manager geändert hat)
    if let Ok(enabled) = app.autolaunch().is_enabled() {
        s.autostart = enabled;
    }
    s
}

#[tauri::command]
fn save_settings(app: AppHandle, state: State<SettingsState>, mut settings: Settings) -> Result<Settings, String> {
    let current = state.0.lock().unwrap().clone();
    if settings.video_encoder.is_empty() {
        settings.video_encoder = "auto".into();
    }
    settings.replay_seconds = settings.replay_seconds.clamp(15, 120);
    {
        let a = &mut settings.appearance;
        a.dim = a.dim.min(90);
        a.blur = a.blur.min(40);
        a.tile_opacity = a.tile_opacity.clamp(30, 100);
        let valid_hex = a.accent.len() == 7 && a.accent.starts_with('#') && a.accent[1..].chars().all(|c| c.is_ascii_hexdigit());
        if !valid_hex {
            a.accent = settings::Appearance::default().accent;
        }
        for t in a.tiles.iter_mut() {
            if ![3, 4, 6, 8, 12].contains(&t.span) {
                t.span = 4;
            }
        }
    }
    // Den Ein/Aus-Zustand des Replay-Puffers steuert nur der Schalter (replay_set_enabled)
    settings.replay_enabled = current.replay_enabled;
    if settings.autostart != current.autostart {
        apply_autostart(&app, settings.autostart)?;
    }
    if settings.overlay_hotkey != current.overlay_hotkey {
        hotkeys::set(&app, "overlay", &settings.overlay_hotkey)?;
    }
    if settings.clip_hotkey != current.clip_hotkey {
        hotkeys::set(&app, "clip", &settings.clip_hotkey)?;
    }
    // Ändert sich etwas an der Aufnahme, läuft sie mit den neuen Werten neu an
    let capture_changed = settings.replay_seconds != current.replay_seconds
        || settings.capture_monitor != current.capture_monitor
        || settings.capture_fps != current.capture_fps
        || settings.capture_resolution != current.capture_resolution
        || settings.capture_quality != current.capture_quality
        || settings.video_encoder != current.video_encoder
        || settings.mic_enabled != current.mic_enabled
        || settings.mic_device != current.mic_device
        || settings.record_discord != current.record_discord
        || settings.record_system != current.record_system
        || settings.output_device != current.output_device;
    settings::save(&settings)?;
    *state.0.lock().unwrap() = settings.clone();
    // Alle Fenster (Hauptfenster, Overlay, Editor) übernehmen die Änderung sofort
    let _ = app.emit("settings-changed", &settings);
    if capture_changed {
        clips::restart_if_running(&app);
    }
    Ok(settings)
}

/// Eigenes Hintergrundbild übernehmen: wird nach %APPDATA%\GameHub\wallpaper kopiert
#[tauri::command]
fn set_wallpaper(path: String) -> Result<String, String> {
    let src = std::path::PathBuf::from(&path);
    let ext = src
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .filter(|e| ["jpg", "jpeg", "png", "webp", "gif", "bmp"].contains(&e.as_str()))
        .ok_or("Bitte ein Bild auswählen (jpg, png, webp, gif)")?;
    let dir = settings::wallpaper_dir();
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let dest = dir.join(format!("hintergrund_{stamp}.{ext}"));
    std::fs::copy(&src, &dest).map_err(|e| format!("Bild kopieren fehlgeschlagen: {e}"))?;
    Ok(dest.to_string_lossy().into_owned())
}

#[tauri::command]
fn get_system_info() -> sysinfo::SystemInfo {
    sysinfo::collect()
}

#[tauri::command]
fn get_settings_path() -> String {
    settings::settings_file().to_string_lossy().into_owned()
}

#[tauri::command]
fn suspend_hotkeys(app: AppHandle, suspended: bool) {
    hotkeys::suspend(&app, suspended);
}

/// `restore`: dem Spiel danach den Fokus zurückgeben (nicht, wenn gerade ein anderes Spiel gestartet wurde)
#[tauri::command]
fn hide_overlay(app: AppHandle, restore: Option<bool>) {
    overlay::hide(&app, restore.unwrap_or(true));
}

#[tauri::command]
fn open_main_window(app: AppHandle) {
    overlay::hide(&app, false);
    tray::show_main_window(&app);
}

/// Öffnet einen Bereich als eigenes kleines Fenster (oder holt es nach vorne).
/// `async`, weil Fenster unter Windows nicht in synchronen Befehlen erstellt werden dürfen.
#[tauri::command]
async fn open_widget_window(app: AppHandle, id: String, title: String) -> Result<(), String> {
    if !DETACHABLE.contains(&id.as_str()) {
        return Err(format!("Unbekannter Bereich: {id}"));
    }
    overlay::hide(&app, false);
    let label = format!("widget-{id}");
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        return Ok(());
    }
    WebviewWindowBuilder::new(&app, &label, WebviewUrl::App("index.html".into()))
        .title(format!("{title} – GameHub"))
        .inner_size(460.0, 560.0)
        .min_inner_size(320.0, 260.0)
        .decorations(false)
        .always_on_top(true)
        .background_color(tauri::window::Color(17, 18, 20, 255))
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn apply_autostart(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let al = app.autolaunch();
    let res = if enabled { al.enable() } else { al.disable() };
    // "disable" schlägt fehl, wenn der Eintrag gar nicht existiert -> das ist ok
    match res {
        Ok(()) => Ok(()),
        Err(e) if !enabled => {
            log::debug!("Autostart deaktivieren: {e}");
            Ok(())
        }
        Err(e) => Err(format!("Autostart konnte nicht eingerichtet werden: {e}")),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let loaded = settings::load();

    tauri::Builder::default()
        // Muss das erste Plugin sein: Startet man GameHub ein zweites Mal,
        // wird stattdessen das schon laufende Fenster nach vorne geholt.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![AUTOSTART_ARG]),
        ))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| hotkeys::handle(app, shortcut, event))
                .build(),
        )
        .manage(SettingsState(std::sync::Mutex::new(loaded.clone())))
        .manage(hotkeys::HotkeyState::default())
        .manage(overlay::OverlayState::default())
        .manage(games::library::LibraryState::default())
        .manage(programs::ProgramsState::default())
        .manage(discord::DiscordState::default())
        .manage(music::local::LocalPlayer::default())
        .manage(music::spotify::Spotify::default())
        .manage(music::system::SysMediaState::default())
        .manage(music::youtube::YtMusicState::default())
        .manage(clips::Recorder::default())
        .manage(clips::gallery::GalleryState::default())
        .manage(clips::editor::EditorState::default())
        .manage(tray::TrayItems::default())
        .setup(move |app| {
            let handle = app.handle().clone();
            tray::create(&handle)?;

            // Cover und Symbole dürfen von der Oberfläche angezeigt werden
            let scope = app.asset_protocol_scope();
            let _ = scope.allow_directory(games::library::covers_dir(), true);
            let _ = scope.allow_directory(games::library::icons_dir(), true);
            let _ = scope.allow_directory(music::local::music_dir(), true);
            let _ = scope.allow_directory(clips::gallery::thumbs_dir(), true);
            let _ = std::fs::create_dir_all(settings::wallpaper_dir());
            let _ = scope.allow_directory(settings::wallpaper_dir(), true);
            let _ = std::fs::create_dir_all(clips::editor::edit_dir());
            let _ = scope.allow_directory(clips::editor::edit_dir(), true);

            discord::start_watcher(handle.clone());
            music::local::init(&handle);
            music::spotify::init(&handle);
            music::system::start_watcher(handle.clone());
            let _ = std::fs::create_dir_all(music::system::covers_dir());
            let _ = scope.allow_directory(music::system::covers_dir(), true);
            clips::init(&handle);

            overlay::create(&handle)?;

            if let Err(e) = hotkeys::set(&handle, "overlay", &loaded.overlay_hotkey) {
                log::warn!("{e}");
            }
            if let Err(e) = hotkeys::set(&handle, "clip", &loaded.clip_hotkey) {
                log::warn!("{e}");
            }

            // Liegt die .exe inzwischen woanders, den Autostart-Eintrag auffrischen.
            if loaded.autostart {
                let _ = apply_autostart(&handle, true);
            }

            let started_by_windows = std::env::args().any(|a| a == AUTOSTART_ARG);
            let hidden = started_by_windows && loaded.start_minimized;
            if !hidden {
                tray::show_main_window(&handle);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            let app = window.app_handle();
            match (window.label(), event) {
                ("main", WindowEvent::CloseRequested { api, .. }) => {
                    let to_tray = app.state::<SettingsState>().0.lock().unwrap().close_to_tray;
                    if to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    } else {
                        app.exit(0);
                    }
                }
                // Das Overlay soll nie geschlossen, nur versteckt werden
                (overlay::LABEL, WindowEvent::CloseRequested { api, .. }) => {
                    api.prevent_close();
                    overlay::hide(app, true);
                }
                // YouTube Music: Schließen versteckt nur, die Musik läuft weiter
                (music::youtube::LABEL, WindowEvent::CloseRequested { api, .. }) => {
                    api.prevent_close();
                    let _ = window.hide();
                }
                (music::youtube::LABEL, WindowEvent::Destroyed) => music::youtube::closed(app),
                // Alt+Tab o. Ä. aus dem Overlay heraus -> Overlay ausblenden
                (overlay::LABEL, WindowEvent::Focused(false)) => {
                    if overlay::is_visible(app) {
                        overlay::hide(app, false);
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            get_system_info,
            set_wallpaper,
            get_settings_path,
            suspend_hotkeys,
            hide_overlay,
            open_main_window,
            open_widget_window,
            games::library::get_library,
            games::library::refresh_library,
            games::library::launch_game,
            games::library::set_favorite,
            games::library::set_hidden,
            games::library::rename_game,
            games::library::add_manual_game,
            games::library::remove_manual_game,
            games::library::set_custom_cover,
            games::library::reset_cover,
            programs::get_programs,
            programs::add_program,
            programs::update_program,
            programs::remove_program,
            programs::move_program,
            programs::launch_program,
            discord::get_discord_status,
            discord::start_discord,
            music::local::local_get_state,
            music::local::local_get_playlist,
            music::local::local_set_folder,
            music::local::local_rescan,
            music::local::local_control,
            music::spotify::spotify_get_state,
            music::spotify::spotify_login,
            music::spotify::spotify_cancel_login,
            music::spotify::spotify_logout,
            music::spotify::spotify_control,
            music::system::sysmedia_state,
            music::system::sysmedia_control,
            music::youtube::ytmusic_open,
            music::youtube::ytmusic_control,
            music::youtube::ytmusic_state,
            clips::replay_status,
            clips::replay_set_enabled,
            clips::replay_save,
            clips::replay_monitors,
            clips::replay_mic_devices,
            clips::replay_output_devices,
            clips::open_clip_folder,
            clips::clip_folder_path,
            clips::gallery::clips_list,
            clips::gallery::clips_rename,
            clips::gallery::clips_delete,
            clips::editor::editor_prepare,
            clips::editor::open_editor,
            clips::editor::editor_export,
            clips::editor::editor_cancel_export
        ])
        .build(tauri::generate_context!())
        .expect("GameHub konnte nicht gestartet werden")
        .run(|app, event| {
            // Beim Beenden FFmpeg sauber stoppen und Temp-Dateien löschen
            if let tauri::RunEvent::Exit = event {
                clips::stop(app);
            }
        });
}
