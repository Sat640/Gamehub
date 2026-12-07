//! YouTube Music in einem eigenen GameHub-Fenster.
//! Die Anmeldung (Google-Konto) bleibt im eigenen Datenordner gespeichert.
//! Ein kleines Skript in der Seite meldet den aktuellen Song über den Fenstertitel
//! ("GH|{...}") an GameHub und nimmt Steuerbefehle entgegen. Die Seite bekommt
//! dadurch keinen Zugriff auf GameHub selbst.

use crate::settings::data_dir;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "ytmusic";

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct YtState {
    pub open: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: String,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
}

#[derive(Default)]
pub struct YtMusicState(pub Mutex<YtState>);

#[derive(Deserialize)]
struct Report {
    t: String,
    a: String,
    al: String,
    art: String,
    p: bool,
    pos: f64,
    dur: f64,
}

const SCRIPT: &str = r#"
(() => {
  if (window.top !== window || window.__ghInstalled) return;
  window.__ghInstalled = true;
  const handlers = {};
  const ms = navigator.mediaSession;
  if (ms && ms.setActionHandler) {
    const orig = ms.setActionHandler.bind(ms);
    ms.setActionHandler = (action, fn) => { handlers[action] = fn; try { orig(action, fn); } catch (e) {} };
  }
  const video = () => document.querySelector('video');
  const click = (sel) => { const b = document.querySelector(sel); if (b) b.click(); };
  window.__gh = (action) => {
    const v = video();
    if (action === 'toggle') { if (v) { v.paused ? v.play() : v.pause(); } else click('#play-pause-button'); return; }
    if (action === 'next') { if (handlers.nexttrack) handlers.nexttrack({ action: 'nexttrack' }); else click('.next-button'); return; }
    if (action === 'prev') { if (handlers.previoustrack) handlers.previoustrack({ action: 'previoustrack' }); else click('.previous-button'); return; }
    if (action.startsWith('seek:') && v) { v.currentTime = parseFloat(action.slice(5)); return; }
    if (action.startsWith('vol:') && v) { v.volume = Math.max(0, Math.min(1, parseFloat(action.slice(4)))); }
  };
  let last = '';
  setInterval(() => {
    const m = ms && ms.metadata;
    const v = video();
    const art = m && m.artwork && m.artwork.length ? m.artwork[m.artwork.length - 1].src : '';
    const st = { t: m ? m.title || '' : '', a: m ? m.artist || '' : '', al: m ? m.album || '' : '', art,
      p: v ? !v.paused : false, pos: v ? v.currentTime || 0 : 0, dur: v && isFinite(v.duration) ? v.duration : 0 };
    const s = 'GH|' + JSON.stringify(st);
    if (s !== last) { last = s; document.title = s; }
  }, 1000);
})();
"#;

fn emit(app: &AppHandle) {
    let s = app.state::<YtMusicState>().0.lock().unwrap().clone();
    let _ = app.emit("ytm-state", s);
}

/// Fenster wurde geschlossen
pub fn closed(app: &AppHandle) {
    *app.state::<YtMusicState>().0.lock().unwrap() = YtState::default();
    emit(app);
}

#[tauri::command]
pub async fn ytmusic_open(app: AppHandle) -> Result<(), String> {
    crate::overlay::hide(&app, false);
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        return Ok(());
    }
    let url: tauri::Url = "https://music.youtube.com/".parse().map_err(|e| format!("{e}"))?;
    WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::External(url))
        .title("YouTube Music – GameHub")
        .inner_size(1180.0, 780.0)
        .min_inner_size(720.0, 480.0)
        .center()
        // Eigener Datenordner: Anmeldung bleibt erhalten und ist vom Rest von GameHub getrennt
        .data_directory(data_dir().join("ytmusic"))
        // Normale Browser-Kennung, sonst lehnt Google die Anmeldung manchmal ab
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0")
        .initialization_script(SCRIPT)
        .on_document_title_changed(|win, title| {
            let Some(json) = title.strip_prefix("GH|") else { return };
            let Ok(r) = serde_json::from_str::<Report>(json) else { return };
            let app = win.app_handle();
            let state = app.state::<YtMusicState>();
            *state.0.lock().unwrap() = YtState { open: true, title: r.t, artist: r.a, album: r.al, cover: r.art, playing: r.p, position: r.pos, duration: r.dur };
            emit(app);
        })
        .build()
        .map_err(|e| e.to_string())?;
    app.state::<YtMusicState>().0.lock().unwrap().open = true;
    emit(&app);
    Ok(())
}

/// action: "toggle" | "next" | "prev" | "seek:<sek>" | "vol:<0..1>" | "show" | "quit"
#[tauri::command]
pub fn ytmusic_control(app: AppHandle, action: String) -> Result<(), String> {
    let w = app.get_webview_window(LABEL).ok_or("YouTube Music ist nicht geöffnet")?;
    match action.as_str() {
        "show" => {
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
            Ok(())
        }
        "quit" => {
            let _ = w.destroy();
            closed(&app);
            Ok(())
        }
        a if ["toggle", "next", "prev"].contains(&a) || a.starts_with("seek:") || a.starts_with("vol:") => {
            // Nur bekannte Befehle, sauber als JS-Text übergeben
            let js = format!("window.__gh && window.__gh({})", serde_json::to_string(a).unwrap_or_default());
            w.eval(&js).map_err(|e| e.to_string())
        }
        _ => Err(format!("Unbekannte Aktion {action}")),
    }
}

#[tauri::command]
pub fn ytmusic_state(state: State<YtMusicState>) -> YtState {
    state.0.lock().unwrap().clone()
}
