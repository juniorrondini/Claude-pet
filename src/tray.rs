//! Ícone na bandeja do sistema: Abrir chat / Pausar / Config / Sair.
//! Só no Windows; no Linux (sem bandeja confiável no GNOME) as mesmas ações ficam no menu do botão direito.

#[cfg_attr(not(windows), allow(dead_code))]
pub enum Action {
    OpenChat,
    Customize,
    TogglePause,
    OpenConfig,
    ReloadConfig,
    Quit,
}

#[cfg(windows)]
pub use real::Tray;

#[cfg(windows)]
mod real {
    use super::Action;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub struct Tray {
    _icon: TrayIcon,
    pause_item: MenuItem,
}

impl Tray {
    pub fn new() -> Option<Self> {
        let menu = Menu::new();
        let chat = MenuItem::with_id("chat", "Abrir chat", true, None);
        let custom = MenuItem::with_id("customize", "Personalizar…", true, None);
        let pause_item = MenuItem::with_id("pause", "Pausar", true, None);
        let cfg = MenuItem::with_id("config", "Abrir config", true, None);
        let reload = MenuItem::with_id("reload", "Recarregar config", true, None);
        let quit = MenuItem::with_id("quit", "Sair", true, None);
        menu.append_items(&[
            &chat,
            &custom,
            &pause_item,
            &PredefinedMenuItem::separator(),
            &cfg,
            &reload,
            &PredefinedMenuItem::separator(),
            &quit,
        ])
        .ok()?;

        let (rgba, w, h) = crate::sprites::icon_rgba();
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("ClaudePet")
            .with_icon(Icon::from_rgba(rgba, w, h).ok()?)
            .build()
            .ok()?;
        Some(Self { _icon: icon, pause_item })
    }

    pub fn set_paused(&self, paused: bool) {
        self.pause_item.set_text(if paused { "Retomar" } else { "Pausar" });
    }

    pub fn poll(&self) -> Vec<Action> {
        let mut out = Vec::new();
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            out.push(match ev.id.0.as_str() {
                "chat" => Action::OpenChat,
                "customize" => Action::Customize,
                "pause" => Action::TogglePause,
                "config" => Action::OpenConfig,
                "reload" => Action::ReloadConfig,
                "quit" => Action::Quit,
                _ => continue,
            });
        }
        while let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                out.push(Action::OpenChat);
            }
        }
        out
    }
}
}

#[cfg(not(windows))]
pub struct Tray;

#[cfg(not(windows))]
impl Tray {
    pub fn new() -> Option<Self> {
        None
    }

    pub fn set_paused(&self, _paused: bool) {}

    pub fn poll(&self) -> Vec<Action> {
        Vec::new()
    }
}
