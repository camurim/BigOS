use std::time::Duration;

use egui::{
    Align2, Area, Color32, Context, CornerRadius, FontFamily, FontId, Id, Key, Order, Pos2, Rect,
    RichText, Sense, Stroke, Vec2,
};

use crate::kernel::config::SystemAppearance;
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, retro_button};

/// Região da interface destacada pelo spotlight retrô em cada passo do BigTour 97.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum TutorialTarget {
    AssistantBig,
    StartButton,
    TerminalApp,
    DesktopIcons,
    MailAndBbs,
    SystemMonitors,
    None,
}

/// Definição de um passo individual do tutorial interativo **BigTour 97**.
#[derive(Debug, Clone)]
pub struct TutorialStep {
    pub title: String,
    pub big_dialogue: String,
    pub pro_tip: String,
    pub highlight_target: TutorialTarget,
}

/// Retângulos reais da UI no frame atual para o spotlight destacar sem erro.
#[derive(Debug, Clone, Copy)]
pub struct TutorialRegions {
    pub screen_rect: Rect,
    pub desktop_rect: Rect,
    pub start_btn_rect: Rect,
    pub taskbar_right_rect: Rect,
    pub assistant_rect: Rect,
    pub desktop_icons_rect: Rect,
    pub terminal_icon_rect: Rect,
    pub mail_bbs_rect: Rect,
}

/// Resultado de um frame do `BigTour 97`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TutorialOutcome {
    Idle,
    Active,
    Finished { skipped: bool },
}

/// Controlador de estado do Tutorial Interativo **BigTour 97**.
pub struct TutorialState {
    pub active: bool,
    current_step: usize,
    steps: Vec<TutorialStep>,
    auto_start_delay: Option<f32>,
}

impl Default for TutorialState {
    fn default() -> Self {
        Self {
            active: false,
            current_step: 0,
            steps: build_bigtour_steps(),
            auto_start_delay: None,
        }
    }
}

impl TutorialState {
    /// Agenda a abertura automática do tutorial ~0.5s após o `SystemBooted`.
    pub fn schedule_auto_start(&mut self) {
        if !self.active {
            self.auto_start_delay = Some(0.5);
        }
    }

