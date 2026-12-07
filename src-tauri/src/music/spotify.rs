//! Spotify-Steuerung über die offizielle Web API.
//! Login mit "Authorization Code + PKCE": Man braucht nur die Client-ID der
//! eigenen Spotify-App, kein Passwort und kein Client-Secret.
//! Die Zugangsdaten werden mit Windows (DPAPI) verschlüsselt gespeichert.

use crate::settings::{data_dir, SettingsState};
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

pub const REDIRECT_PORT: u16 = 43821;
pub const REDIRECT_URI: &str = "http://127.0.0.1:43821/callback";
const SCOPES: &str = "user-read-playback-state user-modify-playback-state user-read-currently-playing";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct Tokens {
    access_token: String,
    refresh_token: String,
    /// Unix-Zeit in Sekunden
    expires_at: u64,
}

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyState {
    pub connected: bool,
    pub logging_in: bool,
    pub playing: bool,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub cover: Option<String>,
    pub progress_ms: u64,
    pub duration_ms: u64,
    pub device: Option<String>,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct Spotify {
    tokens: Mutex<Option<Tokens>>,
    state: Mutex<SpotifyState>,
    poller_running: AtomicBool,
    cancel_login: AtomicBool,
    /// Nach einem Befehl sofort neu abfragen
    poke: AtomicBool,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .new_agent()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn token_file() -> std::path::PathBuf {
    data_dir().join("spotify.dat")
}

/* ---------- Verschlüsselt speichern (nur der eigene Windows-Benutzer kann es lesen) ---------- */

#[cfg(windows)]
fn protect(data: &[u8], encrypt: bool) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        let ok = if encrypt {
            CryptProtectData(&input, windows::core::w!("GameHub Spotify"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        };
        ok.ok()?;
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as *mut _)));
        Some(v)
    }
}

#[cfg(not(windows))]
fn protect(data: &[u8], _encrypt: bool) -> Option<Vec<u8>> {
    Some(data.to_vec())
}

fn save_tokens(t: Option<&Tokens>) {
    match t {
        Some(t) => {
            if let Some(enc) = serde_json::to_vec(t).ok().and_then(|j| protect(&j, true)) {
                let _ = std::fs::create_dir_all(data_dir());
                let _ = std::fs::write(token_file(), enc);
            }
        }
        None => {
            let _ = std::fs::remove_file(token_file());
        }
    }
}

fn load_tokens() -> Option<Tokens> {
    let enc = std::fs::read(token_file()).ok()?;
    let json = protect(&enc, false)?;
    serde_json::from_slice(&json).ok()
}

/* ---------- Zustand ---------- */

fn set_state<F: FnOnce(&mut SpotifyState)>(app: &AppHandle, f: F) {
    let sp = app.state::<Spotify>();
    let new = {
        let mut s = sp.state.lock().unwrap();
        let before = s.clone();
        f(&mut s);
        (*s != before).then(|| s.clone())
    };
    if let Some(s) = new {
        let _ = app.emit("spotify-state", s);
    }
}

fn client_id(app: &AppHandle) -> String {
    app.state::<SettingsState>().0.lock().unwrap().spotify_client_id.trim().to_string()
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: u64,
}

fn token_request(app: &AppHandle, form: &[(&str, &str)]) -> Result<Tokens, String> {
    let mut resp = agent()
        .post("https://accounts.spotify.com/api/token")
        .send_form(form.iter().copied())
        .map_err(|e| format!("Spotify nicht erreichbar: {e}"))?;
    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().unwrap_or_default();
    if status != 200 {
        log::warn!("Spotify Token {status}: {body}");
        return Err(if body.contains("invalid_client") {
            "Die Client-ID stimmt nicht. Bitte im Spotify Developer Dashboard prüfen.".into()
        } else if body.contains("invalid_grant") {
            "Anmeldung abgelaufen, bitte neu verbinden.".into()
        } else {
            format!("Spotify-Anmeldung fehlgeschlagen ({status})")
        });
    }
    let t: TokenResponse = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let old_refresh = app.state::<Spotify>().tokens.lock().unwrap().as_ref().map(|t| t.refresh_token.clone());
    Ok(Tokens {
        access_token: t.access_token,
        refresh_token: t.refresh_token.or(old_refresh).unwrap_or_default(),
        expires_at: now() + t.expires_in.saturating_sub(60),
    })
}

