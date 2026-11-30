//! Janela do pet: janela Win32 "layered" com alpha por pixel (UpdateLayeredWindow).
//! Só os pixels do mascote/balão existem — nada de retângulo/véu — e o mouse atravessa
//! automaticamente tudo que é transparente.

use crate::sprites::Sheet;
use crate::gfx::{self, Surface};
use std::cell::Cell;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

pub const CLASS_NAME: PCWSTR = w!("ClaudePetWnd");

pub use crate::events::{BubbleSpec, Event, MenuCmd, push, set_waker, take_events};

const ID_CHAT: usize = 1;
const ID_CUSTOMIZE: usize = 5;
const ID_SLEEP: usize = 2;
const ID_WAKE: usize = 3;
const ID_QUIT: usize = 4;

thread_local! {
    static PRESSED: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    static MOVED: Cell<bool> = const { Cell::new(false) };
    static SLEEPING: Cell<bool> = const { Cell::new(false) };
}

/// Informa ao menu de contexto se o pet está dormindo (para mostrar "Acordar" ou "Dormir").
pub fn set_menu_sleeping(sleeping: bool) {
    SLEEPING.with(|s| s.set(sleeping));
}

fn cursor() -> (i32, i32) {
    crate::win::cursor_pos()
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_SETCURSOR => {
                if let Ok(c) = LoadCursorW(None, IDC_HAND) {
                    SetCursor(Some(c));
                }
                LRESULT(1)
            }
            WM_LBUTTONDOWN => {
                SetCapture(hwnd);
                PRESSED.with(|p| p.set(Some(cursor())));
                MOVED.with(|m| m.set(false));
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                if let Some((x0, y0)) = PRESSED.with(|p| p.get()) {
                    let (x, y) = cursor();
                    let moved = MOVED.with(|m| m.get());
                    if !moved && ((x - x0).abs() > 4 || (y - y0).abs() > 4) {
                        MOVED.with(|m| m.set(true));
                        push(Event::DragStart);
                    } else if moved {
                        push(Event::DragMove);
                    }
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let was_pressed = PRESSED.with(|p| p.take()).is_some();
                let _ = ReleaseCapture();
                if was_pressed {
                    push(if MOVED.with(|m| m.get()) { Event::DragEnd } else { Event::Click });
                }
                LRESULT(0)
            }
            WM_CAPTURECHANGED => {
                if PRESSED.with(|p| p.take()).is_some() && MOVED.with(|m| m.get()) {
                    push(Event::DragEnd);
                }
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                show_menu(hwnd);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

unsafe fn show_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let sleeping = SLEEPING.with(|s| s.get());
        let _ = AppendMenuW(menu, MF_STRING, ID_CHAT, w!("💬  Abrir chat"));
        let _ = AppendMenuW(menu, MF_STRING, ID_CUSTOMIZE, w!("🎨  Personalizar…"));
        if sleeping {
            let _ = AppendMenuW(menu, MF_STRING, ID_WAKE, w!("☀  Acordar"));
        } else {
            let _ = AppendMenuW(menu, MF_STRING, ID_SLEEP, w!("💤  Dormir"));
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, ID_QUIT, w!("✖  Fechar ClaudePet"));
        let (x, y) = cursor();
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_CENTERALIGN,
            x,
            y,
            None,
            hwnd,
            None,
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        let ev = match cmd.0 as usize {
            ID_CHAT => MenuCmd::OpenChat,
            ID_CUSTOMIZE => MenuCmd::Customize,
            ID_SLEEP => MenuCmd::Sleep,
            ID_WAKE => MenuCmd::Wake,
            ID_QUIT => MenuCmd::Quit,
            _ => return,
        };
        push(Event::Menu(ev));
    }
}

pub struct PetWindow {
    pub hwnd: HWND,
    mem_dc: HDC,
    dib: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u8,
    w: i32,
    h: i32,
    font: HFONT,
    font_px: i32,
}

impl PetWindow {
    pub fn create(waker: eframe::egui::Context) -> Option<Self> {
        set_waker(waker);
        unsafe {
            let hinst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(wndproc),
                hInstance: hinst,
                lpszClassName: CLASS_NAME,
                hCursor: LoadCursorW(None, IDC_HAND).ok()?,
                ..Default::default()
            };
            RegisterClassExW(&wc);
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
                CLASS_NAME,
                w!("ClaudePet"),
                WS_POPUP,
                -3000,
                -3000,
                1,
                1,
                None,
                None,
                Some(hinst),
                None,
            )
            .ok()?;
            crate::win::exclude_from_capture(hwnd);
            let screen = GetDC(None);
            let mem_dc = CreateCompatibleDC(Some(screen));
            ReleaseDC(None, screen);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            Some(Self {
                hwnd,
                mem_dc,
                dib: HBITMAP::default(),
                old_obj: HGDIOBJ::default(),
                bits: std::ptr::null_mut(),
                w: 0,
                h: 0,
                font: HFONT::default(),
                font_px: 0,
            })
        }
    }

    pub fn dpi_scale(&self) -> f32 {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) };
        if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
    }

    fn ensure_dib(&mut self, w: i32, h: i32) {
        if w == self.w && h == self.h && !self.bits.is_null() {
            return;
        }
        unsafe {
            if !self.dib.is_invalid() {
                SelectObject(self.mem_dc, self.old_obj);
                let _ = DeleteObject(self.dib.into());
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let dib = CreateDIBSection(Some(self.mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                .unwrap_or_default();
            self.old_obj = SelectObject(self.mem_dc, dib.into());
            self.dib = dib;
            self.bits = bits.cast();
            self.w = w;
            self.h = h;
        }
    }

    fn ensure_font(&mut self, px: i32) {
        if px == self.font_px && !self.font.is_invalid() {
            return;
        }
        unsafe {
            if !self.font.is_invalid() {
                let _ = DeleteObject(self.font.into());
            }
            self.font = CreateFontW(
                -px,
                0,
                0,
                0,
                FW_SEMIBOLD.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI"),
            );
            self.font_px = px;
        }
    }

    fn buf(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize) }
    }

    /// Desenha o frame e posiciona a janela.
    /// `left/top`: posição da janela na tela (px); `k`: escala do sprite (px de tela por px do quadro).
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        sheet: &Sheet,
        frame: (u32, u32),
        flip: bool,
        k: f32,
        win_w: i32,
        win_h: i32,
        left: i32,
        top: i32,
        bubble: Option<BubbleSpec>,
        look: &gfx::Look,
        dpi: f32,
    ) {
        self.ensure_dib(win_w, win_h);
        if self.bits.is_null() {
            return;
        }
        self.buf().fill(0);

        let sp = gfx::draw_sprite(self, sheet, frame, flip, k, look);

        if let Some(b) = bubble {
            // ponta do balão logo acima da cabeça (≈ 15% do quadro abaixo do topo)
            self.draw_bubble(b, win_w / 2, sp.y0 + (sp.h as f32 * 0.16) as i32, dpi);
        }

        unsafe {
            let _ = GdiFlush();
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let dst = POINT { x: left, y: top };
            let size = SIZE { cx: win_w, cy: win_h };
            let src = POINT { x: 0, y: 0 };
            let _ = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&dst),
                Some(&size),
                Some(self.mem_dc),
                Some(&src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }

    pub fn keep_topmost(&self) {
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
        }
    }

    /// Balão com borda, rabinho apontando para baixo em (`cx`, `bottom`).
    fn draw_bubble(&mut self, b: BubbleSpec, cx: i32, bottom: i32, dpi: f32) {
        let s = |v: f32| (v * dpi).round() as i32;
        self.ensure_font(s(14.0));
        let mut text: Vec<u16> = b.text.encode_utf16().collect();
        let max_text_w = gfx::bubble_max_text_w(self.w, b.tip, dpi);

        // mede o texto
        let mut rc = RECT { left: 0, top: 0, right: max_text_w, bottom: 0 };
        unsafe {
            let old = SelectObject(self.mem_dc, self.font.into());
            DrawTextW(self.mem_dc, &mut text, &mut rc, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX);
            SelectObject(self.mem_dc, old);
        }
        let lay = gfx::draw_bubble_shape(self, b.tip, cx, bottom, (rc.right - rc.left, rc.bottom - rc.top), dpi);

        // texto via GDI (ClearType) sobre o fundo opaco do balão; depois restaura o alpha
        let (tx, ty) = (lay.text_x, lay.text_y);
        let mut trc = RECT { left: tx, top: ty, right: tx + (rc.right - rc.left), bottom: ty + (rc.bottom - rc.top) };
        unsafe {
            let old = SelectObject(self.mem_dc, self.font.into());
            SetBkMode(self.mem_dc, TRANSPARENT);
            SetTextColor(self.mem_dc, COLORREF(0x00171B2B)); // #2B1B17
            DrawTextW(self.mem_dc, &mut text, &mut trc, DT_WORDBREAK | DT_NOPREFIX);
            SelectObject(self.mem_dc, old);
            let _ = GdiFlush();
        }
        let (w, h) = (self.w, self.h);
        let buf = self.buf();
        for y in trc.top.max(0)..trc.bottom.min(h) {
            for x in trc.left.max(0)..trc.right.min(w) {
                buf[((y * w + x) * 4 + 3) as usize] = 255;
            }
        }
    }
}

impl Surface for PetWindow {
    fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }

    /// Pinta um pixel BGRA pré-multiplicado opaco/semitransparente.
    fn put(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || rgba[3] == 0 {
            return;
        }
        let a = rgba[3] as u32;
        let i = ((y * self.w + x) * 4) as usize;
        let b = self.buf();
        b[i] = (rgba[2] as u32 * a / 255) as u8;
        b[i + 1] = (rgba[1] as u32 * a / 255) as u8;
        b[i + 2] = (rgba[0] as u32 * a / 255) as u8;
        b[i + 3] = a as u8;
    }
}

impl Drop for PetWindow {
    fn drop(&mut self) {
        unsafe {
            if !self.dib.is_invalid() {
                SelectObject(self.mem_dc, self.old_obj);
                let _ = DeleteObject(self.dib.into());
            }
            if !self.font.is_invalid() {
                let _ = DeleteObject(self.font.into());
            }
            let _ = DeleteDC(self.mem_dc);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
