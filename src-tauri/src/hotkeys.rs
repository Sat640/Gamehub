//! Globale Tastenkombinationen (funktionieren auch, wenn GameHub nicht im Vordergrund ist).
//!   "overlay" -> Overlay ein/aus
//!   "clip"    -> Clip speichern

use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};

#[derive(Default)]
pub struct HotkeyState {
    map: Mutex<HashMap<&'static str, Shortcut>>,
}

/// Wird vom Plugin bei jedem Tastendruck einer registrierten Kombination aufgerufen.
pub fn handle(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state() != ShortcutState::Pressed {
        return;
    }
    let name = {
        let state = app.state::<HotkeyState>();
        let map = state.map.lock().unwrap();
        map.iter().find(|(_, s)| *s == shortcut).map(|(n, _)| *n)
    };
    match name {
        Some("overlay") => crate::overlay::toggle(app),
        Some("clip") => crate::clips::save_clip(app),
        _ => {}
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

/// Setzt eine Tastenkombination. Klappt das nicht (z. B. von einem anderen
/// Programm belegt), bleibt die alte aktiv und es kommt eine Fehlermeldung.
pub fn set(app: &AppHandle, name: &'static str, text: &str) -> Result<(), String> {
    let new = parse(text)?;
    let gs = app.global_shortcut();
    let state = app.state::<HotkeyState>();
    let mut map = state.map.lock().unwrap();
    let current = map.get(name).copied();

    if let Some(n) = new {
        if map.iter().any(|(other, s)| *other != name && *s == n) {
            return Err(format!("{text} wird in GameHub schon für etwas anderes benutzt"));
        }
    }
    if current == new {
        if let Some(s) = new {
            if !gs.is_registered(s) {
                gs.register(s).map_err(|e| busy(text, e))?;
            }
        }
        return Ok(());
    }
    if let Some(old) = current {
        let _ = gs.unregister(old);
    }
    if let Some(s) = new {
        if let Err(e) = gs.register(s) {
            if let Some(old) = current {
                let _ = gs.register(old);
            }
            return Err(busy(text, e));
        }
        map.insert(name, s);
    } else {
        map.remove(name);
    }
    Ok(())
}

/// Während man in den Einstellungen eine neue Kombination drückt,
/// sollen die vorhandenen nicht auslösen.
pub fn suspend(app: &AppHandle, suspended: bool) {
    let gs = app.global_shortcut();
    let state = app.state::<HotkeyState>();
    let map = state.map.lock().unwrap();
    for s in map.values() {
        if suspended {
            let _ = gs.unregister(*s);
        } else if !gs.is_registered(*s) {
            let _ = gs.register(*s);
        }
    }
}

fn busy(text: &str, e: impl std::fmt::Display) -> String {
    log::warn!("Hotkey {text}: {e}");
    format!("{text} ist schon von einem anderen Programm belegt")
}
