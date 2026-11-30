//! Janela do pet no Linux (X11/XWayland): janela ARGB de 32 bits sem moldura, sem gerenciamento do WM
//! (override-redirect), com região de entrada = só os pixels visíveis (o mouse atravessa o resto).
//! O desenho é em software (`gfx`) e enviado com XPutImage.

use crate::gfx::{self, Surface};
use crate::sprites::Sheet;
use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use x11rb::connection::Connection;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::*;
use x11rb::wrapper::ConnectionExt as _;

pub use crate::events::{BubbleSpec, Event, MenuCmd, push, set_waker, take_events};

/// No Linux o menu é desenhado pelo próprio app (egui), então não há nada a informar aqui.
pub fn set_menu_sleeping(_sleeping: bool) {}

const TEXT_COLOR: [f32; 3] = [0x2B as f32, 0x1B as f32, 0x17 as f32];
const BUBBLE_FILL: [f32; 3] = [0xFF as f32, 0xF8 as f32, 0xF0 as f32];

#[derive(PartialEq)]
struct ContentKey {
    frame: (u32, u32),
    flip: bool,
    k: u32,
    size: (i32, i32),
    bubble: Option<(String, bool)>,
    look: gfx::VisualKey,
    dpi: u32,
}

pub struct PetWindow {
    win: Window,
    gc: Gcontext,
    depth: u8,
    w: i32,
    h: i32,
    buf: Vec<u8>,
    last_sent: Vec<u8>,
    last_geom: (i32, i32, i32, i32),
    /// O que o último desenho mostrava: se igual, só move a janela (sem redesenhar).
    last_content: Option<ContentKey>,
    last_shape: Vec<(i16, i16, u16, u16)>,
    dirty: Arc<AtomicBool>,
    mapped: bool,
    wanted_mapped: bool,
    dpi: f32,
    font: FontArc,
}

fn find_argb_visual(screen: &Screen) -> Option<(Visualid, u8)> {
    for d in &screen.allowed_depths {
        if d.depth != 32 {
            continue;
        }
        for v in &d.visuals {
            if v.class == VisualClass::TRUE_COLOR && v.red_mask == 0xff0000 && v.green_mask == 0xff00 && v.blue_mask == 0xff {
                return Some((v.visual_id, d.depth));
            }
        }
    }
    None
}

/// Fonte do balão: a sans-serif semibold/bold do sistema (fontconfig) ou a embutida do egui.
fn load_font() -> FontArc {
    let from_fc = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", "sans:weight=semibold"])
        .stderr(std::process::Stdio::null())
        .output()
        .ok()
        .and_then(|o| std::fs::read(String::from_utf8_lossy(&o.stdout).trim()).ok())
        .and_then(|b| FontArc::try_from_vec(b).ok());
    from_fc.unwrap_or_else(|| FontArc::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT).expect("fonte embutida"))
}

impl PetWindow {
    pub fn create(waker: eframe::egui::Context) -> Option<Self> {
        set_waker(waker);
        let conn = crate::win::conn()?;
        let c = &conn.c;
        let screen = &c.setup().roots[conn.screen];
        let Some((visual, depth)) = find_argb_visual(screen) else {
            eprintln!("ClaudePet: o servidor X não tem visual ARGB de 32 bits (sem compositor?)");
            return None;
        };
        let win = c.generate_id().ok()?;
        let cmap = c.generate_id().ok()?;
        c.create_colormap(ColormapAlloc::NONE, cmap, screen.root, visual).ok()?;

        // cursor de mãozinha (glifo 60 da fonte "cursor")
        let cursor = (|| {
            let font = c.generate_id().ok()?;
            c.open_font(font, b"cursor").ok()?;
            let cur = c.generate_id().ok()?;
            c.create_glyph_cursor(cur, font, font, 60, 61, 0, 0, 0, 0xffff, 0xffff, 0xffff).ok()?;
            let _ = c.close_font(font);
            Some(cur)
        })();

        let mut aux = CreateWindowAux::new()
            .background_pixel(0)
            .border_pixel(0)
            .override_redirect(1)
            .event_mask(EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION | EventMask::EXPOSURE)
            .colormap(cmap);
        if let Some(cur) = cursor {
            aux = aux.cursor(cur);
        }
        c.create_window(depth, win, screen.root, -3000, -3000, 1, 1, 0, WindowClass::INPUT_OUTPUT, visual, &aux)
            .ok()?;
        let _ = c.change_property8(PropMode::REPLACE, win, AtomEnum::WM_NAME, AtomEnum::STRING, b"ClaudePet");
        let _ = c.change_property8(PropMode::REPLACE, win, AtomEnum::WM_CLASS, AtomEnum::STRING, b"claudepet\0ClaudePet\0");
        let gc = c.generate_id().ok()?;
        c.create_gc(gc, win, &CreateGCAux::new()).ok()?;
        c.flush().ok()?;

        let dirty = Arc::new(AtomicBool::new(true));
        spawn_event_thread(win, dirty.clone());

        Some(Self {
            win,
            gc,
            depth,
            w: 0,
            h: 0,
            buf: Vec::new(),
            last_sent: Vec::new(),
            last_geom: (i32::MIN, 0, 0, 0),
            last_content: None,
            last_shape: Vec::new(),
            dirty,
            mapped: false,
            wanted_mapped: true,
            dpi: crate::win::dpi_scale(),
            font: load_font(),
        })
    }

