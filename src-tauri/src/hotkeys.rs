//! Globale Tastenkombinationen (funktionieren auch, wenn GameHub nicht im Vordergrund ist).

use std::sync::Mutex;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};

#[derive(Default)]
pub struct HotkeyState {
    pub overlay: Mutex<Option<Shortcut>>,
}

/// Wird vom Plugin bei jedem Tastendruck einer registrierten Kombination aufgerufen.
pub fn handle(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state() != ShortcutState::Pressed {
        return;
    }
    let state = app.state::<HotkeyState>();
    let is_overlay = state.overlay.lock().unwrap().as_ref() == Some(shortcut);
    if is_overlay {
        crate::overlay::toggle(app);
    }
}

fn parse(text: &str) -> Result<Option<Shortcut>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse::<Shortcut>()
        .map(Some)
        .map_err(|_| format!("\"{text}\" ist keine gültige Tastenkombination"))
}

/// Setzt den Overlay-Hotkey. Klappt das nicht (z. B. von einem anderen
/// Programm belegt), bleibt der alte aktiv und es kommt eine Fehlermeldung.
pub fn set_overlay(app: &AppHandle, text: &str) -> Result<(), String> {
    let new = parse(text)?;
    let gs = app.global_shortcut();
    let state = app.state::<HotkeyState>();
    let mut current = state.overlay.lock().unwrap();

    if *current == new {
        if let Some(s) = new {
            if !gs.is_registered(s) {
                gs.register(s).map_err(|e| busy(text, e))?;
            }
        }
        return Ok(());
    }
    if let Some(old) = *current {
        let _ = gs.unregister(old);
    }
    if let Some(s) = new {
        if let Err(e) = gs.register(s) {
            if let Some(old) = *current {
                let _ = gs.register(old);
            }
            return Err(busy(text, e));
        }
    }
    *current = new;
    Ok(())
}

/// Während man in den Einstellungen eine neue Kombination drückt,
/// sollen die alten nicht auslösen.
pub fn suspend(app: &AppHandle, suspended: bool) {
    let gs = app.global_shortcut();
    let state = app.state::<HotkeyState>();
    let current = *state.overlay.lock().unwrap();
    if let Some(s) = current {
        if suspended {
            let _ = gs.unregister(s);
        } else if !gs.is_registered(s) {
            let _ = gs.register(s);
        }
    }
}

fn busy(text: &str, e: impl std::fmt::Display) -> String {
    log::warn!("Hotkey {text}: {e}");
    format!("{text} ist schon von einem anderen Programm belegt")
}
