use std::sync::mpsc::Sender;

use egui::{Align, Id, Label, Layout, RichText, ScrollArea, Ui, vec2};
use rc_core::{
    APP_VERSION, BackdropPreset, CLASH_API_ADDR, ConnectionMode, ConnectionState,
    MIXED_PROXY_PORT, RoutingMode, UiAction, UiSnapshot, UpdateState, paths,
};

use crate::theme::{ThemePalette, font_body, font_body_sb, font_display, font_mono};
use crate::widgets::{
    frosted_card, frosted_dropdown, frosted_slider, glass_pill_button, nested_card, pill_switch,
    toggle_switch,
};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsSection {
    #[default]
    General,
    Startup,
    Network,
    CoreZapret,
    Advanced,
}

#[derive(Default)]
pub struct SettingsPageState {
    pub section: SettingsSection,
    pub clear_snow_requested: bool,
}

pub fn render(
    ui: &mut Ui,
    theme: &ThemePalette,
    snap: &UiSnapshot,
    state: &mut SettingsPageState,
    tx: &Sender<UiAction>,
) {
    ui.label(
        RichText::new("Настройки")
            .font(font_display(20.0))
            .color(theme.text_primary),
    );
    ui.add_space(10.0);

    let sections = [
        (SettingsSection::General, "Интерфейс"),
        (SettingsSection::Startup, "Запуск"),
        (SettingsSection::Network, "Сеть"),
        (SettingsSection::CoreZapret, "Ядро / Zapret"),
        (SettingsSection::Advanced, "Дополнительно"),
    ];
    if let Some(next_sec) = pill_switch(
        ui,
        Id::new("settings-section-pill"),
        theme,
        &sections,
        state.section,
        ui.available_width().min(680.0),
    ) {
        state.section = next_sec;
    }
    ui.add_space(12.0);

    ScrollArea::vertical()
        .id_salt("settings-body-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| match state.section {
            SettingsSection::General => render_general(ui, theme, snap, state, tx),
            SettingsSection::Startup => render_startup(ui, theme, snap, tx),
            SettingsSection::Network => render_network(ui, theme, snap, tx),
            SettingsSection::CoreZapret => render_core_zapret(ui, theme, snap, tx),
            SettingsSection::Advanced => render_advanced(ui, theme, snap, tx),
        });
}

