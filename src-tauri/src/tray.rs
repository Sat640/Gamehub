//! Symbol im Infobereich (unten rechts neben der Uhr).
//! Während der Replay-Puffer läuft, bekommt das Symbol einen roten Punkt.

use std::sync::Mutex;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

pub const TRAY_ID: &str = "main";

#[derive(Default)]
pub struct TrayItems {
    replay: Mutex<Option<MenuItem<Wry>>>,
    save: Mutex<Option<MenuItem<Wry>>>,
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "GameHub öffnen", true, None::<&str>)?;
    let overlay = MenuItem::with_id(app, "overlay", "Overlay öffnen", true, None::<&str>)?;
    let replay = MenuItem::with_id(app, "replay", "Replay-Puffer einschalten", true, None::<&str>)?;
    let save = MenuItem::with_id(app, "save", "Clip speichern", false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Beenden", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &overlay,
            &PredefinedMenuItem::separator(app)?,
            &replay,
            &save,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    let items = app.state::<TrayItems>();
    *items.replay.lock().unwrap() = Some(replay);
    *items.save.lock().unwrap() = Some(save);

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("GameHub")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main_window(app),
            "overlay" => crate::overlay::show(app),
            "replay" => {
                let running = app.state::<crate::clips::Recorder>().is_running();
                let app = app.clone();
                std::thread::spawn(move || {
                    let _ = crate::clips::set_enabled_blocking(&app, !running);
                });
            }
            "save" => crate::clips::save_clip(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            // Linksklick auf das Symbol öffnet das Fenster, Rechtsklick zeigt das Menü
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// Symbol mit rotem Punkt unten rechts
fn recording_icon(app: &AppHandle) -> Option<Image<'static>> {
    let base = app.default_window_icon()?;
    let (w, h) = (base.width(), base.height());
    let mut px = base.rgba().to_vec();
    let r = w.min(h) as f32 * 0.24;
    let (cx, cy) = (w as f32 - r - 1.0, h as f32 - r - 1.0);
    for y in 0..h {
        for x in 0..w {
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let i = ((y * w + x) * 4) as usize;
            if d <= r {
                px[i..i + 4].copy_from_slice(&[0xE5, 0x48, 0x4D, 0xFF]);
            } else if d <= r + 1.5 {
                px[i..i + 4].copy_from_slice(&[0x11, 0x12, 0x14, 0xFF]);
            }
        }
    }
    Some(Image::new_owned(px, w, h))
}

pub fn set_recording(app: &AppHandle, on: bool) {
    let items = app.state::<TrayItems>();
    if let Some(i) = items.replay.lock().unwrap().as_ref() {
        let _ = i.set_text(if on { "Replay-Puffer ausschalten" } else { "Replay-Puffer einschalten" });
    }
    if let Some(i) = items.save.lock().unwrap().as_ref() {
        let _ = i.set_enabled(on);
    }
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(if on { "GameHub – Replay-Puffer läuft" } else { "GameHub" }));
        let icon = if on { recording_icon(app) } else { app.default_window_icon().cloned() };
        let _ = tray.set_icon(icon);
    }
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
