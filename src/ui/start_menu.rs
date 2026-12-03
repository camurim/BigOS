use std::f32::consts::FRAC_PI_2;

use egui::epaint::TextShape;
use egui::{
    Align2, Area, Color32, Context, CornerRadius, FontFamily, FontId, Id, Key, Order, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, Ui, Vec2, ViewportCommand,
};

use crate::kernel::config::SystemAppearance;
use crate::kernel::events::{KernelEvent, SystemCommand};
use crate::kernel::process::AppKind;
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, palette, retro_button, retro_titlebar_button};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveSubmenu {
    None,
    Programs,
    Documents,
    Settings,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProgramsThirdSubmenu {
    None,
    Office,
    Comms,
    Games,
    Utilities,
    Development,
}

/// Estado do Menu Iniciar retrô (estilo Win95 + estética 4Dwm/CDE).
pub struct StartMenuState {
    pub open: bool,
    active_submenu: ActiveSubmenu,
    third_submenu: ProgramsThirdSubmenu,
    opened_this_frame: bool,
}

impl Default for StartMenuState {
    fn default() -> Self {
        Self {
            open: false,
            active_submenu: ActiveSubmenu::None,
            third_submenu: ProgramsThirdSubmenu::None,
            opened_this_frame: false,
        }
    }
}

/// Resultado retornado pelo Menu Iniciar para o `BigOsApp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartMenuOutcome {
    None,
    OpenShutdownModal,
}

impl StartMenuState {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.active_submenu = ActiveSubmenu::None;
        self.third_submenu = ProgramsThirdSubmenu::None;
        if self.open {
            self.opened_this_frame = true;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.active_submenu = ActiveSubmenu::None;
        self.third_submenu = ProgramsThirdSubmenu::None;
    }

    /// Renderiza o Menu Iniciar ancorado logo acima do botão "BigOS" da barra inferior.
    pub fn show(
        &mut self,
        ctx: &Context,
        desktop_rect: Rect,
        start_btn_rect: Rect,
        kernel: &mut BigKernel,
    ) -> StartMenuOutcome {
        if !self.open {
            return StartMenuOutcome::None;
        }

        // Fecha com Esc
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.close();
            return StartMenuOutcome::None;
        }

        let mut outcome = StartMenuOutcome::None;

        let app = active_appearance(ctx);
        let surface = SystemAppearance::color(app.surface);
        let title_active = SystemAppearance::color(app.title_active);
        let title_accent = SystemAppearance::color(app.title_active_accent);
        let text_light = SystemAppearance::color(app.text_light);
        let bevel_shadow = SystemAppearance::color(app.bevel_shadow);
        let bevel_light = SystemAppearance::color(app.bevel_light);

        let sidebar_w = 28.0;
        let menu_w = 224.0;
        let row_h = 28.0;
        let sep_h = 10.0;
        // 7 itens + 1 separador + margens
        let menu_h = 8.0 + row_h * 7.0 + sep_h + 6.0;

        let menu_pos = Pos2::new(
            desktop_rect.left() + 4.0,
            (desktop_rect.bottom() - menu_h).max(desktop_rect.top() + 4.0),
        );
        let menu_rect = Rect::from_min_size(menu_pos, Vec2::new(menu_w, menu_h));

        let mut submenu_rect_drawn: Option<Rect> = None;
        let mut third_submenu_rect: Option<Rect> = None;
        let mut programs_row_y = menu_pos.y + 4.0;
        let mut docs_row_y = menu_pos.y + 4.0 + row_h;
        let mut settings_row_y = menu_pos.y + 4.0 + row_h * 2.0;
        let mut help_row_y = menu_pos.y + 4.0 + row_h * 3.0;

