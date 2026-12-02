use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};

use crate::kernel::config::SystemAppearance;
use crate::kernel::dev_challenges::DevChallenge;
use crate::kernel::events::KernelEvent;
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, retro_button};

const MAX_FLOW_STEPS: usize = 400;
const NODE_W: f32 = 136.0;
const NODE_H: f32 = 52.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CondOp {
    GreaterThan,
    EqualsZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowNodeKind {
    ReadInput,
    MathOp { delta: i32 },
    Condition { op: CondOp, threshold: i32 },
    SendOutput,
    LoopStart,
}

impl FlowNodeKind {
    fn title(self) -> String {
        match self {
            FlowNodeKind::ReadInput => "Ler Entrada (IN)".to_string(),
            FlowNodeKind::MathOp { delta } => {
                if delta >= 0 {
                    format!("Somar +{delta}")
                } else {
                    format!("Subtrair {delta}")
                }
            }
            FlowNodeKind::Condition {
                op: CondOp::GreaterThan,
                threshold,
            } => format!("Valor > {threshold} ?"),
            FlowNodeKind::Condition {
                op: CondOp::EqualsZero,
                ..
            } => "Valor == 0 ?".to_string(),
            FlowNodeKind::SendOutput => "Enviar Saida (OUT)".to_string(),
            FlowNodeKind::LoopStart => "Repetir / Inicio".to_string(),
        }
    }

    fn header_color(self) -> Color32 {
        match self {
            FlowNodeKind::ReadInput => Color32::from_rgb(36, 108, 168),
            FlowNodeKind::MathOp { .. } => Color32::from_rgb(122, 86, 164),
            FlowNodeKind::Condition { .. } => Color32::from_rgb(176, 114, 24),
            FlowNodeKind::SendOutput => Color32::from_rgb(32, 134, 68),
            FlowNodeKind::LoopStart => Color32::from_rgb(90, 104, 118),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FlowNode {
    pub id: u32,
    pub kind: FlowNodeKind,
    pub pos: Vec2,
    /// Próximo nó (ou saída "Sim" em blocos condicionais).
    pub next: Option<u32>,
    /// Saída "Não" em blocos condicionais.
    pub next_false: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct FlowRuntime {
    pub current_node: Option<u32>,
    pub packet_value: i32,
    pub input_queue: Vec<i32>,
    pub input_cursor: usize,
    pub output: Vec<i32>,
    pub steps: usize,
    pub halted: bool,
    pub error: Option<String>,
}

impl FlowRuntime {
    pub fn start(nodes: &[FlowNode], input_stream: Vec<i32>) -> Self {
        let start_id = nodes
            .iter()
            .find(|n| matches!(n.kind, FlowNodeKind::ReadInput))
            .or_else(|| nodes.first())
            .map(|n| n.id);
        Self {
            current_node: start_id,
            packet_value: 0,
            input_queue: input_stream,
            input_cursor: 0,
            output: Vec::new(),
            steps: 0,
            halted: start_id.is_none(),
            error: None,
        }
    }

    /// Executa 1 passo no fluxograma. Retorna `true` se ainda está em execução.
    pub fn step(&mut self, nodes: &[FlowNode]) -> bool {
        if self.halted || self.error.is_some() {
            return false;
        }
        if self.steps >= MAX_FLOW_STEPS {
            self.error = Some(
                "TIMEOUT DE CICLO: Loop infinito detectado no fluxograma BigFlow 97!".to_string(),
            );
            self.halted = true;
            return false;
        }
        let Some(curr_id) = self.current_node else {
            self.halted = true;
            return false;
        };
        let Some(node) = nodes.iter().find(|n| n.id == curr_id) else {
            self.halted = true;
            return false;
        };

        self.steps += 1;
        match node.kind {
            FlowNodeKind::ReadInput => {
                if self.input_cursor < self.input_queue.len() {
                    self.packet_value = self.input_queue[self.input_cursor];
                    self.input_cursor += 1;
                    self.current_node = node.next;
                } else {
                    self.halted = true;
                    self.current_node = None;
                }
            }
            FlowNodeKind::MathOp { delta } => {
                self.packet_value = self.packet_value.saturating_add(delta);
                self.current_node = node.next;
            }
            FlowNodeKind::Condition { op, threshold } => {
                let cond = match op {
                    CondOp::GreaterThan => self.packet_value > threshold,
                    CondOp::EqualsZero => self.packet_value == 0,
                };
                self.current_node = if cond { node.next } else { node.next_false };
            }
            FlowNodeKind::SendOutput => {
                self.output.push(self.packet_value);
                self.current_node = node.next;
            }
            FlowNodeKind::LoopStart => {
                let first_id = nodes
                    .iter()
                    .find(|n| matches!(n.kind, FlowNodeKind::ReadInput))
                    .or_else(|| nodes.first())
                    .map(|n| n.id);
                self.current_node = node.next.or(first_id);
            }
        }

        if self.current_node.is_none() {
            self.halted = true;
        }
        !self.halted
    }

    pub fn run_all(&mut self, nodes: &[FlowNode]) {
        while self.step(nodes) {}
    }
}

/// Estado da aba **BigFlow 97** (programação visual por fluxograma).
pub struct DevFlowState {
    nodes: Vec<FlowNode>,
    next_id: u32,
    selected_node: Option<u32>,
    /// `(source_node_id, is_false_branch)` quando o usuário está conectando uma porta.
    connecting_from: Option<(u32, bool)>,
    runtime: Option<FlowRuntime>,
    status_line: String,
    is_error: bool,
    solved_banner: Option<(usize, usize)>,
}

impl Default for DevFlowState {
    fn default() -> Self {
        let mut s = Self {
            nodes: Vec::new(),
            next_id: 1,
            selected_node: None,
            connecting_from: None,
            runtime: None,
            status_line:
                "Conecte as portas [Sim]/[Nao] ou arraste blocos. Clique em '> Rodar' para testar."
                    .to_string(),
            is_error: false,
            solved_banner: None,
        };
        s.load_starter_graph();
        s
    }
}

impl DevFlowState {
    pub fn load_starter_graph(&mut self) {
        self.nodes = vec![
            FlowNode {
                id: 1,
                kind: FlowNodeKind::ReadInput,
                pos: Vec2::new(24.0, 26.0),
                next: Some(2),
                next_false: None,
            },
            FlowNode {
                id: 2,
                kind: FlowNodeKind::Condition {
                    op: CondOp::GreaterThan,
                    threshold: 10,
                },
                pos: Vec2::new(200.0, 26.0),
                next: Some(3),
                next_false: None, // Jogador conecta [Nao] -> [Repetir]
            },
            FlowNode {
                id: 3,
                kind: FlowNodeKind::SendOutput,
                pos: Vec2::new(36.0, 146.0),
                next: Some(4),
                next_false: None,
            },
            FlowNode {
                id: 4,
                kind: FlowNodeKind::LoopStart,
                pos: Vec2::new(224.0, 146.0),
                next: None,
                next_false: None,
            },
        ];
        self.next_id = 5;
        self.selected_node = Some(2);
        self.connecting_from = None;
        self.runtime = None;
        self.is_error = false;
        self.solved_banner = None;
    }

    pub fn show(&mut self, ui: &mut Ui, challenge: &DevChallenge, kernel: &mut BigKernel) {
        let app = active_appearance(ui.ctx());
        let surface = SystemAppearance::color(app.surface);
        let surface_light = SystemAppearance::color(app.surface_light);
        let title_active = SystemAppearance::color(app.title_active);
        let text_dark = SystemAppearance::color(app.text_dark);

        let total_w = ui.available_width().max(640.0);
        let main_h = (ui.available_height() - 32.0).max(300.0);
        let left_w = 236.0;
        let canvas_w = (total_w - left_w - 10.0).max(360.0);

        ui.horizontal_top(|ui| {
            // === PAINEL ESQUERDO: Briefing + I/O + Controles ===
            ui.vertical(|ui| {
                ui.set_width(left_w);
                ui.set_height(main_h);

                ui.label(
                    RichText::new(&challenge.title)
                        .monospace()
                        .strong()
                        .size(10.5)
                        .color(text_dark),
                );
                let (br_rect, _) =
                    ui.allocate_exact_size(Vec2::new(left_w, 108.0), Sense::hover());
                draw_bevel_rect(ui.painter(), br_rect, surface_light, false, true);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(br_rect.shrink(5.0)), |ui| {
                    ScrollArea::vertical()
                        .id_salt("bigflow_brief_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(&challenge.briefing)
                                    .monospace()
                                    .size(9.5)
                                    .color(text_dark),
                            );
                            ui.add_space(3.0);
                            ui.label(
                                RichText::new(format!("Dica: {}", challenge.manual_hint))
                                    .monospace()
                                    .size(9.0)
                                    .color(title_active),
                            );
                        });
                });

                ui.add_space(5.0);
                // Botões de execução visual
                ui.horizontal(|ui| {
                    if retro_button(ui, "> Rodar", Vec2::new(76.0, 26.0), false).clicked() {
                        let mut rt = FlowRuntime::start(&self.nodes, challenge.input_stream.clone());
                        rt.run_all(&self.nodes);
                        self.runtime = Some(rt);
                        self.evaluate_runtime(challenge, kernel);
                    }
                    if retro_button(ui, ">> Passo", Vec2::new(76.0, 26.0), false).clicked() {
                        if self.runtime.as_ref().is_none_or(|r| r.halted) {
                            self.runtime = Some(FlowRuntime::start(
                                &self.nodes,
                                challenge.input_stream.clone(),
                            ));
                        }
                        if let Some(rt) = self.runtime.as_mut() {
                            let still_running = rt.step(&self.nodes);
                            if still_running {
                                self.is_error = false;
                                self.status_line = format!(
                                    "Passo {} | Pacote atual: {} | Saida: {:?}",
                                    rt.steps, rt.packet_value, rt.output
                                );
                            } else {
                                self.evaluate_runtime(challenge, kernel);
                            }
                        }
                    }
                    if retro_button(ui, "Reset", Vec2::new(72.0, 26.0), false).clicked() {
                        self.runtime = None;
                        self.connecting_from = None;
                        self.is_error = false;
                        self.solved_banner = None;
                        self.status_line = "Execucao reiniciada.".to_string();
                    }
                });

                ui.add_space(5.0);
                let io_h = (main_h - 166.0).max(110.0);
                let (io_rect, _) = ui.allocate_exact_size(Vec2::new(left_w, io_h), Sense::hover());
                draw_bevel_rect(
                    ui.painter(),
                    io_rect,
                    Color32::from_rgb(10, 14, 12),
                    false,
                    true,
                );
                let actual_out = self
                    .runtime
                    .as_ref()
                    .map(|r| r.output.as_slice())
                    .unwrap_or(&[]);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(io_rect.shrink(5.0)), |ui| {
                    ui.label(
                        RichText::new(" # |  IN  | ESP. | OUT")
                            .monospace()
                            .strong()
                            .size(9.5)
                            .color(Color32::from_rgb(160, 230, 175)),
                    );
                    ScrollArea::vertical()
                        .id_salt("bigflow_io_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let rows = challenge
                                .input_stream
                                .len()
                                .max(challenge.expected_output.len())
                                .max(actual_out.len());
                            for i in 0..rows {
                                let in_s = challenge
                                    .input_stream
                                    .get(i)
                                    .map(|v| format!("{v:>4}"))
                                    .unwrap_or_else(|| "   -".to_string());
                                let exp_s = challenge
                                    .expected_output
                                    .get(i)
                                    .map(|v| format!("{v:>4}"))
                                    .unwrap_or_else(|| "   -".to_string());
                                let out_opt = actual_out.get(i).copied();
                                let out_s = out_opt
                                    .map(|v| format!("{v:>4}"))
                                    .unwrap_or_else(|| "   .".to_string());
                                let out_col = match (out_opt, challenge.expected_output.get(i)) {
                                    (Some(a), Some(&e)) if a == e => {
                                        Color32::from_rgb(60, 255, 110)
                                    }
                                    (Some(_), _) => Color32::from_rgb(255, 84, 72),
                                    (None, _) => Color32::from_rgb(130, 150, 135),
                                };
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{i:02} | {in_s} | {exp_s} |"))
                                            .monospace()
                                            .size(9.5)
                                            .color(Color32::from_rgb(190, 220, 195)),
                                    );
                                    ui.label(
                                        RichText::new(out_s)
                                            .monospace()
                                            .strong()
                                            .size(9.5)
                                            .color(out_col),
                                    );
                                });
                            }
                        });
                });
            });

            ui.add_space(6.0);

            // === PAINEL DIREITO: Paleta + Grade Visual BigFlow 97 ===
            ui.vertical(|ui| {
                ui.set_width(canvas_w);
                ui.set_height(main_h);

                // Paleta de blocos adicionáveis
                ui.horizontal_wrapped(|ui| {
                    if retro_button(ui, "+ Ler IN", Vec2::new(72.0, 22.0), false).clicked() {
                        self.add_node(FlowNodeKind::ReadInput);
                    }
                    if retro_button(ui, "+ Somar", Vec2::new(72.0, 22.0), false).clicked() {
                        self.add_node(FlowNodeKind::MathOp { delta: 5 });
                    }
                    if retro_button(ui, "+ Condicao", Vec2::new(82.0, 22.0), false).clicked() {
                        self.add_node(FlowNodeKind::Condition {
                            op: CondOp::GreaterThan,
                            threshold: 10,
                        });
                    }
                    if retro_button(ui, "+ OUT", Vec2::new(62.0, 22.0), false).clicked() {
                        self.add_node(FlowNodeKind::SendOutput);
                    }
                    if retro_button(ui, "+ Repetir", Vec2::new(76.0, 22.0), false).clicked() {
                        self.add_node(FlowNodeKind::LoopStart);
                    }
                    if retro_button(ui, "Modelo", Vec2::new(62.0, 22.0), false).clicked() {
                        self.load_starter_graph();
                    }
                });

                // Inspetor rápido do nó selecionado
                if let Some(sel_id) = self.selected_node {
                    if let Some(idx) = self.nodes.iter().position(|n| n.id == sel_id) {
                        ui.horizontal(|ui| {
                            let kind = self.nodes[idx].kind;
                            ui.label(
                                RichText::new(format!("No #{sel_id}: {}", kind.title()))
                                    .monospace()
                                    .size(10.0)
                                    .color(text_dark),
                            );
                            match &mut self.nodes[idx].kind {
                                FlowNodeKind::MathOp { delta } => {
                                    if retro_button(ui, "-5", Vec2::new(28.0, 18.0), false)
                                        .clicked()
                                    {
                                        *delta -= 5;
                                    }
                                    if retro_button(ui, "-1", Vec2::new(28.0, 18.0), false)
                                        .clicked()
                                    {
                                        *delta -= 1;
                                    }
                                    if retro_button(ui, "+1", Vec2::new(28.0, 18.0), false)
                                        .clicked()
                                    {
                                        *delta += 1;
                                    }
                                    if retro_button(ui, "+5", Vec2::new(28.0, 18.0), false)
                                        .clicked()
                                    {
                                        *delta += 5;
                                    }
                                }
                                FlowNodeKind::Condition { op, threshold } => {
                                    if retro_button(
                                        ui,
                                        if *op == CondOp::GreaterThan {
                                            "Modo: >X"
                                        } else {
                                            "Modo: ==0"
                                        },
                                        Vec2::new(76.0, 18.0),
                                        false,
                                    )
                                    .clicked()
                                    {
                                        *op = if *op == CondOp::GreaterThan {
                                            CondOp::EqualsZero
                                        } else {
                                            CondOp::GreaterThan
                                        };
                                    }
                                    if *op == CondOp::GreaterThan {
                                        if retro_button(ui, "-5", Vec2::new(28.0, 18.0), false)
                                            .clicked()
                                        {
                                            *threshold -= 5;
                                        }
                                        if retro_button(ui, "+5", Vec2::new(28.0, 18.0), false)
                                            .clicked()
                                        {
                                            *threshold += 5;
                                        }
                                    }
                                }
                                _ => {}
                            }
                            if self.nodes.len() > 1
                                && retro_button(ui, "Excluir", Vec2::new(62.0, 18.0), false)
                                    .clicked()
                            {
                                self.remove_node(sel_id);
                            }
                        });
                    }
                }

                // Canvas interativo com grade retrô
                let canvas_h = (main_h - 54.0).max(220.0);
                let (canvas_rect, canvas_resp) =
                    ui.allocate_exact_size(Vec2::new(canvas_w, canvas_h), Sense::click());
                let painter = ui.painter_at(canvas_rect);
                draw_bevel_rect(&painter, canvas_rect, Color32::from_rgb(16, 24, 28), false, true);

                // Grade pontilhada/linhas suaves
                let grid_stroke = Stroke::new(1.0_f32, Color32::from_rgb(26, 40, 46));
                let mut gx = canvas_rect.left() + 24.0;
                while gx < canvas_rect.right() {
                    painter.line_segment(
                        [Pos2::new(gx, canvas_rect.top()), Pos2::new(gx, canvas_rect.bottom())],
                        grid_stroke,
                    );
                    gx += 24.0;
                }
                let mut gy = canvas_rect.top() + 24.0;
                while gy < canvas_rect.bottom() {
                    painter.line_segment(
                        [Pos2::new(canvas_rect.left(), gy), Pos2::new(canvas_rect.right(), gy)],
                        grid_stroke,
                    );
                    gy += 24.0;
                }

                // Desenha conexões ortogonais entre os nós
                for node in &self.nodes {
                    let from_rect = Rect::from_min_size(
                        canvas_rect.min + node.pos,
                        Vec2::new(NODE_W, NODE_H),
                    );
                    let is_cond = matches!(node.kind, FlowNodeKind::Condition { .. });
                    if let Some(target_id) = node.next {
                        if let Some(target) = self.nodes.iter().find(|n| n.id == target_id) {
                            let start = if is_cond {
                                Pos2::new(from_rect.left() + NODE_W * 0.28, from_rect.bottom())
                            } else {
                                Pos2::new(from_rect.center().x, from_rect.bottom())
                            };
                            let end = Pos2::new(
                                canvas_rect.min.x + target.pos.x + NODE_W * 0.5,
                                canvas_rect.min.y + target.pos.y,
                            );
                            let col = if is_cond {
                                Color32::from_rgb(70, 235, 110)
                            } else {
                                Color32::from_rgb(140, 210, 255)
                            };
                            draw_orthogonal_wire(&painter, start, end, col);
                        }
                    }
                    if let Some(target_id) = node.next_false {
                        if let Some(target) = self.nodes.iter().find(|n| n.id == target_id) {
                            let start =
                                Pos2::new(from_rect.left() + NODE_W * 0.72, from_rect.bottom());
                            let end = Pos2::new(
                                canvas_rect.min.x + target.pos.x + NODE_W * 0.5,
                                canvas_rect.min.y + target.pos.y,
                            );
                            draw_orthogonal_wire(
                                &painter,
                                start,
                                end,
                                Color32::from_rgb(245, 130, 64),
                            );
                        }
                    }
                }

                // Linha guia enquanto o usuário está conectando uma porta
                if let Some((src_id, is_false)) = self.connecting_from {
                    if let Some(src) = self.nodes.iter().find(|n| n.id == src_id) {
                        let start = Pos2::new(
                            canvas_rect.min.x
                                + src.pos.x
                                + if is_false {
                                    NODE_W * 0.72
                                } else {
                                    NODE_W * 0.35
                                },
                            canvas_rect.min.y + src.pos.y + NODE_H,
                        );
                        if let Some(mouse) = ui.ctx().pointer_hover_pos() {
                            draw_orthogonal_wire(
                                &painter,
                                start,
                                mouse,
                                Color32::from_rgb(255, 240, 90),
                            );
                        }
                    }
                }

                // Interação e desenho dos blocos
                let active_node_id = self.runtime.as_ref().and_then(|r| r.current_node);
                let active_packet = self.runtime.as_ref().map(|r| r.packet_value);
                let mut connect_finish: Option<(u32, bool, u32)> = None;
                let mut start_connect: Option<(u32, bool)> = None;

                for idx in 0..self.nodes.len() {
                    let node_id = self.nodes[idx].id;
                    let kind = self.nodes[idx].kind;
                    let node_rect = Rect::from_min_size(
                        canvas_rect.min + self.nodes[idx].pos,
                        Vec2::new(NODE_W, NODE_H),
                    );

                    let is_active = active_node_id == Some(node_id);
                    let is_selected = self.selected_node == Some(node_id);

                    // Corpo do bloco
                    let body_resp = ui.interact(
                        node_rect,
                        ui.id().with(("bigflow_node", node_id)),
                        Sense::click_and_drag(),
                    );
                    if body_resp.dragged() {
                        let delta = body_resp.drag_delta();
                        self.nodes[idx].pos.x = (self.nodes[idx].pos.x + delta.x)
                            .clamp(6.0, (canvas_w - NODE_W - 6.0).max(6.0));
                        self.nodes[idx].pos.y = (self.nodes[idx].pos.y + delta.y)
                            .clamp(6.0, (canvas_h - NODE_H - 18.0).max(6.0));
                    }
                    if body_resp.clicked() {
                        if let Some((src_id, is_false)) = self.connecting_from {
                            if src_id != node_id {
                                connect_finish = Some((src_id, is_false, node_id));
                            }
                            self.connecting_from = None;
                        } else {
                            self.selected_node = Some(node_id);
                        }
                    }

                    draw_bevel_rect(&painter, node_rect, surface, true, true);
                    let hdr_rect = Rect::from_min_size(
                        Pos2::new(node_rect.left() + 2.0, node_rect.top() + 2.0),
                        Vec2::new(NODE_W - 4.0, 17.0),
                    );
                    painter.rect_filled(hdr_rect, CornerRadius::ZERO, kind.header_color());
                    painter.text(
                        Pos2::new(hdr_rect.left() + 4.0, hdr_rect.center().y),
                        Align2::LEFT_CENTER,
                        format!("#{node_id}"),
                        FontId::new(9.5, FontFamily::Monospace),
                        Color32::WHITE,
                    );
                    painter.text(
                        Pos2::new(node_rect.center().x, node_rect.top() + 30.0),
                        Align2::CENTER_CENTER,
                        kind.title(),
                        FontId::new(10.0, FontFamily::Monospace),
                        text_dark,
                    );

                    // Destaque visual quando o bloco está ativo ou selecionado
                    if is_active {
                        painter.rect_stroke(
                            node_rect.expand(2.0),
                            CornerRadius::ZERO,
                            Stroke::new(2.0_f32, Color32::from_rgb(80, 255, 110)),
                            StrokeKind::Outside,
                        );
                        if let Some(pkt) = active_packet {
                            let badge = Rect::from_min_size(
                                Pos2::new(node_rect.right() - 62.0, node_rect.top() - 16.0),
                                Vec2::new(62.0, 15.0),
                            );
                            painter.rect_filled(
                                badge,
                                CornerRadius::ZERO,
                                Color32::from_rgb(20, 130, 50),
                            );
                            painter.text(
                                badge.center(),
                                Align2::CENTER_CENTER,
                                format!("PKT:{pkt}"),
                                FontId::new(9.0, FontFamily::Monospace),
                                Color32::WHITE,
                            );
                        }
                    } else if is_selected {
                        painter.rect_stroke(
                            node_rect.expand(1.0),
                            CornerRadius::ZERO,
                            Stroke::new(1.5_f32, Color32::from_rgb(240, 210, 70)),
                            StrokeKind::Outside,
                        );
                    }

                    // Portas clicáveis na base do bloco
                    match kind {
                        FlowNodeKind::Condition { .. } => {
                            let yes_rect = Rect::from_min_size(
                                Pos2::new(node_rect.left() + 8.0, node_rect.bottom() - 14.0),
                                Vec2::new(46.0, 13.0),
                            );
                            let no_rect = Rect::from_min_size(
                                Pos2::new(node_rect.right() - 54.0, node_rect.bottom() - 14.0),
                                Vec2::new(46.0, 13.0),
                            );
                            painter.rect_filled(
                                yes_rect,
                                CornerRadius::ZERO,
                                Color32::from_rgb(28, 138, 60),
                            );
                            painter.text(
                                yes_rect.center(),
                                Align2::CENTER_CENTER,
                                "Sim",
                                FontId::new(9.0, FontFamily::Monospace),
                                Color32::WHITE,
                            );
                            if ui
                                .interact(
                                    yes_rect,
                                    ui.id().with(("bigflow_yes", node_id)),
                                    Sense::click(),
                                )
                                .clicked()
                            {
                                start_connect = Some((node_id, false));
                            }

                            painter.rect_filled(
                                no_rect,
                                CornerRadius::ZERO,
                                Color32::from_rgb(176, 68, 32),
                            );
                            painter.text(
                                no_rect.center(),
                                Align2::CENTER_CENTER,
                                "Nao",
                                FontId::new(9.0, FontFamily::Monospace),
                                Color32::WHITE,
                            );
                            if ui
                                .interact(
                                    no_rect,
                                    ui.id().with(("bigflow_no", node_id)),
                                    Sense::click(),
                                )
                                .clicked()
                            {
                                start_connect = Some((node_id, true));
                            }
                        }
                        FlowNodeKind::LoopStart => {}
                        _ => {
                            let next_rect = Rect::from_min_size(
                                Pos2::new(node_rect.center().x - 24.0, node_rect.bottom() - 14.0),
                                Vec2::new(48.0, 13.0),
                            );
                            painter.rect_filled(
                                next_rect,
                                CornerRadius::ZERO,
                                Color32::from_rgb(42, 102, 160),
                            );
                            painter.text(
                                next_rect.center(),
                                Align2::CENTER_CENTER,
                                "Prox",
                                FontId::new(9.0, FontFamily::Monospace),
                                Color32::WHITE,
                            );
                            if ui
                                .interact(
                                    next_rect,
                                    ui.id().with(("bigflow_next", node_id)),
                                    Sense::click(),
                                )
                                .clicked()
                            {
                                start_connect = Some((node_id, false));
                            }
                        }
                    }
                }

                if let Some((src_id, is_false, dst_id)) = connect_finish {
                    if let Some(src) = self.nodes.iter_mut().find(|n| n.id == src_id) {
                        if is_false {
                            src.next_false = Some(dst_id);
                        } else {
                            src.next = Some(dst_id);
                        }
                        self.status_line = format!(
                            "Conectado: No #{src_id} ({}) -> No #{dst_id}.",
                            if is_false { "Nao" } else { "Sim/Prox" }
                        );
                        self.runtime = None;
                    }
                } else if let Some((src_id, is_false)) = start_connect {
                    self.connecting_from = Some((src_id, is_false));
                    self.status_line = format!(
                        "Clique no bloco de destino para conectar a saida {} do No #{src_id}.",
                        if is_false { "[Nao]" } else { "[Sim/Prox]" }
                    );
                } else if canvas_resp.clicked() && self.connecting_from.is_some() {
                    self.connecting_from = None;
                }
            });
        });

        ui.add_space(4.0);
        // Barra de status inferior
        let (st_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 24.0), Sense::hover());
        let (bg, fg) = if self.solved_banner.is_some() {
            (Color32::from_rgb(24, 128, 54), Color32::WHITE)
        } else if self.is_error {
            (Color32::from_rgb(164, 34, 34), Color32::from_rgb(255, 240, 180))
        } else {
            (surface, text_dark)
        };
        draw_bevel_rect(ui.painter(), st_rect, bg, false, true);
        ui.painter().text(
            Pos2::new(st_rect.left() + 8.0, st_rect.center().y),
            Align2::LEFT_CENTER,
            &self.status_line,
            FontId::new(10.0, FontFamily::Monospace),
            fg,
        );
    }

    fn add_node(&mut self, kind: FlowNodeKind) {
        let id = self.next_id;
        self.next_id += 1;
        let offset = ((id as f32) * 18.0) % 140.0;
        self.nodes.push(FlowNode {
            id,
            kind,
            pos: Vec2::new(40.0 + offset, 60.0 + offset * 0.6),
            next: None,
            next_false: None,
        });
        self.selected_node = Some(id);
        self.runtime = None;
    }

    fn remove_node(&mut self, id: u32) {
        self.nodes.retain(|n| n.id != id);
        for n in &mut self.nodes {
            if n.next == Some(id) {
                n.next = None;
            }
            if n.next_false == Some(id) {
                n.next_false = None;
            }
        }
        self.selected_node = self.nodes.first().map(|n| n.id);
        self.runtime = None;
    }

    fn evaluate_runtime(&mut self, challenge: &DevChallenge, kernel: &mut BigKernel) {
        let Some(rt) = self.runtime.as_ref() else {
            return;
        };
        if let Some(err) = &rt.error {
            self.is_error = true;
            self.solved_banner = None;
            self.status_line = err.clone();
            kernel.emit(KernelEvent::DevChallengeFailed {
                challenge_id: challenge.id.clone(),
                reason: err.clone(),
            });
            return;
        }
        if rt.output == challenge.expected_output {
            let blocks = self.nodes.len();
            let steps = rt.steps;
            self.is_error = false;
            self.solved_banner = Some((blocks, steps));
            self.status_line = format!(
                "SUCESSO! Fluxograma validado ({blocks} blocos, {steps} passos) — salvo em /sys/dev_progress.json!"
            );
            kernel.solve_dev_challenge(&challenge.id, blocks, steps, "BigFlow97");
        } else {
            let reason = format!(
                "Saida divergente: esperado {:?}, obtido {:?}.",
                challenge.expected_output, rt.output
            );
            self.is_error = true;
            self.solved_banner = None;
            self.status_line = reason.clone();
            kernel.emit(KernelEvent::DevChallengeFailed {
                challenge_id: challenge.id.clone(),
                reason,
            });
        }
    }
}

