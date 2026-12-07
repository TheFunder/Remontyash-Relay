use std::sync::mpsc::Sender;

use egui::{Align, Layout, RichText, ScrollArea, Ui, vec2};
use rc_core::{LogLevel, UiAction, UiSnapshot};

use crate::theme::{ThemePalette, font_body, font_display, font_mono};
use crate::widgets::{frosted_card, glass_pill_button, nested_card};

pub fn render(ui: &mut Ui, theme: &ThemePalette, snap: &UiSnapshot, tx: &Sender<UiAction>) {
    ui.label(
        RichText::new("Системные логи")
            .font(font_display(20.0))
            .color(theme.text_primary),
    );
    ui.add_space(12.0);

    frosted_card(ui, theme, 22.0, 18, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("ЗАПИСИ ({})", snap.logs.len()))
                    .font(font_mono(11.0))
                    .color(theme.text_muted),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if glass_pill_button(ui, theme, "Очистить", vec2(108.0, 32.0)).clicked() {
                    let _ = tx.send(UiAction::ClearLogs);
                }
            });
        });

        ui.add_space(10.0);

        nested_card(ui, theme, 16.0, 12, |ui| {
            ScrollArea::vertical()
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if snap.logs.is_empty() {
                        ui.label(
                            RichText::new("Журнал событий пуст.")
                                .font(font_body(13.0))
                                .color(theme.text_muted),
                        );
                    } else {
                        for entry in &snap.logs {
                            let lvl_col = match entry.level {
                                LogLevel::Info => theme.text_secondary,
                                LogLevel::Warn => theme.warn,
                                LogLevel::Error => theme.danger,
                            };
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(format!(
                                        "[{} {}]",
                                        entry.timestamp, entry.source
                                    ))
                                    .font(font_mono(11.5))
                                    .color(theme.text_muted),
                                );
                                ui.label(
                                    RichText::new(&entry.message)
                                        .font(font_mono(11.5))
                                        .color(lvl_col),
                                );
                            });
                        }
                    }
                });
        });
    });
}