fn render_general(
    ui: &mut Ui,
    theme: &ThemePalette,
    snap: &UiSnapshot,
    state: &mut SettingsPageState,
    tx: &Sender<UiAction>,
) {
    frosted_card(ui, theme, 22.0, 18, |ui| {
        ui.label(
            RichText::new("ОФОРМЛЕНИЕ И ЖИВОЙ FBM-ФОН")
                .font(font_mono(11.0))
                .color(theme.text_muted),
        );
        ui.add_space(10.0);

        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Тема интерфейса")
                        .font(font_body(13.5))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let opts = [(true, "Тёмная"), (false, "Светлая")];
                    if let Some(next_dark) = pill_switch(
                        ui,
                        Id::new("settings-theme-pill"),
                        theme,
                        &opts,
                        snap.settings.dark_mode,
                        196.0,
                    ) {
                        let _ = tx.send(UiAction::SetDarkMode(next_dark));
                    }
                });
            });
        });

        ui.add_space(8.0);
        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Пресет fBm-градиента")
                        .font(font_body(13.5))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let preset_opts: Vec<(BackdropPreset, &str)> = BackdropPreset::ALL
                        .iter()
                        .map(|&p| (p, p.label()))
                        .collect();
                    if let Some(next_preset) = frosted_dropdown(
                        ui,
                        Id::new("settings-backdrop-dropdown"),
                        theme,
                        snap.settings.backdrop_preset,
                        &preset_opts,
                        220.0,
                    ) {
                        let _ = tx.send(UiAction::SetBackdropPreset(next_preset));
                    }
                });
            });
        });

        ui.add_space(8.0);
        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Интенсивность волн фона")
                        .font(font_body(13.5))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut val = snap.settings.backdrop_intensity;
                    if frosted_slider(
                        ui,
                        Id::new("settings-bg-intensity"),
                        theme,
                        &mut val,
                        0..=100,
                        228.0,
                    ) {
                        let _ = tx.send(UiAction::SetBackdropIntensity(val));
                    }
                });
            });
        });

        ui.add_space(8.0);
        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Живая анимация волн фона")
                        .font(font_body(13.5))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if toggle_switch(
                        ui,
                        Id::new("set-bg-animated"),
                        theme,
                        snap.settings.backdrop_animated,
                    )
                    .clicked()
                    {
                        let _ = tx.send(UiAction::SetBackdropAnimated(
                            !snap.settings.backdrop_animated,
                        ));
                    }
                });
            });
        });

        ui.add_space(8.0);
        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Персонаж Рем в углу главного экрана")
                        .font(font_body(13.5))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if toggle_switch(
                        ui,
                        Id::new("set-show-mascot"),
                        theme,
                        snap.settings.show_mascot,
                    )
                    .clicked()
                    {
                        let _ = tx.send(UiAction::SetShowMascot(!snap.settings.show_mascot));
                    }
                });
            });
        });

        ui.add_space(8.0);
        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Зимний снегопад и сугробы")
                        .font(font_body(13.5))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if toggle_switch(
                        ui,
                        Id::new("set-snow-enabled"),
                        theme,
                        snap.settings.snow_enabled,
                    )
                    .clicked()
                    {
                        let _ = tx.send(UiAction::SetSnowEnabled(!snap.settings.snow_enabled));
                    }
                });
            });
        });

        if snap.settings.snow_enabled {
            ui.add_space(8.0);
            nested_card(ui, theme, 16.0, 14, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Накопленный снежный покров снизу")
                            .font(font_body(13.5))
                            .color(theme.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if glass_pill_button(ui, theme, "Смести сугробы", vec2(150.0, 32.0))
                            .clicked()
                        {
                            state.clear_snow_requested = true;
                        }
                    });
                });
            });
        }
    });
}

fn render_startup(
    ui: &mut Ui,
    theme: &ThemePalette,
    snap: &UiSnapshot,
    tx: &Sender<UiAction>,
) {
    frosted_card(ui, theme, 22.0, 18, |ui| {
        ui.label(
            RichText::new("ЗАПУСК И ПРИВИЛЕГИИ WINDOWS")
                .font(font_mono(11.0))
                .color(theme.text_muted),
        );
        ui.add_space(10.0);

        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Автоподключение при запуске")
                        .font(font_body(13.5))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if toggle_switch(
                        ui,
                        Id::new("set-autoconnect"),
                        theme,
                        snap.settings.auto_connect_on_start,
                    )
                    .clicked()
                    {
                        let _ = tx.send(UiAction::SetAutoConnect(
                            !snap.settings.auto_connect_on_start,
                        ));
                    }
                });
            });
        });

        ui.add_space(8.0);
        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Запускать свёрнутым в трей")
                        .font(font_body(13.5))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if toggle_switch(
                        ui,
                        Id::new("set-minimized"),
                        theme,
                        snap.settings.start_minimized,
                    )
                    .clicked()
                    {
                        let _ = tx.send(UiAction::SetStartMinimized(!snap.settings.start_minimized));
                    }
                });
            });
        });

        ui.add_space(8.0);
        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if snap.is_admin {
                        "Права администратора: активны (TUN и Zapret готовы)"
                    } else {
                        "Права администратора: ограниченные (ошибка UAC 740)"
                    })
                    .font(font_body(13.0))
                    .color(if snap.is_admin {
                        theme.accent
                    } else {
                        theme.warn
                    }),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if !snap.is_admin
                        && glass_pill_button(
                            ui,
                            theme,
                            "Перезапустить с UAC",
                            vec2(170.0, 30.0),
                        )
                        .clicked()
                    {
                        let _ = tx.send(UiAction::RelaunchElevated);
                    }
                });
            });
        });
    });
}

