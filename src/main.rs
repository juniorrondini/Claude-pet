#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

mod capture;
mod chat;
mod claude;
mod config;
mod easter;
mod events;
mod gfx;
mod hats;
mod pet;
#[cfg_attr(windows, path = "petwin.rs")]
#[cfg_attr(not(windows), path = "petwin_x11.rs")]
mod petwin;
mod sprites;
mod terminal;
mod tray;
#[cfg_attr(windows, path = "win.rs")]
#[cfg_attr(not(windows), path = "linux.rs")]
mod win;

use chat::{ChatState, Pending, Role};
use config::Config;
use eframe::egui::{self, Pos2, ViewportCommand, pos2};
use gfx::Look;
use hats::Hat;
use pet::{Pet, State};
use petwin::{BubbleSpec, Event, MenuCmd, PetWindow};
use sprites::{FRAME, Sheet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Instant;

const CHAT_TITLE: &str = "ClaudePet Chat";
/// Largura da janela do pet (px lógicos): cabe o balão.
const WIN_W: f32 = 270.0;
/// Espaço acima do sprite para o balão (px lógicos).
const BUBBLE_SPACE: f32 = 72.0;
/// Folga abaixo dos pés: 1/16 da altura do quadro (2 px num quadro de 32).
const FOOT_PAD_FRAC: f32 = 1.0 / 16.0;
/// Gravidade do pet (px lógicos/s²).
const GRAVITY: f32 = 2600.0;
/// Velocidade máxima de arremesso (múltiplo da gravidade, px/s): mais baixa = quicadas mais suaves.
const THROW_MAX_SPEED: f32 = 0.8;
const CHAT_SIZE: [f32; 2] = [380.0, 520.0];
const HOST_TITLE: &str = "ClaudePet Host";
const CUSTOMIZE_SIZE: [f32; 2] = [400.0, 620.0];

/// Janela "Personalizar": edição do nome e do chapéu antes de salvar.
struct Customize {
    name: String,
    hat: Hat,
    preview: Option<(Hat, Option<easter::Egg>, egui::TextureHandle)>,
}

struct Startup {
    claude_path: Option<PathBuf>,
    warning: Option<String>,
}

struct PetApp {
    cfg: Config,
    sheet: Sheet,
    pet: Pet,
    petwin: Option<PetWindow>,
    tray: Option<tray::Tray>,
    start: Instant,
    last_time: f64,
    last_bounds: f64,
    last_topmost: f64,
    floor: f32,
    work_left: f32,
    work_right: f32,
    work_top: f32,
    chat: ChatState,
    /// A janela do chat já foi excluída das capturas (Windows).
    chat_excluded: bool,
    /// Posição (px físicos do cursor) do menu de contexto aberto (Linux).
    menu_pos: Option<Pos2>,
    menu_focused: bool,
    was_cooking: bool,
    customize: Option<Customize>,
    /// Miniaturas dos chapéus (criadas na primeira vez que a janela Personalizar abre).
    hat_thumbs: Vec<(Hat, Option<egui::TextureHandle>)>,
    /// Posição (px lógicos) em que o chat abre.
    chat_pos: Pos2,
    icon: Arc<egui::IconData>,
    claude_path: Option<PathBuf>,
    auth_warning: Option<String>,
    startup_rx: Option<Receiver<Startup>>,
}

impl PetApp {
    fn new(cc: &eframe::CreationContext<'_>, cfg: Config, icon: Arc<egui::IconData>) -> Self {
        install_fallback_fonts(&cc.egui_ctx);
        terminal::spawn(config::work_dir());
        let (_, work) = win::monitor_at(0, 0);
        let start_x = (work.right - 260) as f32;

        // Localiza o claude.exe e verifica o login em segundo plano.
        let (tx, rx) = mpsc::channel();
        let configured = cfg.claude_path.clone();
        let ctx = cc.egui_ctx.clone();
        std::thread::spawn(move || {
            let claude_path = claude::find_claude(configured.as_deref());
            let warning = match &claude_path {
                None => Some("Não encontrei o Claude Code (claude). Instale o Claude Code ou defina claude_path no config.toml.".into()),
                Some(p) => {
                    let wd = config::work_dir();
                    let _ = std::fs::create_dir_all(&wd);
                    claude::check_auth(p, &wd)
                }
            };
            let _ = tx.send(Startup { claude_path, warning });
            ctx.request_repaint();
        });

        cc.egui_ctx.request_repaint();
        Self {
            cfg,
            sheet: Sheet::load(),
            pet: Pet::new(start_x, 0.0, 30.0),
            petwin: PetWindow::create(cc.egui_ctx.clone()),
            tray: tray::Tray::new(),
            start: Instant::now(),
            last_time: 0.0,
            last_bounds: -10.0,
            last_topmost: 0.0,
            floor: work.bottom as f32,
            work_left: work.left as f32,
            work_right: work.right as f32,
            work_top: work.top as f32,
            chat: ChatState::default(),
            chat_excluded: false,
            menu_pos: None,
            menu_focused: false,
            was_cooking: false,
            customize: None,
            hat_thumbs: Vec::new(),
            chat_pos: pos2(100.0, 100.0),
            icon,
            claude_path: None,
            auth_warning: None,
            startup_rx: Some(rx),
        }
    }

    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    fn dpi(&self) -> f32 {
        self.petwin.as_ref().map_or(1.0, |w| w.dpi_scale())
    }

    /// Altura do sprite na tela (px físicos): 32 px lógicos * scale, qualquer que seja o quadro.
    fn sprite_px(&self) -> f32 {
        (FRAME as f32 * self.cfg.scale * self.dpi()).round().max(8.0)
    }

    fn refresh_bounds(&mut self) {
        let probe_y = (self.floor - 4.0) as i32;
        let (_, work) = win::monitor_at(self.pet.x as i32, probe_y);
        // Chão = topo da barra de tarefas (base da área de trabalho).
        self.floor = work.bottom as f32;
        self.work_left = work.left as f32;
        self.work_right = work.right as f32;
        self.work_top = work.top as f32;
    }

    fn open_chat(&mut self, ctx: &egui::Context) {
        if self.chat.open {
            ctx.send_viewport_cmd_to(chat_id(), ViewportCommand::Focus);
            return;
        }
        // posição (px lógicos): centralizado acima do pet, dentro da área de trabalho
        let dpi = self.dpi();
        let x = (self.pet.x / dpi - CHAT_SIZE[0] / 2.0).clamp(
            self.work_left / dpi + 8.0,
            (self.work_right / dpi - CHAT_SIZE[0] - 8.0).max(self.work_left / dpi),
        );
        let y = ((self.floor - self.sprite_px()) / dpi - CHAT_SIZE[1] - 60.0).max(8.0);
        self.chat.open = true;
        self.chat.focus_input = true;
        self.chat.send_shot = self.cfg.capture_default;
        if self.chat.messages.is_empty() {
            self.chat.push(
                Role::Pet,
                format!(
                    "Oi! 👋 Sou o {}. {}Me pergunte qualquer coisa sobre o que está na sua tela.",
                    self.cfg.pet_name,
                    self.egg().and_then(|e| e.greeting()).map(|g| format!("{g} ")).unwrap_or_default()
                ),
            );
        }
        // o print é tirado antes do chat aparecer
        if self.chat.send_shot {
            self.recapture(ctx);
        }
        self.chat_pos = pos2(x, y);
        ctx.request_repaint();
    }

    fn hide_chat(&mut self) {
        self.chat.open = false;
        self.chat_excluded = false;
    }

    fn quit(&mut self) -> ! {
        self.tray = None;
        self.petwin = None;
        std::process::exit(0);
    }

    fn recapture(&mut self, ctx: &egui::Context) {
        let (x, y) = (self.pet.x as i32, (self.floor - 4.0) as i32);
        // No Linux não há como excluir as janelas do print: o app as esconde enquanto captura.
        let chat_title = self.chat.open.then_some(CHAT_TITLE);
        let shot = win::hidden_for_capture(self.petwin.as_mut(), chat_title, || {
            capture::take(x, y, &config::work_dir())
        });
        match shot {
            Ok(shot) => {
                let tex = ctx.load_texture("shot", shot.thumb, egui::TextureOptions::LINEAR);
                self.chat.shot = Some((shot.path, tex));
                self.chat.shot_sent = false;
            }
            Err(e) => self.chat.push(Role::System, format!("Não consegui capturar a tela: {e}")),
        }
    }

    fn send(&mut self, ctx: &egui::Context, text: String, force_fresh_shot: bool) {
        if self.chat.pending.is_some() {
            return;
        }
        let Some(claude_path) = self.claude_path.clone() else {
            self.chat.push(
                Role::System,
                self.auth_warning
                    .clone()
                    .unwrap_or_else(|| "Ainda procurando o Claude Code… tente de novo em instantes.".into()),
            );
            return;
        };
        if force_fresh_shot {
            self.chat.send_shot = true;
            self.recapture(ctx);
        } else if self.chat.send_shot && self.chat.shot.is_none() {
            self.recapture(ctx);
        }
        let screenshot = (self.chat.send_shot && !self.chat.shot_sent)
            .then(|| self.chat.shot.as_ref().map(|(p, _)| p.clone()))
            .flatten();

        self.chat.push(Role::User, text.clone());
        let attached_shot = screenshot.is_some();
        if attached_shot {
            self.chat.shot_sent = true;
        }
        let req = claude::Request {
            claude_path,
            work_dir: config::work_dir(),
            model: self.cfg.model.clone(),
            prompt: text,
            screenshot,
            pet_name: self.cfg.pet_name.clone(),
            session_id: self.chat.session_id.clone(),
        };
        self.chat.pending = Some(Pending { rx: claude::ask(req, ctx.clone()), attached_shot });
        self.pet.thinking = true;
        self.pet.sleeping = false;
    }

    fn poll_background(&mut self, ctx: &egui::Context, now: f64) {
        if let Some(rx) = &self.startup_rx {
            if let Ok(s) = rx.try_recv() {
                self.claude_path = s.claude_path;
                self.auth_warning = s.warning;
                self.startup_rx = None;
            }
        }

        let res = self.chat.pending.as_ref().map(|p| p.rx.try_recv());
        match res {
            Some(Ok(result)) => {
                let attached = self.chat.pending.take().map(|p| p.attached_shot).unwrap_or(false);
                self.pet.thinking = false;
                match result {
                    Ok(reply) => {
                        if reply.session_id.is_some() {
                            self.chat.session_id = reply.session_id;
                        }
                        self.chat.push(Role::Pet, reply.text);
                        self.pet.set_state(State::Talk, now, 3.0);
                        if !self.chat.open {
                            self.pet.show_bubble("Respondi! Clique para ver.", now, 15.0, false);
                        }
                    }
                    Err(e) => {
                        if attached {
                            self.chat.shot_sent = false;
                        }
                        self.chat.push(Role::System, e);
                    }
                }
                ctx.request_repaint();
            }
            Some(Err(TryRecvError::Disconnected)) => {
                self.chat.pending = None;
                self.pet.thinking = false;
            }
            _ => {}
        }
    }

    fn handle_tray(&mut self, ctx: &egui::Context) {
        let Some(tray) = &self.tray else { return };
        for action in tray.poll() {
            self.do_action(ctx, action);
        }
    }

    /// Ações do ícone da bandeja (Windows) ou do menu de contexto (Linux).
    fn do_action(&mut self, ctx: &egui::Context, action: tray::Action) {
        match action {
            tray::Action::OpenChat => self.open_chat(ctx),
            tray::Action::Customize => self.open_customize(ctx),
            tray::Action::TogglePause => {
                self.pet.paused = !self.pet.paused;
                if self.pet.paused {
                    self.pet.bubble = None;
                }
                if let Some(t) = &self.tray {
                    t.set_paused(self.pet.paused);
                }
            }
            tray::Action::OpenConfig => {
                let _ = Config::load(); // garante que o arquivo existe
                win::open_path(&config::config_path());
            }
            tray::Action::ReloadConfig => {
                self.cfg = Config::load();
                self.startup_rx = None;
                if let Some(p) = claude::find_claude(self.cfg.claude_path.as_deref()) {
                    self.claude_path = Some(p);
                }
                self.pet.next_tip_at = self.now() + self.cfg.tip_interval_secs();
            }
            tray::Action::Quit => self.quit(),
        }
    }

    fn handle_pet_events(&mut self, ctx: &egui::Context, now: f64) {
        for ev in petwin::take_events() {
            match ev {
                Event::DragStart => self.pet.start_drag(now),
                Event::DragMove => {} // posição lida do cursor a cada frame
                Event::DragEnd => self.pet.release(now, THROW_MAX_SPEED * GRAVITY * self.dpi()),
                Event::Click => {
                    if self.pet.sleeping {
                        self.pet.wake(now);
                        self.pet.show_bubble("Bom dia! Já acordei.", now, 3.0, false);
                    } else if self.pet.is_dizzy(now) {
                        self.pet.show_bubble("Ai, tô zonzo… calma aí!", now, 3.0, false);
                    } else {
                        self.pet.bubble = None;
                        self.pet.hop(now);
                        self.pet.next_tip_at = now + self.cfg.tip_interval_secs();
                        self.open_chat(ctx);
                    }
                }
                Event::ContextMenu => {
                    let (cx, cy) = win::cursor_pos();
                    self.menu_pos = Some(pos2(cx as f32, cy as f32));
                    self.menu_focused = false;
                    ctx.request_repaint();
                }
                Event::Menu(MenuCmd::OpenChat) => {
                    if self.pet.sleeping {
                        self.pet.wake(now);
                    }
                    self.open_chat(ctx);
                }
                Event::Menu(MenuCmd::Customize) => self.open_customize(ctx),
                Event::Menu(MenuCmd::Sleep) => self.pet.sleep(),
                Event::Menu(MenuCmd::Wake) => self.pet.wake(now),
                Event::Menu(MenuCmd::Quit) => self.quit(),
            }
        }
    }

    /// Simulação + desenho do pet. Roda mesmo com a janela do chat oculta.
    fn tick(&mut self, ctx: &egui::Context) {
        let now = self.now();
        let dt = (now - self.last_time).clamp(0.0, 0.1) as f32;
        self.last_time = now;

        if now - self.last_bounds > 2.0 {
            self.last_bounds = now;
            self.refresh_bounds();
        }
        self.handle_tray(ctx);
        self.handle_pet_events(ctx, now);
        self.poll_background(ctx, now);

        self.pet.terminal_busy = self.cfg.watch_terminal && terminal::busy();
        self.pet.cook_chance = if self.cfg.easter_eggs { 0.15 } else { 0.0 };
        let cooking = self.pet.is_cooking();
        if cooking && !self.was_cooking {
            self.pet.show_bubble("Cooking…", now, 3.0, false);
        }
        self.was_cooking = cooking;
        self.pet.fall_cap = self.cfg.hat.fall_cap().map(|f| f * GRAVITY * self.dpi());
        let dpi = self.dpi();
        let sprite_px = self.sprite_px();
        let k = sprite_px / self.sheet.fh as f32;
        let half = sprite_px * 0.4;
        let bounds = (self.work_left + half, self.work_right - half);
        // teto: o topo do sprite não passa do topo da área de trabalho
        let max_lift = (self.floor - self.work_top - sprite_px).max(0.0);
        let cfg = &self.cfg;
        self.pet.update(
            dt,
            now,
            bounds,
            cfg.walk_speed * dpi,
            GRAVITY * dpi,
            max_lift,
            self.chat.open,
            || cfg.tip_interval_secs(),
        );
        if self.pet.dragging {
            let (cx, cy) = win::cursor_pos();
            let x = (cx as f32).clamp(bounds.0, bounds.1.max(bounds.0));
            let lift = (self.floor - cy as f32 - sprite_px * 0.35).min(max_lift);
            self.pet.drag_to(x, lift, now, 30.0 * dpi);
        }
        petwin::set_menu_sleeping(self.pet.sleeping);

        // --- desenho ----------------------------------------------------------
        let egg = self.egg();
        let Some(pw) = self.petwin.as_mut() else { return };
        let win_w = (WIN_W * dpi).round() as i32;
        let win_h = sprite_px as i32 + (BUBBLE_SPACE * dpi).round() as i32;
        let left = (self.pet.x - win_w as f32 / 2.0).round() as i32;
        let top = (self.floor - win_h as f32 + sprite_px * FOOT_PAD_FRAC - self.pet.lift).round() as i32;
        let frame = self.sheet.frame_origin(self.pet.anim(now), self.pet.anim_clock(now));
        let bubble = self
            .pet
            .bubble
            .as_ref()
            .map(|b| BubbleSpec { text: &b.text, tip: b.tip });
        let look = Look { hat: self.cfg.hat, chair: self.pet.chair_openness(now),
            working: self.pet.is_working(),
            time: now as f32,
            airborne: self.pet.lift > 0.0,
            egg,
            cooking: self.pet.is_cooking(),
        };
        pw.render(&self.sheet, frame, self.pet.dir < 0.0, k, win_w, win_h, left, top, bubble, &look, dpi);
        if now - self.last_topmost > 3.0 {
            self.last_topmost = now;
            pw.keep_topmost();
        }
    }
}

impl eframe::App for PetApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tick(ctx);
        ctx.request_repaint_after(self.pet.frame_interval(self.now()));
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    /// A janela raiz do eframe é só uma âncora invisível de 1 px (precisa estar "na tela" para o
    /// eframe processar comandos). O chat é um viewport próprio, criado quando você clica no pet.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ui.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose); // Alt+F4 na âncora não fecha o app
        }
        self.context_menu(&ctx);
        self.customize_window(&ctx);
        if !self.chat.open {
            return;
        }

        let builder = egui::ViewportBuilder::default()
            .with_title(CHAT_TITLE)
            .with_inner_size(CHAT_SIZE)
            .with_min_inner_size([300.0, 340.0])
            .with_position(self.chat_pos)
            .with_always_on_top()
            .with_icon(self.icon.clone());
        let model = self.cfg.model.clone();
        let name = self.cfg.pet_name.clone();
        let warning = self.auth_warning.clone();
        let chat_state = &mut self.chat;
        let actions = ctx.show_viewport_immediate(chat_id(), builder, |ui, _class| {
            chat::ui(chat_state, ui, &name, &model, warning.as_deref())
        });
        if !self.chat_excluded {
            self.chat_excluded = win::exclude_window_by_title(CHAT_TITLE);
        }
        for a in actions {
            match a {
                chat::Action::Send(text) => self.send(&ctx, text, false),
                chat::Action::TipAboutScreen => self.send(&ctx, chat::TIP_PROMPT.into(), true),
                chat::Action::Recapture => self.recapture(&ctx),
                chat::Action::NewChat => {
                    self.chat.session_id = None;
                    self.chat.messages.clear();
                    self.chat.shot_sent = false;
                    self.chat.push(Role::Pet, "Conversa nova! Sobre o que vamos falar? 🙂");
                }
                chat::Action::Customize => self.open_customize(&ctx),
                chat::Action::Close => self.hide_chat(),
            }
        }
    }
}