/// Gültigen Access-Token holen, bei Bedarf erneuern
fn access_token(app: &AppHandle) -> Result<String, String> {
    let sp = app.state::<Spotify>();
    let cur = sp.tokens.lock().unwrap().clone().ok_or("Nicht mit Spotify verbunden")?;
    if cur.expires_at > now() {
        return Ok(cur.access_token);
    }
    let cid = client_id(app);
    match token_request(app, &[("grant_type", "refresh_token"), ("refresh_token", &cur.refresh_token), ("client_id", &cid)]) {
        Ok(t) => {
            save_tokens(Some(&t));
            *sp.tokens.lock().unwrap() = Some(t.clone());
            Ok(t.access_token)
        }
        Err(e) => {
            // Token nicht mehr gültig -> abmelden
            if e.contains("abgelaufen") || e.contains("Client-ID") {
                *sp.tokens.lock().unwrap() = None;
                save_tokens(None);
                set_state(app, |s| {
                    *s = SpotifyState { error: Some(e.clone()), ..Default::default() };
                });
            }
            Err(e)
        }
    }
}

/* ---------- Wiedergabe-Zustand abfragen ---------- */

#[derive(Deserialize)]
struct PlayerResponse {
    is_playing: bool,
    progress_ms: Option<u64>,
    item: Option<Item>,
    device: Option<Device>,
}
#[derive(Deserialize)]
struct Device {
    name: String,
}
#[derive(Deserialize)]
struct Item {
    name: String,
    duration_ms: u64,
    #[serde(default)]
    artists: Vec<Named>,
    album: Option<Album>,
    // Podcasts
    show: Option<Show>,
    #[serde(default)]
    images: Vec<Image>,
}
#[derive(Deserialize)]
struct Named {
    name: String,
}
#[derive(Deserialize)]
struct Album {
    name: String,
    #[serde(default)]
    images: Vec<Image>,
}
#[derive(Deserialize)]
struct Show {
    name: String,
}
#[derive(Deserialize)]
struct Image {
    url: String,
    width: Option<u32>,
}

fn pick_image(images: &[Image]) -> Option<String> {
    // Mittlere Größe (~300px) reicht
    images
        .iter()
        .min_by_key(|i| (i.width.unwrap_or(300) as i64 - 300).abs())
        .map(|i| i.url.clone())
}

fn poll_once(app: &AppHandle) {
    let Ok(token) = access_token(app) else { return };
    let resp = agent()
        .get("https://api.spotify.com/v1/me/player")
        .query("additional_types", "track,episode")
        .header("Authorization", &format!("Bearer {token}"))
        .call();
    let mut resp = match resp {
        Ok(r) => r,
        Err(_) => return, // offline -> beim nächsten Mal
    };
    match resp.status().as_u16() {
        204 => set_state(app, |s| {
            s.playing = false;
            s.title = None;
            s.artist = None;
            s.album = None;
            s.cover = None;
            s.device = None;
            s.progress_ms = 0;
            s.duration_ms = 0;
        }),
        200 => {
            let Ok(p) = resp.body_mut().read_json::<PlayerResponse>() else { return };
            set_state(app, |s| {
                s.playing = p.is_playing;
                s.progress_ms = p.progress_ms.unwrap_or(0);
                s.device = p.device.map(|d| d.name);
                if let Some(item) = p.item {
                    s.duration_ms = item.duration_ms;
                    s.artist = Some(if item.artists.is_empty() {
                        item.show.as_ref().map(|sh| sh.name.clone()).unwrap_or_default()
                    } else {
                        item.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")
                    });
                    s.cover = item.album.as_ref().and_then(|a| pick_image(&a.images)).or_else(|| pick_image(&item.images));
                    s.album = item.album.map(|a| a.name);
                    s.title = Some(item.name);
                }
            });
        }
        401 => {
            // Token abgelaufen -> beim nächsten Mal erneuern
            if let Some(t) = app.state::<Spotify>().tokens.lock().unwrap().as_mut() {
                t.expires_at = 0;
            }
        }
        429 => std::thread::sleep(Duration::from_secs(10)),
        _ => {}
    }
}

