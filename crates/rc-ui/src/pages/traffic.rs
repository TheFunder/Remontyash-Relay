use egui::{Align, CornerRadius, Id, Layout, RichText, ScrollArea, Sense, Ui, vec2};
use rc_core::UiSnapshot;

use crate::icons::{IconKind, paint_icon};
use crate::theme::{ThemePalette, font_body, font_body_sb, font_display, font_mono};
use crate::widgets::{
    format_bytes, format_rate, frosted_card, nested_card, odometer_text, smooth_progress_bar,
};

pub fn render(ui: &mut Ui, theme: &ThemePalette, snap: &UiSnapshot) {
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.label(
            RichText::new("Трафик приложений")
                .font(font_display(20.0))
                .color(theme.text_primary),
        );
        ui.add_space(12.0);

        let gap = 12.0;
        let card_w = ((ui.available_width() - gap * 2.0) / 3.0).floor().max(150.0);
        let max_rate = (20 * 1024 * 1024) as f32;

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.allocate_ui_with_layout(vec2(card_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_max_width(card_w);
                frosted_card(ui, theme, 20.0, 16, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        paint_icon(ui.painter(), r, IconKind::ArrowDown, theme.accent);
                        ui.label(
                            RichText::new("ЗАГРУЗКА")
                                .font(font_mono(11.0))
                                .color(theme.text_muted),
                        );
                    });
                    ui.add_space(6.0);
                    let txt = format_rate(snap.download_bps);
                    odometer_text(
                        ui,
                        Id::new("tr-down"),
                        &txt,
                        snap.download_bps,
                        font_mono(18.0),
                        theme.accent,
                    );
                    ui.add_space(8.0);
                    smooth_progress_bar(
                        ui,
                        Id::new("tr-bar-down"),
                        theme,
                        (snap.download_bps as f32 / max_rate).sqrt().clamp(0.0, 1.0),
                        theme.accent,
                        5.0,
                    );
                });
            });

            ui.allocate_ui_with_layout(vec2(card_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_max_width(card_w);
                frosted_card(ui, theme, 20.0, 16, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        paint_icon(ui.painter(), r, IconKind::ArrowUp, theme.text_secondary);
                        ui.label(
                            RichText::new("ОТДАЧА")
                                .font(font_mono(11.0))
                                .color(theme.text_muted),
                        );
                    });
                    ui.add_space(6.0);
                    let txt = format_rate(snap.upload_bps);
                    odometer_text(
                        ui,
                        Id::new("tr-up"),
                        &txt,
                        snap.upload_bps,
                        font_mono(18.0),
                        theme.text_primary,
                    );
                    ui.add_space(8.0);
                    smooth_progress_bar(
                        ui,
                        Id::new("tr-bar-up"),
                        theme,
                        (snap.upload_bps as f32 / max_rate).sqrt().clamp(0.0, 1.0),
                        theme.text_secondary,
                        5.0,
                    );
                });
            });

            ui.allocate_ui_with_layout(vec2(card_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_max_width(card_w);
                frosted_card(ui, theme, 20.0, 16, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                        paint_icon(ui.painter(), r, IconKind::ArrowUpDown, theme.text_muted);
                        ui.label(
                            RichText::new("СЕССИЯ")
                                .font(font_mono(11.0))
                                .color(theme.text_muted),
                        );
                    });
                    ui.add_space(6.0);
                    let total = snap.session_down.saturating_add(snap.session_up);
                    let txt = format_bytes(total);
                    odometer_text(
                        ui,
                        Id::new("tr-ses"),
                        &txt,
                        total,
                        font_mono(18.0),
                        theme.text_primary,
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "Вх: {}   Исх: {}",
                            format_bytes(snap.session_down),
                            format_bytes(snap.session_up)
                        ))
                        .font(font_mono(11.0))
                        .color(theme.text_muted),
                    );
                });
            });
        });

        ui.add_space(14.0);

        frosted_card(ui, theme, 22.0, 18, |ui| {
            ui.label(
                RichText::new(format!("АКТИВНЫЕ ПРОЦЕССЫ ({})", snap.app_traffic.len()))
                    .font(font_mono(11.0))
                    .color(theme.text_muted),
            );
            ui.add_space(10.0);

            if snap.app_traffic.is_empty() {
                ui.label(
                    RichText::new("Активных соединений приложений сейчас нет.")
                        .font(font_body(13.5))
                        .color(theme.text_secondary),
                );
            } else {
                let top_bytes = snap
                    .app_traffic
                    .iter()
                    .map(|r| r.down_bytes.saturating_add(r.up_bytes))
                    .max()
                    .unwrap_or(1)
                    .max(1) as f32;

                for (i, row) in snap.app_traffic.iter().enumerate() {
                    let row_total = row.down_bytes.saturating_add(row.up_bytes);
                    nested_card(ui, theme, 14.0, 12, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&row.process_name)
                                    .font(font_body_sb(13.5))
                                    .color(theme.text_primary),
                            );
                            egui::Frame::NONE
                                .fill(theme.item_surface)
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(egui::Margin::symmetric(6, 2))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(format!("{} соед.", row.active_connections))
                                            .font(font_mono(10.5))
                                            .color(theme.text_muted),
                                    );
                                });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let txt = format_bytes(row_total);
                                odometer_text(
                                    ui,
                                    Id::new(("app-tr-odo", i)),
                                    &txt,
                                    row_total,
                                    font_mono(12.5),
                                    theme.text_secondary,
                                );
                            });
                        });
                        ui.add_space(6.0);
                        smooth_progress_bar(
                            ui,
                            Id::new(("app-tr-bar", i)),
                            theme,
                            (row_total as f32 / top_bytes).clamp(0.0, 1.0),
                            theme.accent,
                            4.0,
                        );
                    });
                    ui.add_space(6.0);
                }
            }
        });
    });
}
