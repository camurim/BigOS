pub mod brain;
pub mod engine;
pub mod widget;

use egui::{Context, CornerRadius, Frame, Key, Rect, RichText, ScrollArea, TextEdit, Ui, Vec2};

use crate::assistant::brain::{BigBrain, ChatMessage};
use crate::assistant::widget::BigFloatingWidget;
use crate::kernel::events::KernelEvent;
use crate::kernel::BigKernel;
use crate::ui::theme::{draw_bevel_rect, palette, retro_button};

/// Assistente virtual "Big" integrado ao BigOS:
/// combina a máquina de estados (`BigBrain`), a janela flutuante (`BigFloatingWidget`)
/// e a janela completa de conversa (`Big AI`).
pub struct BigAssistant {
    pub brain: BigBrain,
    widget: BigFloatingWidget,
    input: String,
}

impl Default for BigAssistant {
    fn default() -> Self {
        Self::new()
    }
}

impl BigAssistant {
    pub fn new() -> Self {
        Self {
            brain: BigBrain::new(),
            widget: BigFloatingWidget::default(),
            input: String::new(),
        }
    }

    /// Reage aos eventos do `EventBus` a cada frame.
    pub fn on_events(&mut self, events: &[KernelEvent]) {
        self.brain.on_events(events);
    }

    /// Renderiza o personagem flutuante e o balão de fala typewriter sobre o desktop.
    pub fn show_floating(
        &mut self,
        ctx: &Context,
        desktop_rect: Rect,
        kernel: &mut BigKernel,
        dt: f32,
    ) {
        self.widget
            .show(ctx, desktop_rect, &mut self.brain, kernel, dt);
    }

    /// Renderiza a janela tradicional de chat do Big (quando aberta pelo ícone/Toolchest).
    pub fn show(&mut self, ui: &mut Ui, kernel: &mut BigKernel) {
        let header_size = Vec2::new(ui.available_width(), 44.0);
        let (header_rect, _) = ui.allocate_exact_size(header_size, egui::Sense::hover());
        draw_bevel_rect(ui.painter(), header_rect, palette::TERMINAL_BG, false, true);

        ui.painter().text(
            egui::Pos2::new(header_rect.left() + 10.0, header_rect.center().y - 7.0),
            egui::Align2::LEFT_CENTER,
            format!(
                "[o_o]  BIG // {} | PACIENCIA {}%",
                self.brain.humor.label(),
                self.brain.paciencia
            ),
            egui::FontId::new(12.0, egui::FontFamily::Monospace),
            palette::ACCENT_AMBER,
        );
        ui.painter().text(
            egui::Pos2::new(header_rect.left() + 10.0, header_rect.center().y + 10.0),
            egui::Align2::LEFT_CENTER,
            "Ouvinte do EventBus — teimoso, ranzinza e sarcastico",
            egui::FontId::new(10.5, egui::FontFamily::Monospace),
            palette::TERMINAL_FG,
        );

        ui.add_space(4.0);

        ui.horizontal(|ui| {
            if retro_button(ui, "Status", Vec2::new(62.0, 20.0), false).clicked() {
                self.submit_prompt("status do sistema", kernel);
            }
            if retro_button(ui, "Terminal", Vec2::new(72.0, 20.0), false).clicked() {
                self.submit_prompt("abrir terminal", kernel);
            }
            if retro_button(ui, "Organizar", Vec2::new(78.0, 20.0), false).clicked() {
                self.submit_prompt("organizar janelas", kernel);
            }
        });

        ui.add_space(4.0);

        let avail = ui.available_size();
        let chat_h = (avail.y - 34.0).max(80.0);
        let (chat_rect, _) =
            ui.allocate_exact_size(Vec2::new(avail.x, chat_h), egui::Sense::hover());
        draw_bevel_rect(ui.painter(), chat_rect, palette::INPUT_BG, false, true);

        let inner = chat_rect.shrink(6.0);
        let mut chat_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        chat_ui.set_clip_rect(inner);

        ScrollArea::vertical()
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(&mut chat_ui, |ui| {
                for msg in &self.brain.history {
                    let prefix_color = if msg.sender == "Big" {
                        palette::TITLE_ACTIVE
                    } else {
                        palette::TEXT_MUTED
                    };
                    ui.label(
                        RichText::new(format!("[{}]", msg.sender))
                            .monospace()
                            .strong()
                            .color(prefix_color),
                    );
                    ui.label(RichText::new(&msg.text).monospace().color(palette::TEXT_DARK));
                    ui.add_space(6.0);
                }
            });

        ui.add_space(4.0);

        let mut send = false;
        ui.horizontal(|ui| {
            let input_w = (ui.available_width() - 68.0).max(80.0);
            let resp = Frame::NONE
                .fill(palette::INPUT_BG)
                .corner_radius(CornerRadius::ZERO)
                .stroke(egui::Stroke::new(1.0_f32, palette::BEVEL_SHADOW))
                .show(ui, |ui| {
                    ui.add_sized(
                        Vec2::new(input_w, 22.0),
                        TextEdit::singleline(&mut self.input)
                            .hint_text("Fale com o Big...")
                            .frame(false)
                            .font(egui::TextStyle::Monospace),
                    )
                })
                .inner;

            if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                send = true;
                resp.request_focus();
            }
            if retro_button(ui, "Enviar", Vec2::new(60.0, 22.0), false).clicked() {
                send = true;
            }
        });

        if send {
            let prompt = self.input.trim().to_string();
            self.input.clear();
            if !prompt.is_empty() {
                self.submit_prompt(&prompt, kernel);
            }
        }
    }

    fn submit_prompt(&mut self, prompt: &str, kernel: &mut BigKernel) {
        self.brain.history.push(ChatMessage {
            sender: "Voce",
            text: prompt.to_string(),
        });

        let (reply, command) = engine::respond(prompt, kernel);
        if let Some(cmd) = command {
            kernel.dispatch(cmd);
        }

        let replies = self.brain.quick_replies.clone();
        self.brain.say(self.brain.humor, reply, replies);
    }
}
