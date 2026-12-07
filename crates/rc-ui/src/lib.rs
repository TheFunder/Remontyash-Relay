//! Authorial Frosted Glass UI crate for Remontyash Relay (`RemontyashConnect`).
//! Author: TheFunder (MIT).

pub mod backdrop;
pub mod icons;
pub mod mascot;
pub mod minigames;
pub mod pages;
pub mod snow;
pub mod theme;
pub mod widgets;

use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use egui::{
    Align, Align2, Color32, CornerRadius, CursorIcon, Id, Layout, Rect, ResizeDirection, Sense,
    Shadow, Shape, Stroke, Ui, ViewportCommand, pos2, vec2,
};
use parking_lot::RwLock;
use rc_core::{APP_VERSION, ConnectionState, UiAction, UiSnapshot, UpdateState};

use crate::backdrop::BackdropRenderer;
use crate::icons::{IconKind, brand_logo_texture, paint_icon};
use crate::pages::home::HomeNavRequests;
use crate::pages::servers::ServersPageState;
use crate::pages::settings::SettingsPageState;
use crate::theme::{ThemePalette, font_body_sb, font_mono_bold, install_fonts};
use crate::widgets::{
    AnnouncementData, circle_glass_button, frosted_card, lerp_color, show_announcement_modal,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Home,
    Servers,
    Zapret,
    Traffic,
    Logs,
    Updates,
    Settings,
}

impl NavTab {
    const TOP_NAV: [(NavTab, IconKind, &str); 5] = [
        (NavTab::Home, IconKind::Home, "Главная"),
        (NavTab::Servers, IconKind::Servers, "Серверы"),
        (NavTab::Zapret, IconKind::Zapret, "Zapret 2.0"),
        (NavTab::Traffic, IconKind::Traffic, "Трафик приложений"),
        (NavTab::Logs, IconKind::Logs, "Логи"),
    ];

    const BOTTOM_NAV: [(NavTab, IconKind, &str); 2] = [
        (NavTab::Updates, IconKind::Updates, "Обновления"),
        (NavTab::Settings, IconKind::Settings, "Настройки"),
    ];
}

pub struct RemontyashApp {
    snapshot: Arc<RwLock<UiSnapshot>>,
    tx: Sender<UiAction>,
    backdrop: BackdropRenderer,
    tab: NavTab,
    page_anim: f32,
    servers_state: ServersPageState,
    settings_state: SettingsPageState,
    allow_exit: Arc<AtomicBool>,
    shutdown_done: Arc<AtomicBool>,
    announcement: AnnouncementData,
    announcement_open: bool,
    update_modal_dismissed: bool,
    last_downloaded_tag: Option<String>,
    minigames_state: crate::minigames::MinigamesState,
    mascot: crate::mascot::MascotPlayer,
    snow: crate::snow::SnowSystem,
    rounding_applied: bool,
    nav_pill_y: Option<f32>,
    active_tile_rect: Option<Rect>,
    last_tray_active: Option<bool>,
    on_connection_sync: Option<Box<dyn FnMut(bool)>>,
}

