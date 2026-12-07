//! Erkennt Windows-Version und Grafikkarte(n).
//! Daraus ergibt sich der empfohlene Video-Encoder für das Clipping (Etappe 4)
//! und ob Process-Loopback-Audio (Discord getrennt aufnehmen) möglich ist.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub name: String,
    pub vendor: String,
    pub vendor_id: u32,
    pub vram_mb: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    /// z. B. "Windows 11 Pro 24H2"
    pub os_name: String,
    /// z. B. 26100
    pub os_build: u32,
    /// z. B. "26100.2605"
    pub os_build_full: String,
    pub gpus: Vec<Gpu>,
    /// "nvenc" | "amf" | "qsv" | "x264"
    pub recommended_encoder: String,
    /// Process Loopback Capture braucht Build 20348 oder neuer
    pub process_loopback_supported: bool,
}

pub const PROCESS_LOOPBACK_MIN_BUILD: u32 = 20348;

fn vendor_name(id: u32) -> &'static str {
    match id {
        0x10DE => "Nvidia",
        0x1002 | 0x1022 => "AMD",
        0x8086 => "Intel",
        _ => "Unbekannt",
    }
}

/// Wählt den Encoder nach der "stärksten" Grafikkarte (meiste eigene VRAM).
/// Bei Laptops mit Intel + Nvidia gewinnt so die Nvidia-Karte.
pub fn pick_encoder(gpus: &[Gpu]) -> String {
    let best = gpus.iter().max_by_key(|g| g.vram_mb);
    match best.map(|g| g.vendor_id) {
        Some(0x10DE) => "nvenc",
        Some(0x1002) | Some(0x1022) => "amf",
        Some(0x8086) => "qsv",
        _ => "x264",
    }
    .to_string()
}

#[cfg(windows)]
pub fn collect() -> SystemInfo {
    let (os_name, os_build, os_build_full) = windows_version();
    let gpus = gpus();
    SystemInfo {
        recommended_encoder: pick_encoder(&gpus),
        process_loopback_supported: os_build >= PROCESS_LOOPBACK_MIN_BUILD,
        os_name,
        os_build,
        os_build_full,
        gpus,
    }
}

#[cfg(not(windows))]
pub fn collect() -> SystemInfo {
    SystemInfo {
        os_name: std::env::consts::OS.to_string(),
        os_build: 0,
        os_build_full: String::new(),
        gpus: vec![],
        recommended_encoder: "x264".into(),
        process_loopback_supported: false,
    }
}

#[cfg(windows)]
fn windows_version() -> (String, u32, String) {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    let key = match RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
    {
        Ok(k) => k,
        Err(_) => return ("Windows".into(), 0, String::new()),
    };
    let build_str: String = key.get_value("CurrentBuildNumber").unwrap_or_default();
    let build: u32 = build_str.parse().unwrap_or(0);
    let ubr: u32 = key.get_value("UBR").unwrap_or(0);
    let mut product: String = key.get_value("ProductName").unwrap_or_else(|_| "Windows".into());
    let display: String = key.get_value("DisplayVersion").unwrap_or_default();

    // Windows 11 meldet in der Registry weiterhin "Windows 10 ...".
    if build >= 22000 {
        product = product.replace("Windows 10", "Windows 11");
    }
    let name = if display.is_empty() { product } else { format!("{product} {display}") };
    (name, build, format!("{build}.{ubr}"))
}

#[cfg(windows)]
fn gpus() -> Vec<Gpu> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};

    let mut out = Vec::new();
    // SAFETY: einfache DXGI-Abfragen ohne geteilten Zustand.
    unsafe {
        let factory: IDXGIFactory1 = match CreateDXGIFactory1() {
            Ok(f) => f,
            Err(_) => return out,
        };
        let mut i = 0u32;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let Ok(desc) = adapter.GetDesc1() else { continue };
            if desc.Flags & (DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
                continue; // "Microsoft Basic Render Driver"
            }
            let len = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..len]).trim().to_string();
            // Derselbe Adapter kann mehrfach auftauchen (mehrere Monitore) -> doppelte weglassen
            if out.iter().any(|g: &Gpu| g.name == name) {
                continue;
            }
            out.push(Gpu {
                vendor: vendor_name(desc.VendorId).into(),
                vendor_id: desc.VendorId,
                vram_mb: (desc.DedicatedVideoMemory as u64) / (1024 * 1024),
                name,
            });
        }
    }
    out
}
