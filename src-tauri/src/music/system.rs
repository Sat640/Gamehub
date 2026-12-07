//! Windows-Mediensteuerung (die gleiche, die Windows bei den Lautstärketasten zeigt).
//! Damit sieht und steuert GameHub, was in irgendeiner App läuft:
//! YouTube / YouTube Music im Browser, die Spotify-App (auch ohne Premium), usw.

use crate::settings::data_dir;
use serde::Serialize;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Clone, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SysMedia {
    pub available: bool,
    /// App, aus der die Musik kommt (z. B. "Spotify.exe", "chrome")
    pub app: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<String>,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
}

#[derive(Default)]
pub struct SysMediaState(pub Mutex<SysMedia>);

pub fn covers_dir() -> std::path::PathBuf {
    data_dir().join("media")
}

#[cfg(windows)]
mod imp {
    use super::*;
    use windows::core::Interface;
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    use windows::Storage::Streams::DataReader;
    use windows_future::IAsyncOperation;

    pub fn manager() -> Option<Manager> {
        Manager::RequestAsync().ok()?.get().ok()
    }

    fn session(m: &Manager) -> Option<Session> {
        m.GetCurrentSession().ok()
    }

    fn read_thumbnail(props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<Vec<u8>> {
        let r = props.Thumbnail().ok()?;
        let stream = r.OpenReadAsync().ok()?.get().ok()?;
        let size = stream.Size().ok()? as u32;
        if size == 0 || size > 8_000_000 {
            return None;
        }
        let reader = DataReader::CreateDataReader(&stream).ok()?;
        let op: IAsyncOperation<u32> = reader.LoadAsync(size).ok()?.cast().ok()?;
        op.get().ok()?;
        let mut buf = vec![0u8; size as usize];
        reader.ReadBytes(&mut buf).ok()?;
        Some(buf)
    }

    /// Liest den aktuellen Zustand. `last_title`: Cover nur bei neuem Titel neu laden.
    pub fn read(m: &Manager, last: &SysMedia) -> SysMedia {
        let Some(s) = session(m) else { return SysMedia::default() };
        let app = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
        let Ok(props) = s.TryGetMediaPropertiesAsync().and_then(|o| o.get()) else {
            return SysMedia { available: true, app, ..Default::default() };
        };
        let title = props.Title().map(|h| h.to_string()).unwrap_or_default();
        let artist = props.Artist().map(|h| h.to_string()).unwrap_or_default();
        let playing = s
            .GetPlaybackInfo()
            .and_then(|i| i.PlaybackStatus())
            .map(|st| st == Status::Playing)
            .unwrap_or(false);
        let (position, duration) = s
            .GetTimelineProperties()
            .map(|t| {
                let p = t.Position().map(|d| d.Duration as f64 / 1e7).unwrap_or(0.0);
                let e = t.EndTime().map(|d| d.Duration as f64 / 1e7).unwrap_or(0.0);
                (p, e)
            })
            .unwrap_or((0.0, 0.0));
        let cover = if title == last.title && artist == last.artist && last.cover.is_some() {
            last.cover.clone()
        } else {
            read_thumbnail(&props).and_then(|bytes| {
                let dir = covers_dir();
                let _ = std::fs::create_dir_all(&dir);
                if let Ok(entries) = std::fs::read_dir(&dir) {
                    for e in entries.flatten() {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
                let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
                let path = dir.join(format!("cover_{stamp}.jpg"));
                std::fs::write(&path, bytes).ok()?;
                Some(path.to_string_lossy().into_owned())
            })
        };
        SysMedia { available: true, app, title, artist, cover, playing, position, duration }
    }

    pub fn control(action: &str, value: Option<f64>) -> Result<(), String> {
        let m = manager().ok_or("Windows-Mediensteuerung nicht verfügbar")?;
        let s = session(&m).ok_or("Gerade läuft in keiner App Musik")?;
        let op = match action {
            "toggle" => s.TryTogglePlayPauseAsync(),
            "next" => s.TrySkipNextAsync(),
            "prev" => s.TrySkipPreviousAsync(),
            "seek" => s.TryChangePlaybackPositionAsync((value.unwrap_or(0.0) * 1e7) as i64),
            _ => return Err(format!("Unbekannte Aktion {action}")),
        };
        let ok = op.and_then(|o| o.get()).map_err(|e| e.message().to_string())?;
        if ok { Ok(()) } else { Err("Die App hat den Befehl nicht angenommen".into()) }
    }
}

pub fn start_watcher(app: AppHandle) {
    #[cfg(windows)]
    std::thread::spawn(move || {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let Some(manager) = imp::manager() else { return };
        loop {
            let last = app.state::<SysMediaState>().0.lock().unwrap().clone();
            let now = imp::read(&manager, &last);
            if now != last {
                *app.state::<SysMediaState>().0.lock().unwrap() = now.clone();
                let _ = app.emit("sys-media", &now);
            }
            std::thread::sleep(Duration::from_millis(if now.playing { 1000 } else { 2500 }));
        }
    });
    #[cfg(not(windows))]
    let _ = app;
}

#[tauri::command]
pub fn sysmedia_state(state: State<SysMediaState>) -> SysMedia {
    state.0.lock().unwrap().clone()
}

/// action: "toggle" | "next" | "prev" | "seek" (value = Sekunden)
#[tauri::command]
pub async fn sysmedia_control(action: String, value: Option<f64>) -> Result<(), String> {
    #[cfg(windows)]
    {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        imp::control(&action, value)
    }
    #[cfg(not(windows))]
    {
        let _ = (action, value);
        Err("Nur unter Windows".into())
    }
}