impl PetApp {
    /// Easter egg do nome atual, se estiverem ligados.
    fn egg(&self) -> Option<easter::Egg> {
        self.cfg.easter_eggs.then(|| easter::detect(&self.cfg.pet_name)).flatten()
    }

    fn open_customize(&mut self, ctx: &egui::Context) {
        if self.customize.is_none() {
            self.customize = Some(Customize { name: self.cfg.pet_name.clone(), hat: self.cfg.hat, preview: None });
        }
        ctx.send_viewport_cmd_to(customize_id(), ViewportCommand::Focus);
        ctx.request_repaint();
    }

    /// Imagem do mascote (parado, olhando para a frente) com o chapéu escolhido.
    fn preview_image(&self, hat: Hat, egg: Option<easter::Egg>) -> egui::ColorImage {
        const K: f32 = 2.5;
        let (fw, fh) = (self.sheet.fw as f32, self.sheet.fh as f32);
        let mut r = gfx::Raster::new((fw * K) as i32 + 20, (fh * K) as i32 + 40);
        let frame = self.sheet.frame_origin("idle", 0.0);
        gfx::draw_sprite(&mut r, &self.sheet, frame, false, K, &Look { hat, egg, ..Look::default() });
        egui::ColorImage::from_rgba_unmultiplied([r.w as usize, r.h as usize], &r.rgba)
    }