    pub fn dpi_scale(&self) -> f32 {
        self.dpi
    }

    /// Mostra/esconde a janela (usado para o pet não sair no print).
    pub fn set_mapped(&self, mapped: bool) {
        let Some(conn) = crate::win::conn() else { return };
        if mapped {
            let _ = conn.c.map_window(self.win);
            self.dirty.store(true, Ordering::Relaxed);
        } else {
            let _ = conn.c.unmap_window(self.win);
        }
        let _ = conn.c.flush();
    }

    pub fn keep_topmost(&self) {
        let Some(conn) = crate::win::conn() else { return };
        let _ = conn.c.configure_window(self.win, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
        let _ = conn.c.flush();
    }

    fn ensure_buf(&mut self, w: i32, h: i32) {
        if self.w != w || self.h != h || self.buf.is_empty() {
            self.w = w;
            self.h = h;
            self.buf = vec![0; (w * h * 4) as usize];
        }
    }

    /// Desenha o frame e posiciona a janela. Mesma assinatura da versão Windows.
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
        let Some(conn) = crate::win::conn() else { return };
        let key = ContentKey {
            frame,
            flip,
            k: k.to_bits(),
            size: (win_w, win_h),
            bubble: bubble.as_ref().map(|b| (b.text.to_string(), b.tip)),
            look: look.visual_key(),
            dpi: dpi.to_bits(),
        };
        if self.last_content.as_ref() != Some(&key) || self.buf.is_empty() {
            self.ensure_buf(win_w, win_h);
            self.buf.fill(0);
            let sp = gfx::draw_sprite(self, sheet, frame, flip, k, look);
            if let Some(b) = bubble {
                self.draw_bubble(b, win_w / 2, sp.y0 + (sp.h as f32 * 0.16) as i32, dpi);
            }
            self.last_content = Some(key);
        }

        let c = &conn.c;
        let geom = (left, top, win_w, win_h);
        if geom != self.last_geom {
            let _ = c.configure_window(
                self.win,
                &ConfigureWindowAux::new().x(left).y(top).width(win_w as u32).height(win_h as u32),
            );
            self.last_geom = geom;
        }
        let shape = self.input_rects();
        if shape != self.last_shape {
            let rects: Vec<Rectangle> = shape.iter().map(|&(x, y, width, height)| Rectangle { x, y, width, height }).collect();
            let _ = c.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, self.win, 0, 0, &rects);
            self.last_shape = shape;
        }
        if self.wanted_mapped && !self.mapped {
            let _ = c.map_window(self.win);
            self.mapped = true;
            self.dirty.store(true, Ordering::Relaxed);
        }
        if self.buf != self.last_sent || self.dirty.swap(false, Ordering::Relaxed) {
            let _ = c.put_image(
                ImageFormat::Z_PIXMAP,
                self.win,
                self.gc,
                win_w as u16,
                win_h as u16,
                0,
                0,
                0,
                self.depth,
                &self.buf,
            );
            self.last_sent.clone_from(&self.buf);
        }
        let _ = c.flush();
    }

    /// Região clicável: o vão horizontal ocupado por pixels visíveis em cada linha.
    fn input_rects(&self) -> Vec<(i16, i16, u16, u16)> {
        let mut out = Vec::new();
        let w = self.w as usize;
        for y in 0..self.h as usize {
            let row = &self.buf[y * w * 4..(y + 1) * w * 4];
            let first = row.chunks_exact(4).position(|p| p[3] != 0);
            let last = row.chunks_exact(4).rposition(|p| p[3] != 0);
            if let (Some(a), Some(b)) = (first, last) {
                out.push((a as i16, y as i16, (b - a + 1) as u16, 1));
            }
        }
        if out.is_empty() {
            out.push((0, 0, 1, 1));
        }
        out
    }

    /// Quebra o texto em linhas de no máximo `max_w` px. Retorna (linhas, largura, altura da linha).
    fn wrap(&self, text: &str, px: f32, max_w: i32) -> (Vec<String>, i32, i32) {
        let font = self.font.as_scaled(PxScale::from(px));
        let width = |s: &str| -> f32 {
            let mut x = 0.0;
            let mut prev = None;
            for ch in s.chars() {
                let id = font.glyph_id(ch);
                if let Some(p) = prev {
                    x += font.kern(p, id);
                }
                x += font.h_advance(id);
                prev = Some(id);
            }
            x
        };
        let mut lines: Vec<String> = Vec::new();
        let mut cur = String::new();
        for word in text.split_whitespace() {
            let trial = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if cur.is_empty() || width(&trial) <= max_w as f32 {
                cur = trial;
            } else {
                lines.push(std::mem::take(&mut cur));
                cur = word.to_string();
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        let w = lines.iter().map(|l| width(l).ceil() as i32).max().unwrap_or(0);
        let lh = (font.ascent() - font.descent() + font.line_gap()).ceil() as i32;
        (lines, w, lh)
    }

    fn draw_bubble(&mut self, b: BubbleSpec, cx: i32, bottom: i32, dpi: f32) {
        let px = 14.0 * dpi;
        let max_w = gfx::bubble_max_text_w(self.w, b.tip, dpi);
        let (lines, tw, lh) = self.wrap(b.text, px, max_w);
        let th = lh * lines.len() as i32;
        let lay = gfx::draw_bubble_shape(self, b.tip, cx, bottom, (tw, th), dpi);

        let font = self.font.clone();
        let scaled = font.as_scaled(PxScale::from(px));
        let ascent = scaled.ascent();
        for (i, line) in lines.iter().enumerate() {
            let mut x = lay.text_x as f32;
            let baseline = (lay.text_y + i as i32 * lh) as f32 + ascent;
            let mut prev = None;
            for ch in line.chars() {
                let id = scaled.glyph_id(ch);
                if let Some(p) = prev {
                    x += scaled.kern(p, id);
                }
                let glyph = id.with_scale_and_position(PxScale::from(px), ab_glyph::point(x, baseline));
                if let Some(og) = font.outline_glyph(glyph) {
                    let bb = og.px_bounds();
                    og.draw(|gx, gy, cov| {
                        if cov <= 0.0 {
                            return;
                        }
                        let col = [0, 1, 2].map(|i| (BUBBLE_FILL[i] + (TEXT_COLOR[i] - BUBBLE_FILL[i]) * cov) as u8);
                        self.put(bb.min.x as i32 + gx as i32, bb.min.y as i32 + gy as i32, [col[0], col[1], col[2], 255]);
                    });
                }
                x += scaled.h_advance(id);
                prev = Some(id);
            }
        }
    }
}

impl Surface for PetWindow {
    fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }

    /// Pinta um pixel BGRA pré-multiplicado.
    fn put(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || rgba[3] == 0 {
            return;
        }
        let a = rgba[3] as u32;
        let i = ((y * self.w + x) * 4) as usize;
        self.buf[i] = (rgba[2] as u32 * a / 255) as u8;
        self.buf[i + 1] = (rgba[1] as u32 * a / 255) as u8;
        self.buf[i + 2] = (rgba[0] as u32 * a / 255) as u8;
        self.buf[i + 3] = a as u8;
    }
}