fn draw_orthogonal_wire(painter: &egui::Painter, start: Pos2, end: Pos2, color: Color32) {
    let stroke = Stroke::new(1.8_f32, color);
    let mid_y = (start.y + end.y) * 0.5;
    let p1 = Pos2::new(start.x, mid_y);
    let p2 = Pos2::new(end.x, mid_y);
    painter.line_segment([start, p1], stroke);
    painter.line_segment([p1, p2], stroke);
    painter.line_segment([p2, end], stroke);
    // Pequena seta na ponta de destino
    painter.rect_filled(
        Rect::from_center_size(end, Vec2::new(6.0, 6.0)),
        CornerRadius::ZERO,
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernel::dev_challenges::DevChallengesRegistry;

    #[test]
    fn flow_runtime_solves_flow_01_filtro_spam() {
        let reg = DevChallengesRegistry::default_seeded();
        let ch = reg.get("flow_01_filtro_spam").unwrap();

        let nodes = vec![
            FlowNode {
                id: 1,
                kind: FlowNodeKind::ReadInput,
                pos: Vec2::ZERO,
                next: Some(2),
                next_false: None,
            },
            FlowNode {
                id: 2,
                kind: FlowNodeKind::Condition {
                    op: CondOp::GreaterThan,
                    threshold: 10,
                },
                pos: Vec2::ZERO,
                next: Some(3),
                next_false: Some(4),
            },
            FlowNode {
                id: 3,
                kind: FlowNodeKind::SendOutput,
                pos: Vec2::ZERO,
                next: Some(4),
                next_false: None,
            },
            FlowNode {
                id: 4,
                kind: FlowNodeKind::LoopStart,
                pos: Vec2::ZERO,
                next: None,
                next_false: None,
            },
        ];

        let mut rt = FlowRuntime::start(&nodes, ch.input_stream.clone());
        rt.run_all(&nodes);
        assert!(rt.error.is_none());
        assert_eq!(rt.output, ch.expected_output);
    }
}