    fn customize_window(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.customize.take() else { return };
        // a prévia acompanha o nome digitado (easter eggs aparecem ao vivo)
        let egg = self.cfg.easter_eggs.then(|| easter::detect(&st.name)).flatten();
        if st.preview.as_ref().is_none_or(|(h, e, _)| *h != st.hat || *e != egg) {
            let tex = ctx.load_texture("customize-preview", self.preview_image(st.hat, egg), egui::TextureOptions::NEAREST);
            st.preview = Some((st.hat, egg, tex));
        }
        if self.hat_thumbs.is_empty() {
            self.hat_thumbs = hats::ALL
                .iter()
                .map(|&h| {
                    let tex = gfx::hat_thumbnail(h).map(|r| {
                        let img = egui::ColorImage::from_rgba_unmultiplied([r.w as usize, r.h as usize], &r.rgba);
                        ctx.load_texture(format!("hat-{h:?}"), img, egui::TextureOptions::NEAREST)
                    });
                    (h, tex)
                })
                .collect();
        }
        let thumbs = &self.hat_thumbs;
        let dpi = self.dpi();
        let pos = pos2(
            (self.pet.x / dpi - CUSTOMIZE_SIZE[0] / 2.0)
                .clamp(self.work_left / dpi + 8.0, (self.work_right / dpi - CUSTOMIZE_SIZE[0] - 8.0).max(8.0)),
            ((self.floor - self.sprite_px()) / dpi - CUSTOMIZE_SIZE[1] - 60.0).max(8.0),
        );
        let builder = egui::ViewportBuilder::default()
            .with_title("Personalizar")
            .with_inner_size(CUSTOMIZE_SIZE)
            .with_position(pos)
            .with_resizable(false)
            .with_always_on_top()
            .with_icon(self.icon.clone());
        let (mut save, mut cancel) = (false, false);
        ctx.show_viewport_immediate(customize_id(), builder, |ui, _class| {
            cancel = ui.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape));
            // botões fixos embaixo (sempre visíveis, mesmo com a lista de chapéus rolando)
            egui::Panel::bottom("customize_buttons").show(ui, |ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new("Salvar").fill(egui::Color32::from_rgb(0xD9, 0x77, 0x57))).clicked() {
                        save = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        cancel = true;
                    }
                });
                ui.add_space(8.0);
            });
            egui::CentralPanel::default().show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    if let Some((_, _, tex)) = &st.preview {
                        ui.add(egui::Image::new(tex).fit_to_exact_size(tex.size_vec2()));
                    }
                });
                ui.add_space(6.0);
                ui.label("Nome");
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut st.name)
                        .hint_text(config::DEFAULT_NAME)
                        .char_limit(config::MAX_NAME_CHARS)
                        .desired_width(f32::INFINITY),
                );
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    save = true;
                }
                ui.add_space(8.0);
                ui.label("Chapéu");
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (h, tex) in thumbs {
                            let label = egui::RichText::new(h.label()).small();
                            let btn = match tex {
                                Some(t) => {
                                    // miniatura ampliada 3x sem suavizar, com altura fixa para alinhar os botões
                                    let s = t.size_vec2() * 3.0;
                                    egui::Button::image_and_text(egui::Image::new(t).fit_to_exact_size(s), label)
                                }
                                None => egui::Button::new(label),
                            };
                            let btn = btn.selected(st.hat == *h).min_size(egui::vec2(0.0, 42.0));
                            if ui.add(btn).on_hover_text(h.label()).clicked() {
                                st.hat = *h;
                            }
                        }
                    });
                });
            });
        });
        if save {
            self.cfg.pet_name = config::clean_name(&st.name);
            self.cfg.hat = st.hat;
            self.cfg.save();
            let name = self.cfg.pet_name.clone();
            let now = self.now();
            self.pet.show_bubble(&format!("Prazer, eu sou {name}!"), now, 4.0, false);
        } else if !cancel {
            self.customize = Some(st);
        }
        ctx.request_repaint();
    }

    /// Menu do botão direito (Linux): uma janelinha egui sem moldura que fecha ao perder o foco.
    fn context_menu(&mut self, ctx: &egui::Context) {
        let Some(cursor) = self.menu_pos else { return };
        let dpi = self.dpi();
        let (w, h) = (210.0, 8.0 * 30.0 + 14.0);
        let pos = pos2(
            (cursor.x / dpi - w / 2.0).clamp(self.work_left / dpi, (self.work_right / dpi - w).max(0.0)),
            (cursor.y / dpi - h - 8.0).max(0.0),
        );
        let builder = egui::ViewportBuilder::default()
            .with_title("ClaudePet Menu")
            .with_inner_size([w, h])
            .with_position(pos)
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false);
        let sleeping = self.pet.sleeping;
        let paused = self.pet.paused;
        let mut choice: Option<MenuChoice> = None;
        let mut close = false;
        let mut focused_now = false;
        ctx.show_viewport_immediate(menu_id(), builder, |ui, _class| {
            let (has_focus, esc) = ui.input(|i| (i.viewport().focused.unwrap_or(false), i.key_pressed(egui::Key::Escape)));
            focused_now = has_focus;
            close = esc || ui.input(|i| i.viewport().close_requested());
            egui::CentralPanel::default().show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let mut item = |ui: &mut egui::Ui, text: &str, c: MenuChoice| {
                    let btn = egui::Button::new(text).frame(false).min_size(egui::vec2(ui.available_width(), 26.0));
                    if ui.add(btn).clicked() {
                        choice = Some(c);
                    }
                };
                item(ui, "💬  Abrir chat", MenuChoice::Menu(MenuCmd::OpenChat));
                item(ui, "🎨  Personalizar…", MenuChoice::Action(tray::Action::Customize));
                if sleeping {
                    item(ui, "☀  Acordar", MenuChoice::Menu(MenuCmd::Wake));
                } else {
                    item(ui, "💤  Dormir", MenuChoice::Menu(MenuCmd::Sleep));
                }
                item(ui, if paused { "▶  Retomar" } else { "⏸  Pausar" }, MenuChoice::Action(tray::Action::TogglePause));
                item(ui, "⚙  Abrir config", MenuChoice::Action(tray::Action::OpenConfig));
                item(ui, "↻  Recarregar config", MenuChoice::Action(tray::Action::ReloadConfig));
                ui.separator();
                item(ui, "✖  Fechar ClaudePet", MenuChoice::Menu(MenuCmd::Quit));
            });
        });
        if focused_now {
            self.menu_focused = true;
        }
        if close || (self.menu_focused && !focused_now) || choice.is_some() {
            self.menu_pos = None;
        }
        let now = self.now();
        match choice {
            Some(MenuChoice::Menu(MenuCmd::OpenChat)) => {
                if self.pet.sleeping {
                    self.pet.wake(now);
                }
                self.open_chat(ctx);
            }
            Some(MenuChoice::Menu(MenuCmd::Customize)) => self.open_customize(ctx),
            Some(MenuChoice::Menu(MenuCmd::Sleep)) => self.pet.sleep(),
            Some(MenuChoice::Menu(MenuCmd::Wake)) => self.pet.wake(now),
            Some(MenuChoice::Menu(MenuCmd::Quit)) => self.quit(),
            Some(MenuChoice::Action(a)) => self.do_action(ctx, a),
            None => {}
        }
    }
}

