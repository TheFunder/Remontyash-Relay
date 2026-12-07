use std::sync::mpsc::Sender;
use std::time::{SystemTime, UNIX_EPOCH};

use egui::{
    Align, Align2, CornerRadius, Id, Label, Layout, Rect, RichText, ScrollArea, Sense, Ui, pos2,
    vec2,
};
use rc_core::{ConnectionMode, ConnectionState, RoutingMode, UiAction, UiSnapshot};

use crate::icons::{IconKind, paint_country_flag_circle, paint_icon};
use crate::theme::{ThemePalette, font_body, font_body_sb, font_display, font_mono};
use crate::widgets::{
    accent_pill_button, circle_glass_button, format_duration, format_rate, frosted_card,
    glass_pill_button, lerp_color, muted_pill_button, nested_card, smooth_u64, status_dot,
    toggle_switch,
};

#[derive(Default)]
pub struct HomeNavRequests {
    pub open_servers: bool,
    pub open_zapret: bool,
    pub open_traffic: bool,
    pub open_settings: bool,
}

pub fn render(
    ui: &mut Ui,
    theme: &ThemePalette,
    snap: &UiSnapshot,
    tx: &Sender<UiAction>,
    nav: &mut HomeNavRequests,
    minigames: &mut crate::minigames::MinigamesState,
    mascot: &mut crate::mascot::MascotPlayer,
) {
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if snap.settings.show_mascot {
            ui.add_space(26.0);
        }
        ui.horizontal(|ui| {
            if snap.settings.show_mascot {
                ui.add_space(60.0);
            }
            ui.label(
                RichText::new("Remontyash Relay")
                    .font(font_display(20.0))
                    .color(theme.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Subtle, barely noticeable toggle button for mini-games & calculator
                let (br, bresp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                let alpha = if minigames.panel_open {
                    190
                } else if bresp.hovered() {
                    150
                } else {
                    42
                };
                let bg = if minigames.panel_open || bresp.hovered() {
                    theme.card_l2
                } else {
                    egui::Color32::from_rgba_unmultiplied(
                        theme.card_l2.r(),
                        theme.card_l2.g(),
                        theme.card_l2.b(),
                        alpha,
                    )
                };
                ui.painter().circle_filled(br.center(), 13.0, bg);
                let fg = if minigames.panel_open {
                    theme.accent
                } else {
                    egui::Color32::from_rgba_unmultiplied(
                        theme.text_muted.r(),
                        theme.text_muted.g(),
                        theme.text_muted.b(),
                        alpha.saturating_add(45),
                    )
                };
                ui.painter().text(
                    br.center(),
                    Align2::CENTER_CENTER,
                    "✦",
                    font_body_sb(12.0),
                    fg,
                );
                if bresp
                    .on_hover_text("Мини-игры и калькулятор")
                    .clicked()
                {
                    minigames.panel_open = !minigames.panel_open;
                }
            });
        });
        ui.add_space(12.0);

        let active_node = snap.connected_server.as_ref().or_else(|| {
            snap.settings
                .selected_server_id
                .as_ref()
                .and_then(|id| snap.nodes.iter().find(|n| &n.id == id))
                .or_else(|| snap.nodes.first())
        });

        // Main 2-column Frosted Glass Card (`radius: 24px`, `padding: 20px`, `Stroke::NONE`)
        let main_card_top_left = ui.cursor().min;
        frosted_card(ui, theme, 24.0, 20, |ui| {
            let gap = 16.0;
            let total_w = ui.available_width().max(320.0);
            let left_w = ((total_w - gap) * 0.54).floor();
            let right_w = (total_w - gap - left_w).max(200.0);

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                // LEFT COLUMN (1.15fr)
                ui.allocate_ui_with_layout(
                    vec2(left_w, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_max_width(left_w);
                        // 1. Top Status + Session Timer row
                        let (dot_col, status_label) = match &snap.connection {
                            ConnectionState::Disconnected => {
                                (theme.text_muted, "Отключено".to_string())
                            }
                            ConnectionState::Connecting => {
                                (theme.warn, "Подключение к узлу...".to_string())
                            }
                            ConnectionState::Connected => (
                                theme.accent,
                                format!("Подключено ({})", snap.settings.connection_mode.label()),
                            ),
                            ConnectionState::Error(err) => (theme.danger, err.clone()),
                        };

                        let elapsed_secs = match (&snap.connection, snap.connected_since) {
                            (ConnectionState::Connected, Some(since)) => {
                                let now = SystemTime::now()
                                    .duration_since(UNIX_EPOCH)
                                    .map(|d| d.as_secs() as i64)
                                    .unwrap_or(since);
                                (now - since).max(0)
                            }
                            _ => 0,
                        };
                        let timer_str = format_duration(elapsed_secs);

                        ui.horizontal(|ui| {
                            if snap.settings.show_mascot {
                                ui.add_space(10.0);
                            }
                            status_dot(ui, dot_col);
                            let label_w = (ui.available_width() - 100.0).max(80.0);
                            ui.allocate_ui_with_layout(
                                vec2(label_w, 20.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.add(
                                        Label::new(
                                            RichText::new(&status_label).font(font_body_sb(13.0)).color(
                                                if matches!(snap.connection, ConnectionState::Error(_)) {
                                                    theme.danger
                                                } else {
                                                    theme.text_secondary
                                                },
                                            ),
                                        )
                                        .truncate(),
                                    );
                                },
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(timer_str)
                                        .font(font_mono(13.0))
                                        .color(theme.text_muted),
                                );
                            });
                        });

                        ui.add_space(16.0);

                        // 2. Active Server Row (`34x34` circular flag + truncated name + protocol capsule + star)
                        if let Some(node) = active_node {
                            let chip_label = match &node.obfs {
                                Some(o) if o.kind.eq_ignore_ascii_case("gecko") => {
                                    "HY2 Gecko".to_string()
                                }
                                Some(o) => format!("{} {}", node.protocol.badge(), o.kind),
                                None if node.reality.is_some() => {
                                    format!("{} REALITY", node.protocol.badge())
                                }
                                None => node.protocol.badge().to_string(),
                            };
                            let chip_text_w = ui
                                .painter()
                                .layout_no_wrap(chip_label.clone(), font_mono(11.0), theme.chip_fg)
                                .size()
                                .x;
                            let chip_pill_w = chip_text_w + 20.0;
                            let row_avail = ui.available_width();
                            // Strict budget: flag(34) + gap(8) + chip_pill_w + star(26) + spacing(24)
                            let name_w = (row_avail - 34.0 - chip_pill_w - 26.0 - 60.0).max(60.0);

                            ui.horizontal(|ui| {
                                let (fr, _) =
                                    ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                                paint_country_flag_circle(
                                    ui.painter(),
                                    fr.center(),
                                    17.0,
                                    node.country_code.as_deref(),
                                );
                                ui.add_space(6.0);

                                let clean_name = rc_core::clean_node_display_name(
                                    &node.name,
                                    node.country_code.as_deref(),
                                );
                                ui.allocate_ui_with_layout(
                                    vec2(name_w, 30.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.add(
                                            Label::new(
                                                RichText::new(&clean_name)
                                                    .font(font_body_sb(21.0))
                                                    .color(theme.text_primary),
                                            )
                                            .truncate(),
                                        );
                                    },
                                );

                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let is_fav = snap
                                        .settings
                                        .favorite_server_ids
                                        .iter()
                                        .any(|id| id == &node.id);
                                    let (sr, sresp) =
                                        ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                                    paint_icon(
                                        ui.painter(),
                                        sr.shrink(4.0),
                                        if is_fav {
                                            IconKind::StarFilled
                                        } else {
                                            IconKind::Star
                                        },
                                        if is_fav {
                                            theme.accent
                                        } else {
                                            theme.text_muted
                                        },
                                    );
                                    if sresp.clicked() {
                                        let _ = tx.send(UiAction::ToggleFavoriteServer(node.id.clone()));
                                    }

                                    ui.add_space(4.0);
                                    egui::Frame::NONE
                                        .fill(theme.chip_bg)
                                        .corner_radius(CornerRadius::same(255))
                                        .inner_margin(egui::Margin::symmetric(10, 4))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(&chip_label)
                                                    .font(font_mono(11.0))
                                                    .color(theme.chip_fg),
                                            );
                                        });
                                });
                            });
                        } else {
                            ui.horizontal(|ui| {
                                let (fr, _) =
                                    ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
                                paint_country_flag_circle(ui.painter(), fr.center(), 17.0, None);
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new("Сервер не выбран")
                                        .font(font_body_sb(21.0))
                                        .color(theme.text_primary),
                                );
                            });
                        }

                        ui.add_space(16.0);

                        // 3. Clickable Frosted Server Selector (`height: 44px`, `radius: 14px`, `Stroke::NONE`)
                        let (sel_rect, sel_resp) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
                        let sel_hover = ui.ctx().animate_bool_with_time(
                            Id::new("home-srv-sel-hover"),
                            sel_resp.hovered(),
                            0.14,
                        );
                        let sel_bg = lerp_color(theme.card_l2, theme.card_hover, sel_hover);
                        ui.painter()
                            .rect_filled(sel_rect, CornerRadius::same(14), sel_bg);
                        paint_icon(
                            ui.painter(),
                            Rect::from_center_size(
                                pos2(sel_rect.left() + 22.0, sel_rect.center().y),
                                vec2(16.0, 16.0),
                            ),
                            IconKind::Search,
                            theme.text_muted,
                        );
                        ui.painter().text(
                            pos2(sel_rect.left() + 42.0, sel_rect.center().y),
                            Align2::LEFT_CENTER,
                            "Выбрать сервер или подписку...",
                            font_body(13.5),
                            theme.text_secondary,
                        );
                        paint_icon(
                            ui.painter(),
                            Rect::from_center_size(
                                pos2(sel_rect.right() - 18.0, sel_rect.center().y),
                                vec2(14.0, 14.0),
                            ),
                            IconKind::ChevronRight,
                            theme.text_muted,
                        );
                        if sel_resp.clicked() {
                            nav.open_servers = true;
                        }

                        ui.add_space(16.0);

                        // 4. Bottom Action Row (`Disconnect` / `Connect` pill + `46x46` Restart button)
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            let is_active = matches!(
                                snap.connection,
                                ConnectionState::Connected | ConnectionState::Connecting
                            );
                            let main_btn_w = (ui.available_width() - 56.0).max(120.0);
                            if is_active {
                                let disc_resp = muted_pill_button(
                                    ui,
                                    theme,
                                    "Отключить",
                                    font_body_sb(14.0),
                                    vec2(main_btn_w, 46.0),
                                );
                                if snap.connection == ConnectionState::Connecting {
                                    // Smooth breathing shimmer sweep while Citrus negotiates handshake
                                    let t = ui.ctx().input(|i| i.time);
                                    let pulse = 0.5 + 0.5 * (t as f32 * 4.2).sin();
                                    let sweep_alpha = (18.0 + 26.0 * pulse) as u8;
                                    ui.painter().rect_filled(
                                        disc_resp.rect,
                                        CornerRadius::same(14),
                                        egui::Color32::from_rgba_unmultiplied(
                                            theme.accent.r(),
                                            theme.accent.g(),
                                            theme.accent.b(),
                                            sweep_alpha,
                                        ),
                                    );
                                    ui.ctx().request_repaint();
                                }
                                if disc_resp.clicked() {
                                    let _ = tx.send(UiAction::Disconnect);
                                }
                            } else if snap.nodes.is_empty() {
                                if accent_pill_button(
                                    ui,
                                    theme,
                                    "Добавить сервер",
                                    vec2(main_btn_w, 46.0),
                                )
                                .clicked()
                                {
                                    nav.open_servers = true;
                                }
                            } else if accent_pill_button(
                                ui,
                                theme,
                                "Подключить",
                                vec2(main_btn_w, 46.0),
                            )
                            .clicked()
                            {
                                let _ = tx.send(UiAction::ConnectSelected);
                            }

                            if circle_glass_button(
                                ui,
                                theme,
                                Id::new("home-restart-core"),
                                46.0,
                                IconKind::Restart,
                                theme.text_primary,
                                Some(theme.control_bg),
                            )
                            .clicked()
                            {
                                let _ = tx.send(UiAction::RestartCore);
                            }
                        });

                        if !snap.is_admin {
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                let warn_w = (ui.available_width() - 128.0).max(120.0);
                                ui.allocate_ui_with_layout(
                                    vec2(warn_w, 28.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.add(
                                            Label::new(
                                                RichText::new("Для VPN (TUN) и Zapret нужны права UAC")
                                                    .font(font_body(12.0))
                                                    .color(theme.warn),
                                            )
                                            .truncate(),
                                        );
                                    },
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if glass_pill_button(
                                        ui,
                                        theme,
                                        "Повысить UAC",
                                        vec2(118.0, 28.0),
                                    )
                                    .clicked()
                                    {
                                        let _ = tx.send(UiAction::RelaunchElevated);
                                    }
                                });
                            });
                        }
                    },
                );

                // RIGHT COLUMN (1fr — 3 stacked L2 glass switch cards, `radius: 16px`, `Stroke::NONE`)
                ui.allocate_ui_with_layout(
                    vec2(right_w, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_max_width(right_w);
                        let tun_on = snap.settings.connection_mode == ConnectionMode::VpnTun;
                        let (tun_toggled, tun_gear) = render_switch_tile(
                            ui,
                            theme,
                            Id::new("home-sw-tun"),
                            "Режим VPN (TUN)",
                            "Перехват системного сетевого трафика",
                            tun_on,
                        );
                        if tun_toggled {
                            let next = if tun_on {
                                ConnectionMode::SystemProxy
                            } else {
                                ConnectionMode::VpnTun
                            };
                            let _ = tx.send(UiAction::SetConnectionMode(next));
                        }
                        if tun_gear {
                            nav.open_settings = true;
                        }

                        ui.add_space(10.0);

                        let smart_on = snap.settings.routing_mode == RoutingMode::AllExceptRu;
                        let (smart_toggled, smart_gear) = render_switch_tile(
                            ui,
                            theme,
                            Id::new("home-sw-smart"),
                            "Умный обход (Без РФ)",
                            "Прямой маршрут для банков и сервисов РФ",
                            smart_on,
                        );
                        if smart_toggled {
                            let next = if smart_on {
                                RoutingMode::Global
                            } else {
                                RoutingMode::AllExceptRu
                            };
                            let _ = tx.send(UiAction::SetRoutingMode(next));
                        }
                        if smart_gear {
                            nav.open_settings = true;
                        }

                        ui.add_space(10.0);

                        let zap_sub = format!("Стратегия: {}", snap.settings.selected_zapret_preset);
                        let (zap_toggled, zap_gear) = render_switch_tile(
                            ui,
                            theme,
                            Id::new("home-sw-zapret"),
                            "Zapret 2.0.0",
                            &zap_sub,
                            snap.settings.zapret_enabled,
                        );
                        if zap_toggled {
                            let _ = tx.send(UiAction::ToggleZapret(!snap.settings.zapret_enabled));
                        }
                        if zap_gear {
                            nav.open_zapret = true;
                        }
                    },
                );
            });
        });

        if snap.settings.show_mascot {
            mascot.paint_sitting_on_panel(ui.ctx(), ui.painter(), main_card_top_left);
        }

        ui.add_space(20.0);
        ui.label(
            RichText::new("Телеметрия и инструменты")
                .font(font_display(17.0))
                .color(theme.text_primary),
        );
        ui.add_space(12.0);

        // Bottom 3 Equal Frosted Telemetry Cards (`radius: 20px`, `height: 152px`, bottom-aligned `34px` pills)
        let col_gap = 12.0;
        let card_w = ((ui.available_width() - col_gap * 2.0) / 3.0).floor().max(150.0);
        let tile_inner_h = 168.0;

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = col_gap;

            // Card 1: Channel Speed
            ui.allocate_ui_with_layout(vec2(card_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_max_width(card_w);
                frosted_card(ui, theme, 20.0, 16, |ui| {
                    ui.set_max_width((card_w - 32.0).max(110.0));
                    ui.set_min_height(tile_inner_h);
                    ui.horizontal(|ui| {
                        circle_glass_badge(ui, theme, IconKind::ArrowUpDown);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.add(
                                Label::new(
                                    RichText::new("Скорость канала")
                                        .font(font_body_sb(14.0))
                                        .color(theme.text_primary),
                                )
                                .truncate(),
                            );
                            ui.add(
                                Label::new(
                                    RichText::new("Живой поток ядра")
                                        .font(font_body(12.0))
                                        .color(theme.text_muted),
                                )
                                .truncate(),
                            );
                        });
                    });
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        let (ar1, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        paint_icon(ui.painter(), ar1, IconKind::ArrowDown, theme.accent);
                        let down_smooth =
                            smooth_rate_bps(ui.ctx(), "home-smooth-down", snap.download_bps);
                        let down_txt = format_rate(down_smooth);
                        ui.allocate_ui_with_layout(
                            vec2(76.0, 18.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.label(
                                    RichText::new(down_txt)
                                        .font(font_mono(13.0))
                                        .color(theme.text_primary),
                                );
                            },
                        );
                        ui.label(RichText::new("•").font(font_mono(12.0)).color(theme.text_muted));
                        let (ar2, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        paint_icon(ui.painter(), ar2, IconKind::ArrowUp, theme.text_secondary);
                        let up_smooth =
                            smooth_rate_bps(ui.ctx(), "home-smooth-up", snap.upload_bps);
                        let up_txt = format_rate(up_smooth);
                        ui.allocate_ui_with_layout(
                            vec2(76.0, 18.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.label(
                                    RichText::new(up_txt)
                                        .font(font_mono(13.0))
                                        .color(theme.text_secondary),
                                );
                            },
                        );
                    });

                    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                        let lbl = format!("Трафик ({})", snap.app_traffic.len());
                        if glass_pill_button(ui, theme, &lbl, vec2(ui.available_width(), 34.0))
                            .clicked()
                        {
                            nav.open_traffic = true;
                        }
                    });
                });
            });

            // Card 2: Zapret 2.0 Presets
            ui.allocate_ui_with_layout(vec2(card_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_max_width(card_w);
                frosted_card(ui, theme, 20.0, 16, |ui| {
                    ui.set_max_width((card_w - 32.0).max(110.0));
                    ui.set_min_height(tile_inner_h);
                    ui.horizontal(|ui| {
                        circle_glass_badge(ui, theme, IconKind::Sliders);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.add(
                                Label::new(
                                    RichText::new("Пресеты Zapret 2.0")
                                        .font(font_body_sb(14.0))
                                        .color(theme.text_primary),
                                )
                                .truncate(),
                            );
                            ui.add(
                                Label::new(
                                    RichText::new("Движок winws2.exe")
                                        .font(font_body(12.0))
                                        .color(theme.text_muted),
                                )
                                .truncate(),
                            );
                        });
                    });
                    ui.add_space(14.0);
                    let status_line = if snap.zapret_running {
                        format!(
                            "{} стратегий • {}",
                            snap.zapret_presets.len(),
                            snap.active_zapret_preset.as_deref().unwrap_or("ALT")
                        )
                    } else {
                        format!("{} стратегий • Готов", snap.zapret_presets.len())
                    };
                    ui.add(
                        Label::new(
                            RichText::new(status_line)
                                .font(font_mono(12.5))
                                .color(if snap.zapret_running {
                                    theme.accent
                                } else {
                                    theme.text_secondary
                                }),
                        )
                        .truncate(),
                    );

                    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                        if glass_pill_button(
                            ui,
                            theme,
                            "Настроить DPI",
                            vec2(ui.available_width(), 34.0),
                        )
                        .clicked()
                        {
                            nav.open_zapret = true;
                        }
                    });
                });
            });

            // Card 3: Node Delay
            ui.allocate_ui_with_layout(vec2(card_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_max_width(card_w);
                frosted_card(ui, theme, 20.0, 16, |ui| {
                    ui.set_max_width((card_w - 32.0).max(110.0));
                    ui.set_min_height(tile_inner_h);
                    ui.horizontal(|ui| {
                        circle_glass_badge(ui, theme, IconKind::Gauge);
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.add(
                                Label::new(
                                    RichText::new("Задержка узла")
                                        .font(font_body_sb(14.0))
                                        .color(theme.text_primary),
                                )
                                .truncate(),
                            );
                            ui.add(
                                Label::new(
                                    RichText::new("TCP отклик сервера")
                                        .font(font_body(12.0))
                                        .color(theme.text_muted),
                                )
                                .truncate(),
                            );
                        });
                    });
                    ui.add_space(12.0);
                    let delay_val = active_node.and_then(|n| n.delay_ms);
                    const SEG_N: usize = 18;
                    let delay_col = match delay_val {
                        Some(ms) if ms < 130 => theme.accent,
                        Some(ms) if ms < 260 => theme.warn,
                        Some(_) => theme.danger,
                        None => theme.text_secondary,
                    };
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        match delay_val {
                            Some(ms) => {
                                let ms_smooth = smooth_u64(
                                    ui.ctx(),
                                    Id::new("home-smooth-ping"),
                                    ms as u64,
                                    14.0,
                                );
                                ui.label(
                                    RichText::new(ms_smooth.to_string())
                                        .font(font_mono(26.0))
                                        .color(delay_col),
                                );
                                ui.label(
                                    RichText::new("ms")
                                        .font(font_mono(13.0))
                                        .color(theme.text_muted),
                                );
                            }
                            None => {
                                ui.label(
                                    RichText::new("—")
                                        .font(font_mono(26.0))
                                        .color(theme.text_secondary),
                                );
                                ui.label(
                                    RichText::new("ms")
                                        .font(font_mono(13.0))
                                        .color(theme.text_muted),
                                );
                            }
                        }
                    });
                    ui.add_space(10.0);

                    // Lumen-style segmented latency scale (rounded vertical bars, smooth gradient).
                    let target_active = match delay_val {
                        Some(ms) => (SEG_N as f32 - (ms as f32 / 22.0)).clamp(1.0, SEG_N as f32),
                        None => 0.0,
                    };
                    let active_f = ui
                        .ctx()
                        .animate_value_with_time(Id::new("home-delay-seg"), target_active, 0.35);
                    let scale_w = ui.available_width();
                    let (scale_rect, scale_resp) =
                        ui.allocate_exact_size(vec2(scale_w, 22.0), Sense::click());
                    let gap = 3.0_f32;
                    let seg_w = ((scale_w - gap * (SEG_N as f32 - 1.0)) / SEG_N as f32).max(3.0);
                    let end_col = match delay_val {
                        Some(ms) if ms < 130 => egui::Color32::from_rgb(34, 211, 238),
                        Some(ms) if ms < 260 => theme.warn,
                        Some(_) => theme.danger,
                        None => egui::Color32::from_rgb(34, 211, 238),
                    };
                    let last_active = (active_f.ceil() as usize).saturating_sub(1);
                    for i in 0..SEG_N {
                        let x = scale_rect.left() + i as f32 * (seg_w + gap);
                        let r = Rect::from_min_size(pos2(x, scale_rect.top()), vec2(seg_w, 22.0));
                        let lit = (active_f - i as f32).clamp(0.0, 1.0);
                        let grad_t = i as f32 / (SEG_N as f32 - 1.0);
                        let seg_col = lerp_color(theme.accent, end_col, grad_t);
                        let fill = lerp_color(theme.item_surface, seg_col, lit);
                        ui.painter().rect_filled(r, CornerRadius::same(4), fill);
                        if lit > 0.5 && i == last_active {
                            ui.painter().rect_stroke(
                                r.expand(1.0),
                                CornerRadius::same(5),
                                egui::Stroke::new(
                                    1.0_f32,
                                    egui::Color32::from_white_alpha(120),
                                ),
                                egui::StrokeKind::Outside,
                            );
                        }
                    }
                    let _ = delay_col;
                    if scale_resp.on_hover_text("Замерить пинг").clicked() && !snap.testing_delays {
                        let _ = tx.send(UiAction::TestAllDelays);
                    }

                    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                        let ping_lbl = if snap.testing_delays {
                            "Замер..."
                        } else {
                            "Замерить пинг"
                        };
                        if glass_pill_button(ui, theme, ping_lbl, vec2(ui.available_width(), 34.0))
                            .clicked()
                            && !snap.testing_delays
                        {
                            let _ = tx.send(UiAction::TestAllDelays);
                        }
                    });
                });
            });
        });

        if minigames.panel_open {
            ui.add_space(12.0);
            crate::minigames::render_launcher_panel(ui, theme, minigames);
        }
    });
}

