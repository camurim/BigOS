use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, TextEdit, Ui, Vec2,
};

use crate::kernel::antivirus::{ThreatDefinition, ThreatSeverity};
use crate::kernel::config::SystemAppearance;
use crate::kernel::events::KernelEvent;
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, palette, retro_button};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AvTab {
    Scanner,
    Quarantine,
}

#[derive(Debug, Clone)]
struct DetectedThreat {
    file_path: String,
    threat: ThreatDefinition,
}

/// Aplicativo nativo de antivírus retrô **BigDefender 97** (Norton AntiVirus / McAfee 90s).
pub struct AntivirusState {
    tab: AvTab,
    custom_target: String,
    scanning: bool,
    scan_queue: Vec<String>,
    scan_index: usize,
    scan_step_accum: f32,
    current_file: String,
    has_scanned_once: bool,
    detected: Vec<DetectedThreat>,
    inspected_quarantine_path: Option<String>,
    status_message: String,
}

impl Default for AntivirusState {
    fn default() -> Self {
        Self {
            tab: AvTab::Scanner,
            custom_target: "/home/usuario/downloads".to_string(),
            scanning: false,
            scan_queue: Vec::new(),
            scan_index: 0,
            scan_step_accum: 0.0,
            current_file: String::new(),
            has_scanned_once: false,
            detected: Vec::new(),
            inspected_quarantine_path: None,
            status_message: "Execute uma varredura para verificar a integridade do VFS.".to_string(),
        }
    }
}

impl AntivirusState {
    fn start_scan(&mut self, root_dir: &str, scan_type: &str, kernel: &mut BigKernel) {
        self.scan_queue = kernel.vfs.collect_file_paths(root_dir);
        self.scan_index = 0;
        self.scan_step_accum = 0.0;
        self.detected.clear();
        self.current_file.clear();
        self.has_scanned_once = true;

        kernel.emit(KernelEvent::AntivirusScanStarted {
            scan_type: scan_type.to_string(),
        });

        if self.scan_queue.is_empty() {
            self.scanning = false;
            self.status_message = format!("Nenhum arquivo encontrado em '{root_dir}'.");
        } else {
            self.scanning = true;
            self.status_message = format!(
                "Varrendo {} arquivo(s) em '{root_dir}'...",
                self.scan_queue.len()
            );
        }
    }