enum MenuChoice {
    Menu(MenuCmd),
    Action(tray::Action),
}

fn customize_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("claudepet-customize")
}

fn menu_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("claudepet-menu")
}

/// Fontes do sistema como fallback para emojis/símbolos (a fonte padrão do egui não tem 💡 etc.).
fn chat_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("claudepet-chat")
}

fn install_fallback_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in system_symbol_fonts() {
        fonts.font_data.insert(name.clone(), Arc::new(egui::FontData::from_owned(bytes)));
        for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.entry(fam).or_default().push(name.clone());
        }
    }
    ctx.set_fonts(fonts);
}

#[cfg(windows)]
fn system_symbol_fonts() -> Vec<(String, Vec<u8>)> {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    [("segoe_symbol", "seguisym.ttf"), ("segoe_emoji", "seguiemj.ttf")]
        .into_iter()
        .filter_map(|(name, file)| {
            let bytes = std::fs::read(PathBuf::from(&windir).join("Fonts").join(file)).ok()?;
            Some((name.to_string(), bytes))
        })
        .collect()
}

/// Linux: pergunta ao fontconfig por fontes de símbolos/emoji monocromáticas (o egui não desenha emoji coloridos).
#[cfg(not(windows))]
fn system_symbol_fonts() -> Vec<(String, Vec<u8>)> {
    ["DejaVu Sans", "Noto Sans Symbols2", "Noto Sans Symbols", "Noto Emoji"]
        .into_iter()
        .filter_map(|family| {
            let out = std::process::Command::new("fc-match")
                .args(["-f", "%{family}|%{file}", family])
                .stderr(std::process::Stdio::null())
                .output()
                .ok()?;
            let text = String::from_utf8_lossy(&out.stdout).into_owned();
            let (fam, file) = text.split_once('|')?;
            if !fam.to_lowercase().contains(&family.to_lowercase()) {
                return None; // o fontconfig devolveu outra fonte no lugar
            }
            let bytes = std::fs::read(file.trim()).ok()?;
            Some((format!("sys_{}", family.replace(' ', "_")), bytes))
        })
        .collect()
}