        Area::new(Id::new("bigos_start_menu"))
            .order(Order::Foreground)
            .fixed_pos(menu_pos)
            .show(ctx, |ui| {
                ui.allocate_rect(menu_rect, Sense::hover());
                draw_bevel_rect(ui.painter(), menu_rect, surface, true, true);

                // Faixa lateral vertical estilo Windows 95 ("BigOS 95")
                let banner_rect = Rect::from_min_max(
                    Pos2::new(menu_rect.left() + 3.0, menu_rect.top() + 3.0),
                    Pos2::new(menu_rect.left() + 3.0 + sidebar_w, menu_rect.bottom() - 3.0),
                );
                ui.painter()
                    .rect_filled(banner_rect, CornerRadius::ZERO, title_active);
                ui.painter().line_segment(
                    [
                        Pos2::new(banner_rect.right(), banner_rect.top()),
                        Pos2::new(banner_rect.right(), banner_rect.bottom()),
                    ],
                    Stroke::new(1.0_f32, title_accent),
                );

                // Texto vertical "BigOS 95" rotacionado 90° anti-horário
                let galley = ui.painter().layout_no_wrap(
                    "BigOS 95".to_string(),
                    FontId::new(15.0, FontFamily::Monospace),
                    text_light,
                );
                let text_pos = Pos2::new(
                    banner_rect.center().x - galley.size().y * 0.5,
                    banner_rect.bottom() - 10.0,
                );
                let mut shape = TextShape::new(text_pos, galley, text_light);
                shape.angle = -FRAC_PI_2;
                ui.painter().add(shape);

                // Itens do menu à direita da faixa vertical
                let item_x = banner_rect.right() + 4.0;
                let item_w = menu_rect.right() - item_x - 4.0;
                let mut y = menu_rect.top() + 4.0;

                // 1. Programas -> submenu
                programs_row_y = y;
                let prog_rect = Rect::from_min_size(Pos2::new(item_x, y), Vec2::new(item_w, row_h));
                let prog_resp = draw_menu_row(
                    ui,
                    prog_rect,
                    "[P]",
                    "Programas",
                    true,
                    self.active_submenu == ActiveSubmenu::Programs,
                );
                if prog_resp.hovered() || prog_resp.clicked() {
                    self.active_submenu = ActiveSubmenu::Programs;
                }
                y += row_h;

                // 2. Documentos -> submenu
                docs_row_y = y;
                let docs_rect = Rect::from_min_size(Pos2::new(item_x, y), Vec2::new(item_w, row_h));
                let docs_resp = draw_menu_row(
                    ui,
                    docs_rect,
                    "[D]",
                    "Documentos",
                    true,
                    self.active_submenu == ActiveSubmenu::Documents,
                );
                if docs_resp.hovered() || docs_resp.clicked() {
                    self.active_submenu = ActiveSubmenu::Documents;
                }
                y += row_h;

                // 3. Configuracoes -> submenu (Aparencia)
                settings_row_y = y;
                let cfg_rect = Rect::from_min_size(Pos2::new(item_x, y), Vec2::new(item_w, row_h));
                let cfg_resp = draw_menu_row(
                    ui,
                    cfg_rect,
                    "[C]",
                    "Configuracoes",
                    true,
                    self.active_submenu == ActiveSubmenu::Settings,
                );
                if cfg_resp.hovered() || cfg_resp.clicked() {
                    self.active_submenu = ActiveSubmenu::Settings;
                }
                y += row_h;

                // 3b. Ajuda -> submenu (Tour pelo BigOS)
                help_row_y = y;
                let help_rect =
                    Rect::from_min_size(Pos2::new(item_x, y), Vec2::new(item_w, row_h));
                let help_resp = draw_menu_row(
                    ui,
                    help_rect,
                    "[?]",
                    "Ajuda",
                    true,
                    self.active_submenu == ActiveSubmenu::Help,
                );
                if help_resp.hovered() || help_resp.clicked() {
                    self.active_submenu = ActiveSubmenu::Help;
                }
                y += row_h;

                // 4. Chamar o Big
                let big_rect = Rect::from_min_size(Pos2::new(item_x, y), Vec2::new(item_w, row_h));
                let big_resp = draw_menu_row(ui, big_rect, "[B]", "Chamar o Big", false, false);
                if big_resp.hovered() {
                    self.active_submenu = ActiveSubmenu::None;
                }
                if big_resp.clicked() {
                    kernel.emit(KernelEvent::BigSummoned);
                    self.close();
                }
                y += row_h;

                // 5. Sobre o BigOS
                let about_rect =
                    Rect::from_min_size(Pos2::new(item_x, y), Vec2::new(item_w, row_h));
                let about_resp =
                    draw_menu_row(ui, about_rect, "[i]", "Sobre o BigOS", false, false);
                if about_resp.hovered() {
                    self.active_submenu = ActiveSubmenu::None;
                }
                if about_resp.clicked() {
                    kernel.dispatch(SystemCommand::OpenApp(AppKind::About));
                    self.close();
                }
                y += row_h;

                // Separador horizontal chanfrado em relevo
                let sep_y = y + sep_h * 0.5;
                ui.painter().line_segment(
                    [
                        Pos2::new(item_x + 2.0, sep_y - 1.0),
                        Pos2::new(menu_rect.right() - 6.0, sep_y - 1.0),
                    ],
                    Stroke::new(1.0_f32, bevel_shadow),
                );
                ui.painter().line_segment(
                    [
                        Pos2::new(item_x + 2.0, sep_y),
                        Pos2::new(menu_rect.right() - 6.0, sep_y),
                    ],
                    Stroke::new(1.0_f32, bevel_light),
                );
                y += sep_h;

                // 6. Desligar...
                let shut_rect = Rect::from_min_size(Pos2::new(item_x, y), Vec2::new(item_w, row_h));
                let shut_resp = draw_menu_row(ui, shut_rect, "[!]", "Desligar...", false, false);
                if shut_resp.hovered() {
                    self.active_submenu = ActiveSubmenu::None;
                }
                if shut_resp.clicked() {
                    kernel.dispatch(SystemCommand::RequestShutdown);
                    outcome = StartMenuOutcome::OpenShutdownModal;
                    self.close();
                }
            });