impl RemontyashApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        snapshot: Arc<RwLock<UiSnapshot>>,
        tx: Sender<UiAction>,
        allow_exit: Arc<AtomicBool>,
        shutdown_done: Arc<AtomicBool>,
    ) -> Self {
        install_fonts(&cc.egui_ctx);

        let mut visuals = egui::Visuals::dark();
        visuals.window_corner_radius = CornerRadius::same(14);
        visuals.panel_fill = Color32::TRANSPARENT;
        visuals.window_stroke = Stroke::NONE;
        visuals.window_shadow = Shadow::NONE;
        visuals.popup_shadow = Shadow::NONE;
        cc.egui_ctx.set_visuals(visuals);

        let announcement = AnnouncementData::default();
        let announcement_open = snapshot.read().settings.seen_announcement_id.as_deref()
            != Some(announcement.id.as_str());

        Self {
            snapshot,
            tx,
            backdrop: BackdropRenderer::default(),
            tab: NavTab::Home,
            page_anim: 1.0,
            servers_state: ServersPageState::default(),
            settings_state: SettingsPageState::default(),
            allow_exit,
            shutdown_done,
            announcement,
            announcement_open,
            update_modal_dismissed: false,
            last_downloaded_tag: None,
            minigames_state: crate::minigames::MinigamesState::default(),
            mascot: crate::mascot::MascotPlayer::default(),
            snow: crate::snow::SnowSystem::new(),
            rounding_applied: false,
            nav_pill_y: None,
            active_tile_rect: None,
            last_tray_active: None,
            on_connection_sync: None,
        }
    }

    pub fn with_tray_sync(mut self, f: Box<dyn FnMut(bool)>) -> Self {
        self.on_connection_sync = Some(f);
        self
    }

    fn switch_tab(&mut self, next: NavTab, _now: f64) {
        if self.tab != next {
            self.tab = next;
            self.page_anim = 0.0;
        }
    }
}