fn selftest(question: Option<String>) {
    let cfg = Config::load();
    let Some(claude_path) = claude::find_claude(cfg.claude_path.as_deref()) else {
        println!("Claude Code (claude) não encontrado");
        return;
    };
    let wd = config::work_dir();
    let _ = std::fs::create_dir_all(&wd);
    println!("claude: {}\nauth: {:?}", claude_path.display(), claude::check_auth(&claude_path, &wd));
    let shot = match capture::take(0, 0, &wd) {
        Ok(s) => {
            println!("print: {}", s.path.display());
            Some(s.path)
        }
        Err(e) => {
            println!("captura falhou: {e}");
            None
        }
    };
    let req = claude::Request {
        claude_path,
        work_dir: wd,
        model: cfg.model,
        prompt: question.unwrap_or_else(|| "Descreva em uma frase o que aparece na minha tela.".into()),
        screenshot: shot,
        session_id: None,
        pet_name: cfg.pet_name.clone(),
    };
    let rx = claude::ask(req, egui::Context::default());
    match rx.recv() {
        Ok(Ok(r)) => println!("sessão: {:?}\nresposta: {}", r.session_id, r.text),
        Ok(Err(e)) => println!("erro: {e}"),
        Err(e) => println!("canal: {e}"),
    }
}

