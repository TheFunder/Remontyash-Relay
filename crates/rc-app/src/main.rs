#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use egui::{IconData, ViewportBuilder, ViewportCommand};
use parking_lot::Mutex;
use rc_core::controller::CoreHandle;
use rc_core::{APP_DISPLAY_NAME, ConnectionState, UiAction, win_sys};
use rc_ui::RemontyashApp;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

fn load_app_icon() -> (IconData, tray_icon::Icon) {
    let bytes = include_bytes!("../../../assets/icon_64.png");
    let rgba_img = image::load_from_memory(bytes)
        .map(|d| d.to_rgba8())
        .unwrap_or_else(|_| image::RgbaImage::new(64, 64));
    let w = rgba_img.width();
    let h = rgba_img.height();
    let raw = rgba_img.into_raw();

    let egui_icon = IconData {
        rgba: raw.clone(),
        width: w,
        height: h,
    };
    let tray = tray_icon::Icon::from_rgba(raw, w, h).expect("valid icon RGBA");
    (egui_icon, tray)
}

fn main() {
    let _single = match win_sys::acquire_single_instance() {
        Some(guard) => guard,
        None => return,
    };

    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        win_sys::emergency_cleanup();
        prev_hook(info);
    }));

    let ctx_slot: Arc<Mutex<Option<egui::Context>>> = Arc::new(Mutex::new(None));
    let wake_slot = Arc::clone(&ctx_slot);
    let wake_fn = Arc::new(move || {
        if let Some(ctx) = wake_slot.lock().as_ref() {
            ctx.request_repaint();
        }
    });

    let core = match CoreHandle::start(wake_fn) {
        Ok(c) => c,
        Err(err) => {
            eprintln!("Startup failure: {err}");
            return;
        }
    };

    let launched_autostart = std::env::args().any(|a| a == "--autostart");
    let start_minimized = core.snapshot().settings.start_minimized || launched_autostart;
    let initial_active = matches!(
        core.snapshot().connection,
        ConnectionState::Connected | ConnectionState::Connecting
    );
    let (egui_icon, tray_icon_img) = load_app_icon();

    let menu = Menu::new();
    let item_show = MenuItem::new("Показать окно", true, None);
    let item_toggle = MenuItem::new(
        if initial_active {
            "Отключить VPN"
        } else {
            "Подключить VPN"
        },
        true,
        None,
    );
    let item_quit = MenuItem::new("Выход", true, None);
    let _ = menu.append(&item_show);
    let _ = menu.append(&item_toggle);
    let _ = menu.append(&item_quit);

    let _tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip(APP_DISPLAY_NAME)
        .with_icon(tray_icon_img)
        .build()
        .ok();

    let allow_exit = Arc::new(AtomicBool::new(false));

    let show_id = item_show.id().clone();
    let toggle_id = item_toggle.id().clone();
    let quit_id = item_quit.id().clone();
    let tray_tx = core.tx.clone();
    let tray_ctx = Arc::clone(&ctx_slot);
    let tray_exit = Arc::clone(&allow_exit);
    let tray_shutdown_done = Arc::clone(&core.shutdown_done);

    std::thread::Builder::new()
        .name("rc-tray-events".into())
        .spawn(move || {
            let menu_rx = MenuEvent::receiver();
            let icon_rx = TrayIconEvent::receiver();
            loop {
                let mut wake_ui = false;
                while let Ok(ev) = menu_rx.try_recv() {
                    if ev.id == show_id {
                        win_sys::show_main_window();
                        if let Some(ctx) = tray_ctx.lock().as_ref() {
                            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                            ctx.send_viewport_cmd(ViewportCommand::Focus);
                            wake_ui = true;
                        }
                    } else if ev.id == toggle_id {
                        let _ = tray_tx.send(UiAction::QuickConnect);
                    } else if ev.id == quit_id {
                        tray_exit.store(true, Ordering::SeqCst);
                        let _ = tray_tx.send(UiAction::Shutdown);
                        let wait_start = Instant::now();
                        while !tray_shutdown_done.load(Ordering::SeqCst)
                            && wait_start.elapsed() < Duration::from_millis(2000)
                        {
                            std::thread::sleep(Duration::from_millis(25));
                        }
                        win_sys::emergency_cleanup();
                        if let Some(ctx) = tray_ctx.lock().as_ref() {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                            ctx.request_repaint();
                        }
                        std::thread::sleep(Duration::from_millis(80));
                        std::process::exit(0);
                    }
                }
                while let Ok(ev) = icon_rx.try_recv() {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = ev
                    {
                        win_sys::show_main_window();
                        if let Some(ctx) = tray_ctx.lock().as_ref() {
                            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                            ctx.send_viewport_cmd(ViewportCommand::Focus);
                            wake_ui = true;
                        }
                    }
                }
                if wake_ui {
                    if let Some(ctx) = tray_ctx.lock().as_ref() {
                        ctx.request_repaint();
                    }
                }
                std::thread::sleep(Duration::from_millis(60));
            }
        })
        .ok();

    let viewport = ViewportBuilder::default()
        .with_title(APP_DISPLAY_NAME)
        .with_inner_size([1060.0, 700.0])
        .with_min_inner_size([960.0, 640.0])
        .with_max_inner_size([1680.0, 1080.0])
        .with_resizable(true)
        .with_decorations(false)
        .with_visible(!start_minimized)
        .with_icon(egui_icon);

    let native_opts = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let snapshot = Arc::clone(&core.snapshot);
    let tx = core.tx.clone();
    let exit_flag = Arc::clone(&allow_exit);
    let shutdown_done = Arc::clone(&core.shutdown_done);
    let ui_ctx_bind = Arc::clone(&ctx_slot);

    let _ = eframe::run_native(
        APP_DISPLAY_NAME,
        native_opts,
        Box::new(move |cc| {
            *ui_ctx_bind.lock() = Some(cc.egui_ctx.clone());
            Ok(Box::new(
                RemontyashApp::new(cc, snapshot, tx, exit_flag, shutdown_done).with_tray_sync(
                    Box::new(move |active| {
                        item_toggle.set_text(if active {
                            "Отключить VPN"
                        } else {
                            "Подключить VPN"
                        });
                    }),
                ),
            ))
        }),
    );

    win_sys::emergency_cleanup();
}
