//! Spiele-Bibliothek: findet installierte Spiele, merkt sich Favoriten usw.
//! und startet Spiele.

mod covers;
mod epic;
pub mod library;
mod others;
mod steam;
mod vdf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Steam,
    Epic,
    Ea,
    Ubisoft,
    Riot,
    #[default]
    Manual,
}

/// Wie ein Spiel gestartet wird
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Launch {
    /// z. B. steam://rungameid/730
    Url(String),
    /// .exe direkt starten
    Exe { path: String, args: Vec<String> },
}

impl Default for Launch {
    fn default() -> Self {
        Launch::Url(String::new())
    }
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: String,
    pub name: String,
    /// Name, wie ihn die Plattform liefert (vor einer Umbenennung)
    #[serde(skip)]
    pub original_name: String,
    pub source: Source,
    pub install_dir: Option<String>,
    /// .exe des Spiels (für das Symbol und "Im Explorer zeigen")
    pub exe: Option<String>,
    #[serde(skip)]
    pub launch: Launch,
    #[serde(skip)]
    pub steam_app_id: Option<u32>,
    /// Lokaler Pfad zum Cover-Bild (falls vorhanden)
    pub cover: Option<String>,
    /// Lokaler Pfad zum Symbol aus der .exe (für den Platzhalter)
    pub icon: Option<String>,
    pub favorite: bool,
    pub hidden: bool,
    /// Unix-Zeit in Sekunden, wann zuletzt über GameHub gestartet
    pub last_played: Option<u64>,
    /// Name wurde vom Benutzer geändert
    pub renamed: bool,
    /// Eigenes Cover gesetzt
    pub custom_cover: bool,
}

/// Alle Plattformen durchsuchen. Dauert normalerweise nur Millisekunden.
pub fn scan_installed() -> Vec<Game> {
    let mut games = steam::scan();
    games.extend(epic::scan());
    games.extend(others::scan());

    // Doppelte (gleiche ID) entfernen
    let mut seen = std::collections::HashSet::new();
    games.retain(|g| seen.insert(g.id.clone()));
    games
}

/// Startet ein Spiel. Über die Windows-Shell, damit auch Spiele mit
/// Adminrechten (UAC-Abfrage) und Links wie steam:// funktionieren.
pub fn launch(launch: &Launch) -> Result<(), String> {
    match launch {
        Launch::Url(url) if url.is_empty() => Err("Für dieses Spiel ist kein Startweg bekannt".into()),
        Launch::Url(url) => shell_open(url, "", None),
        Launch::Exe { path, args } => {
            let p = std::path::Path::new(path);
            if !p.exists() {
                return Err(format!("Datei nicht gefunden: {path}"));
            }
            let params = args
                .iter()
                .map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() })
                .collect::<Vec<_>>()
                .join(" ");
            shell_open(path, &params, p.parent().map(|d| d.to_string_lossy().into_owned()).as_deref())
        }
    }
}

#[cfg(windows)]
fn shell_open(file: &str, params: &str, dir: Option<&str>) -> Result<(), String> {
    use windows::core::{w, PCWSTR};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let file_w = wide(file);
    let params_w = wide(params);
    let dir_w = dir.map(wide);
    let res = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(file_w.as_ptr()),
            if params.is_empty() { PCWSTR::null() } else { PCWSTR(params_w.as_ptr()) },
            dir_w.as_ref().map(|d| PCWSTR(d.as_ptr())).unwrap_or(PCWSTR::null()),
            SW_SHOWNORMAL,
        )
    };
    // Laut Doku: Werte > 32 bedeuten Erfolg
    let code = res.0 as isize;
    if code > 32 {
        Ok(())
    } else {
        Err(match code {
            2 | 3 => "Datei oder Programm nicht gefunden".to_string(),
            5 => "Zugriff verweigert".to_string(),
            31 => "Kein Programm für diesen Link installiert (fehlt der Launcher?)".to_string(),
            _ => format!("Start fehlgeschlagen (Fehler {code})"),
        })
    }
}

#[cfg(not(windows))]
fn shell_open(file: &str, _params: &str, _dir: Option<&str>) -> Result<(), String> {
    Err(format!("Starten nur unter Windows möglich: {file}"))
}
