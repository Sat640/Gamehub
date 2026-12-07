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
    /// Breites Banner-Bild (Steam "library_hero") für die Startseite
    pub hero: Option<String>,
    /// Spiel-Logo mit transparentem Hintergrund
    pub logo: Option<String>,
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
        Launch::Url(url) => crate::shell::open(url, "", None),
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
            crate::shell::open(path, &params, p.parent().map(|d| d.to_string_lossy().into_owned()).as_deref())
        }
    }
}
