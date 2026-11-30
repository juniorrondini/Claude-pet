//! Eventos do mouse sobre o pet, produzidos pela janela nativa de cada plataforma e consumidos pelo loop principal.

use std::sync::Mutex;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy)]
pub enum Event {
    DragStart,
    DragMove,
    DragEnd,
    Click,
    /// Botão direito (só nas plataformas sem menu nativo; o app mostra o próprio menu).
    #[cfg_attr(windows, allow(dead_code))]
    ContextMenu,
    #[cfg_attr(not(windows), allow(dead_code))]
    Menu(MenuCmd),
}

#[derive(Debug, Clone, Copy)]
pub enum MenuCmd {
    OpenChat,
    #[cfg_attr(not(windows), allow(dead_code))]
    Customize,
    Sleep,
    Wake,
    Quit,
}

/// Bolha a desenhar.
pub struct BubbleSpec<'a> {
    pub text: &'a str,
    pub tip: bool,
}

static EVENTS: Mutex<Vec<Event>> = Mutex::new(Vec::new());
static WAKER: OnceLock<eframe::egui::Context> = OnceLock::new();

pub fn set_waker(ctx: eframe::egui::Context) {
    let _ = WAKER.set(ctx);
}

pub fn push(ev: Event) {
    if let Ok(mut e) = EVENTS.lock() {
        e.push(ev);
    }
    if let Some(ctx) = WAKER.get() {
        ctx.request_repaint();
    }
}

pub fn take_events() -> Vec<Event> {
    EVENTS.lock().map(|mut e| std::mem::take(&mut *e)).unwrap_or_default()
}