        // Submenu lateral (Programas ou Documentos)
        match self.active_submenu {
            ActiveSubmenu::Programs => {
                let sub_w = 204.0;
                let sub_h = 8.0 + row_h * 10.0;
                let sub_pos = Pos2::new(
                    menu_rect.right() - 2.0,
                    programs_row_y.min(desktop_rect.bottom() - sub_h),
                );
                let sub_rect = Rect::from_min_size(sub_pos, Vec2::new(sub_w, sub_h));
                submenu_rect_drawn = Some(sub_rect);
                let mut office_row_y = sub_rect.top() + 4.0 + row_h * 5.0;
                let mut comms_row_y = sub_rect.top() + 4.0 + row_h * 6.0;
                let mut games_row_y = sub_rect.top() + 4.0 + row_h * 7.0;
                let mut utils_row_y = sub_rect.top() + 4.0 + row_h * 8.0;
                let mut dev_row_y = sub_rect.top() + 4.0 + row_h * 9.0;

                Area::new(Id::new("bigos_start_submenu_programs"))
                    .order(Order::Foreground)
                    .fixed_pos(sub_pos)
                    .show(ctx, |ui| {
                        ui.allocate_rect(sub_rect, Sense::hover());
                        draw_bevel_rect(ui.painter(), sub_rect, surface, true, true);

                        let mut y = sub_rect.top() + 4.0;
                        let r1 = Rect::from_min_size(
                            Pos2::new(sub_rect.left() + 4.0, y),
                            Vec2::new(sub_w - 8.0, row_h),
                        );
                        let resp1 = draw_menu_row(ui, r1, ">_", "Terminal", false, false);
                        if resp1.hovered() {
                            self.third_submenu = ProgramsThirdSubmenu::None;
                        }
                        if resp1.clicked() {
                            kernel.dispatch(SystemCommand::OpenApp(AppKind::Terminal));
                            self.close();
                        }
                        y += row_h;

                        let r2 = Rect::from_min_size(
                            Pos2::new(sub_rect.left() + 4.0, y),
                            Vec2::new(sub_w - 8.0, row_h),
                        );
                        let resp2 =
                            draw_menu_row(ui, r2, "[]", "Explorador de Arquivos", false, false);
                        if resp2.hovered() {
                            self.third_submenu = ProgramsThirdSubmenu::None;
                        }
                        if resp2.clicked() {
                            kernel.dispatch(SystemCommand::OpenApp(AppKind::file_manager_home()));
                            self.close();
                        }
                        y += row_h;

                        let r3 = Rect::from_min_size(
                            Pos2::new(sub_rect.left() + 4.0, y),
                            Vec2::new(sub_w - 8.0, row_h),
                        );
                        let resp3 = draw_menu_row(ui, r3, "==", "Bloco de Notas", false, false);
                        if resp3.hovered() {
                            self.third_submenu = ProgramsThirdSubmenu::None;
                        }
                        if resp3.clicked() {
                            kernel.dispatch(SystemCommand::OpenFile(
                                "/home/usuario/Notas.txt".to_string(),
                            ));
                            self.close();
                        }
                        y += row_h;

                        let r4 = Rect::from_min_size(
                            Pos2::new(sub_rect.left() + 4.0, y),
                            Vec2::new(sub_w - 8.0, row_h),
                        );
                        let resp4 = draw_menu_row(ui, r4, "@>", "BigMail", false, false);
                        if resp4.hovered() {
                            self.third_submenu = ProgramsThirdSubmenu::None;
                        }
                        if resp4.clicked() {
                            kernel.dispatch(SystemCommand::OpenApp(AppKind::MailClient));
                            self.close();
                        }
                        y += row_h;

                        let r_amp = Rect::from_min_size(
                            Pos2::new(sub_rect.left() + 4.0, y),
                            Vec2::new(sub_w - 8.0, row_h),
                        );
                        let resp_amp = draw_menu_row(ui, r_amp, ">>", "BigAmp 97", false, false);
                        if resp_amp.hovered() {
                            self.third_submenu = ProgramsThirdSubmenu::None;
                        }
                        if resp_amp.clicked() {
                            kernel.dispatch(SystemCommand::OpenApp(AppKind::MusicPlayer));
                            self.close();
                        }
                        y += row_h;

                        office_row_y = y;
                        let r_office = Rect::from_min_size(
                            Pos2::new(sub_rect.left() + 4.0, y),
                            Vec2::new(sub_w - 8.0, row_h),
                        );
                        let resp_office = draw_menu_row(
                            ui,
                            r_office,
                            "[T]",
                            "Escritorio",
                            true,
                            self.third_submenu == ProgramsThirdSubmenu::Office,
                        );
                        if resp_office.hovered() || resp_office.clicked() {
                            self.third_submenu = ProgramsThirdSubmenu::Office;
                        }
                        y += row_h;

                        comms_row_y = y;
                        let r5 = Rect::from_min_size(
                            Pos2::new(sub_rect.left() + 4.0, y),
                            Vec2::new(sub_w - 8.0, row_h),
                        );
                        let resp5 = draw_menu_row(
                            ui,
                            r5,
                            "<>",
                            "Comunicacoes",
                            true,
                            self.third_submenu == ProgramsThirdSubmenu::Comms,
                        );
                        if resp5.hovered() || resp5.clicked() {
                            self.third_submenu = ProgramsThirdSubmenu::Comms;
                        }
                        y += row_h;

                        games_row_y = y;
                        let r6 = Rect::from_min_size(
                            Pos2::new(sub_rect.left() + 4.0, y),
                            Vec2::new(sub_w - 8.0, row_h),
                        );
                        let resp6 = draw_menu_row(
                            ui,
                            r6,
                            "**",
                            "Jogos",
                            true,
                            self.third_submenu == ProgramsThirdSubmenu::Games,
                        );
                        if resp6.hovered() || resp6.clicked() {
                            self.third_submenu = ProgramsThirdSubmenu::Games;
                        }
                        y += row_h;

                        utils_row_y = y;
                        let r7 = Rect::from_min_size(
                            Pos2::new(sub_rect.left() + 4.0, y),
                            Vec2::new(sub_w - 8.0, row_h),
                        );
                        let resp7 = draw_menu_row(
                            ui,
                            r7,
                            "AV",
                            "Utilitarios",
                            true,
                            self.third_submenu == ProgramsThirdSubmenu::Utilities,
                        );
                        if resp7.hovered() || resp7.clicked() {
                            self.third_submenu = ProgramsThirdSubmenu::Utilities;
                        }
                        y += row_h;

                        dev_row_y = y;
                        let r8 = Rect::from_min_size(
                            Pos2::new(sub_rect.left() + 4.0, y),
                            Vec2::new(sub_w - 8.0, row_h),
                        );
                        let resp8 = draw_menu_row(
                            ui,
                            r8,
                            "{}",
                            "Desenvolvimento",
                            true,
                            self.third_submenu == ProgramsThirdSubmenu::Development,
                        );
                        if resp8.hovered() || resp8.clicked() {
                            self.third_submenu = ProgramsThirdSubmenu::Development;
                        }
                    });

                match self.third_submenu {
                    ProgramsThirdSubmenu::Office => {
                        let t_w = 196.0;
                        let t_h = 8.0 + row_h * 2.0;
                        let t_pos = Pos2::new(
                            sub_rect.right() - 2.0,
                            office_row_y.min(desktop_rect.bottom() - t_h),
                        );
                        let t_rect = Rect::from_min_size(t_pos, Vec2::new(t_w, t_h));
                        third_submenu_rect = Some(t_rect);

                        Area::new(Id::new("bigos_start_submenu_office"))
                            .order(Order::Foreground)
                            .fixed_pos(t_pos)
                            .show(ctx, |ui| {
                                ui.allocate_rect(t_rect, Sense::hover());
                                draw_bevel_rect(ui.painter(), t_rect, surface, true, true);

                                let mut ty = t_rect.top() + 4.0;
                                let r1 = Rect::from_min_size(
                                    Pos2::new(t_rect.left() + 4.0, ty),
                                    Vec2::new(t_w - 8.0, row_h),
                                );
                                if draw_menu_row(ui, r1, "[V]", "Demandas", false, false).clicked()
                                {
                                    kernel.dispatch(SystemCommand::OpenApp(AppKind::WorkOrders));
                                    self.close();
                                }
                                ty += row_h;

                                let r2 = Rect::from_min_size(
                                    Pos2::new(t_rect.left() + 4.0, ty),
                                    Vec2::new(t_w - 8.0, row_h),
                                );
                                if draw_menu_row(ui, r2, "B$", "BigMoney 97", false, false)
                                    .clicked()
                                {
                                    kernel.dispatch(SystemCommand::OpenApp(AppKind::Finance));
                                    self.close();
                                }
                            });
                    }
                    ProgramsThirdSubmenu::Comms => {
                        let browser_installed = kernel.installed_apps.is_installed("bigobrowser");
                        let rows = if browser_installed { 2.0 } else { 1.0 };
                        let t_w = 192.0;
                        let t_h = 8.0 + row_h * rows;
                        let t_pos = Pos2::new(
                            sub_rect.right() - 2.0,
                            comms_row_y.min(desktop_rect.bottom() - t_h),
                        );
                        let t_rect = Rect::from_min_size(t_pos, Vec2::new(t_w, t_h));
                        third_submenu_rect = Some(t_rect);

                        Area::new(Id::new("bigos_start_submenu_comms"))
                            .order(Order::Foreground)
                            .fixed_pos(t_pos)
                            .show(ctx, |ui| {
                                ui.allocate_rect(t_rect, Sense::hover());
                                draw_bevel_rect(ui.painter(), t_rect, surface, true, true);

                                let mut ty = t_rect.top() + 4.0;
                                let bbs_r = Rect::from_min_size(
                                    Pos2::new(t_rect.left() + 4.0, ty),
                                    Vec2::new(t_w - 8.0, row_h),
                                );
                                if draw_menu_row(ui, bbs_r, "##", "BBBS", false, false).clicked() {
                                    kernel.dispatch(SystemCommand::OpenApp(AppKind::BbsClient));
                                    self.close();
                                }
                                ty += row_h;

                                if browser_installed {
                                    let br_r = Rect::from_min_size(
                                        Pos2::new(t_rect.left() + 4.0, ty),
                                        Vec2::new(t_w - 8.0, row_h),
                                    );
                                    if draw_menu_row(
                                        ui,
                                        br_r,
                                        "ww",
                                        "BigoBrowser 1.0",
                                        false,
                                        false,
                                    )
                                    .clicked()
                                    {
                                        kernel.dispatch(SystemCommand::OpenApp(
                                            AppKind::BigoBrowser,
                                        ));
                                        self.close();
                                    }
                                }
                            });
                    }
                    ProgramsThirdSubmenu::Games => {
                        let has_mines = kernel.installed_apps.is_installed("big_mines");
                        let has_snake = kernel.installed_apps.is_installed("big_snake");
                        let rows = ((has_mines as usize) + (has_snake as usize)).max(1) as f32;
                        let t_w = 216.0;
                        let t_h = 8.0 + row_h * rows;
                        let t_pos = Pos2::new(
                            sub_rect.right() - 2.0,
                            games_row_y.min(desktop_rect.bottom() - t_h),
                        );
                        let t_rect = Rect::from_min_size(t_pos, Vec2::new(t_w, t_h));
                        third_submenu_rect = Some(t_rect);

                        Area::new(Id::new("bigos_start_submenu_games"))
                            .order(Order::Foreground)
                            .fixed_pos(t_pos)
                            .show(ctx, |ui| {
                                ui.allocate_rect(t_rect, Sense::hover());
                                draw_bevel_rect(ui.painter(), t_rect, surface, true, true);

                                let mut ty = t_rect.top() + 4.0;
                                if !has_mines && !has_snake {
                                    let empty_r = Rect::from_min_size(
                                        Pos2::new(t_rect.left() + 4.0, ty),
                                        Vec2::new(t_w - 8.0, row_h),
                                    );
                                    ui.painter().text(
                                        Pos2::new(empty_r.left() + 8.0, empty_r.center().y),
                                        Align2::LEFT_CENTER,
                                        "(Baixe na BBBS ou bww)",
                                        FontId::new(11.0, FontFamily::Monospace),
                                        SystemAppearance::color(app.text_muted),
                                    );
                                }
                                if has_mines {
                                    let r = Rect::from_min_size(
                                        Pos2::new(t_rect.left() + 4.0, ty),
                                        Vec2::new(t_w - 8.0, row_h),
                                    );
                                    if draw_menu_row(
                                        ui,
                                        r,
                                        "*!",
                                        "Campo Minado do Bigode",
                                        false,
                                        false,
                                    )
                                    .clicked()
                                    {
                                        kernel
                                            .dispatch(SystemCommand::OpenApp(AppKind::Minesweeper));
                                        self.close();
                                    }
                                    ty += row_h;
                                }
                                if has_snake {
                                    let r = Rect::from_min_size(
                                        Pos2::new(t_rect.left() + 4.0, ty),
                                        Vec2::new(t_w - 8.0, row_h),
                                    );
                                    if draw_menu_row(ui, r, "~~", "BigSnake 97", false, false)
                                        .clicked()
                                    {
                                        kernel.dispatch(SystemCommand::OpenApp(AppKind::Snake));
                                        self.close();
                                    }
                                }
                            });
                    }
                    ProgramsThirdSubmenu::Utilities => {
                        let t_w = 212.0;
                        let t_h = 8.0 + row_h * 3.0;
                        let t_pos = Pos2::new(
                            sub_rect.right() - 2.0,
                            utils_row_y.min(desktop_rect.bottom() - t_h),
                        );
                        let t_rect = Rect::from_min_size(t_pos, Vec2::new(t_w, t_h));
                        third_submenu_rect = Some(t_rect);

                        Area::new(Id::new("bigos_start_submenu_utils"))
                            .order(Order::Foreground)
                            .fixed_pos(t_pos)
                            .show(ctx, |ui| {
                                ui.allocate_rect(t_rect, Sense::hover());
                                draw_bevel_rect(ui.painter(), t_rect, surface, true, true);

                                let mut ty = t_rect.top() + 4.0;
                                let r1 = Rect::from_min_size(
                                    Pos2::new(t_rect.left() + 4.0, ty),
                                    Vec2::new(t_w - 8.0, row_h),
                                );
                                if draw_menu_row(ui, r1, "AV", "BigDefender 97", false, false)
                                    .clicked()
                                {
                                    kernel.dispatch(SystemCommand::OpenApp(AppKind::Antivirus));
                                    self.close();
                                }
                                ty += row_h;

                                let r2 = Rect::from_min_size(
                                    Pos2::new(t_rect.left() + 4.0, ty),
                                    Vec2::new(t_w - 8.0, row_h),
                                );
                                if draw_menu_row(ui, r2, "%%", "BigMonitor 97", false, false)
                                    .clicked()
                                {
                                    kernel.dispatch(SystemCommand::OpenApp(
                                        AppKind::ResourceMonitor,
                                    ));
                                    self.close();
                                }
                                ty += row_h;

                                let r3 = Rect::from_min_size(
                                    Pos2::new(t_rect.left() + 4.0, ty),
                                    Vec2::new(t_w - 8.0, row_h),
                                );
                                if draw_menu_row(ui, r3, "!!", "MagicWord (Sec. Sim)", false, false)
                                    .clicked()
                                {
                                    kernel.dispatch(SystemCommand::OpenApp(AppKind::MagicWord));
                                    self.close();
                                }
                            });
                    }
                    ProgramsThirdSubmenu::Development => {
                        let has_bigdev = kernel.installed_apps.is_installed("bigdev");
                        let t_w = 212.0;
                        let t_h = 8.0 + row_h;
                        let t_pos = Pos2::new(
                            sub_rect.right() - 2.0,
                            dev_row_y.min(desktop_rect.bottom() - t_h),
                        );
                        let t_rect = Rect::from_min_size(t_pos, Vec2::new(t_w, t_h));
                        third_submenu_rect = Some(t_rect);

                        Area::new(Id::new("bigos_start_submenu_dev"))
                            .order(Order::Foreground)
                            .fixed_pos(t_pos)
                            .show(ctx, |ui| {
                                ui.allocate_rect(t_rect, Sense::hover());
                                draw_bevel_rect(ui.painter(), t_rect, surface, true, true);

                                let r1 = Rect::from_min_size(
                                    Pos2::new(t_rect.left() + 4.0, t_rect.top() + 4.0),
                                    Vec2::new(t_w - 8.0, row_h),
                                );
                                if has_bigdev {
                                    if draw_menu_row(ui, r1, "{}", "BigDev Studio", false, false)
                                        .clicked()
                                    {
                                        kernel.dispatch(SystemCommand::OpenApp(AppKind::BigDev));
                                        self.close();
                                    }
                                } else {
                                    ui.painter().text(
                                        Pos2::new(r1.left() + 8.0, r1.center().y),
                                        Align2::LEFT_CENTER,
                                        "(Nenhuma IDE instalada)",
                                        FontId::new(11.0, FontFamily::Monospace),
                                        SystemAppearance::color(app.text_muted),
                                    );
                                }
                            });
                    }
                    ProgramsThirdSubmenu::None => {}
                }
            }
            ActiveSubmenu::Documents => {
                let sub_w = 210.0;
                let sub_h = 8.0 + row_h * 3.0;
                let sub_pos = Pos2::new(
                    menu_rect.right() - 2.0,
                    docs_row_y.min(desktop_rect.bottom() - sub_h),
                );
                let sub_rect = Rect::from_min_size(sub_pos, Vec2::new(sub_w, sub_h));
                submenu_rect_drawn = Some(sub_rect);

                Area::new(Id::new("bigos_start_submenu_docs"))
                    .order(Order::Foreground)
                    .fixed_pos(sub_pos)
                    .show(ctx, |ui| {
                        ui.allocate_rect(sub_rect, Sense::hover());
                        draw_bevel_rect(ui.painter(), sub_rect, surface, true, true);

                        let mut y = sub_rect.top() + 4.0;
                        let r1 = Rect::from_min_size(
                            Pos2::new(sub_rect.left() + 4.0, y),
                            Vec2::new(sub_w - 8.0, row_h),
                        );
                        if draw_menu_row(ui, r1, "[]", "Home (/home/usuario)", false, false)
                            .clicked()
                        {
                            kernel.dispatch(SystemCommand::OpenFileManagerAt(
                                "/home/usuario".to_string(),
                            ));
                            self.close();
                        }
                        y += row_h;

                        let r2 = Rect::from_min_size(
                            Pos2::new(sub_rect.left() + 4.0, y),
                            Vec2::new(sub_w - 8.0, row_h),
                        );
                        if draw_menu_row(ui, r2, "[]", "Documentos (/docs)", false, false).clicked()
                        {
                            kernel.dispatch(SystemCommand::OpenFileManagerAt("/docs".to_string()));
                            self.close();
                        }
                        y += row_h;

                        let r3 = Rect::from_min_size(
                            Pos2::new(sub_rect.left() + 4.0, y),
                            Vec2::new(sub_w - 8.0, row_h),
                        );
                        if draw_menu_row(ui, r3, "==", "LEIA-ME.txt", false, false).clicked() {
                            kernel.dispatch(SystemCommand::OpenFile(
                                "/home/usuario/LEIA-ME.txt".to_string(),
                            ));
                            self.close();
                        }
                    });
            }
            ActiveSubmenu::Settings => {
                let sub_w = 228.0;
                let sub_h = 8.0 + row_h * 2.0;
                let sub_pos = Pos2::new(
                    menu_rect.right() - 2.0,
                    settings_row_y.min(desktop_rect.bottom() - sub_h),
                );
                let sub_rect = Rect::from_min_size(sub_pos, Vec2::new(sub_w, sub_h));
                submenu_rect_drawn = Some(sub_rect);

                Area::new(Id::new("bigos_start_submenu_settings"))
                    .order(Order::Foreground)
                    .fixed_pos(sub_pos)
                    .show(ctx, |ui| {
                        ui.allocate_rect(sub_rect, Sense::hover());
                        draw_bevel_rect(ui.painter(), sub_rect, surface, true, true);

                        let mut sy = sub_rect.top() + 4.0;
                        let r1 = Rect::from_min_size(
                            Pos2::new(sub_rect.left() + 4.0, sy),
                            Vec2::new(sub_w - 8.0, row_h),
                        );
                        if draw_menu_row(ui, r1, "[*]", "Aparencia", false, false).clicked() {
                            kernel.dispatch(SystemCommand::OpenApp(AppKind::Settings));
                            self.close();
                        }
                        sy += row_h;

                        let r2 = Rect::from_min_size(
                            Pos2::new(sub_rect.left() + 4.0, sy),
                            Vec2::new(sub_w - 8.0, row_h),
                        );
                        if draw_menu_row(ui, r2, "[!]", "Resetar de Fabrica...", false, false)
                            .clicked()
                        {
                            kernel.dispatch(SystemCommand::RequestFactoryReset);
                            self.close();
                        }
                    });
            }
            ActiveSubmenu::Help => {
                let sub_w = 212.0;
                let sub_h = 8.0 + row_h;
                let sub_pos = Pos2::new(
                    menu_rect.right() - 2.0,
                    help_row_y.min(desktop_rect.bottom() - sub_h),
                );
                let sub_rect = Rect::from_min_size(sub_pos, Vec2::new(sub_w, sub_h));
                submenu_rect_drawn = Some(sub_rect);

                Area::new(Id::new("bigos_start_submenu_help"))
                    .order(Order::Foreground)
                    .fixed_pos(sub_pos)
                    .show(ctx, |ui| {
                        ui.allocate_rect(sub_rect, Sense::hover());
                        draw_bevel_rect(ui.painter(), sub_rect, surface, true, true);

                        let r1 = Rect::from_min_size(
                            Pos2::new(sub_rect.left() + 4.0, sub_rect.top() + 4.0),
                            Vec2::new(sub_w - 8.0, row_h),
                        );
                        if draw_menu_row(ui, r1, "[?]", "Tour pelo BigOS", false, false).clicked()
                        {
                            kernel.dispatch(SystemCommand::StartTutorial);
                            self.close();
                        }
                    });
            }
            ActiveSubmenu::None => {}
        }