/// Instância única: no Windows pela classe da janela do pet; no Linux por um arquivo com lock exclusivo.
#[cfg(windows)]
fn already_running() -> bool {
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::FindWindowW(petwin::CLASS_NAME, windows::core::PCWSTR::null())
    }
    .is_ok_and(|h| !h.is_invalid())
}

#[cfg(not(windows))]
fn already_running() -> bool {
    let _ = std::fs::create_dir_all(config::app_dir());
    let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(config::app_dir().join("instance.lock"))
    else {
        return false;
    };
    if file.try_lock().is_err() {
        return true;
    }
    std::mem::forget(file); // o lock vale até o processo terminar
    false
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    // `claude_pet --export-sprite caminho.png` exporta o sprite desenhado em código.
    if let Some(i) = args.iter().position(|a| a == "--export-sprite") {
        let out = args.get(i + 1).map(String::as_str).unwrap_or("pet_referencia.png");
        if let Err(e) = sprites::export_procedural(std::path::Path::new(out)) {
            eprintln!("erro ao exportar: {e}");
        }
        return Ok(());
    }
    // `claude_pet --screenshot saida.png`: só testa a captura de tela (debug).
    if let Some(i) = args.iter().position(|a| a == "--screenshot") {
        let out = args.get(i + 1).map(String::as_str).unwrap_or("captura.png");
        match win::capture_monitor(0, 0).map(|img| img.save(out)) {
            Ok(Ok(())) => println!("salvo em {out}"),
            Ok(Err(e)) => eprintln!("erro ao salvar: {e}"),
            Err(e) => eprintln!("captura falhou: {e}"),
        }
        return Ok(());
    }
    // `claude_pet --selftest [pergunta]`: print da tela + claude.exe, sem UI (debug).
    if let Some(i) = args.iter().position(|a| a == "--selftest") {
        selftest(args.get(i + 1).cloned());
        return Ok(());
    }
    if already_running() {
        return Ok(());
    }

    let cfg = Config::load();
    let (rgba, width, height) = sprites::icon_rgba();
    let icon = Arc::new(egui::IconData { rgba, width, height });

    let options = eframe::NativeOptions {
        // âncora invisível: 1 px transparente, sem borda, fora da barra de tarefas, mouse atravessa
        viewport: egui::ViewportBuilder::default()
            .with_title(HOST_TITLE)
            .with_inner_size([1.0, 1.0])
            .with_position([0.0, 0.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_taskbar(false)
            .with_resizable(false)
            .with_has_shadow(false)
            .with_mouse_passthrough(true)
            .with_icon(icon.clone()),
        ..Default::default()
    };
    eframe::run_native(
        "ClaudePet",
        options,
        Box::new(move |cc| Ok(Box::new(PetApp::new(cc, cfg, icon)))),
    )
}