    /// Inicia (ou reinicia) o BigTour 97 imediatamente a partir do passo 1.
    pub fn start(&mut self) {
        self.active = true;
        self.current_step = 0;
        self.auto_start_delay = None;
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        dt: f32,
        regions: TutorialRegions,
        kernel: &mut BigKernel,
    ) -> TutorialOutcome {
        // Disparo automático ~0.5s pós-boot na primeira execução
        if let Some(rem) = self.auto_start_delay {
            let next = rem - dt.max(0.01);
            if next <= 0.0 {
                self.auto_start_delay = None;
                if !kernel.user_prefs.tutorial_completed {
                    self.start();
                }
            } else {
                self.auto_start_delay = Some(next);
                ctx.request_repaint_after(Duration::from_millis(60));
            }
        }

        if !self.active || self.steps.is_empty() {
            return TutorialOutcome::Idle;
        }

        // Animação leve da moldura pulsante apenas enquanto o tutorial está ativo
        ctx.request_repaint_after(Duration::from_millis(90));

        let step_idx = self.current_step.min(self.steps.len() - 1);
        let step = self.steps[step_idx].clone();
        let total_steps = self.steps.len();

        let target_rect = resolve_target_rect(step.highlight_target, &regions);

        // 1. Overlay Spotlight Retrô na camada Foreground (acima do desktop/janelas,
        //    mas ESTRITAMENTE ABAIXO do card do tutorial em Order::Tooltip!)
        let t = ctx.input(|i| i.time);
        let overlay_painter = ctx.layer_painter(egui::LayerId::new(
            Order::Foreground,
            Id::new("bigtour_spotlight_layer"),
        ));
        draw_spotlight_overlay(&overlay_painter, regions.screen_rect, target_rect, t);

        // 2. Painel flutuante do BigTour 97 posicionado para NUNCA cobrir o alvo destacado
        let card_size = Vec2::new(436.0, 262.0);
        let card_pos = pick_non_overlapping_pos(regions.desktop_rect, target_rect, card_size);
        let card_rect = Rect::from_min_size(card_pos, card_size);

        let app = active_appearance(ctx);
        let surface = SystemAppearance::color(app.surface);
        let surface_light = SystemAppearance::color(app.surface_light);
        let title_active = SystemAppearance::color(app.title_active);
        let text_dark = SystemAppearance::color(app.text_dark);
        let text_light = SystemAppearance::color(app.text_light);

        let mut outcome = TutorialOutcome::Active;

        Area::new(Id::new("bigtour_97_card"))
            .order(Order::Tooltip)
            .fixed_pos(card_pos)
            .show(ctx, |ui| {
                ui.allocate_rect(card_rect, Sense::hover());
                draw_bevel_rect(ui.painter(), card_rect, surface, true, true);

                // Barra de título retrô
                let hdr = Rect::from_min_size(
                    Pos2::new(card_rect.left() + 3.0, card_rect.top() + 3.0),
                    Vec2::new(card_size.x - 6.0, 24.0),
                );
                draw_bevel_rect(ui.painter(), hdr, title_active, true, false);
                ui.painter().text(
                    Pos2::new(hdr.left() + 8.0, hdr.center().y),
                    Align2::LEFT_CENTER,
                    format!("BigTour 97 — {}", step.title),
                    FontId::new(11.5, FontFamily::Monospace),
                    text_light,
                );

                let content_rect = Rect::from_min_max(
                    Pos2::new(card_rect.left() + 12.0, hdr.bottom() + 10.0),
                    Pos2::new(card_rect.right() - 12.0, card_rect.bottom() - 10.0),
                );

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content_rect), |ui| {
                    // Barra de progresso segmentada ("Passo X de 6")
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("Passo {} de {total_steps}", step_idx + 1))
                                .monospace()
                                .strong()
                                .size(10.5)
                                .color(text_dark),
                        );
                        ui.add_space(6.0);
                        let bar_w = ui.available_width().max(120.0);
                        let (bar_rect, _) =
                            ui.allocate_exact_size(Vec2::new(bar_w, 12.0), Sense::hover());
                        draw_bevel_rect(ui.painter(), bar_rect, Color32::BLACK, false, true);
                        let inner = bar_rect.shrink(2.0);
                        let gap = 2.0_f32;
                        let seg_w = ((inner.width() - gap * (total_steps as f32 - 1.0))
                            / total_steps as f32)
                            .max(4.0);
                        for i in 0..total_steps {
                            let sx = inner.left() + i as f32 * (seg_w + gap);
                            let sr = Rect::from_min_size(
                                Pos2::new(sx, inner.top()),
                                Vec2::new(seg_w, inner.height()),
                            );
                            let col = if i <= step_idx {
                                Color32::from_rgb(0, 224, 96)
                            } else {
                                Color32::from_rgb(24, 48, 32)
                            };
                            ui.painter().rect_filled(sr, CornerRadius::ZERO, col);
                        }
                    });

                    ui.add_space(8.0);

                    // Diálogo do Assistente Big em caixa chanfrada
                    let (dlg_rect, _) = ui.allocate_exact_size(
                        Vec2::new(content_rect.width(), 96.0),
                        Sense::hover(),
                    );
                    draw_bevel_rect(ui.painter(), dlg_rect, surface_light, false, true);
                    ui.allocate_new_ui(
                        egui::UiBuilder::new().max_rect(dlg_rect.shrink(8.0)),
                        |ui| {
                            ui.label(
                                RichText::new("Big diz:")
                                    .monospace()
                                    .strong()
                                    .size(10.5)
                                    .color(title_active),
                            );
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(&step.big_dialogue)
                                    .monospace()
                                    .size(11.0)
                                    .color(text_dark),
                            );
                        },
                    );

                    ui.add_space(6.0);

                    // Caixa de Dica Prática (Pro Tip)
                    let (tip_rect, _) = ui.allocate_exact_size(
                        Vec2::new(content_rect.width(), 44.0),
                        Sense::hover(),
                    );
                    draw_bevel_rect(
                        ui.painter(),
                        tip_rect,
                        Color32::from_rgb(16, 26, 34),
                        false,
                        true,
                    );
                    ui.allocate_new_ui(
                        egui::UiBuilder::new().max_rect(tip_rect.shrink(6.0)),
                        |ui| {
                            ui.label(
                                RichText::new(format!("DICA: {}", step.pro_tip))
                                    .monospace()
                                    .size(10.0)
                                    .color(Color32::from_rgb(120, 245, 220)),
                            );
                        },
                    );

                    ui.add_space(10.0);

                    // Botões de navegação: Pular (ESC) | Anterior | Próximo / Concluir
                    ui.horizontal(|ui| {
                        if retro_button(ui, "Pular Tutorial (ESC)", Vec2::new(154.0, 26.0), false)
                            .clicked()
                        {
                            self.active = false;
                            kernel.complete_tutorial(true);
                            outcome = TutorialOutcome::Finished { skipped: true };
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let is_last = step_idx + 1 >= total_steps;
                            let next_label = if is_last { "Concluir" } else { "Proximo >" };
                            if retro_button(ui, next_label, Vec2::new(96.0, 26.0), false).clicked()
                            {
                                if is_last {
                                    self.active = false;
                                    kernel.complete_tutorial(false);
                                    outcome = TutorialOutcome::Finished { skipped: false };
                                } else {
                                    self.current_step += 1;
                                }
                            }

                            let can_prev = step_idx > 0;
                            if ui
                                .add_enabled_ui(can_prev, |ui| {
                                    retro_button(ui, "< Anterior", Vec2::new(94.0, 26.0), false)
                                })
                                .inner
                                .clicked()
                            {
                                self.current_step = self.current_step.saturating_sub(1);
                            }
                        });
                    });
                });
            });

        // Atalho ESC para pular o tutorial a qualquer momento
        if self.active && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.active = false;
            kernel.complete_tutorial(true);
            outcome = TutorialOutcome::Finished { skipped: true };
        }

        outcome
    }
}