        // Fecha automaticamente ao clicar fora do menu, submenu e botão Iniciar
        if self.opened_this_frame {
            self.opened_this_frame = false;
        } else if self.open && ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pointer_pos) = ctx.input(|i| i.pointer.interact_pos()) {
                let inside_menu = menu_rect.contains(pointer_pos);
                let inside_sub = submenu_rect_drawn
                    .map(|r| r.contains(pointer_pos))
                    .unwrap_or(false);
                let inside_third = third_submenu_rect
                    .map(|r| r.contains(pointer_pos))
                    .unwrap_or(false);
                let inside_start_btn = start_btn_rect.contains(pointer_pos);

                if !inside_menu && !inside_sub && !inside_third && !inside_start_btn {
                    self.close();
                }
            }
        }

        outcome
    }
}

fn draw_menu_row(
    ui: &mut Ui,
    rect: Rect,
    badge: &str,
    label: &str,
    has_submenu: bool,
    forced_active: bool,
) -> egui::Response {
    let app = active_appearance(ui.ctx());
    let resp = ui.allocate_rect(rect, Sense::click());
    let highlighted = resp.hovered() || forced_active;

    if highlighted {
        ui.painter().rect_filled(
            rect,
            CornerRadius::ZERO,
            SystemAppearance::color(app.title_active),
        );
    }

    let text_color = if highlighted {
        SystemAppearance::color(app.text_light)
    } else {
        SystemAppearance::color(app.text_dark)
    };
    let badge_color = if highlighted {
        SystemAppearance::color(app.accent)
    } else {
        SystemAppearance::color(app.title_active)
    };

    ui.painter().text(
        Pos2::new(rect.left() + 6.0, rect.center().y),
        Align2::LEFT_CENTER,
        badge,
        FontId::new(11.5, FontFamily::Monospace),
        badge_color,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 34.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::new(12.0, FontFamily::Monospace),
        text_color,
    );

    if has_submenu {
        ui.painter().text(
            Pos2::new(rect.right() - 8.0, rect.center().y),
            Align2::RIGHT_CENTER,
            ">",
            FontId::new(12.0, FontFamily::Monospace),
            text_color,
        );
    }

    resp
}

