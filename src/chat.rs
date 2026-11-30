//! Estado e UI da janelinha de chat.

use crate::claude::Reply;
use eframe::egui::{self, Align, Color32, Key, Layout, RichText, TextureHandle};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;

pub const TIP_PROMPT: &str =
    "Olhe a minha tela e me dê uma dica útil e específica sobre o que estou fazendo agora.";

#[derive(PartialEq)]
pub enum Role {
    User,
    Pet,
    System,
}

pub struct Msg {
    pub role: Role,
    pub text: String,
}

pub struct Pending {
    pub rx: Receiver<Result<Reply, String>>,
    pub attached_shot: bool,
}

#[derive(Default)]
pub struct ChatState {
    pub open: bool,
    pub messages: Vec<Msg>,
    pub input: String,
    pub send_shot: bool,
    pub shot: Option<(PathBuf, TextureHandle)>,
    /// O print atual já foi enviado nesta conversa (não reenviar em cada mensagem).
    pub shot_sent: bool,
    pub session_id: Option<String>,
    pub pending: Option<Pending>,
    pub focus_input: bool,
}

pub enum Action {
    Send(String),
    TipAboutScreen,
    Recapture,
    NewChat,
    Customize,
    Close,
}

impl ChatState {
    pub fn push(&mut self, role: Role, text: impl Into<String>) {
        self.messages.push(Msg { role, text: text.into() });
    }
}

const ACCENT: Color32 = Color32::from_rgb(0xD9, 0x77, 0x57);

pub fn ui(st: &mut ChatState, ui: &mut egui::Ui, name: &str, model: &str, warning: Option<&str>) -> Vec<Action> {
    let mut actions = Vec::new();
    if ui.input(|i| i.viewport().close_requested() || i.key_pressed(Key::Escape)) {
        actions.push(Action::Close);
    }
    let busy = st.pending.is_some();

    egui::Panel::top("chat_header").show(ui, |ui| {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).strong().color(ACCENT).size(16.0));
            ui.label(RichText::new(format!("· {model} · sua conta Claude")).weak().small());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(!busy, egui::Button::new("Nova conversa"))
                    .on_hover_text("Esquece o contexto e começa do zero")
                    .clicked()
                {
                    actions.push(Action::NewChat);
                }
                if ui.button("🎨").on_hover_text("Personalizar nome e chapéu").clicked() {
                    actions.push(Action::Customize);
                }
            });
        });
        if let Some(w) = warning {
            ui.colored_label(Color32::from_rgb(0xE0, 0x5A, 0x4A), w);
        }
        ui.add_space(4.0);
    });

    egui::Panel::bottom("chat_input").show(ui, |ui| {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.checkbox(&mut st.send_shot, "Enviar print da tela");
            if st.send_shot && ui.add_enabled(!busy, egui::Button::new("Recapturar")).clicked() {
                actions.push(Action::Recapture);
            }
        });
        if st.send_shot {
            if let Some((_, tex)) = &st.shot {
                let note = if st.shot_sent { " (já enviado)" } else { "" };
                ui.horizontal(|ui| {
                    ui.add(egui::Image::new(tex).max_width(150.0).corner_radius(4.0));
                    ui.label(RichText::new(format!("print atual{note}")).weak().small());
                });
            }
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let w = ui.available_width() - 70.0;
            let resp = ui.add_enabled(
                !busy,
                egui::TextEdit::singleline(&mut st.input)
                    .hint_text("Pergunte algo sobre a tela…")
                    .desired_width(w),
            );
            if st.focus_input {
                resp.request_focus();
                st.focus_input = false;
            }
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let click = ui.add_enabled(!busy, egui::Button::new("Enviar")).clicked();
            if (enter || click) && !st.input.trim().is_empty() {
                actions.push(Action::Send(std::mem::take(&mut st.input).trim().to_string()));
                st.focus_input = true;
            }
        });
        if ui
            .add_enabled(!busy, egui::Button::new("💡 Me dê uma dica sobre a tela"))
            .clicked()
        {
            actions.push(Action::TipAboutScreen);
        }
        ui.add_space(6.0);
    });

    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .auto_shrink(false)
            .show(ui, |ui| {
                let max_w = ui.available_width() * 0.85;
                for m in &st.messages {
                    let (fill, align, text_color) = match m.role {
                        Role::User => (ACCENT, Align::Max, Color32::WHITE),
                        Role::Pet => (ui.visuals().faint_bg_color.gamma_multiply(2.0), Align::Min, ui.visuals().text_color()),
                        Role::System => (Color32::TRANSPARENT, Align::Center, Color32::from_rgb(0xE0, 0x8A, 0x6A)),
                    };
                    ui.with_layout(Layout::top_down(align), |ui| {
                        egui::Frame::new()
                            .fill(fill)
                            .corner_radius(10.0)
                            .inner_margin(egui::Margin::symmetric(10, 7))
                            .show(ui, |ui| {
                                ui.set_max_width(max_w);
                                ui.add(egui::Label::new(RichText::new(&m.text).color(text_color)).wrap());
                            });
                    });
                    ui.add_space(6.0);
                }
                if busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("pensando…").weak());
                    });
                }
            });
    });

    actions
}