fn handle_window_resize(ctx: &egui::Context) {
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let screen = ctx.screen_rect();
    if !screen.is_positive() {
        return;
    }
    let edge = 6.0;
    let corner = 14.0;
    let left = (pos.x - screen.left()) <= edge;
    let right = (screen.right() - pos.x) <= edge;
    let top = (pos.y - screen.top()) <= edge;
    let bottom = (screen.bottom() - pos.y) <= edge;

    let near_left = (pos.x - screen.left()) <= corner;
    let near_right = (screen.right() - pos.x) <= corner;
    let near_top = (pos.y - screen.top()) <= corner;
    let near_bottom = (screen.bottom() - pos.y) <= corner;

    let hit = if (left && near_top) || (top && near_left) {
        Some((ResizeDirection::NorthWest, CursorIcon::ResizeNorthWest))
    } else if (right && near_top) || (top && near_right) {
        Some((ResizeDirection::NorthEast, CursorIcon::ResizeNorthEast))
    } else if (left && near_bottom) || (bottom && near_left) {
        Some((ResizeDirection::SouthWest, CursorIcon::ResizeSouthWest))
    } else if (right && near_bottom) || (bottom && near_right) {
        Some((ResizeDirection::SouthEast, CursorIcon::ResizeSouthEast))
    } else if top {
        Some((ResizeDirection::North, CursorIcon::ResizeNorth))
    } else if bottom {
        Some((ResizeDirection::South, CursorIcon::ResizeSouth))
    } else if left {
        Some((ResizeDirection::West, CursorIcon::ResizeWest))
    } else if right {
        Some((ResizeDirection::East, CursorIcon::ResizeEast))
    } else {
        None
    };

    if let Some((dir, icon)) = hit {
        ctx.set_cursor_icon(icon);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}

impl eframe::App for RemontyashApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0745, 0.0784, 0.0863, 1.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.rounding_applied {
            rc_core::win_sys::apply_window_rounding();
            self.rounding_applied = true;
        }

        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_exit.load(Ordering::SeqCst)
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        if !self.announcement_open
            && !ctx.input(|i| i.viewport().maximized.unwrap_or(false))
        {
            handle_window_resize(ctx);
        }

        let snap = self.snapshot.read().clone();
        let is_active = matches!(
            snap.connection,
            ConnectionState::Connected | ConnectionState::Connecting
        );
        if self.last_tray_active != Some(is_active) {
            self.last_tray_active = Some(is_active);
            if let Some(cb) = self.on_connection_sync.as_mut() {
                cb(is_active);
            }
        }
        let theme = ThemePalette::from_dark(snap.settings.dark_mode);

        // Enforce Stroke::NONE and Shadow::NONE while preserving visible label foreground strokes.
        let mut vis = if theme.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        vis.panel_fill = Color32::TRANSPARENT;
        vis.window_fill = theme.modal_bg;
        vis.window_stroke = Stroke::NONE;
        vis.window_shadow = Shadow::NONE;
        vis.popup_shadow = Shadow::NONE;
        vis.window_corner_radius = CornerRadius::same(14);
        vis.widgets.noninteractive.bg_stroke = Stroke::NONE;
        vis.widgets.inactive.bg_fill = theme.control_bg;
        vis.widgets.inactive.bg_stroke = Stroke::NONE;
        vis.widgets.hovered.bg_fill = theme.card_hover;
        vis.widgets.hovered.bg_stroke = Stroke::NONE;
        vis.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, theme.text_primary);
        vis.widgets.active.bg_fill = theme.card_hover;
        vis.widgets.active.bg_stroke = Stroke::NONE;
        vis.widgets.active.fg_stroke = Stroke::new(1.0_f32, theme.text_primary);
        vis.widgets.open.bg_fill = theme.card_hover;
        vis.widgets.open.bg_stroke = Stroke::NONE;
        vis.selection.bg_fill = theme.accent_soft;
        vis.selection.stroke = Stroke::new(0.0_f32, theme.text_primary);
        ctx.set_visuals(vis);

        let now = ctx.input(|i| i.time);
        // Frame-rate independent exponential smoothing of the page transition (120+ FPS safe).
        let dt = ctx.input(|i| i.unstable_dt).min(0.05);
        if 1.0 - self.page_anim > 0.001 {
            self.page_anim += (1.0 - self.page_anim) * (1.0 - (-dt * 20.0).exp());
            if 1.0 - self.page_anim > 0.001 {
                ctx.request_repaint();
            } else {
                self.page_anim = 1.0;
            }
        }
        let ease = self.page_anim.clamp(0.0, 1.0);

        let is_minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
        let needs_fast_repaint = !is_minimized
            && (snap.connection == ConnectionState::Connecting
                || snap.testing_delays
                || snap.updating_subs
                || (self.tab == NavTab::Traffic && snap.connection == ConnectionState::Connected)
                || (self.tab == NavTab::Updates
                    && matches!(
                        snap.update_state,
                        UpdateState::Checking
                            | UpdateState::Downloading { .. }
                            | UpdateState::Installing { .. }
                    )));
        let repaint_ms = if is_minimized {
            500
        } else if snap.settings.snow_enabled {
            16
        } else if needs_fast_repaint || (snap.settings.show_mascot && self.tab == NavTab::Home) {
            33
        } else {
            500
        };
        ctx.request_repaint_after(std::time::Duration::from_millis(repaint_ms));

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
            .show(ctx, |ui| {
                let full = ui.max_rect();
                self.backdrop.paint(
                    ctx,
                    ui.painter(),
                    full,
                    snap.settings.dark_mode,
                    snap.settings.backdrop_preset,
                    snap.settings.backdrop_intensity,
                    snap.settings.backdrop_animated,
                    &snap.connection,
                );
                self.snow.update(dt, full, snap.settings.snow_enabled);
                self.snow.paint_backdrop_snow(
                    ui.painter(),
                    full,
                    snap.settings.dark_mode,
                    snap.settings.snow_enabled,
                );

                let outer_pad = 12.0;
                let sidebar_w = 68.0;
                let body_rect = full.shrink(outer_pad);

                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(body_rect)
                        .layout(Layout::left_to_right(Align::Min)),
                );

                // Left Narrow Frosted Icon Sidebar (`width: 68px`, `radius: 22px`, `Stroke::NONE`)
                child.allocate_ui_with_layout(
                    vec2(sidebar_w, body_rect.height()),
                    Layout::top_down(Align::Center),
                    |ui| {
                        frosted_card(ui, &theme, 22.0, 12, |ui| {
                            ui.set_min_height((body_rect.height() - 24.0).max(200.0));
                            ui.set_width((sidebar_w - 24.0).max(40.0));

                            // Matte dark logo container (`38x38px`, `radius: 12px`, `#20232A`) so R relay pops sharply.
                            let (logo_r, logo_resp) =
                                ui.allocate_exact_size(vec2(38.0, 38.0), Sense::click());
                            ui.painter().rect_filled(
                                logo_r,
                                CornerRadius::same(12),
                                theme.logo_tile_bg,
                            );
                            ui.painter().image(
                                brand_logo_texture(ctx),
                                logo_r.shrink(3.0),
                                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                            if logo_resp.on_hover_text("Remontyash Relay").clicked() {
                                self.switch_tab(NavTab::Home, now);
                            }

                            ui.add_space(16.0);

                            self.active_tile_rect = None;
                            let pill_shape_idx = ui.painter().add(Shape::Noop);
                            let upd_badge = matches!(
                                snap.update_state,
                                UpdateState::Downloading { .. } | UpdateState::Downloaded { .. }
                            );

                            for (tab, icon, tip) in NavTab::TOP_NAV {
                                self.paint_nav_tile(ui, &theme, tab, icon, tip, false, now);
                                ui.add_space(6.0);
                            }

                            ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                                for (tab, icon, tip) in NavTab::BOTTOM_NAV.into_iter().rev() {
                                    let show_badge = tab == NavTab::Updates && upd_badge;
                                    self.paint_nav_tile(
                                        ui, &theme, tab, icon, tip, show_badge, now,
                                    );
                                    ui.add_space(6.0);
                                }
                            });

                            if let Some(target_r) = self.active_tile_rect {
                                let pill_y = self.nav_pill_y.get_or_insert(target_r.top());
                                *pill_y += (target_r.top() - *pill_y) * (1.0 - (-dt * 18.0).exp());
                                if (target_r.top() - *pill_y).abs() > 0.35 {
                                    ctx.request_repaint();
                                } else {
                                    *pill_y = target_r.top();
                                }
                                let pill_rect =
                                    Rect::from_min_size(pos2(target_r.left(), *pill_y), target_r.size());
                                ui.painter().set(
                                    pill_shape_idx,
                                    Shape::rect_filled(pill_rect, CornerRadius::same(14), theme.accent),
                                );
                            }
                        });
                    },
                );

                child.add_space(14.0);

                // Right Area: Top Bar + Page Content
                let right_w = (body_rect.width() - sidebar_w - 14.0).max(260.0);
                child.allocate_ui_with_layout(
                    vec2(right_w, body_rect.height()),
                    Layout::top_down(Align::Min),
                    |ui| {
                        let unread = snap.settings.seen_announcement_id.as_deref()
                            != Some(self.announcement.id.as_str());
                        self.paint_top_bar(ctx, ui, &theme, &snap, unread, now);
                        ui.add_space(12.0);

                        let page_rect = ui.available_rect_before_wrap();
                        let mut home_nav = HomeNavRequests::default();
                        ui.allocate_ui_with_layout(
                            page_rect.size(),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_clip_rect(page_rect);
                                ui.set_opacity(0.25 + 0.75 * ease);
                                let slide_y = (1.0 - ease) * 10.0;
                                if slide_y > 0.1 {
                                    ui.add_space(slide_y);
                                }
                                match self.tab {
                                    NavTab::Home => pages::home::render(
                                        ui,
                                        &theme,
                                        &snap,
                                        &self.tx,
                                        &mut home_nav,
                                        &mut self.minigames_state,
                                        &mut self.mascot,
                                    ),
                                    NavTab::Servers => pages::servers::render(
                                        ui,
                                        &theme,
                                        &snap,
                                        &mut self.servers_state,
                                        &self.tx,
                                    ),
                                    NavTab::Zapret => {
                                        pages::zapret::render(ui, &theme, &snap, &self.tx)
                                    }
                                    NavTab::Traffic => pages::traffic::render(ui, &theme, &snap),
                                    NavTab::Logs => {
                                        pages::logs::render(ui, &theme, &snap, &self.tx)
                                    }
                                    NavTab::Updates => {
                                        pages::updates::render(ui, &theme, &snap, &self.tx)
                                    }
                                    NavTab::Settings => {
                                        pages::settings::render(
                                            ui,
                                            &theme,
                                            &snap,
                                            &mut self.settings_state,
                                            &self.tx,
                                        );
                                        if self.settings_state.clear_snow_requested {
                                            self.snow.clear_drifts();
                                            self.settings_state.clear_snow_requested = false;
                                        }
                                    }
                                }
                            },
                        );

                        if home_nav.open_servers {
                            self.switch_tab(NavTab::Servers, now);
                        } else if home_nav.open_zapret {
                            self.switch_tab(NavTab::Zapret, now);
                        } else if home_nav.open_traffic {
                            self.switch_tab(NavTab::Traffic, now);
                        } else if home_nav.open_settings {
                            self.switch_tab(NavTab::Settings, now);
                        }
                    },
                );
            });

        self.snow.paint_foreground_snow_and_drifts(
            ctx,
            ctx.screen_rect(),
            snap.settings.dark_mode,
            snap.settings.snow_enabled,
        );

        if show_announcement_modal(ctx, &theme, &self.announcement, self.announcement_open) {
            self.announcement_open = false;
            let _ = self
                .tx
                .send(UiAction::MarkAnnouncementRead(self.announcement.id.clone()));
        }

        // Reset dismissal automatically if a newer tag finishes downloading
        if let UpdateState::Downloaded { ref tag, .. } = snap.update_state {
            if self.last_downloaded_tag.as_deref() != Some(tag.as_str()) {
                self.last_downloaded_tag = Some(tag.clone());
                self.update_modal_dismissed = false;
            }
        }

        // In-app 1-click installer modal once the update package has downloaded in background
        if !self.announcement_open {
            match &snap.update_state {
                UpdateState::Downloaded { tag, notes, .. } if !self.update_modal_dismissed => {
                    let screen = ctx.screen_rect();
                    egui::Area::new(Id::new("rc-auto-update-backdrop"))
                        .order(egui::Order::Foreground)
                        .fixed_pos(screen.min)
                        .show(ctx, |ui| {
                            let (r, _) = ui.allocate_exact_size(screen.size(), Sense::click());
                            ui.painter().rect_filled(
                                r,
                                CornerRadius::ZERO,
                                Color32::from_rgba_unmultiplied(0, 0, 0, 150),
                            );
                        });
                    egui::Area::new(Id::new("rc-auto-update-modal"))
                        .order(egui::Order::Tooltip)
                        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
                        .show(ctx, |ui| {
                            egui::Frame::NONE
                                .fill(theme.modal_bg)
                                .corner_radius(CornerRadius::same(22))
                                .stroke(Stroke::NONE)
                                .inner_margin(egui::Margin::same(22))
                                .show(ui, |ui| {
                                    ui.set_width(440.0);
                                    ui.label(
                                        egui::RichText::new("ОБНОВЛЕНИЕ ГОТОВО К УСТАНОВКЕ")
                                            .font(crate::theme::font_mono(11.0))
                                            .color(theme.accent),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        egui::RichText::new(format!("Remontyash Relay {tag}"))
                                            .font(crate::theme::font_display(19.0))
                                            .color(theme.text_primary),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "Текущая версия: v{APP_VERSION} → Новая: {tag}"
                                        ))
                                        .font(crate::theme::font_body(12.5))
                                        .color(theme.text_secondary),
                                    );
                                    if !notes.trim().is_empty() {
                                        ui.add_space(10.0);
                                        crate::widgets::nested_card(ui, &theme, 14.0, 12, |ui| {
                                            ui.label(
                                                egui::RichText::new(
                                                    notes
                                                        .trim()
                                                        .chars()
                                                        .take(360)
                                                        .collect::<String>(),
                                                )
                                                .font(crate::theme::font_body(12.0))
                                                .color(theme.text_secondary),
                                            );
                                        });
                                    }
                                    ui.add_space(14.0);
                                    ui.horizontal(|ui| {
                                        if crate::widgets::accent_pill_button(
                                            ui,
                                            &theme,
                                            "Установить обновление",
                                            vec2(214.0, 38.0),
                                        )
                                        .clicked()
                                        {
                                            let _ = self.tx.send(UiAction::InstallDownloadedUpdate);
                                        }
                                        ui.add_space(8.0);
                                        if crate::widgets::glass_pill_button(
                                            ui,
                                            &theme,
                                            "Позже",
                                            vec2(100.0, 38.0),
                                        )
                                        .clicked()
                                        {
                                            self.update_modal_dismissed = true;
                                        }
                                    });
                                });
                        });
                }
                UpdateState::Installing { tag } => {
                    let screen = ctx.screen_rect();
                    egui::Area::new(Id::new("rc-auto-update-backdrop"))
                        .order(egui::Order::Foreground)
                        .fixed_pos(screen.min)
                        .show(ctx, |ui| {
                            let (r, _) = ui.allocate_exact_size(screen.size(), Sense::click());
                            ui.painter().rect_filled(
                                r,
                                CornerRadius::ZERO,
                                Color32::from_rgba_unmultiplied(0, 0, 0, 150),
                            );
                        });
                    egui::Area::new(Id::new("rc-auto-update-modal"))
                        .order(egui::Order::Tooltip)
                        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
                        .show(ctx, |ui| {
                            egui::Frame::NONE
                                .fill(theme.modal_bg)
                                .corner_radius(CornerRadius::same(22))
                                .stroke(Stroke::NONE)
                                .inner_margin(egui::Margin::same(22))
                                .show(ui, |ui| {
                                    ui.set_width(380.0);
                                    ui.label(
                                        egui::RichText::new("УСТАНОВКА ОБНОВЛЕНИЯ")
                                            .font(crate::theme::font_mono(11.0))
                                            .color(theme.accent),
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        egui::RichText::new(format!("Запускаем установщик {tag}..."))
                                            .font(crate::theme::font_display(17.5))
                                            .color(theme.text_primary),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        egui::RichText::new(
                                            "VPN и системный прокси безопасно отключаются перед обновлением.",
                                        )
                                        .font(crate::theme::font_body(12.5))
                                        .color(theme.text_secondary),
                                    );
                                });
                        });
                }
                _ => {}
            }
        }

        self.minigames_state.show_modal(ctx, &theme);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.tx.send(UiAction::Shutdown);
        let start = std::time::Instant::now();
        while !self.shutdown_done.load(Ordering::SeqCst)
            && start.elapsed() < std::time::Duration::from_millis(1500)
        {
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        rc_core::win_sys::emergency_cleanup();
    }
}