/// Opções clássicas da caixa de diálogo de desligamento do BigOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownOption {
    PowerOff,
    Restart,
    CoffeeBreak,
}

/// Ação confirmada no modal de desligamento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownModalAction {
    None,
    PowerOff,
    Restart,
    CoffeeBreak,
}

/// Estado do modal retrô de desligamento.
pub struct ShutdownModalState {
    pub open: bool,
    pub selected: ShutdownOption,
}

impl Default for ShutdownModalState {
    fn default() -> Self {
        Self {
            open: false,
            selected: ShutdownOption::PowerOff,
        }
    }
}

impl ShutdownModalState {
    pub fn open(&mut self) {
        self.open = true;
        self.selected = ShutdownOption::PowerOff;
    }

    /// Renderiza o modal centralizado com fundo escurecido/bloqueado.
    pub fn show(&mut self, ctx: &Context, screen_rect: Rect) -> ShutdownModalAction {
        if !self.open {
            return ShutdownModalAction::None;
        }

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.open = false;
            return ShutdownModalAction::None;
        }

        let mut action = ShutdownModalAction::None;

        // Backdrop escurecido bloqueando interação com o desktop
        Area::new(Id::new("bigos_shutdown_backdrop"))
            .order(Order::Foreground)
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                ui.allocate_rect(screen_rect, Sense::click());
                ui.painter().rect_filled(
                    screen_rect,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(12, 18, 24, 140),
                );
            });

        let modal_size = Vec2::new(430.0, 232.0);
        let modal_pos = Pos2::new(
            (screen_rect.center().x - modal_size.x * 0.5).max(8.0),
            (screen_rect.center().y - modal_size.y * 0.5).max(8.0),
        );

        Area::new(Id::new("bigos_shutdown_modal"))
            .order(Order::Tooltip)
            .fixed_pos(modal_pos)
            .show(ctx, |ui| {
                let rect = Rect::from_min_size(modal_pos, modal_size);
                ui.allocate_rect(rect, Sense::hover());
                draw_bevel_rect(ui.painter(), rect, palette::SURFACE, true, true);

                // Barra de título
                let title_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 4.0, rect.top() + 4.0),
                    Vec2::new(modal_size.x - 8.0, 24.0),
                );
                draw_bevel_rect(ui.painter(), title_rect, palette::TITLE_ACTIVE, true, false);
                ui.painter().text(
                    Pos2::new(title_rect.left() + 8.0, title_rect.center().y),
                    Align2::LEFT_CENTER,
                    "Desligar o BigOS",
                    FontId::new(12.5, FontFamily::Monospace),
                    palette::TEXT_LIGHT,
                );

                let close_rect = Rect::from_min_size(
                    Pos2::new(title_rect.right() - 21.0, title_rect.top() + 3.0),
                    Vec2::new(18.0, 18.0),
                );
                let painter = ui.painter().clone();
                if retro_titlebar_button(&painter, ui, close_rect, "X").clicked() {
                    self.open = false;
                }

                // Ícone retrô de computador/energia à esquerda
                let icon_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 18.0, title_rect.bottom() + 20.0),
                    Vec2::new(46.0, 46.0),
                );
                draw_bevel_rect(ui.painter(), icon_rect, palette::SURFACE_DARK, true, true);
                let screen = icon_rect.shrink2(Vec2::new(6.0, 8.0));
                draw_bevel_rect(ui.painter(), screen, palette::TERMINAL_BG, false, false);
                ui.painter().text(
                    screen.center(),
                    Align2::CENTER_CENTER,
                    "PWR",
                    FontId::new(11.0, FontFamily::Monospace),
                    palette::ACCENT_AMBER,
                );

                // Pergunta + opções de radio button retrô
                let body_rect = Rect::from_min_max(
                    Pos2::new(icon_rect.right() + 16.0, title_rect.bottom() + 14.0),
                    Pos2::new(rect.right() - 14.0, rect.bottom() - 46.0),
                );
                let mut body_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(body_rect)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                body_ui.label(
                    RichText::new("O que voce deseja que o BigOS faca?")
                        .monospace()
                        .strong()
                        .color(palette::TEXT_DARK),
                );
                body_ui.add_space(10.0);

                let options = [
                    (ShutdownOption::PowerOff, "Desligar o sistema"),
                    (ShutdownOption::Restart, "Reiniciar o sistema"),
                    (
                        ShutdownOption::CoffeeBreak,
                        "Fechar a tampa e ir tomar cafe",
                    ),
                ];

                for (opt, label) in options {
                    if retro_radio_option(&mut body_ui, label, self.selected == opt) {
                        self.selected = opt;
                    }
                    body_ui.add_space(4.0);
                }

                // Botões Sim / Nao na base
                let btn_area = Rect::from_min_max(
                    Pos2::new(rect.left() + 14.0, rect.bottom() - 38.0),
                    Pos2::new(rect.right() - 14.0, rect.bottom() - 10.0),
                );
                let mut btn_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(btn_area)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );

                if retro_button(&mut btn_ui, "Nao", Vec2::new(82.0, 24.0), false).clicked() {
                    self.open = false;
                }
                if retro_button(&mut btn_ui, "Sim", Vec2::new(82.0, 24.0), false).clicked() {
                    action = match self.selected {
                        ShutdownOption::PowerOff => ShutdownModalAction::PowerOff,
                        ShutdownOption::Restart => ShutdownModalAction::Restart,
                        ShutdownOption::CoffeeBreak => ShutdownModalAction::CoffeeBreak,
                    };
                    self.open = false;
                }
            });

        action
    }
}

