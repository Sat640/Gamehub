//! EA App, Ubisoft Connect und Riot (Valorant, League of Legends):
//! werden über die Windows-Registry gefunden (Einträge unter "Apps & Features").

use super::{Game, Launch, Source};
use std::path::{Path, PathBuf};

#[allow(dead_code)]
struct UninstallEntry {
    key: String,
    name: String,
    install_location: String,
    uninstall_string: String,
    display_icon: String,
    publisher: String,
}

#[cfg(windows)]
fn uninstall_entries() -> Vec<UninstallEntry> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;

    let roots = [
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
    ];
    let mut out = Vec::new();
    for (hive, path) in roots {
        let Ok(root) = RegKey::predef(hive).open_subkey(path) else { continue };
        for key in root.enum_keys().flatten() {
            let Ok(k) = root.open_subkey(&key) else { continue };
            let get = |n: &str| k.get_value::<String, _>(n).unwrap_or_default();
            let name = get("DisplayName");
            if name.is_empty() {
                continue;
            }
            out.push(UninstallEntry {
                key,
                name,
                install_location: get("InstallLocation"),
                uninstall_string: get("UninstallString"),
                display_icon: get("DisplayIcon"),
                publisher: get("Publisher"),
            });
        }
    }
    out
}

#[cfg(not(windows))]
fn uninstall_entries() -> Vec<UninstallEntry> {
    vec![]
}

/// "C:\Spiel\game.exe",0  ->  C:\Spiel\game.exe
fn clean_icon_path(s: &str) -> Option<PathBuf> {
    let s = s.trim();
    let s = s.rsplit_once(',').filter(|(_, n)| n.trim().parse::<i32>().is_ok()).map(|(p, _)| p).unwrap_or(s);
    let p = PathBuf::from(s.trim().trim_matches('"'));
    (p.extension().map(|e| e.eq_ignore_ascii_case("exe")).unwrap_or(false) && p.exists()).then_some(p)
}

/// Rät die Haupt-.exe eines Spielordners: die größte .exe, die nicht nach Installer/Crash-Reporter aussieht.
pub fn find_main_exe(dir: &Path) -> Option<PathBuf> {
    const SKIP: &[&str] = &[
        "unins", "uninst", "crash", "report", "setup", "redist", "vc_", "vcredist", "dxsetup", "cleanup",
        "touchup", "activation", "easyanticheat", "battleye", "helper", "updater", "dotnet", "ue4prereq",
    ];
    fn walk(dir: &Path, depth: u32, best: &mut Option<(u64, PathBuf)>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                if depth > 0 {
                    walk(&p, depth - 1, best);
                }
                continue;
            }
            let name = e.file_name().to_string_lossy().to_lowercase();
            if !name.ends_with(".exe") || SKIP.iter().any(|s| name.contains(s)) {
                continue;
            }
            if best.as_ref().map(|(s, _)| meta.len() > *s).unwrap_or(true) {
                *best = Some((meta.len(), p));
            }
        }
    }
    let mut best = None;
    walk(dir, 2, &mut best);
    best.map(|(_, p)| p)
}

fn ea_games(entries: &[UninstallEntry]) -> Vec<Game> {
    let mut out = Vec::new();
    for e in entries {
        let is_ea = e.uninstall_string.to_lowercase().contains("eainstaller")
            || (e.publisher == "Electronic Arts" && !e.install_location.is_empty());
        let lname = e.name.to_lowercase();
        if !is_ea || lname == "ea app" || lname.starts_with("origin") || e.install_location.is_empty() {
            continue;
        }
        let dir = PathBuf::from(e.install_location.trim_matches('"'));
        if !dir.exists() {
            continue;
        }
        let exe = clean_icon_path(&e.display_icon)
            .filter(|p| !p.to_string_lossy().to_lowercase().contains("eainstaller"))
            .or_else(|| find_main_exe(&dir));
        let Some(exe) = exe else { continue };
        out.push(Game {
            id: format!("ea:{}", e.key),
            name: e.name.clone(),
            source: Source::Ea,
            install_dir: Some(dir.to_string_lossy().into_owned()),
            launch: Launch::Exe { path: exe.to_string_lossy().into_owned(), args: vec![] },
            exe: Some(exe.to_string_lossy().into_owned()),
            ..Default::default()
        });
    }
    out
}

fn ubisoft_games(entries: &[UninstallEntry]) -> Vec<Game> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        use winreg::RegKey;
        let Ok(root) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs")
        else {
            return out;
        };
        for id in root.enum_keys().flatten() {
            let Ok(k) = root.open_subkey(&id) else { continue };
            let Ok(dir) = k.get_value::<String, _>("InstallDir") else { continue };
            let dir = PathBuf::from(dir.replace('/', "\\"));
            if !dir.exists() {
                continue;
            }
            let name = entries
                .iter()
                .find(|e| e.key == format!("Uplay Install {id}"))
                .map(|e| e.name.clone())
                .unwrap_or_else(|| dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
            out.push(Game {
                id: format!("ubisoft:{id}"),
                name,
                source: Source::Ubisoft,
                exe: find_main_exe(&dir).map(|p| p.to_string_lossy().into_owned()),
                install_dir: Some(dir.to_string_lossy().into_owned()),
                launch: Launch::Url(format!("uplay://launch/{id}/0")),
                ..Default::default()
            });
        }
    }
    let _ = entries;
    out
}

fn riot_games(entries: &[UninstallEntry]) -> Vec<Game> {
    let mut out = Vec::new();
    for e in entries {
        let us = &e.uninstall_string;
        if !us.contains("RiotClientServices.exe") {
            continue;
        }
        let arg = |name: &str| {
            us.split_whitespace()
                .find_map(|a| a.strip_prefix(name))
                .map(|v| v.trim_matches('"').to_string())
        };
        let (Some(product), Some(patchline)) = (arg("--uninstall-product="), arg("--uninstall-patchline=")) else {
            continue;
        };
        let client = us.split(".exe").next().unwrap_or_default().trim_start_matches('"').to_string() + ".exe";
        if !Path::new(&client).exists() {
            continue;
        }
        let icon = clean_icon_path(&e.display_icon);
        out.push(Game {
            id: format!("riot:{product}"),
            name: e.name.clone(),
            source: Source::Riot,
            install_dir: (!e.install_location.is_empty()).then(|| e.install_location.clone()),
            exe: icon.map(|p| p.to_string_lossy().into_owned()),
            launch: Launch::Exe {
                path: client,
                args: vec![format!("--launch-product={product}"), format!("--launch-patchline={patchline}")],
            },
            ..Default::default()
        });
    }
    out
}

pub fn scan() -> Vec<Game> {
    let entries = uninstall_entries();
    let mut out = ea_games(&entries);
    out.extend(ubisoft_games(&entries));
    out.extend(riot_games(&entries));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn icon_path_cleanup() {
        assert_eq!(clean_icon_path(r#""C:\nope\x.exe",0"#), None); // existiert nicht
    }
}