impl RemontyashApp {
    #[allow(clippy::too_many_arguments)]
    fn paint_nav_tile(
        &mut self,
        ui: &mut Ui,
        theme: &ThemePalette,
        tab: NavTab,
        icon: IconKind,
        tooltip: &str,
        badge: bool,
        now: f64,
    ) {
        let active = self.tab == tab;
        let (rect, resp) = ui.allocate_exact_size(vec2(42.0, 42.0), Sense::click());
        let hover_t = ui.ctx().animate_bool_with_time(
            Id::new(("nav-tile-hover", icon as u8)),
            resp.hovered(),
            0.14,
        );
        let active_t = ui.ctx().animate_bool_with_time(
            Id::new(("nav-tile-active", icon as u8)),
            active,
            0.16,
        );

        let bg = lerp_color(
            Color32::TRANSPARENT,
            theme.hover_tint,
            hover_t * (1.0 - active_t),
        );
        if bg.a() > 0 {
            ui.painter().rect_filled(rect, CornerRadius::same(14), bg);
        }
        let fg = lerp_color(
            lerp_color(theme.text_secondary, theme.text_primary, hover_t),
            theme.on_accent,
            active_t,
        );
        paint_icon(ui.painter(), rect.shrink(11.0), icon, fg);
        if active {
            self.active_tile_rect = Some(rect);
            ui.painter().circle_filled(
                pos2(rect.right() - 8.0, rect.top() + 8.0),
                2.8,
                theme.accent_dot,
            );
        } else if badge {
            ui.painter().circle_filled(
                pos2(rect.right() - 8.0, rect.top() + 8.0),
                3.2,
                theme.accent,
            );
        }
        if resp.on_hover_text(tooltip).clicked() {
            self.switch_tab(tab, now);
        }
    }