fn circle_glass_badge(ui: &mut Ui, theme: &ThemePalette, icon: IconKind) {
    let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
    ui.painter()
        .circle_filled(r.center(), 20.0, theme.card_l2);
    paint_icon(ui.painter(), r.shrink(11.0), icon, theme.text_primary);
}

fn render_switch_tile(
    ui: &mut Ui,
    theme: &ThemePalette,
    id: Id,
    title: &str,
    subtitle: &str,
    on: bool,
) -> (bool, bool) {
    let mut toggled = false;
    let mut gear_clicked = false;
    nested_card(ui, theme, 16.0, 14, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 78.0).max(100.0));
                ui.add(
                    Label::new(
                        RichText::new(title)
                            .font(font_body_sb(14.0))
                            .color(theme.text_primary),
                    )
                    .truncate(),
                );
                ui.add(
                    Label::new(
                        RichText::new(subtitle)
                            .font(font_body(11.5))
                            .color(theme.text_muted),
                    )
                    .truncate(),
                );
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if toggle_switch(ui, id, theme, on).clicked() {
                    toggled = true;
                }
                ui.add_space(6.0);
                let (gr, gresp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                paint_icon(
                    ui.painter(),
                    gr.shrink(4.0),
                    IconKind::Gear,
                    if gresp.hovered() {
                        theme.text_primary
                    } else {
                        theme.text_muted
                    },
                );
                if gresp.clicked() {
                    gear_clicked = true;
                }
            });
        });
    });
    (toggled, gear_clicked)
}

fn smooth_rate_bps(ctx: &egui::Context, id_key: &str, target_bps: u64) -> u64 {
    let dt = ctx.input(|i| i.unstable_dt).min(0.05) as f64;
    let target = target_bps as f64;
    let id = Id::new(id_key);
    let mut cur = ctx.data(|d| d.get_temp::<f64>(id)).unwrap_or(target);
    if (target - cur).abs() > 1.0 {
        cur += (target - cur) * (1.0 - (-dt * 8.5).exp());
        ctx.request_repaint();
    } else {
        cur = target;
    }
    ctx.data_mut(|d| d.insert_temp(id, cur));
    cur.round().max(0.0) as u64
}
