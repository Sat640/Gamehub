//! Kleine Windows-Helfer für das Clipping: Vordergrund-Programm, CPU-Messung, Hinweiston.

use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Pfad der .exe des Fensters im Vordergrund (meist das Spiel)
#[cfg(windows)]
pub fn foreground_exe() -> Option<PathBuf> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_invalid() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }
}

#[cfg(not(windows))]
pub fn foreground_exe() -> Option<PathBuf> {
    None
}

/// Name für den Dateinamen: Spiel aus der Bibliothek, sonst Programmname, sonst "Desktop"
pub fn detect_game(app: &tauri::AppHandle) -> String {
    const IGNORE: &[&str] = &[
        "explorer", "gamehub", "applicationframehost", "searchhost", "shellexperiencehost", "startmenuexperiencehost",
        "lockapp", "textinputhost", "taskmgr", "systemsettings",
    ];
    let Some(exe) = foreground_exe() else { return "Desktop".into() };
    if let Some(name) = crate::games::library::game_for_path(app, &exe) {
        return name;
    }
    let stem = exe.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if stem.is_empty() || IGNORE.contains(&stem.to_lowercase().as_str()) {
        return "Desktop".into();
    }
    stem
}

/// Misst die CPU-Last eines Prozesses in Prozent der gesamten CPU
pub struct CpuMeter {
    last: Option<(Instant, u64)>,
    cores: f64,
}

impl CpuMeter {
    pub fn new() -> Self {
        Self { last: None, cores: std::thread::available_parallelism().map(|n| n.get() as f64).unwrap_or(1.0) }
    }

    /// `busy_100ns` = Kernel- + User-Zeit des Prozesses
    pub fn sample(&mut self, busy_100ns: Option<u64>) -> f64 {
        let Some(busy) = busy_100ns else { return 0.0 };
        let now = Instant::now();
        let pct = match self.last {
            Some((t, b)) if now > t => {
                let wall = now.duration_since(t).as_secs_f64() * 1e7;
                ((busy.saturating_sub(b)) as f64 / wall / self.cores * 100.0).clamp(0.0, 100.0)
            }
            _ => 0.0,
        };
        self.last = Some((now, busy));
        pct
    }
}

#[cfg(windows)]
pub fn process_busy_time(handle: Option<isize>) -> Option<u64> {
    use windows::Win32::Foundation::{FILETIME, HANDLE};
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    unsafe {
        let h = match handle {
            Some(raw) => HANDLE(raw as *mut _),
            None => GetCurrentProcess(),
        };
        let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u).ok()?;
        let ft = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
        Some(ft(k) + ft(u))
    }
}

#[cfg(not(windows))]
pub fn process_busy_time(_handle: Option<isize>) -> Option<u64> {
    None
}

/// Kurzer Doppelton "Clip gespeichert"
pub fn play_saved_sound() {
    std::thread::spawn(|| {
        use rodio::Source;
        let Ok(mut sink) = rodio::DeviceSinkBuilder::open_default_sink() else { return };
        sink.log_on_drop(false);
        let player = rodio::Player::connect_new(sink.mixer());
        let tone = |f: f32, ms: u64| {
            rodio::source::SineWave::new(f)
                .take_duration(Duration::from_millis(ms))
                .fade_in(Duration::from_millis(8))
                .amplify(0.12)
        };
        player.append(tone(880.0, 70));
        player.append(tone(1320.0, 110));
        player.sleep_until_end();
    });
}
