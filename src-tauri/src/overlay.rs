//! Overlay: ein durchsichtiges Fenster über dem ganzen Bildschirm,
//! das per Hotkey über dem Spiel erscheint (nur bei Fenster-/randlosem Modus,
//! nicht bei exklusivem Vollbild).

use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "overlay";

/// Fenster, das vor dem Öffnen des Overlays vorne war (meist das Spiel).
/// Beim Schließen bekommt es den Fokus zurück.
#[derive(Default)]
pub struct OverlayState {
    previous_window: Mutex<Option<isize>>,
}

/// Wird beim Start einmal versteckt angelegt, damit es später sofort erscheint.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("GameHub Overlay")
        .visible(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .build()?;
    Ok(())
}

pub fn is_visible(app: &AppHandle) -> bool {
    app.get_webview_window(LABEL)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false)
}

pub fn toggle(app: &AppHandle) {
    if is_visible(app) {
        hide(app, true);
    } else {
        show(app);
    }
}

pub fn show(app: &AppHandle) {
    let Some(win) = app.get_webview_window(LABEL) else { return };

    *app.state::<OverlayState>().previous_window.lock().unwrap() = foreground_window();

    // Auf den Monitor legen, auf dem gerade die Maus ist
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    if let Some(m) = monitor {
        let _ = win.set_position(PhysicalPosition::new(m.position().x, m.position().y));
        let _ = win.set_size(PhysicalSize::new(m.size().width, m.size().height));
    }

    let _ = win.show();
    let _ = win.set_always_on_top(true);
    let _ = win.set_focus();
    let _ = win.emit_to(LABEL, "overlay-shown", ());
}

/// `restore_focus`: dem vorherigen Fenster (Spiel) den Fokus zurückgeben.
pub fn hide(app: &AppHandle, restore_focus: bool) {
    let Some(win) = app.get_webview_window(LABEL) else { return };
    let _ = win.hide();
    let prev = app.state::<OverlayState>().previous_window.lock().unwrap().take();
    if restore_focus {
        if let Some(hwnd) = prev {
            set_foreground_window(hwnd);
        }
    }
}

#[cfg(windows)]
fn foreground_window() -> Option<isize> {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let hwnd = unsafe { GetForegroundWindow() };
    (!hwnd.is_invalid()).then_some(hwnd.0 as isize)
}

#[cfg(windows)]
fn set_foreground_window(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;
    unsafe {
        let _ = SetForegroundWindow(HWND(hwnd as *mut _));
    }
}

#[cfg(not(windows))]
fn foreground_window() -> Option<isize> {
    None
}

#[cfg(not(windows))]
fn set_foreground_window(_hwnd: isize) {}