fn resolve_target_rect(target: TutorialTarget, r: &TutorialRegions) -> Option<Rect> {
    match target {
        TutorialTarget::AssistantBig => Some(r.assistant_rect),
        TutorialTarget::StartButton => {
            if r.start_btn_rect.width() > 1.0 {
                Some(r.start_btn_rect)
            } else {
                Some(Rect::from_min_size(
                    Pos2::new(4.0, r.screen_rect.bottom() - 32.0),
                    Vec2::new(92.0, 28.0),
                ))
            }
        }
        TutorialTarget::TerminalApp => Some(r.terminal_icon_rect),
        TutorialTarget::DesktopIcons => Some(r.desktop_icons_rect),
        TutorialTarget::MailAndBbs => Some(r.mail_bbs_rect),
        TutorialTarget::SystemMonitors => Some(r.taskbar_right_rect),
        TutorialTarget::None => None,
    }
}

fn draw_spotlight_overlay(
    painter: &egui::Painter,
    screen: Rect,
    target: Option<Rect>,
    time: f64,
) {
    let scrim = Color32::from_rgba_unmultiplied(8, 12, 18, 142);

    let Some(raw_target) = target else {
        painter.rect_filled(screen, CornerRadius::ZERO, scrim);
        return;
    };

    let hole = raw_target.expand(5.0).intersect(screen);

    // 4 faixas escurecidas em volta do recorte (sem cobrir o alvo!)
    if hole.top() > screen.top() {
        painter.rect_filled(
            Rect::from_min_max(screen.min, Pos2::new(screen.right(), hole.top())),
            CornerRadius::ZERO,
            scrim,
        );
    }
    if hole.bottom() < screen.bottom() {
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(screen.left(), hole.bottom()), screen.max),
            CornerRadius::ZERO,
            scrim,
        );
    }
    if hole.left() > screen.left() {
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(screen.left(), hole.top()),
                Pos2::new(hole.left(), hole.bottom()),
            ),
            CornerRadius::ZERO,
            scrim,
        );
    }
    if hole.right() < screen.right() {
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(hole.right(), hole.top()),
                Pos2::new(screen.right(), hole.bottom()),
            ),
            CornerRadius::ZERO,
            scrim,
        );
    }

    // Moldura tracejada pulsante em âmbar/ciano ao redor do elemento destacado
    let pulse = ((time * 3.2) as u64) % 2 == 0;
    let border_col = if pulse {
        Color32::from_rgb(255, 190, 40)
    } else {
        Color32::from_rgb(56, 240, 255)
    };
    draw_dashed_rect(painter, hole, Stroke::new(2.2_f32, border_col), 8.0, 5.0);
}

fn draw_dashed_rect(
    painter: &egui::Painter,
    rect: Rect,
    stroke: Stroke,
    dash: f32,
    gap: f32,
) {
    let step = (dash + gap).max(2.0);
    // Topo e base
    let mut x = rect.left();
    while x < rect.right() {
        let x2 = (x + dash).min(rect.right());
        painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x2, rect.top())], stroke);
        painter.line_segment(
            [Pos2::new(x, rect.bottom()), Pos2::new(x2, rect.bottom())],
            stroke,
        );
        x += step;
    }
    // Esquerda e direita
    let mut y = rect.top();
    while y < rect.bottom() {
        let y2 = (y + dash).min(rect.bottom());
        painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.left(), y2)], stroke);
        painter.line_segment(
            [Pos2::new(rect.right(), y), Pos2::new(rect.right(), y2)],
            stroke,
        );
        y += step;
    }
}

