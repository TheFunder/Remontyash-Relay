use std::collections::BTreeSet;
use std::sync::mpsc::Sender;

use egui::{Align, CornerRadius, Id, Label, Layout, Rect, RichText, ScrollArea, Sense, Ui, pos2, vec2};
use rc_core::{UiAction, UiSnapshot};

use crate::icons::{IconKind, paint_country_flag_circle, paint_icon};
use crate::theme::{ThemePalette, font_body, font_body_sb, font_display, font_mono};
use crate::widgets::{
    accent_pill_button, format_bytes, frosted_card, glass_pill_button, glass_text_edit, lerp_color,
    nested_card, pill_switch,
};

#[derive(Default)]
pub struct ServersPageState {
    pub sub_name: String,
    pub sub_url: String,
    pub raw_import: String,
    pub search_query: String,
    pub group_idx: usize,
    pub inspected_node_id: Option<String>,
}

pub fn render(
    ui: &mut Ui,
    theme: &ThemePalette,
    snap: &UiSnapshot,
    state: &mut ServersPageState,
    tx: &Sender<UiAction>,
) {
    ui.label(
        RichText::new("Серверы и подписки")
            .font(font_display(20.0))
            .color(theme.text_primary),
    );
    ui.add_space(12.0);

    // Subscriptions & Import Frosted Card (`Stroke::NONE`)
    frosted_card(ui, theme, 22.0, 18, |ui| {
            ui.label(
                RichText::new("ПОДПИСКИ И ИМПОРТ")
                    .font(font_mono(11.0))
                    .color(theme.text_muted),
            );
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let name_w = 152.0;
                let btn_w = 116.0;
                let url_w = (ui.available_width() - name_w - btn_w - 16.0).max(140.0);
                glass_text_edit(ui, theme, &mut state.sub_name, "Название (опц.)", name_w, 34.0);
                glass_text_edit(
                    ui,
                    theme,
                    &mut state.sub_url,
                    "https://... (ссылка подписки)",
                    url_w,
                    34.0,
                );
                if accent_pill_button(ui, theme, "Добавить", vec2(btn_w, 34.0)).clicked() {
                    let url = state.sub_url.trim().to_string();
                    if !url.is_empty() {
                        let _ = tx.send(UiAction::AddSubscription {
                            name: state.sub_name.clone(),
                            url,
                        });
                        state.sub_name.clear();
                        state.sub_url.clear();
                    }
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let btn_w = 116.0;
                let imp_w = (ui.available_width() - btn_w - 8.0).max(140.0);
                glass_text_edit(
                    ui,
                    theme,
                    &mut state.raw_import,
                    "vless://  hysteria2://  trojan://  ss://  или Base64 / https://",
                    imp_w,
                    34.0,
                );
                if glass_pill_button(ui, theme, "Импорт", vec2(btn_w, 34.0)).clicked()
                    && !state.raw_import.trim().is_empty()
                {
                    let _ = tx.send(UiAction::ImportTextOrUri(state.raw_import.clone()));
                    state.raw_import.clear();
                }
            });

            if !snap.subscriptions.is_empty() {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let upd_lbl = if snap.updating_subs {
                        "Обновление..."
                    } else {
                        "Обновить все"
                    };
                    if glass_pill_button(ui, theme, upd_lbl, vec2(132.0, 32.0)).clicked()
                        && !snap.updating_subs
                    {
                        let _ = tx.send(UiAction::RefreshAllSubscriptions);
                    }
                    let ping_lbl = if snap.testing_delays {
                        "Замер пинга..."
                    } else {
                        "Замерить пинг"
                    };
                    if glass_pill_button(ui, theme, ping_lbl, vec2(140.0, 32.0)).clicked()
                        && !snap.testing_delays
                    {
                        let _ = tx.send(UiAction::TestAllDelays);
                    }
                });

                ui.add_space(10.0);
                ScrollArea::vertical()
                    .id_salt("servers-subs-scroll")
                    .max_height(112.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for sub in &snap.subscriptions {
                            nested_card(ui, theme, 14.0, 10, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.set_max_width((ui.available_width() - 72.0).max(140.0));
                                        let title_lbl = if sub.is_mikan_panel {
                                            format!("{}  •  Mikan", sub.name)
                                        } else {
                                            sub.name.clone()
                                        };
                                        ui.add(
                                            Label::new(
                                                RichText::new(title_lbl)
                                                    .font(font_body_sb(13.5))
                                                    .color(theme.text_primary),
                                            )
                                            .truncate(),
                                        );
                                        let traffic_meta = match (sub.used_bytes, sub.total_bytes) {
                                            (Some(u), Some(t)) => {
                                                format!("  •  {} / {}", format_bytes(u), format_bytes(t))
                                            }
                                            (Some(u), None) => format!("  •  {}", format_bytes(u)),
                                            _ => String::new(),
                                        };
                                        let meta = match &sub.last_error {
                                            Some(err) => err.clone(),
                                            None => format!(
                                                "Серверов: {}{}  •  Обновлено: {}",
                                                sub.node_count,
                                                traffic_meta,
                                                sub.updated_at.as_deref().unwrap_or("—")
                                            ),
                                        };
                                        ui.add(
                                            Label::new(
                                                RichText::new(meta).font(font_mono(11.0)).color(
                                                    if sub.last_error.is_some() {
                                                        theme.danger
                                                    } else {
                                                        theme.text_muted
                                                    },
                                                ),
                                            )
                                            .truncate(),
                                        );
                                    });

                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let (dr, dresp) =
                                            ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                                        paint_icon(ui.painter(), dr.shrink(5.0), IconKind::Trash, theme.danger);
                                        if dresp.clicked() {
                                            let _ = tx.send(UiAction::DeleteSubscription(sub.id.clone()));
                                        }

                                        let (rr, rresp) =
                                            ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                                        paint_icon(
                                            ui.painter(),
                                            rr.shrink(5.0),
                                            IconKind::Refresh,
                                            theme.text_primary,
                                        );
                                        if rresp.clicked() {
                                            let _ = tx.send(UiAction::RefreshSubscription(sub.id.clone()));
                                        }
                                    });
                                });
                            });
                            ui.add_space(5.0);
                        }
                    });
            }
        });

        ui.add_space(10.0);

        // Node Details Frosted Card (inspect selected or clicked server)
        let inspected_node = state
            .inspected_node_id
            .as_deref()
            .and_then(|id| snap.nodes.iter().find(|n| n.id == id))
            .or_else(|| {
                snap.settings
                    .selected_server_id
                    .as_deref()
                    .and_then(|id| snap.nodes.iter().find(|n| n.id == id))
            })
            .or_else(|| snap.nodes.first());

        if let Some(node) = inspected_node {
            frosted_card(ui, theme, 20.0, 14, |ui| {
                let security = match (&node.reality, &node.obfs, &node.cipher) {
                    (Some(_), _, _) => "REALITY".to_string(),
                    (_, Some(o), _) => format!("Obfs: {}", o.kind),
                    (_, _, Some(c)) => c.clone(),
                    _ if node.tls => "TLS".to_string(),
                    _ => "Plain".to_string(),
                };
                let endpoint = if let Some(mp) = &node.mport {
                    format!("{}:{} (mport {})", node.server, node.port, mp)
                } else {
                    format!("{}:{}", node.server, node.port)
                };
                let is_fav = snap
                    .settings
                    .favorite_server_ids
                    .iter()
                    .any(|id| id == &node.id);

                ui.horizontal(|ui| {
                    let (fr, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
                    paint_country_flag_circle(
                        ui.painter(),
                        fr.center(),
                        14.0,
                        node.country_code.as_deref(),
                    );
                    ui.add_space(6.0);

                    let clean_name = rc_core::clean_node_display_name(
                        &node.name,
                        node.country_code.as_deref(),
                    );
                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 370.0).max(160.0));
                        ui.add(
                            Label::new(
                                RichText::new(&clean_name)
                                    .font(font_body_sb(14.0))
                                    .color(theme.text_primary),
                            )
                            .truncate(),
                        );
                        let sni_txt = node.sni.as_deref().unwrap_or("—");
                        let ping_txt = match node.delay_ms {
                            Some(ms) => format!("{ms} ms"),
                            None => "—".to_string(),
                        };
                        ui.add(
                            Label::new(
                                RichText::new(format!(
                                    "{} • {} • {} • {} • SNI: {} • {} • {}",
                                    node.protocol.badge(),
                                    node.transport.network,
                                    security,
                                    endpoint,
                                    sni_txt,
                                    node.group,
                                    ping_txt
                                ))
                                .font(font_mono(11.0))
                                .color(theme.text_muted),
                            )
                            .truncate(),
                        );
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if glass_pill_button(ui, theme, "Удалить", vec2(78.0, 30.0)).clicked() {
                            if state.inspected_node_id.as_deref() == Some(node.id.as_str()) {
                                state.inspected_node_id = None;
                            }
                            let _ = tx.send(UiAction::DeleteServer(node.id.clone()));
                        }
                        if let Some(raw_uri) = &node.raw_uri {
                            if glass_pill_button(ui, theme, "URI", vec2(54.0, 30.0))
                                .on_hover_text("Копировать ссылку узла")
                                .clicked()
                            {
                                ui.ctx().copy_text(raw_uri.clone());
                            }
                        }
                        let fav_lbl = if is_fav { "В избранном" } else { "Избранное" };
                        if glass_pill_button(ui, theme, fav_lbl, vec2(96.0, 30.0)).clicked() {
                            let _ = tx.send(UiAction::ToggleFavoriteServer(node.id.clone()));
                        }
                        if accent_pill_button(ui, theme, "Подключить", vec2(106.0, 30.0)).clicked()
                        {
                            let _ = tx.send(UiAction::SelectServer(node.id.clone()));
                            let _ = tx.send(UiAction::ConnectSelected);
                        }
                    });
                });
            });
            ui.add_space(10.0);
        }

        // Server List Frosted Card (`Stroke::NONE`)
        frosted_card(ui, theme, 22.0, 18, |ui| {
            let mut groups: Vec<String> = vec!["Все".to_string()];
            if !snap.settings.favorite_server_ids.is_empty() {
                groups.push("Избранное".to_string());
            }
            let mut seen = BTreeSet::new();
            for n in &snap.nodes {
                if seen.insert(n.group.clone()) {
                    groups.push(n.group.clone());
                }
            }
            if state.group_idx >= groups.len() {
                state.group_idx = 0;
            }

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("УЗЛЫ ({})", snap.nodes.len()))
                        .font(font_mono(11.0))
                        .color(theme.text_muted),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if groups.len() > 1 {
                        let tab_opts: Vec<(usize, &str)> = groups
                            .iter()
                            .enumerate()
                            .take(5)
                            .map(|(i, g)| (i, g.as_str()))
                            .collect();
                        if let Some(next_g) = pill_switch(
                            ui,
                            Id::new("servers-group-pill"),
                            theme,
                            &tab_opts,
                            state.group_idx,
                            (tab_opts.len() as f32 * 96.0).min(460.0),
                        ) {
                            state.group_idx = next_g;
                        }
                    }
                });
            });
            let query = state.search_query.trim().to_ascii_lowercase();
            let active_group = groups.get(state.group_idx).map(String::as_str).unwrap_or("Все");
            let selected_id = snap.settings.selected_server_id.as_deref();

            ui.add_space(8.0);
            glass_text_edit(
                ui,
                theme,
                &mut state.search_query,
                "Поиск по имени, хосту, протоколу...",
                ui.available_width(),
                34.0,
            );
            ui.add_space(10.0);

            let filtered: Vec<_> = snap
                .nodes
                .iter()
                .filter(|n| {
                    let grp_ok = match active_group {
                        "Все" => true,
                        "Избранное" => snap.settings.favorite_server_ids.iter().any(|id| id == &n.id),
                        g => n.group == g,
                    };
                    if !grp_ok {
                        return false;
                    }
                    if query.is_empty() {
                        return true;
                    }
                    let clean = rc_core::clean_node_display_name(
                        &n.name,
                        n.country_code.as_deref(),
                    );
                    clean.to_ascii_lowercase().contains(&query)
                        || n.name.to_ascii_lowercase().contains(&query)
                        || n.server.to_ascii_lowercase().contains(&query)
                        || n.protocol.badge().to_ascii_lowercase().contains(&query)
                        || n.transport.network.to_ascii_lowercase().contains(&query)
                        || n.group.to_ascii_lowercase().contains(&query)
                })
                .collect();

            if filtered.is_empty() {
                ui.label(
                    RichText::new("Список серверов пуст.")
                        .font(font_body(13.5))
                        .color(theme.text_muted),
                );
            } else {
                const ROW_H: f32 = 52.0;
                const ROW_GAP: f32 = 4.0;
                ScrollArea::vertical()
                    .id_salt("servers-virtual-list")
                    .auto_shrink([false, false])
                    .show_rows(ui, ROW_H + ROW_GAP, filtered.len(), |ui, row_range| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for idx in row_range {
                            let node = filtered[idx];
                            let is_sel = selected_id == Some(node.id.as_str());
                            let row_w = ui.available_width();
                            let name_max_w = (row_w - 220.0).max(120.0);

                            let (row_rect, row_resp) =
                                ui.allocate_exact_size(vec2(row_w, ROW_H), Sense::click());
                            let hover_t = ui.ctx().animate_bool_with_time(
                                Id::new(("srv-row-hover", &node.id)),
                                row_resp.hovered(),
                                0.14,
                            );
                            let fill = if is_sel {
                                theme.row_selected
                            } else {
                                lerp_color(theme.card_l2, theme.card_hover, hover_t)
                            };
                            ui.painter()
                                .rect_filled(row_rect, CornerRadius::same(14), fill);
                            if is_sel {
                                let ind = Rect::from_center_size(
                                    pos2(row_rect.left() + 8.0, row_rect.center().y),
                                    vec2(3.5, 28.0),
                                );
                                ui.painter()
                                    .rect_filled(ind, CornerRadius::same(2), theme.accent);
                            }

                            let mut row_clicked = row_resp.clicked();
                            let inner_rect = row_rect.shrink2(vec2(14.0, 8.0));
                            ui.allocate_new_ui(
                                egui::UiBuilder::new()
                                    .max_rect(inner_rect)
                                    .layout(Layout::left_to_right(Align::Center)),
                                |ui| {
                                    if is_sel {
                                        ui.add_space(6.0);
                                    }
                                    let (fr, _) =
                                        ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                                    paint_country_flag_circle(
                                        ui.painter(),
                                        fr.center(),
                                        13.0,
                                        node.country_code.as_deref(),
                                    );
                                    ui.add_space(8.0);

                                    let clean_name = rc_core::clean_node_display_name(
                                        &node.name,
                                        node.country_code.as_deref(),
                                    );
                                    ui.vertical(|ui| {
                                        ui.set_max_width(name_max_w);
                                        ui.add(
                                            Label::new(
                                                RichText::new(&clean_name)
                                                    .font(font_body_sb(14.0))
                                                    .color(theme.text_primary),
                                            )
                                            .truncate(),
                                        );
                                        let proto = match &node.obfs {
                                            Some(o) => {
                                                format!("{} {}", node.protocol.badge(), o.kind)
                                            }
                                            None if node.reality.is_some() => {
                                                format!("{} REALITY", node.protocol.badge())
                                            }
                                            None => node.protocol.badge().to_string(),
                                        };
                                        ui.label(
                                            RichText::new(format!(
                                                "{}  •  {}:{}  •  {}",
                                                proto, node.server, node.port, node.group
                                            ))
                                            .font(font_mono(11.0))
                                            .color(theme.text_muted),
                                        );
                                    });

                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let (dr, dresp) = ui.allocate_exact_size(
                                            vec2(24.0, 24.0),
                                            Sense::click(),
                                        );
                                        paint_icon(
                                            ui.painter(),
                                            dr.shrink(5.0),
                                            IconKind::Trash,
                                            theme.text_muted,
                                        );
                                        if dresp.clicked() {
                                            row_clicked = false;
                                            let _ =
                                                tx.send(UiAction::DeleteServer(node.id.clone()));
                                        }

                                        let is_fav = snap
                                            .settings
                                            .favorite_server_ids
                                            .iter()
                                            .any(|id| id == &node.id);
                                        let (sr, sresp) = ui.allocate_exact_size(
                                            vec2(24.0, 24.0),
                                            Sense::click(),
                                        );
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
                                            row_clicked = false;
                                            let _ = tx.send(UiAction::ToggleFavoriteServer(
                                                node.id.clone(),
                                            ));
                                        }

                                        if let Some(ms) = node.delay_ms {
                                            let ping_col = if ms < 130 {
                                                theme.accent
                                            } else if ms < 260 {
                                                theme.warn
                                            } else {
                                                theme.danger
                                            };
                                            ui.label(
                                                RichText::new(format!("{ms} ms"))
                                                    .font(font_mono(12.0))
                                                    .color(ping_col),
                                            );
                                        }
                                    });
                                },
                            );

                            if row_clicked {
                                state.inspected_node_id = Some(node.id.clone());
                                let _ = tx.send(UiAction::SelectServer(node.id.clone()));
                            }
                            ui.add_space(ROW_GAP);
                        }
                    });
            }
        });
}