fn render_network(
    ui: &mut Ui,
    theme: &ThemePalette,
    snap: &UiSnapshot,
    tx: &Sender<UiAction>,
) {
    frosted_card(ui, theme, 22.0, 18, |ui| {
        ui.label(
            RichText::new("СЕТЬ И МАРШРУТИЗАЦИЯ")
                .font(font_mono(11.0))
                .color(theme.text_muted),
        );
        ui.add_space(10.0);

        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Режим подключения")
                        .font(font_body(13.5))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let opts: Vec<(ConnectionMode, &str)> = ConnectionMode::ALL
                        .iter()
                        .map(|&m| (m, m.label()))
                        .collect();
                    if let Some(next_mode) = pill_switch(
                        ui,
                        Id::new("set-conn-mode"),
                        theme,
                        &opts,
                        snap.settings.connection_mode,
                        330.0,
                    ) {
                        let _ = tx.send(UiAction::SetConnectionMode(next_mode));
                    }
                });
            });
        });

        ui.add_space(8.0);
        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Правила маршрутизации")
                        .font(font_body(13.5))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let opts: Vec<(RoutingMode, &str)> = RoutingMode::ALL
                        .iter()
                        .map(|&r| (r, r.label()))
                        .collect();
                    if let Some(next_route) = pill_switch(
                        ui,
                        Id::new("set-route-mode"),
                        theme,
                        &opts,
                        snap.settings.routing_mode,
                        330.0,
                    ) {
                        let _ = tx.send(UiAction::SetRoutingMode(next_route));
                    }
                });
            });
        });

        ui.add_space(8.0);
        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Локальный прокси-порт (Mixed HTTP/SOCKS5)")
                        .font(font_body(13.0))
                        .color(theme.text_secondary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("127.0.0.1:{MIXED_PROXY_PORT}"))
                            .font(font_mono(12.5))
                            .color(theme.text_primary),
                    );
                });
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Локальный Clash API (телеметрия ядра)")
                        .font(font_body(13.0))
                        .color(theme.text_secondary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(CLASH_API_ADDR)
                            .font(font_mono(12.5))
                            .color(theme.text_primary),
                    );
                });
            });
        });
    });
}

fn render_core_zapret(
    ui: &mut Ui,
    theme: &ThemePalette,
    snap: &UiSnapshot,
    tx: &Sender<UiAction>,
) {
    frosted_card(ui, theme, 22.0, 18, |ui| {
        ui.label(
            RichText::new("ЯДРО CITRUS И ZAPRET 2.0.0")
                .font(font_mono(11.0))
                .color(theme.text_muted),
        );
        ui.add_space(10.0);

        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                let status_txt = match &snap.connection {
                    ConnectionState::Connected => "Ядро Citrus: подключено",
                    ConnectionState::Connecting => "Ядро Citrus: запуск...",
                    ConnectionState::Disconnected => "Ядро Citrus: остановлено",
                    ConnectionState::Error(e) => e.as_str(),
                };
                ui.allocate_ui_with_layout(
                    vec2((ui.available_width() - 180.0).max(120.0), 28.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add(
                            Label::new(
                                RichText::new(status_txt)
                                    .font(font_body(13.5))
                                    .color(theme.text_primary),
                            )
                            .truncate(),
                        );
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let btn_lbl = match &snap.connection {
                        ConnectionState::Connected | ConnectionState::Connecting => {
                            "Перезапустить ядро"
                        }
                        _ => "Запустить ядро",
                    };
                    if glass_pill_button(ui, theme, btn_lbl, vec2(168.0, 30.0)).clicked() {
                        let _ = tx.send(UiAction::RestartCore);
                    }
                });
            });
        });

        ui.add_space(8.0);
        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Включить Zapret 2.0.0 (winws2.exe)")
                        .font(font_body(13.5))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if toggle_switch(
                        ui,
                        Id::new("set-core-zapret-en"),
                        theme,
                        snap.settings.zapret_enabled,
                    )
                    .clicked()
                    {
                        let _ = tx.send(UiAction::ToggleZapret(!snap.settings.zapret_enabled));
                    }
                });
            });
        });

        ui.add_space(8.0);
        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("GameFilter (порты 1024–65535 TCP/UDP)")
                        .font(font_body(13.5))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if toggle_switch(
                        ui,
                        Id::new("set-core-game-filter"),
                        theme,
                        snap.settings.game_filter,
                    )
                    .clicked()
                    {
                        let _ = tx.send(UiAction::SetGameFilter(!snap.settings.game_filter));
                    }
                });
            });
        });

        ui.add_space(8.0);
        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Активная стратегия Zapret")
                        .font(font_body(13.5))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if snap.zapret_presets.is_empty() {
                        ui.label(
                            RichText::new("Стратегии не найдены")
                                .font(font_mono(12.0))
                                .color(theme.text_muted),
                        );
                    } else {
                        let cur_idx = snap
                            .zapret_presets
                            .iter()
                            .position(|p| p.id == snap.settings.selected_zapret_preset)
                            .unwrap_or(0);
                        let opts: Vec<(usize, &str)> = snap
                            .zapret_presets
                            .iter()
                            .enumerate()
                            .map(|(i, p)| (i, p.name.as_str()))
                            .collect();
                        if let Some(next_idx) = frosted_dropdown(
                            ui,
                            Id::new("set-zapret-preset-dropdown"),
                            theme,
                            cur_idx,
                            &opts,
                            230.0,
                        ) {
                            if let Some(preset) = snap.zapret_presets.get(next_idx) {
                                let _ = tx.send(UiAction::SelectZapretPreset(preset.id.clone()));
                            }
                        }
                    }
                });
            });
        });
    });
}