fn retro_radio_option(ui: &mut Ui, label: &str, selected: bool) -> bool {
    let row_size = Vec2::new(ui.available_width(), 22.0);
    let (rect, resp) = ui.allocate_exact_size(row_size, Sense::click());

    let box_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 2.0, rect.center().y - 6.0),
        Vec2::new(12.0, 12.0),
    );
    draw_bevel_rect(ui.painter(), box_rect, palette::INPUT_BG, false, true);

    if selected {
        ui.painter().rect_filled(
            box_rect.shrink(3.0),
            CornerRadius::ZERO,
            palette::TITLE_ACTIVE,
        );
    }

    ui.painter().text(
        Pos2::new(box_rect.right() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::new(12.0, FontFamily::Monospace),
        palette::TEXT_DARK,
    );

    if resp.hovered() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, palette::BEVEL_SHADOW),
            StrokeKind::Inside,
        );
    }

    resp.clicked()
}

/// Tela clássica de encerramento estilo Windows 95 (~1.6s antes de fechar a viewport).
#[derive(Default)]
pub struct ShutdownScreenState {
    pub active: bool,
    pub elapsed_secs: f32,
}

impl ShutdownScreenState {
    pub fn begin(&mut self) {
        self.active = true;
        self.elapsed_secs = 0.0;
    }

