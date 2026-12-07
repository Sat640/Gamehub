//! Holt das Symbol aus einer .exe und speichert es als PNG.
//! Wird für Spiele ohne Cover und später für die Programm-Schnellstartleiste benutzt.

use std::path::Path;

#[cfg(windows)]
pub fn extract_exe_icon(exe: &Path, out_png: &Path, size: u32) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;

    let wide: Vec<u16> = exe.as_os_str().encode_wide().chain(std::iter::once(0)).collect();

    // Die Shell-Funktionen brauchen COM im aktuellen Thread
    let com = unsafe {
        windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED)
    };
    let result = unsafe { extract(&wide, out_png, size) };
    if com.is_ok() {
        unsafe { windows::Win32::System::Com::CoUninitialize() };
    }
    result
}

#[cfg(windows)]
unsafe fn extract(wide: &[u16], out_png: &Path, size: u32) -> Result<(), String> {
    use std::ffi::c_void;
    use windows::core::PCWSTR;
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
        BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
    };
    use windows::Win32::UI::Shell::SHDefExtractIconW;
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

    unsafe {
        let mut hicon = HICON::default();
        SHDefExtractIconW(PCWSTR(wide.as_ptr()), 0, 0, Some(&mut hicon), None, size)
            .ok()
            .map_err(|e| format!("Kein Symbol: {e}"))?;
        if hicon.is_invalid() {
            return Err("Kein Symbol in der Datei".into());
        }

        let mut info = ICONINFO::default();
        let result = (|| {
            GetIconInfo(hicon, &mut info).map_err(|e| e.to_string())?;
            if info.hbmColor.is_invalid() {
                return Err("Schwarz-weiß-Symbol wird nicht unterstützt".to_string());
            }
            let mut bmp = BITMAP::default();
            GetObjectW(
                HGDIOBJ(info.hbmColor.0),
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut bmp as *mut _ as *mut c_void),
            );
            let (w, h) = (bmp.bmWidth, bmp.bmHeight);
            if w <= 0 || h <= 0 {
                return Err("Ungültige Symbolgröße".into());
            }

            let hdc = CreateCompatibleDC(None);
            let mut bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // negativ = von oben nach unten
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut px = vec![0u8; (w * h * 4) as usize];
            GetDIBits(hdc, info.hbmColor, 0, h as u32, Some(px.as_mut_ptr() as *mut c_void), &mut bi, DIB_RGB_COLORS);

            // Alte Symbole haben keinen Alphakanal -> Transparenz aus der Maske nehmen
            if px.chunks(4).all(|c| c[3] == 0) {
                let mut mask = vec![0u8; (w * h * 4) as usize];
                GetDIBits(hdc, info.hbmMask, 0, h as u32, Some(mask.as_mut_ptr() as *mut c_void), &mut bi, DIB_RGB_COLORS);
                for (p, m) in px.chunks_mut(4).zip(mask.chunks(4)) {
                    p[3] = if m[0] == 0 { 255 } else { 0 };
                }
            }
            let _ = DeleteDC(hdc);

            // BGRA -> RGBA
            for p in px.chunks_mut(4) {
                p.swap(0, 2);
            }
            let img = image::RgbaImage::from_raw(w as u32, h as u32, px).ok_or("Bildfehler")?;
            if let Some(parent) = out_png.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            img.save(out_png).map_err(|e| e.to_string())
        })();

        if !info.hbmColor.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
        }
        if !info.hbmMask.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
        }
        let _ = DestroyIcon(hicon);
        result
    }
}

#[cfg(not(windows))]
pub fn extract_exe_icon(_exe: &Path, _out_png: &Path, _size: u32) -> Result<(), String> {
    Err("Nur unter Windows".into())
}
