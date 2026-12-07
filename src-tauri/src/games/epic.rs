//! Epic Games: JSON-Manifeste in C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests\*.item

use super::{Game, Launch, Source};
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "PascalCase")]
struct Item {
    display_name: String,
    install_location: String,
    launch_executable: String,
    app_name: String,
    main_game_app_name: String,
    catalog_namespace: String,
    catalog_item_id: String,
    app_categories: Vec<String>,
    b_is_incomplete_install: bool,
}

fn manifest_dir() -> PathBuf {
    let base = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    base.join(r"Epic\EpicGamesLauncher\Data\Manifests")
}

pub fn scan() -> Vec<Game> {
    let Ok(entries) = std::fs::read_dir(manifest_dir()) else { return vec![] };
    let mut games = Vec::new();
    for entry in entries.flatten() {
        if entry.path().extension().and_then(|e| e.to_str()) != Some("item") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(entry.path()) else { continue };
        let Ok(item) = serde_json::from_str::<Item>(&text) else { continue };

        let is_game = item.app_categories.iter().any(|c| c == "games");
        let is_dlc = !item.main_game_app_name.is_empty() && item.main_game_app_name != item.app_name;
        if !is_game || is_dlc || item.b_is_incomplete_install || item.display_name.is_empty() {
            continue;
        }
        let dir = PathBuf::from(&item.install_location);
        if !dir.exists() {
            continue;
        }
        let exe = (!item.launch_executable.is_empty())
            .then(|| dir.join(&item.launch_executable))
            .filter(|p| p.exists());

        let url = format!(
            "com.epicgames.launcher://apps/{}%3A{}%3A{}?action=launch&silent=true",
            item.catalog_namespace, item.catalog_item_id, item.app_name
        );
        games.push(Game {
            id: format!("epic:{}", item.app_name),
            name: item.display_name,
            source: Source::Epic,
            install_dir: Some(item.install_location),
            exe: exe.map(|p| p.to_string_lossy().into_owned()),
            launch: Launch::Url(url),
            ..Default::default()
        });
    }
    games
}