impl Drop for PetWindow {
    fn drop(&mut self) {
        if let Some(conn) = crate::win::conn() {
            let _ = conn.c.destroy_window(self.win);
            let _ = conn.c.flush();
        }
    }
}

/// Lê os eventos do X numa thread própria e os converte em `Event` (mesma lógica do wndproc do Windows).
fn spawn_event_thread(win: Window, dirty: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        let Some(conn) = crate::win::conn() else { return };
        let mut pressed: Option<(i32, i32)> = None;
        let mut moved = false;
        loop {
            let Ok(ev) = conn.c.wait_for_event() else { break };
            match ev {
                x11rb::protocol::Event::ButtonPress(e) if e.event == win && e.detail == 1 => {
                    pressed = Some((e.root_x as i32, e.root_y as i32));
                    moved = false;
                }
                x11rb::protocol::Event::MotionNotify(e) if e.event == win => {
                    if let Some((x0, y0)) = pressed {
                        let (x, y) = (e.root_x as i32, e.root_y as i32);
                        if !moved && ((x - x0).abs() > 4 || (y - y0).abs() > 4) {
                            moved = true;
                            push(Event::DragStart);
                        } else if moved {
                            push(Event::DragMove);
                        }
                    }
                }
                x11rb::protocol::Event::ButtonRelease(e) if e.event == win => match e.detail {
                    1 => {
                        if pressed.take().is_some() {
                            push(if moved { Event::DragEnd } else { Event::Click });
                        }
                    }
                    3 => push(Event::ContextMenu),
                    _ => {}
                },
                x11rb::protocol::Event::Expose(e) if e.window == win => dirty.store(true, Ordering::Relaxed),
                _ => {}
            }
        }
    });
}