/// Escolhe uma posição para o card do tutorial dentro de `desktop_rect` sem cobrir `target`.
fn pick_non_overlapping_pos(desktop: Rect, target: Option<Rect>, card_size: Vec2) -> Pos2 {
    let margin = 18.0;
    let max_x = (desktop.right() - card_size.x - margin).max(desktop.left() + margin);
    let max_y = (desktop.bottom() - card_size.y - margin).max(desktop.top() + margin);
    let center = Pos2::new(
        (desktop.center().x - card_size.x * 0.5).clamp(desktop.left() + margin, max_x),
        (desktop.center().y - card_size.y * 0.5).clamp(desktop.top() + margin, max_y),
    );

    let Some(t) = target else {
        return center;
    };
    let padded_target = t.expand(16.0);

    let candidates = [
        Pos2::new(
            (desktop.center().x - card_size.x * 0.5).clamp(desktop.left() + margin, max_x),
            desktop.top() + margin + 24.0,
        ),
        Pos2::new(max_x - 10.0, desktop.top() + margin + 24.0),
        Pos2::new(desktop.left() + margin + 10.0, desktop.top() + margin + 24.0),
        center,
        Pos2::new(desktop.left() + margin + 10.0, max_y - 10.0),
        Pos2::new(max_x - 10.0, max_y - 10.0),
    ];

    for pos in candidates {
        let candidate_rect = Rect::from_min_size(pos, card_size);
        if !candidate_rect.intersects(padded_target) {
            return pos;
        }
    }
    center
}

fn build_bigtour_steps() -> Vec<TutorialStep> {
    vec![
        TutorialStep {
            title: "1/6 — Boas-vindas & O Assistente Big".to_string(),
            big_dialogue: "Bem-vindo ao BigOS! Eu sou o Big, o unico adulto responsavel nesta estacao de 1997. Eu observo tudo o que voce faz no sistema — e reclamo bastante quando voce faz besteira."
                .to_string(),
            pro_tip: "Clique em mim no canto inferior direito a qualquer momento para conversar ou receber respostas rapidas."
                .to_string(),
            highlight_target: TutorialTarget::AssistantBig,
        },
        TutorialStep {
            title: "2/6 — Botao Iniciar & Barra de Tarefas".to_string(),
            big_dialogue: "Aqui embaixo fica o Botao Iniciar do BigOS. E por ele que voce abre programas, muda o tema em Configuracoes, reinicia a sessao ou pede socorro em Ajuda -> Tour pelo BigOS."
                .to_string(),
            pro_tip: "Na aba Configuracoes voce encontra presets classicos (IRIX Indigo, Amiga Workbench, Terminal Fosforo) e Reset de Fabrica."
                .to_string(),
            highlight_target: TutorialTarget::StartButton,
        },
        TutorialStep {
            title: "3/6 — Terminal CLI (bigos@root:~$)".to_string(),
            big_dialogue: "Usuario de verdade nao tem medo de linha de comando! Abra o Terminal (bigsh) para explorar arquivos ocultos, inspecionar logs do kernel e destravar segredos."
                .to_string(),
            pro_tip: "Experimente digitar: help, ls -a /sys, cat LEIA-ME.txt, neofetch, tour ou elogiar-big."
                .to_string(),
            highlight_target: TutorialTarget::TerminalApp,
        },
        TutorialStep {
            title: "4/6 — Arquivos & Bloco de Notas (VFS)".to_string(),
            big_dialogue: "Todo o disco do BigOS vive em um Sistema de Arquivos Virtual (/home/usuario, /docs e o protegido /sys). Voce pode abrir pistas no Bloco de Notas, criar textos e até executar jogos .bgame ou musicas .bmusic."
                .to_string(),
            pro_tip: "Duplo clique em arquivos no Explorador abre automaticamente textos, minigames (.bgame) ou chiptunes (.bmusic)."
                .to_string(),
            highlight_target: TutorialTarget::DesktopIcons,
        },
        TutorialStep {
            title: "5/6 — Comunicacoes (BigMail & BBBS)".to_string(),
            big_dialogue: "Sua historia acontece no BigMail e na BBBS! Leia e-mails do Operador Zero, extraia anexos suspeitos e disque a 14400 bps na BBBS para baixar novos apps como o BigoBrowser 1.0 e jogos."
                .to_string(),
            pro_tip: "Quando chegar e-mail novo, um envelope piscante aparecera ao lado do relogio na barra de tarefas."
                .to_string(),
            highlight_target: TutorialTarget::MailAndBbs,
        },
        TutorialStep {
            title: "6/6 — Monitoramento & Seguranca".to_string(),
            big_dialogue: "Fique de olho nesse mini-grafico de CPU ao lado do relogio! Se a maquina comecar a engasgar ou piscar, abra o BigMonitor 97 para cacar processos suspeitos e passe o BigDefender 97."
                .to_string(),
            pro_tip: "Clique direto no mini-medidor verde/vermelho ao lado do relogio para abrir o BigMonitor 97 na hora."
                .to_string(),
            highlight_target: TutorialTarget::SystemMonitors,
        },
    ]
}