    /// Renderiza a tela de encerramento sobre toda a janela e envia `ViewportCommand::Close`
    /// após ~1.6 segundos.
    pub fn show(&mut self, ctx: &Context, dt: f32) {
        if !self.active {
            return;
        }

        self.elapsed_secs += dt.max(0.016);
        ctx.request_repaint();

        let screen = ctx.screen_rect();
        Area::new(Id::new("bigos_shutdown_screen"))
            .order(Order::Tooltip)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.allocate_rect(screen, Sense::click());
                ui.painter()
                    .rect_filled(screen, CornerRadius::ZERO, Color32::from_rgb(10, 10, 12));

                let amber = Color32::from_rgb(232, 146, 44);
                let muted = Color32::from_rgb(154, 98, 36);

                let (headline, subline) = if self.elapsed_secs < 0.75 {
                    (
                        "Aguarde enquanto o BigOS salva suas reclamacoes...",
                        "Sincronizando VFS em memoria e despedindo-se do Big...",
                    )
                } else {
                    (
                        "Agora voce ja pode desligar o seu computador com seguranca.",
                        "BigOS 0.1.0 // Encerrando sessao...",
                    )
                };

                ui.painter().text(
                    Pos2::new(screen.center().x, screen.center().y - 14.0),
                    Align2::CENTER_CENTER,
                    headline,
                    FontId::new(20.0, FontFamily::Monospace),
                    amber,
                );
                ui.painter().text(
                    Pos2::new(screen.center().x, screen.center().y + 22.0),
                    Align2::CENTER_CENTER,
                    subline,
                    FontId::new(13.0, FontFamily::Monospace),
                    muted,
                );
            });

        if self.elapsed_secs >= 1.6 {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

/// Resultado da interação com o modal retrô de Restauração de Fábrica.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactoryResetModalAction {
    None,
    ConfirmReset,
}