    fn paint_top_bar(
        &mut self,
        ctx: &egui::Context,
        ui: &mut Ui,
        theme: &ThemePalette,
        snap: &UiSnapshot,
        unread_announcement: bool,
        now: f64,
    ) {
        let top_h = 38.0;
        let (bar_rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), top_h), Sense::hover());

        let right_controls_w = 192.0;
        let max_pill_w = (bar_rect.width() - right_controls_w - 16.0).max(120.0);
        let sub_label = snap
            .subscriptions
            .first()
            .map(|s| s.name.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("Профиль TheFunder");
        let display_sub: String = sub_label.chars().take(18).collect();
        let pill_w = (90.0 + display_sub.chars().count() as f32 * 7.2).clamp(120.0, max_pill_w);
        let drag_rect = Rect::from_min_max(
            pos2(bar_rect.left() + pill_w + 8.0, bar_rect.top()),
            pos2(
                (bar_rect.right() - right_controls_w).max(bar_rect.left() + pill_w + 8.0),
                bar_rect.bottom(),
            ),
        );
        if drag_rect.width() > 24.0 {
            let drag_resp =
                ui.interact(drag_rect, Id::new("rc-topbar-drag"), Sense::click_and_drag());
            if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            if drag_resp.double_clicked() {
                let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
            }
        }

        // Left: Borderless Frosted Profile Pill (`height: 36px`, `radius: 999px`)
        let pill_rect = Rect::from_min_size(
            pos2(bar_rect.left(), bar_rect.center().y - 18.0),
            vec2(pill_w, 36.0),
        );
        let pill_resp = ui.interact(pill_rect, Id::new("rc-profile-pill"), Sense::click());
        let pill_hover = ctx.animate_bool_with_time(
            Id::new("rc-profile-hover"),
            pill_resp.hovered(),
            0.14,
        );
        let pill_bg = lerp_color(theme.card_l1, theme.card_hover, pill_hover);
        ui.painter()
            .rect_filled(pill_rect, CornerRadius::same(255), pill_bg);

        let av_center = pos2(pill_rect.left() + 18.0, pill_rect.center().y);
        ui.painter().circle_filled(av_center, 12.0, theme.accent);
        ui.painter().text(
            av_center,
            Align2::CENTER_CENTER,
            "TF",
            font_mono_bold(10.5),
            theme.on_accent,
        );
        let pill_text_clip = Rect::from_min_max(
            pos2(pill_rect.left() + 36.0, pill_rect.top()),
            pos2((pill_rect.right() - 26.0).max(pill_rect.left() + 40.0), pill_rect.bottom()),
        );
        ui.painter().with_clip_rect(pill_text_clip).text(
            pos2(pill_rect.left() + 38.0, pill_rect.center().y),
            Align2::LEFT_CENTER,
            &display_sub,
            font_body_sb(12.5),
            theme.text_primary,
        );
        paint_icon(
            ui.painter(),
            Rect::from_center_size(
                pos2(pill_rect.right() - 16.0, pill_rect.center().y),
                vec2(12.0, 12.0),
            ),
            IconKind::ChevronDown,
            theme.text_muted,
        );
        if pill_resp.clicked() {
            self.switch_tab(NavTab::Servers, now);
        }

        // Right controls: Bell (`34x34`), Theme (`34x34`), Window Capsule (`102x34`, `Stroke::NONE`)
        let cy = bar_rect.center().y;
        let capsule_rect = Rect::from_center_size(
            pos2(bar_rect.right() - 51.0, cy),
            vec2(102.0, 34.0),
        );
        ui.painter()
            .rect_filled(capsule_rect, CornerRadius::same(255), theme.card_l1);

        let seg_w = 34.0;
        let mut hovered_slot: Option<usize> = None;
        let slots = [
            (0, IconKind::Minimize, theme.text_secondary),
            (1, IconKind::Maximize, theme.text_secondary),
            (2, IconKind::Close, theme.close_icon),
        ];

        for (idx, _icon, _col) in slots {
            let s_rect = Rect::from_min_size(
                pos2(capsule_rect.left() + idx as f32 * seg_w, capsule_rect.top()),
                vec2(seg_w, 34.0),
            );
            let s_resp = ui.interact(s_rect, Id::new(("tb-win-slot", idx)), Sense::hover());
            if s_resp.hovered() {
                hovered_slot = Some(idx);
            }
        }

        let hover_active = ctx.animate_bool_with_time(
            Id::new("tb-win-hover-vis"),
            hovered_slot.is_some(),
            0.14,
        );
        let prev_idx = ctx.data(|d| d.get_temp::<f32>(Id::new("tb-win-last-idx")).unwrap_or(0.0));
        let target_idx = hovered_slot.map(|v| v as f32).unwrap_or(prev_idx);
        if hovered_slot.is_some() {
            ctx.data_mut(|d| d.insert_temp(Id::new("tb-win-last-idx"), target_idx));
        }
        let anim_slot = ctx.animate_value_with_time(Id::new("tb-win-slot-pos"), target_idx, 0.16);
        if hover_active > 0.01 {
            let cx = capsule_rect.left() + (anim_slot + 0.5) * seg_w;
            let base_c = if hovered_slot == Some(2) || anim_slot > 1.5 {
                theme.close_hover_bg
            } else {
                theme.hover_tint
            };
            let animated_col = Color32::from_rgba_unmultiplied(
                base_c.r(),
                base_c.g(),
                base_c.b(),
                ((base_c.a() as f32) * hover_active) as u8,
            );
            ui.painter()
                .circle_filled(pos2(cx, capsule_rect.center().y), 14.0, animated_col);
        }

        for (idx, icon, icon_col) in slots {
            let s_rect = Rect::from_min_size(
                pos2(capsule_rect.left() + idx as f32 * seg_w, capsule_rect.top()),
                vec2(seg_w, 34.0),
            );
            let s_resp = ui.interact(s_rect, Id::new(("tb-win-click", idx)), Sense::click());
            paint_icon(ui.painter(), s_rect.shrink(9.5), icon, icon_col);
            if s_resp.clicked() {
                match idx {
                    0 => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                    1 => {
                        let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                    }
                    _ => ctx.send_viewport_cmd(ViewportCommand::Visible(false)),
                }
            }
        }

        // Theme switch circular glass button (`34x34`)
        let theme_rect =
            Rect::from_center_size(pos2(capsule_rect.left() - 25.0, cy), vec2(34.0, 34.0));
        let mut child_r = ui.new_child(egui::UiBuilder::new().max_rect(theme_rect));
        if circle_glass_button(
            &mut child_r,
            theme,
            Id::new("tb-theme-btn"),
            34.0,
            if snap.settings.dark_mode {
                IconKind::Sun
            } else {
                IconKind::Moon
            },
            theme.text_secondary,
            Some(theme.card_l1),
        )
        .on_hover_text("Переключить тему")
        .clicked()
        {
            let _ = self.tx.send(UiAction::SetDarkMode(!snap.settings.dark_mode));
        }

        // Bell notification circular glass button (`34x34`) with `#10B981` unread dot
        let bell_rect =
            Rect::from_center_size(pos2(theme_rect.left() - 25.0, cy), vec2(34.0, 34.0));
        let mut child_b = ui.new_child(egui::UiBuilder::new().max_rect(bell_rect));
        let bell_resp = circle_glass_button(
            &mut child_b,
            theme,
            Id::new("tb-bell-btn"),
            34.0,
            IconKind::Bell,
            theme.text_secondary,
            Some(theme.card_l1),
        );
        if unread_announcement {
            ui.painter().circle_filled(
                pos2(bell_rect.right() - 7.0, bell_rect.top() + 7.0),
                3.2,
                theme.accent,
            );
        }
        if bell_resp.on_hover_text("Уведомления").clicked() {
            self.announcement_open = true;
        }
    }
}