    fn advance_scan(&mut self, dt: f32, kernel: &mut BigKernel) {
        if !self.scanning {
            return;
        }
        self.scan_step_accum += dt;
        // ~12 arquivos por segundo para dar sensação clássica de varredura retrô
        while self.scan_step_accum >= 0.08 && self.scan_index < self.scan_queue.len() {
            self.scan_step_accum -= 0.08;
            let path = self.scan_queue[self.scan_index].clone();
            self.current_file = path.clone();

            let found_threat = kernel
                .vfs
                .read_file(&path)
                .ok()
                .and_then(|content| kernel.antivirus.scan_content(&content).cloned());

            if let Some(def) = found_threat {
                kernel.emit(KernelEvent::ThreatDetected {
                    vfs_path: path.clone(),
                    threat_id: def.threat_id.clone(),
                    threat_name: def.threat_name.clone(),
                });
                self.detected.push(DetectedThreat {
                    file_path: path,
                    threat: def,
                });
            }
            self.scan_index += 1;
        }

        if self.scan_index >= self.scan_queue.len() {
            self.scanning = false;
            kernel.emit(KernelEvent::AntivirusScanFinished);
            if self.detected.is_empty() {
                self.status_message = format!(
                    "Varredura concluida ({} arquivos): nenhuma ameaca encontrada!",
                    self.scan_queue.len()
                );
            } else {
                self.status_message = format!(
                    "ALERTA: {} ameaca(s) detectada(s) em {} arquivos!",
                    self.detected.len(),
                    self.scan_queue.len()
                );
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, kernel: &mut BigKernel) {
        if self.scanning {
            let dt = ui.input(|i| i.stable_dt.clamp(0.016, 0.1));
            self.advance_scan(dt, kernel);
            ui.ctx().request_repaint();
        }

        let app = active_appearance(ui.ctx());
        let surface = SystemAppearance::color(app.surface);
        let surface_light = SystemAppearance::color(app.surface_light);
        let input_bg = SystemAppearance::color(app.input_bg);
        let title_active = SystemAppearance::color(app.title_active);
        let text_dark = SystemAppearance::color(app.text_dark);
        let text_muted = SystemAppearance::color(app.text_muted);

        // 1. Cabeçalho de Status (Escudo/Semáforo + versão das definições + Atualizar Vacinas)
        let header_size = Vec2::new(ui.available_width(), 56.0);
        let (header_rect, _) = ui.allocate_exact_size(header_size, Sense::hover());
        draw_bevel_rect(ui.painter(), header_rect, surface_light, false, true);

        let (shield_color, status_title) = if !self.detected.is_empty() {
            (Color32::from_rgb(206, 42, 38), "AMEACA DETECTADA!")
        } else if !self.has_scanned_once || kernel.antivirus.version.contains("v1.04") {
            (palette::ACCENT_AMBER, "ATENCAO / VACINAS 1997")
        } else {
            (Color32::from_rgb(38, 152, 68), "SISTEMA PROTEGIDO")
        };

        let shield_rect = Rect::from_min_size(
            Pos2::new(header_rect.left() + 10.0, header_rect.top() + 8.0),
            Vec2::new(38.0, 40.0),
        );
        draw_shield_badge(ui.painter(), shield_rect, shield_color);

        ui.painter().text(
            Pos2::new(shield_rect.right() + 12.0, header_rect.top() + 17.0),
            Align2::LEFT_CENTER,
            format!("BigDefender 97 — {status_title}"),
            FontId::new(13.0, FontFamily::Monospace),
            if !self.detected.is_empty() {
                Color32::from_rgb(186, 32, 28)
            } else {
                title_active
            },
        );
        ui.painter().text(
            Pos2::new(shield_rect.right() + 12.0, header_rect.top() + 38.0),
            Align2::LEFT_CENTER,
            format!(
                "{} ({} assinaturas)",
                kernel.antivirus.version,
                kernel.antivirus.definitions.len()
            ),
            FontId::new(11.0, FontFamily::Monospace),
            text_muted,
        );

        let btn_rect = Rect::from_min_size(
            Pos2::new(header_rect.right() - 144.0, header_rect.center().y - 12.0),
            Vec2::new(134.0, 24.0),
        );
        let mut btn_ui = ui.new_child(egui::UiBuilder::new().max_rect(btn_rect));
        if retro_button(&mut btn_ui, "Atualizar Vacinas", Vec2::new(132.0, 24.0), false).clicked() {
            match kernel.update_av_definitions_from_downloads() {
                Ok((added, ver)) => {
                    self.status_message =
                        format!("Vacinas atualizadas (+{added} novas): {ver}");
                }
                Err(msg) => {
                    self.status_message = msg;
                }
            }
        }

        ui.add_space(5.0);

        // 2. Abas retrô: Varredura & Ameaças | Quarentena
        let q_count = kernel.antivirus.quarantine.len();
        ui.horizontal(|ui| {
            if retro_button(
                ui,
                "Varredura & Ameacas",
                Vec2::new(158.0, 22.0),
                self.tab == AvTab::Scanner,
            )
            .clicked()
            {
                self.tab = AvTab::Scanner;
            }
            if retro_button(
                ui,
                &format!("Quarentena ({q_count})"),
                Vec2::new(134.0, 22.0),
                self.tab == AvTab::Quarantine,
            )
            .clicked()
            {
                self.tab = AvTab::Quarantine;
            }
        });

        ui.add_space(4.0);

        match self.tab {
            AvTab::Scanner => self.show_scanner_tab(ui, kernel, surface, input_bg, title_active, text_dark, text_muted),
            AvTab::Quarantine => self.show_quarantine_tab(ui, kernel, surface, input_bg, title_active, text_dark, text_muted),
        }

        ui.add_space(4.0);
        ui.label(RichText::new(&self.status_message).small().color(text_muted));
    }

    #[allow(clippy::too_many_arguments)]
    fn show_scanner_tab(
        &mut self,
        ui: &mut Ui,
        kernel: &mut BigKernel,
        surface: Color32,
        input_bg: Color32,
        title_active: Color32,
        text_dark: Color32,
        text_muted: Color32,
    ) {
        // Modos de Varredura
        ui.horizontal_wrapped(|ui| {
            if retro_button(ui, "Varredura Rapida (/home/usuario)", Vec2::new(0.0, 22.0), false)
                .clicked()
            {
                self.start_scan("/home/usuario", "quick", kernel);
            }
            if retro_button(ui, "Varredura Completa (Todo VFS)", Vec2::new(0.0, 22.0), false)
                .clicked()
            {
                self.start_scan("/", "full", kernel);
            }
        });

        ui.horizontal(|ui| {
            ui.label(RichText::new("Alvo especifico:").small().color(text_dark));
            let w = (ui.available_width() - 128.0).max(100.0);
            Frame::NONE
                .fill(input_bg)
                .corner_radius(CornerRadius::ZERO)
                .stroke(Stroke::new(
                    1.0_f32,
                    SystemAppearance::color(active_appearance(ui.ctx()).bevel_shadow),
                ))
                .show(ui, |ui| {
                    ui.add_sized(
                        Vec2::new(w, 20.0),
                        TextEdit::singleline(&mut self.custom_target)
                            .frame(false)
                            .font(egui::TextStyle::Monospace),
                    );
                });
            if retro_button(ui, "Escanear Alvo", Vec2::new(116.0, 22.0), false).clicked() {
                let target = self.custom_target.clone();
                self.start_scan(&target, "custom", kernel);
            }
        });

        ui.add_space(4.0);

        // Painel de Progresso Retrô (barra segmentada + arquivo atual)
        let progress = if self.scan_queue.is_empty() {
            0.0
        } else {
            (self.scan_index as f32 / self.scan_queue.len() as f32).clamp(0.0, 1.0)
        };
        let (bar_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
        draw_bevel_rect(ui.painter(), bar_rect, input_bg, false, true);

        let inner = bar_rect.shrink(3.0);
        let blocks = 24usize;
        let gap = 2.0;
        let block_w = (inner.width() - gap * (blocks as f32 - 1.0)) / blocks as f32;
        let filled = ((progress * blocks as f32).round() as usize).min(blocks);
        for i in 0..filled {
            let x = inner.left() + i as f32 * (block_w + gap);
            let r = Rect::from_min_size(Pos2::new(x, inner.top()), Vec2::new(block_w, inner.height()));
            ui.painter().rect_filled(r, CornerRadius::ZERO, title_active);
        }

        let scan_label = if self.scanning {
            format!(
                "Verificando ({}/{}): {}",
                self.scan_index,
                self.scan_queue.len(),
                self.current_file
            )
        } else if self.has_scanned_once {
            format!("Ultima varredura: {} arquivo(s) analisado(s).", self.scan_queue.len())
        } else {
            "Pronto para iniciar varredura.".to_string()
        };
        ui.label(RichText::new(scan_label).small().color(text_muted));

        ui.add_space(4.0);

        // Lista de Ameaças e Ações
        let list_h = (ui.available_height() - 22.0).max(110.0);
        let (list_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), list_h), Sense::hover());
        draw_bevel_rect(ui.painter(), list_rect, input_bg, false, true);

        let inner_list = list_rect.shrink(6.0);
        let mut list_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner_list)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        list_ui.set_clip_rect(inner_list);

        let mut action_quarantine: Option<usize> = None;
        let mut action_cure: Option<usize> = None;
        let mut action_delete: Option<usize> = None;

        ScrollArea::vertical()
            .id_salt("bigdefender_threats_scroll")
            .auto_shrink([false, false])
            .show(&mut list_ui, |ui| {
                if self.detected.is_empty() {
                    ui.label(
                        RichText::new("Nenhuma ameaca ativa listada.")
                            .small()
                            .color(text_muted),
                    );
                    return;
                }

                for (idx, item) in self.detected.iter().enumerate() {
                    let sev_col = match item.threat.severity {
                        ThreatSeverity::Critica => Color32::from_rgb(200, 32, 32),
                        ThreatSeverity::Alta => Color32::from_rgb(204, 112, 24),
                        ThreatSeverity::Baixa => title_active,
                    };

                    Frame::NONE
                        .fill(surface)
                        .corner_radius(CornerRadius::ZERO)
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(format!("[{}]", item.threat.severity.label()))
                                        .small()
                                        .strong()
                                        .color(sev_col),
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "{} ({})",
                                        item.threat.threat_id, item.threat.threat_name
                                    ))
                                    .small()
                                    .strong()
                                    .color(text_dark),
                                );
                            });
                            ui.label(
                                RichText::new(format!("Arquivo: {}", item.file_path))
                                    .small()
                                    .color(text_muted),
                            );
                            ui.label(
                                RichText::new(&item.threat.description)
                                    .small()
                                    .color(text_dark),
                            );
                            ui.add_space(3.0);
                            ui.horizontal_wrapped(|ui| {
                                if retro_button(
                                    ui,
                                    "Colocar em Quarentena",
                                    Vec2::new(0.0, 20.0),
                                    false,
                                )
                                .clicked()
                                {
                                    action_quarantine = Some(idx);
                                }
                                if item.threat.can_cure
                                    && retro_button(
                                        ui,
                                        "Desinfetar / Limpar",
                                        Vec2::new(0.0, 20.0),
                                        false,
                                    )
                                    .clicked()
                                {
                                    action_cure = Some(idx);
                                }
                                if retro_button(
                                    ui,
                                    "Excluir Definitivamente",
                                    Vec2::new(0.0, 20.0),
                                    false,
                                )
                                .clicked()
                                {
                                    action_delete = Some(idx);
                                }
                            });
                        });
                    ui.add_space(4.0);
                }
            });

        if let Some(idx) = action_quarantine {
            let item = self.detected[idx].clone();
            match kernel.quarantine_file(&item.file_path, &item.threat) {
                Ok(q_path) => {
                    self.detected.remove(idx);
                    self.status_message = format!("Isolado em quarentena: {q_path}");
                }
                Err(err) => self.status_message = format!("Erro na quarentena: {err}"),
            }
        } else if let Some(idx) = action_cure {
            let item = self.detected[idx].clone();
            match kernel.cure_file(&item.file_path, &item.threat) {
                Ok(()) => {
                    self.detected.remove(idx);
                    self.status_message = format!(
                        "Arquivo '{}' desinfetado! Conteudo legitimo preservado.",
                        item.file_path
                    );
                }
                Err(err) => self.status_message = format!("Erro ao desinfetar: {err}"),
            }
        } else if let Some(idx) = action_delete {
            let item = self.detected[idx].clone();
            match kernel.delete_vfs_path(&item.file_path) {
                Ok(()) => {
                    self.detected.remove(idx);
                    kernel.emit(KernelEvent::ThreatResolved {
                        vfs_path: item.file_path.clone(),
                        threat_id: item.threat.threat_id,
                        action: "deleted".to_string(),
                    });
                    self.status_message =
                        format!("Arquivo '{}' excluido definitivamente.", item.file_path);
                }
                Err(err) => self.status_message = format!("Erro ao excluir: {err}"),
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn show_quarantine_tab(
        &mut self,
        ui: &mut Ui,
        kernel: &mut BigKernel,
        surface: Color32,
        input_bg: Color32,
        title_active: Color32,
        text_dark: Color32,
        text_muted: Color32,
    ) {
        let list_h = (ui.available_height() - 22.0).max(160.0);
        let (list_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), list_h), Sense::hover());
        draw_bevel_rect(ui.painter(), list_rect, input_bg, false, true);

        let inner = list_rect.shrink(6.0);
        let mut q_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        q_ui.set_clip_rect(inner);

        let entries = kernel.antivirus.quarantine.clone();
        let mut restore_path: Option<String> = None;

        ScrollArea::vertical()
            .id_salt("bigdefender_quarantine_scroll")
            .auto_shrink([false, false])
            .show(&mut q_ui, |ui| {
                if entries.is_empty() {
                    ui.label(
                        RichText::new("Quarentena vazia (/sys/quarantine/).")
                            .small()
                            .color(text_muted),
                    );
                    return;
                }

                for entry in &entries {
                    Frame::NONE
                        .fill(surface)
                        .corner_radius(CornerRadius::ZERO)
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} — {} [{}]",
                                    entry.threat_id,
                                    entry.threat_name,
                                    entry.severity.label()
                                ))
                                .small()
                                .strong()
                                .color(title_active),
                            );
                            ui.label(
                                RichText::new(format!(
                                    "Original: {} | Isolado em: {}",
                                    entry.original_path, entry.quarantined_at
                                ))
                                .small()
                                .color(text_muted),
                            );
                            ui.add_space(3.0);
                            ui.horizontal(|ui| {
                                if retro_button(ui, "Restaurar", Vec2::new(84.0, 20.0), false)
                                    .clicked()
                                {
                                    restore_path = Some(entry.quarantine_path.clone());
                                }
                                if retro_button(
                                    ui,
                                    "Inspecionar Metadados",
                                    Vec2::new(152.0, 20.0),
                                    self.inspected_quarantine_path.as_deref()
                                        == Some(entry.quarantine_path.as_str()),
                                )
                                .clicked()
                                {
                                    self.inspected_quarantine_path =
                                        Some(entry.quarantine_path.clone());
                                }
                            });

                            if self.inspected_quarantine_path.as_deref()
                                == Some(entry.quarantine_path.as_str())
                            {
                                ui.add_space(3.0);
                                let size = kernel
                                    .vfs
                                    .stat(&entry.quarantine_path)
                                    .map(|s| s.size)
                                    .unwrap_or(0);
                                ui.label(
                                    RichText::new(format!(
                                        "Caminho isolado: {} | Tamanho: {} bytes | Status: selado",
                                        entry.quarantine_path, size
                                    ))
                                    .small()
                                    .color(text_dark),
                                );
                            }
                        });
                    ui.add_space(4.0);
                }
            });

        if let Some(q_path) = restore_path {
            match kernel.restore_from_quarantine(&q_path) {
                Ok(orig) => {
                    self.status_message = format!("Arquivo restaurado para '{orig}'.");
                    if self.inspected_quarantine_path.as_deref() == Some(q_path.as_str()) {
                        self.inspected_quarantine_path = None;
                    }
                }
                Err(err) => self.status_message = format!("Erro ao restaurar: {err}"),
            }
        }
    }
}

fn draw_shield_badge(painter: &egui::Painter, rect: Rect, color: Color32) {
    draw_bevel_rect(painter, rect, color, true, true);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        "AV",
        FontId::new(14.0, FontFamily::Monospace),
        palette::TEXT_LIGHT,
    );
}
