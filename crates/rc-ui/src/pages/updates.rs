use std::sync::mpsc::Sender;

use egui::{Align, Id, Layout, RichText, ScrollArea, Ui, vec2};
use rc_core::{APP_DISPLAY_NAME, APP_VERSION, GITHUB_REPO, UiAction, UiSnapshot, UpdateState};

use crate::theme::{ThemePalette, font_body, font_body_sb, font_display, font_mono};
use crate::widgets::{
    accent_pill_button, format_bytes, frosted_card, glass_pill_button, nested_card,
    smooth_progress_bar, status_dot,
};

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
                        RichText::new(format!(
                            "Автообновление из github.com/{GITHUB_REPO} (фон + 4 ч)"
                        ))
                        .font(font_body(12.5))
                        .color(theme.text_secondary),
                    );
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let busy = matches!(
                        snap.update_state,
                        UpdateState::Checking
                            | UpdateState::Downloading { .. }
                            | UpdateState::Installing { .. }
                    );
                    let label = match &snap.update_state {
                        UpdateState::Checking => "Проверка...",
                        UpdateState::Downloading { .. } => "Загрузка...",
                        UpdateState::Installing { .. } => "Установка...",
                        _ => "Проверить обновления",
                    };
                    if accent_pill_button(ui, theme, label, vec2(182.0, 38.0)).clicked() && !busy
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
                                "Фоновая проверка включена: приложение само находит и загружает новые версии.",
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
                            RichText::new(format!("Проверка релизов {GITHUB_REPO}..."))
                                .font(font_body(13.0))
                                .color(theme.text_secondary),
                        );
                    });
                }
                UpdateState::UpToDate { version } => {
                    ui.horizontal(|ui| {
                        status_dot(ui, theme.accent);
                        ui.label(
                            RichText::new(format!("Установлена актуальная версия (v{version})."))
                                .font(font_body(13.0))
                                .color(theme.accent),
                        );
                    });
                }
                UpdateState::Downloading {
                    tag,
                    progress_pct,
                    downloaded,
                    total,
                } => {
                    ui.horizontal(|ui| {
                        status_dot(ui, theme.accent);
                        ui.label(
                            RichText::new(format!(
                                "Загрузка обновления {tag} ({progress_pct}%)..."
                            ))
                            .font(font_body_sb(13.5))
                            .color(theme.accent),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let size_txt = if *total > 0 {
                                format!("{} / {}", format_bytes(*downloaded), format_bytes(*total))
                            } else {
                                format_bytes(*downloaded)
                            };
                            ui.label(
                                RichText::new(size_txt)
                                    .font(font_mono(11.5))
                                    .color(theme.text_secondary),
                            );
                        });
                    });
                    ui.add_space(10.0);
                    smooth_progress_bar(
                        ui,
                        Id::new("updates-dl-bar"),
                        theme,
                        (*progress_pct as f32 / 100.0).clamp(0.0, 1.0),
                        theme.accent,
                        6.0,
                    );
                }
                UpdateState::Downloaded { tag, notes, .. } => {
                    ui.horizontal(|ui| {
                        status_dot(ui, theme.accent);
                        ui.label(
                            RichText::new(format!(
                                "Обновление {tag} загружено и готово к установке (установлена v{APP_VERSION})"
                            ))
                            .font(font_body_sb(13.5))
                            .color(theme.accent),
                        );
                    });
                    if !notes.trim().is_empty() {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(notes.trim())
                                .font(font_body(12.5))
                                .color(theme.text_secondary),
                        );
                    }
                    ui.add_space(12.0);
                    if accent_pill_button(
                        ui,
                        theme,
                        "Установить обновление",
                        vec2(210.0, 36.0),
                    )
                    .clicked()
                    {
                        let _ = tx.send(UiAction::InstallDownloadedUpdate);
                    }
                }
                UpdateState::Installing { tag } => {
                    ui.horizontal(|ui| {
                        status_dot(ui, theme.accent);
                        ui.label(
                            RichText::new(format!(
                                "Запускаем установщик {tag} — приложение автоматически перезапустится..."
                            ))
                            .font(font_body_sb(13.0))
                            .color(theme.accent),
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
                    ui.add_space(10.0);
                    if glass_pill_button(ui, theme, "Повторить проверку", vec2(176.0, 32.0))
                        .clicked()
                    {
                        let _ = tx.send(UiAction::CheckUpdates);
                    }
                }
            });
        });
    });
}