fn start_poller(app: &AppHandle) {
    let sp = app.state::<Spotify>();
    if sp.poller_running.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            let sp = app.state::<Spotify>();
            if sp.tokens.lock().unwrap().is_none() {
                break;
            }
            poll_once(&app);
            let playing = sp.state.lock().unwrap().playing;
            // Während Musik läuft öfter abfragen
            let wait = if playing { 3 } else { 8 };
            let until = Instant::now() + Duration::from_secs(wait);
            while Instant::now() < until && !sp.poke.swap(false, Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(250));
            }
        }
        app.state::<Spotify>().poller_running.store(false, Ordering::SeqCst);
    });
}

pub fn init(app: &AppHandle) {
    if let Some(t) = load_tokens() {
        *app.state::<Spotify>().tokens.lock().unwrap() = Some(t);
        set_state(app, |s| s.connected = true);
        start_poller(app);
    }
}

/* ---------- Login ---------- */

fn random_string(len: usize) -> String {
    use rand::RngExt;
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
    let mut rng = rand::rng();
    (0..len).map(|_| CHARS[rng.random_range(0..CHARS.len())] as char).collect()
}

fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn query_param(query: &str, key: &str) -> Option<String> {
    query.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k == key).then(|| v.to_string())
    })
}

const PAGE: &str = "<!doctype html><html lang=de><meta charset=utf-8><title>GameHub</title>\
<body style=\"background:#111214;color:#e4e5e7;font:15px Segoe UI,sans-serif;display:grid;place-items:center;height:90vh\">\
<div style=\"text-align:center\"><h2 style=\"margin:0 0 8px\">{TITLE}</h2><p style=\"color:#8a8e96\">{TEXT}</p></div></body></html>";

fn respond(stream: &mut std::net::TcpStream, title: &str, text: &str) {
    let body = PAGE.replace("{TITLE}", title).replace("{TEXT}", text);
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
}

fn login_flow(app: &AppHandle) -> Result<Tokens, String> {
    let cid = client_id(app);
    if cid.is_empty() {
        return Err("Bitte zuerst die Client-ID eintragen".into());
    }
    let verifier = random_string(96);
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(verifier.as_bytes()));
    let state = random_string(24);

    let listener = TcpListener::bind(("127.0.0.1", REDIRECT_PORT))
        .map_err(|_| format!("Port {REDIRECT_PORT} ist belegt. Läuft GameHub doppelt?"))?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;

    let url = format!(
        "https://accounts.spotify.com/authorize?response_type=code&client_id={}&scope={}&redirect_uri={}&code_challenge_method=S256&code_challenge={}&state={}",
        url_encode(&cid),
        url_encode(SCOPES),
        url_encode(REDIRECT_URI),
        challenge,
        state
    );
    crate::shell::open(&url, "", None)?;

    let sp = app.state::<Spotify>();
    sp.cancel_login.store(false, Ordering::SeqCst);
    let deadline = Instant::now() + Duration::from_secs(300);
    let code = loop {
        if sp.cancel_login.load(Ordering::SeqCst) {
            return Err("Anmeldung abgebrochen".into());
        }
        if Instant::now() > deadline {
            return Err("Anmeldung hat zu lange gedauert. Bitte nochmal versuchen.".into());
        }
        let mut stream = match listener.accept() {
            Ok((s, _)) => s,
            Err(_) => {
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
        };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut buf = [0u8; 8192];
        let n = stream.read(&mut buf).unwrap_or(0);
        let req = String::from_utf8_lossy(&buf[..n]);
        let path = req.split_whitespace().nth(1).unwrap_or("");
        let Some(query) = path.strip_prefix("/callback?") else {
            continue; // z. B. favicon.ico
        };
        if query_param(query, "state").as_deref() != Some(state.as_str()) {
            respond(&mut stream, "Fehler", "Ungültige Antwort. Bitte in GameHub nochmal verbinden.");
            continue;
        }
        if let Some(err) = query_param(query, "error") {
            respond(&mut stream, "Abgebrochen", "Du kannst dieses Fenster schließen.");
            return Err(if err == "access_denied" {
                "Anmeldung abgelehnt".into()
            } else {
                format!("Spotify meldet: {err}")
            });
        }
        match query_param(query, "code") {
            Some(code) => {
                respond(&mut stream, "Verbunden", "GameHub ist jetzt mit Spotify verbunden. Du kannst dieses Fenster schließen.");
                break code;
            }
            None => continue,
        }
    };

    token_request(
        app,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", REDIRECT_URI),
            ("client_id", &cid),
            ("code_verifier", &verifier),
        ],
    )
}

