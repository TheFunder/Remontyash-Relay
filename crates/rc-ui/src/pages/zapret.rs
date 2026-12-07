use std::sync::mpsc::Sender;

use egui::{Align, CornerRadius, Id, Label, Layout, Rect, RichText, ScrollArea, Sense, Shape, Ui, pos2, vec2};
use rc_core::{UiAction, UiSnapshot};

use crate::theme::{ThemePalette, font_body, font_body_sb, font_display, font_mono};
use crate::widgets::{frosted_card, glass_pill_button, lerp_color, status_dot, toggle_switch};

pub fn render(ui: &mut Ui, theme: &ThemePalette, snap: &UiSnapshot, tx: &Sender<UiAction>) {
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.label(
            RichText::new("Zapret 2.0.0")
                .font(font_display(20.0))
                .color(theme.text_primary),
        );
        ui.add_space(12.0);

        frosted_card(ui, theme, 22.0, 18, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("FLOWSEAL ZAPRET 2.0.0 • WINWS2")
                            .font(font_mono(11.0))
                            .color(theme.text_muted),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        status_dot(
                            ui,
                            if snap.zapret_running {
                                theme.accent
                            } else {
                                theme.text_muted
                            },
                        );
                        ui.label(
                            RichText::new(if snap.zapret_running {
                                "Активен (winws2.exe + WinDivert64)"
                            } else {
                                "Остановлен"
                            })
                            .font(font_body_sb(13.5))
                            .color(if snap.zapret_running {
                                theme.accent
                            } else {
                                theme.text_secondary
                            }),
                        );
                    });
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if toggle_switch(
                        ui,
                        Id::new("zapret-master-toggle"),
                        theme,
                        snap.settings.zapret_enabled,
                    )
                    .clicked()
                    {
                        let _ = tx.send(UiAction::ToggleZapret(!snap.settings.zapret_enabled));
                    }
                    ui.add_space(16.0);
                    if toggle_switch(
                        ui,
                        Id::new("zapret-game-filter"),
                        theme,
                        snap.settings.game_filter,
                    )
                    .clicked()
                    {
                        let _ = tx.send(UiAction::SetGameFilter(!snap.settings.game_filter));
                    }
                    ui.label(
                        RichText::new("GameFilter")
                            .font(font_body(13.0))
                            .color(theme.text_secondary),
                    );
                });
            });

            if !snap.is_admin {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Для запуска Zapret 2.0.0 требуются права администратора (UAC)")
                            .font(font_body(12.5))
                            .color(theme.warn),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if glass_pill_button(ui, theme, "Перезапустить с UAC", vec2(170.0, 30.0))
                            .clicked()
                        {
                            let _ = tx.send(UiAction::RelaunchElevated);
                        }
                    });
                });
            }
        });

        ui.add_space(12.0);

        frosted_card(ui, theme, 22.0, 18, |ui| {
            ui.label(
                RichText::new(format!("СТРАТЕГИИ ({})", snap.zapret_presets.len()))
                    .font(font_mono(11.0))
                    .color(theme.text_muted),
            );
            ui.add_space(10.0);

            if snap.zapret_presets.is_empty() {
                ui.label(
                    RichText::new("Пресеты Zapret не найдены рядом с программой в каталоге zapret/.")
                        .font(font_body(13.0))
                        .color(theme.text_muted),
                );
            } else {
                for preset in &snap.zapret_presets {
                    let is_sel = snap.settings.selected_zapret_preset == preset.id;
                    let bg_idx = ui.painter().add(Shape::Noop);

                    let resp = egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(14, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if is_sel {
                                    ui.add_space(6.0);
                                }
                                ui.label(
                                    RichText::new(&preset.name)
                                        .font(font_body_sb(13.5))
                                        .color(if is_sel {
                                            theme.accent
                                        } else {
                                            theme.text_primary
                                        }),
                                );
                                ui.add(
                                    Label::new(
                                        RichText::new(&preset.description)
                                            .font(font_body(12.0))
                                            .color(theme.text_secondary),
                                    )
                                    .truncate(),
                                );
                            });
                        })
                        .response
                        .interact(Sense::click());

                    let hover_t = ui.ctx().animate_bool_with_time(
                        Id::new(("zap-row-hover", &preset.id)),
                        resp.hovered(),
                        0.14,
                    );
                    let fill = if is_sel {
                        theme.row_selected
                    } else {
                        lerp_color(theme.card_l2, theme.card_hover, hover_t)
                    };
                    let mut shapes = vec![Shape::rect_filled(resp.rect, CornerRadius::same(14), fill)];
                    if is_sel {
                        let ind = Rect::from_center_size(
                            pos2(resp.rect.left() + 8.0, resp.rect.center().y),
                            vec2(3.5, 22.0),
                        );
                        shapes.push(Shape::rect_filled(ind, CornerRadius::same(2), theme.accent));
                    }
                    ui.painter().set(bg_idx, Shape::Vec(shapes));

                    if resp.clicked() {
                        let _ = tx.send(UiAction::SelectZapretPreset(preset.id.clone()));
                    }
                    ui.add_space(6.0);
                }
            }
        });
    });
}
