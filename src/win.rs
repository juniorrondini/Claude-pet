//! Helpers Win32: localizar janelas, mover/topmost, cursor global, área de trabalho do monitor, captura.

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::HSTRING;

pub fn find_window(title: &str) -> Option<HWND> {
    let h = unsafe { FindWindowW(None, &HSTRING::from(title)) }.ok()?;
    (!h.is_invalid()).then_some(h)
}

/// Faz a janela não aparecer em capturas de tela (Win10 2004+). O pet nunca sai no print.
pub fn exclude_from_capture(hwnd: HWND) {
    // Depuração: CLAUDEPET_SHOW_IN_CAPTURE=1 deixa o pet aparecer em prints.
    if std::env::var_os("CLAUDEPET_SHOW_IN_CAPTURE").is_some() {
        return;
    }
    unsafe {
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
    }
}

pub fn cursor_pos() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

#[allow(dead_code)]
pub fn window_rect(hwnd: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut r) }.ok()?;
    Some(r)
}

/// (retângulo do monitor, área de trabalho sem a barra de tarefas) do monitor que contém o ponto.
pub fn monitor_at(x: i32, y: i32) -> (RECT, RECT) {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(hmon, &mut mi);
        (mi.rcMonitor, mi.rcWork)
    }
}

/// Captura o monitor que contém o ponto (x, y) como RGBA. Janelas com WDA_EXCLUDEFROMCAPTURE não aparecem.
pub fn capture_monitor(x: i32, y: i32) -> Result<image::RgbaImage, String> {
    let (mon, _) = monitor_at(x, y);
    let w = mon.right - mon.left;
    let h = mon.bottom - mon.top;
    if w <= 0 || h <= 0 {
        return Err("monitor inválido".into());
    }
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp.into());
        let blt = BitBlt(
            mem,
            0,
            0,
            w,
            h,
            Some(screen),
            mon.left,
            mon.top,
            ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0),
        );

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(
            mem,
            bmp,
            0,
            h as u32,
            Some(buf.as_mut_ptr().cast()),
            &mut bmi,
            DIB_RGB_COLORS,
        );

        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);

        blt.map_err(|e| format!("BitBlt falhou: {e}"))?;
        if lines == 0 {
            return Err("GetDIBits falhou".into());
        }
        // BGRA -> RGBA opaco
        for px in buf.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        image::RgbaImage::from_raw(w as u32, h as u32, buf).ok_or_else(|| "buffer inválido".into())
    }
}

/// Procura a janela pelo título e a exclui das capturas. true quando achou.
pub fn exclude_window_by_title(title: &str) -> bool {
    match find_window(title) {
        Some(h) => {
            exclude_from_capture(h);
            true
        }
        None => false,
    }
}

/// No Windows as janelas do app já ficam fora do print (WDA_EXCLUDEFROMCAPTURE): só executa `f`.
pub fn hidden_for_capture<R>(_pet: Option<&mut crate::petwin::PetWindow>, _chat_title: Option<&str>, f: impl FnOnce() -> R) -> R {
    f()
}

/// Escala de DPI do monitor principal (a do pet é lida da própria janela).
#[allow(dead_code)]
pub fn dpi_scale() -> f32 {
    1.0
}

/// Abre um arquivo no editor padrão.
pub fn open_path(path: &std::path::Path) {
    let _ = std::process::Command::new("notepad.exe").arg(path).spawn();
}