/// Modal retrô de confirmação para "Resetar Configurações de Fábrica".
#[derive(Default)]
pub struct FactoryResetModalState {
    pub open: bool,
}

impl FactoryResetModalState {
    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn show(&mut self, ctx: &Context, screen_rect: Rect) -> FactoryResetModalAction {
        if !self.open {
            return FactoryResetModalAction::None;
        }

        let mut action = FactoryResetModalAction::None;
        let app = active_appearance(ctx);
        let surface = SystemAppearance::color(app.surface);
        let text_dark = SystemAppearance::color(app.text_dark);
        let text_light = SystemAppearance::color(app.text_light);

        // Escurece o fundo com scrim retrô
        Area::new(Id::new("bigos_factory_reset_backdrop"))
            .order(Order::Tooltip)
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                ui.allocate_rect(screen_rect, Sense::click());
                ui.painter().rect_filled(
                    screen_rect,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(8, 12, 18, 155),
                );
            });

        let modal_w = 430.0;
        let modal_h = 250.0;
        let modal_pos = Pos2::new(
            (screen_rect.center().x - modal_w * 0.5).max(12.0),
            (screen_rect.center().y - modal_h * 0.5).max(12.0),
        );
        let modal_rect = Rect::from_min_size(modal_pos, Vec2::new(modal_w, modal_h));

        Area::new(Id::new("bigos_factory_reset_modal"))
            .order(Order::Tooltip)
            .fixed_pos(modal_pos)
            .show(ctx, |ui| {
                ui.allocate_rect(modal_rect, Sense::hover());
                draw_bevel_rect(ui.painter(), modal_rect, surface, true, true);

                // Barra de título em vermelho de alerta retrô
                let title_rect = Rect::from_min_size(
                    Pos2::new(modal_rect.left() + 3.0, modal_rect.top() + 3.0),
                    Vec2::new(modal_w - 6.0, 24.0),
                );
                draw_bevel_rect(
                    ui.painter(),
                    title_rect,
                    Color32::from_rgb(164, 34, 34),
                    true,
                    false,
                );
                ui.painter().text(
                    Pos2::new(title_rect.left() + 8.0, title_rect.center().y),
                    Align2::LEFT_CENTER,
                    "BigOS — Resetar Configuracoes de Fabrica",
                    FontId::new(12.0, FontFamily::Monospace),
                    text_light,
                );

                let content_rect = Rect::from_min_max(
                    Pos2::new(modal_rect.left() + 14.0, title_rect.bottom() + 12.0),
                    Pos2::new(modal_rect.right() - 14.0, modal_rect.bottom() - 12.0),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content_rect), |ui| {
                    ui.label(
                        egui::RichText::new("ATENCAO: Esta acao ira restaurar o computador ao estado original!")
                            .monospace()
                            .strong()
                            .size(11.5)
                            .color(Color32::from_rgb(164, 24, 24)),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(
                            "Os seguintes dados da sessao serao apagados/reiniciados:\n\
                             - Tema, papel de parede e personalizacoes (/sys/appearance.json)\n\
                             - Arquivos criados/baixados no VFS e e-mails do BigMail\n\
                             - Apps instalados via BBBS/bww (BigoBrowser, Jogos)\n\
                             - Recordes de jogos, vacinas/quarentena do BigDefender 97\n\
                             - Estado dos mods Lua e processos narrativos",
                        )
                        .monospace()
                        .size(10.5)
                        .color(text_dark),
                    );

                    ui.add_space(16.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if retro_button(ui, "Cancelar", Vec2::new(92.0, 26.0), false).clicked() {
                            self.open = false;
                        }
                        if retro_button(ui, "Resetar de Fabrica", Vec2::new(164.0, 26.0), false)
                            .clicked()
                        {
                            self.open = false;
                            action = FactoryResetModalAction::ConfirmReset;
                        }
                    });
                });
            });

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.open = false;
        }

        action
    }
}