/* ---------------- Befehle ---------------- */

#[tauri::command]
pub fn spotify_get_state(sp: State<Spotify>) -> SpotifyState {
    sp.state.lock().unwrap().clone()
}

#[tauri::command]
pub async fn spotify_login(app: AppHandle) -> Result<(), String> {
    set_state(&app, |s| {
        s.logging_in = true;
        s.error = None;
    });
    let result = login_flow(&app);
    match result {
        Ok(t) => {
            save_tokens(Some(&t));
            *app.state::<Spotify>().tokens.lock().unwrap() = Some(t);
            set_state(&app, |s| {
                s.logging_in = false;
                s.connected = true;
            });
            start_poller(&app);
            Ok(())
        }
        Err(e) => {
            set_state(&app, |s| s.logging_in = false);
            Err(e)
        }
    }
}

#[tauri::command]
pub fn spotify_cancel_login(sp: State<Spotify>) {
    sp.cancel_login.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub fn spotify_logout(app: AppHandle) {
    *app.state::<Spotify>().tokens.lock().unwrap() = None;
    save_tokens(None);
    set_state(&app, |s| *s = SpotifyState::default());
}

/// action: "play" | "pause" | "next" | "previous"
#[tauri::command]
pub async fn spotify_control(app: AppHandle, action: String) -> Result<(), String> {
    let token = access_token(&app)?;
    let (method, path) = match action.as_str() {
        "play" => ("PUT", "play"),
        "pause" => ("PUT", "pause"),
        "next" => ("POST", "next"),
        "previous" => ("POST", "previous"),
        _ => return Err(format!("Unbekannte Aktion {action}")),
    };
    let url = format!("https://api.spotify.com/v1/me/player/{path}");
    let auth = format!("Bearer {token}");
    let a = agent();
    let resp = if method == "PUT" {
        a.put(&url).header("Authorization", &auth).send_empty()
    } else {
        a.post(&url).header("Authorization", &auth).send_empty()
    };
    let mut resp = resp.map_err(|e| format!("Spotify nicht erreichbar: {e}"))?;
    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().unwrap_or_default();
    // Sofort neuen Zustand holen
    let sp = app.state::<Spotify>();
    if status < 300 {
        set_state(&app, |s| match path {
            "play" => s.playing = true,
            "pause" => s.playing = false,
            _ => {}
        });
        std::thread::sleep(Duration::from_millis(350));
        sp.poke.store(true, Ordering::SeqCst);
        return Ok(());
    }
    log::warn!("Spotify {action}: {status} {body}");
    Err(if body.contains("PREMIUM_REQUIRED") || status == 403 {
        "Steuern geht nur mit Spotify Premium.".into()
    } else if body.contains("NO_ACTIVE_DEVICE") || status == 404 {
        "Kein aktives Spotify-Gerät. Öffne Spotify und starte kurz ein Lied.".into()
    } else {
        format!("Spotify-Fehler ({status})")
    })
}
