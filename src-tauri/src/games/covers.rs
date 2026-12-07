//! Cover-Bilder von der Steam-CDN laden.
//! Spiele, die nicht über Steam installiert sind (Epic, EA, ...), werden per
//! Namenssuche im Steam-Shop gefunden, falls es sie dort auch gibt.

use serde::Deserialize;
use std::path::Path;
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .user_agent("GameHub/0.1")
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .new_agent()
}

/// Lädt das Hochformat-Cover (600x900). Fällt auf das Querformat-Bild zurück.
pub fn download_steam_cover(agent: &ureq::Agent, appid: u32, out: &Path) -> bool {
    let urls = [
        format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/library_600x900.jpg"),
        format!("https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/{appid}/library_600x900.jpg"),
        format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/header.jpg"),
    ];
    download_first(agent, &urls, out)
}

/// Weitere Steam-Bilder, z. B. "library_hero.jpg" (Banner) oder "logo.png"
pub fn download_steam_art(agent: &ureq::Agent, appid: u32, file: &str, out: &Path) -> bool {
    let urls = [
        format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/{file}"),
        format!("https://shared.cloudflare.steamstatic.com/store_item_assets/steam/apps/{appid}/{file}"),
    ];
    download_first(agent, &urls, out)
}

fn download_first(agent: &ureq::Agent, urls: &[String], out: &Path) -> bool {
    for url in urls {
        let Ok(mut resp) = agent.get(url.as_str()).call() else { continue };
        if resp.status() != 200 {
            continue;
        }
        let is_image = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .map(|v| v.starts_with("image/"))
            .unwrap_or(false);
        let Ok(bytes) = resp.body_mut().read_to_vec() else { continue };
        if !is_image || bytes.len() < 2000 {
            continue;
        }
        if let Some(parent) = out.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = out.with_extension("part");
        if std::fs::write(&tmp, &bytes).is_ok() && std::fs::rename(&tmp, out).is_ok() {
            return true;
        }
    }
    false
}

#[derive(Deserialize)]
struct SearchResult {
    #[serde(default)]
    items: Vec<SearchItem>,
}

#[derive(Deserialize)]
struct SearchItem {
    id: u32,
    name: String,
}

/// "Counter-Strike™ 2" -> "counterstrike2"
pub fn normalize(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Sucht ein Spiel im Steam-Shop. Nur ein exakter Namens-Treffer zählt,
/// damit kein falsches Cover erscheint.
/// `Err` = Netzwerkfehler (später nochmal probieren), `Ok(None)` = gibt es nicht auf Steam.
pub fn lookup_steam_appid(agent: &ureq::Agent, name: &str) -> Result<Option<u32>, ()> {
    let mut resp = agent
        .get("https://store.steampowered.com/api/storesearch/")
        .query("term", name)
        .query("l", "english")
        .query("cc", "US")
        .call()
        .map_err(|_| ())?;
    let result: SearchResult = resp.body_mut().read_json().map_err(|_| ())?;
    let wanted = normalize(name);
    Ok(result.items.iter().find(|i| normalize(&i.name) == wanted).map(|i| i.id))
}

#[cfg(test)]
mod tests {
    #[test]
    fn normalize_names() {
        assert_eq!(super::normalize("Counter-Strike™ 2"), "counterstrike2");
        assert_eq!(super::normalize("Cyberpunk2077"), super::normalize("Cyberpunk 2077"));
    }
}
