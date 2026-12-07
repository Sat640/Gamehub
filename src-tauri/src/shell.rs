//! Dateien, Programme und Links (steam://, https://) über die Windows-Shell öffnen.
//! So funktionieren auch Programme mit Adminrechten (UAC-Abfrage).

#[cfg(windows)]
pub fn open(file: &str, params: &str, dir: Option<&str>) -> Result<(), String> {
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
pub fn open(file: &str, _params: &str, _dir: Option<&str>) -> Result<(), String> {
    Err(format!("Starten nur unter Windows möglich: {file}"))
}
