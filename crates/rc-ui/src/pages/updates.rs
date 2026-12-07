use std::sync::mpsc::Sender;

use egui::{Align, Layout, OpenUrl, RichText, ScrollArea, Ui, vec2};
use rc_core::{APP_DISPLAY_NAME, APP_VERSION, GITHUB_REPO, UiAction, UiSnapshot, UpdateState};

use crate::theme::{ThemePalette, font_body, font_body_sb, font_display, font_mono};
use crate::widgets::{accent_pill_button, frosted_card, glass_pill_button, nested_card, status_dot};

pub fn render(ui: &mut Ui, theme: &ThemePalette, snap: &UiSnapshot, tx: &Sender<UiAction>) {
    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.label(
            RichText::new("Обновления")
                .font(font_display(20.0))
                .color(theme.text_primary),
        );
        ui.add_space(12.0);

        frosted_card(ui, theme, 22.0, 20, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("GITHUB RELEASES")
                            .font(font_mono(11.0))
                            .color(theme.text_muted),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("{APP_DISPLAY_NAME} v{APP_VERSION}"))
                            .font(font_body_sb(17.0))
                            .color(theme.text_primary),
                    );
                    ui.label(
                        RichText::new(format!("Источник обновлений: github.com/{GITHUB_REPO}"))
                            .font(font_body(12.5))
                            .color(theme.text_secondary),
                    );
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let checking = snap.update_state == UpdateState::Checking;
                    let label = if checking {
                        "Проверка..."
                    } else {
                        "Проверить обновления"
                    };
                    if accent_pill_button(ui, theme, label, vec2(182.0, 38.0)).clicked()
                        && !checking
                    {
                        let _ = tx.send(UiAction::CheckUpdates);
                    }
                });
            });

            ui.add_space(14.0);

            nested_card(ui, theme, 16.0, 14, |ui| match &snap.update_state {
                UpdateState::Idle => {
                    ui.horizontal(|ui| {
                        status_dot(ui, theme.text_muted);
                        ui.label(
                            RichText::new(
                                "Нажмите «Проверить обновления» для проверки нового релиза.",
                            )
                            .font(font_body(13.0))
                            .color(theme.text_secondary),
                        );
                    });
                }
                UpdateState::Checking => {
                    ui.horizontal(|ui| {
                        status_dot(ui, theme.warn);
                        ui.label(
                            RichText::new("Проверка релизов TheFunder/RemontyashConnect...")
                                .font(font_body(13.0))
                                .color(theme.text_secondary),
                        );
                    });
                }
                UpdateState::Failed(msg) => {
                    ui.horizontal(|ui| {
                        status_dot(ui, theme.danger);
                        ui.label(
                            RichText::new(msg)
                                .font(font_body(13.0))
                                .color(theme.danger),
                        );
                    });
                }
                UpdateState::Ready(info) => {
                    if info.has_update {
                        ui.horizontal(|ui| {
                            status_dot(ui, theme.accent);
                            ui.label(
                                RichText::new(format!(
                                    "Доступно обновление {} (установлена v{})",
                                    info.tag, info.current_version
                                ))
                                .font(font_body_sb(13.5))
                                .color(theme.accent),
                            );
                        });
                        if !info.notes.trim().is_empty() {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(info.notes.trim())
                                    .font(font_body(12.5))
                                    .color(theme.text_secondary),
                            );
                        }
                        ui.add_space(10.0);
                        if let Some(dl) = info.asset_url.as_ref().or(Some(&info.release_url)) {
                            if glass_pill_button(ui, theme, "Скачать релиз", vec2(150.0, 32.0))
                                .clicked()
                            {
                                ui.ctx().open_url(OpenUrl::new_tab(dl));
                            }
                        }
                    } else {
                        ui.horizontal(|ui| {
                            status_dot(ui, theme.accent);
                            ui.label(
                                RichText::new(format!(
                                    "Установлена актуальная версия ({}).",
                                    info.tag
                                ))
                                .font(font_body(13.0))
                                .color(theme.accent),
                            );
                        });
                    }
                }
            });
        });
    });
}
