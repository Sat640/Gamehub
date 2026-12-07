mod settings;
mod sysinfo;
mod tray;

use settings::{Settings, SettingsState};
use tauri::{AppHandle, Manager, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

/// Dieses Argument hängt Windows beim Autostart an. So wissen wir,
/// ob die App vom Benutzer oder automatisch gestartet wurde.
const AUTOSTART_ARG: &str = "--autostart";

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
fn save_settings(app: AppHandle, state: State<SettingsState>, settings: Settings) -> Result<Settings, String> {
    apply_autostart(&app, settings.autostart)?;
    settings::save(&settings)?;
    *state.0.lock().unwrap() = settings.clone();
    Ok(settings)
}

#[tauri::command]
fn get_system_info() -> sysinfo::SystemInfo {
    sysinfo::collect()
}

#[tauri::command]
fn get_settings_path() -> String {
    settings::settings_file().to_string_lossy().into_owned()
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
        .manage(SettingsState(std::sync::Mutex::new(loaded.clone())))
        .setup(move |app| {
            let handle = app.handle().clone();
            tray::create(&handle)?;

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
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.app_handle().state::<SettingsState>();
                let to_tray = state.0.lock().unwrap().close_to_tray;
                if to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    window.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            get_system_info,
            get_settings_path
        ])
        .run(tauri::generate_context!())
        .expect("GameHub konnte nicht gestartet werden");
}