fn render_advanced(
    ui: &mut Ui,
    theme: &ThemePalette,
    snap: &UiSnapshot,
    tx: &Sender<UiAction>,
) {
    frosted_card(ui, theme, 22.0, 18, |ui| {
        ui.label(
            RichText::new("ДИАГНОСТИКА И ДАННЫЕ")
                .font(font_mono(11.0))
                .color(theme.text_muted),
        );
        ui.add_space(10.0);

        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                let data_dir = paths::app_data_dir().to_string_lossy().to_string();
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 160.0).max(140.0));
                    ui.label(
                        RichText::new("Папка конфигурации и логов")
                            .font(font_body_sb(13.5))
                            .color(theme.text_primary),
                    );
                    ui.add(
                        Label::new(
                            RichText::new(data_dir)
                                .font(font_mono(11.0))
                                .color(theme.text_muted),
                        )
                        .truncate(),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if glass_pill_button(ui, theme, "Открыть папку", vec2(142.0, 30.0)).clicked() {
                        let _ = tx.send(UiAction::OpenDataDir);
                    }
                });
            });
        });

        ui.add_space(8.0);
        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Сбросить настройки системного прокси Windows")
                        .font(font_body(13.5))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if glass_pill_button(ui, theme, "Сбросить прокси", vec2(142.0, 30.0)).clicked()
                    {
                        let _ = tx.send(UiAction::ResetSystemProxy);
                    }
                });
            });
        });

        ui.add_space(8.0);
        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.horizontal(|ui| {
                let upd_lbl = match &snap.update_state {
                    UpdateState::Checking => "Проверка обновлений...",
                    UpdateState::Ready(info) if info.has_update => "Доступна новая версия",
                    UpdateState::Ready(_) => "Установлена актуальная версия",
                    UpdateState::Failed(_) => "Не удалось проверить обновления",
                    UpdateState::Idle => "Проверка обновлений GitHub",
                };
                ui.label(
                    RichText::new(upd_lbl)
                        .font(font_body(13.5))
                        .color(theme.text_primary),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let checking = matches!(snap.update_state, UpdateState::Checking);
                    if glass_pill_button(
                        ui,
                        theme,
                        if checking { "Проверка..." } else { "Проверить" },
                        vec2(142.0, 30.0),
                    )
                    .clicked()
                        && !checking
                    {
                        let _ = tx.send(UiAction::CheckUpdates);
                    }
                });
            });
        });

        ui.add_space(8.0);
        nested_card(ui, theme, 16.0, 14, |ui| {
            ui.label(
                RichText::new(format!(
                    "Remontyash Relay v{APP_VERSION} • TheFunder (MIT) • Ядро Citrus + Zapret 2.0.0"
                ))
                .font(font_mono(11.5))
                .color(theme.text_muted),
            );
        });
    });
}
