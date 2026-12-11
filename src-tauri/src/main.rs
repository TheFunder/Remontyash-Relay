#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use rc_core::controller::CoreHandle;
use rc_core::{APP_DISPLAY_NAME, APP_VERSION, GITHUB_REPO, UiAction, UiSnapshot, paths};
use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, Wry};

struct AppState {
    core: Arc<CoreHandle>,
    quitting: Arc<AtomicBool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppMeta {
    display_name: String,
    version: String,
    data_dir: String,
    mixed_proxy_port: u16,
    clash_api_addr: String,
    github_repo: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct MinigameRecords {
    #[serde(default)]
    block_blast_best: u32,
    #[serde(default)]
    snake_best: u32,
}

fn minigame_records_path() -> PathBuf {
    paths::config_path()
        .parent()
        .map(|p| p.join("minigames.txt"))
        .unwrap_or_else(|| PathBuf::from("minigames.txt"))
}

fn load_minigame_records() -> MinigameRecords {
    let mut records = MinigameRecords::default();
    if let Ok(text) = fs::read_to_string(minigame_records_path()) {
        for line in text.lines() {
            if let Some((key, value)) = line.split_once('=') {
                if let Ok(n) = value.trim().parse::<u32>() {
                    match key.trim() {
                        "block_blast_best" => records.block_blast_best = n,
                        "snake_best" => records.snake_best = n,
                        _ => {}
                    }
                }
            }
        }
    }
    records
}

#[tauri::command]
fn get_snapshot(state: State<'_, AppState>) -> UiSnapshot {
    state.core.snapshot()
}

#[tauri::command]
fn core_send_action(state: State<'_, AppState>, action: UiAction) -> Result<(), String> {
    state.core.send(action);
    Ok(())
}

#[tauri::command]
fn get_app_meta() -> AppMeta {
    AppMeta {
        display_name: APP_DISPLAY_NAME.to_string(),
        version: APP_VERSION.to_string(),
        data_dir: paths::app_data_dir().to_string_lossy().to_string(),
        mixed_proxy_port: rc_core::MIXED_PROXY_PORT,
        clash_api_addr: rc_core::CLASH_API_ADDR.to_string(),
        github_repo: GITHUB_REPO.to_string(),
    }
}

#[tauri::command]
fn load_minigame_records_cmd() -> MinigameRecords {
    load_minigame_records()
}

#[tauri::command]
fn save_minigame_records_cmd(records: MinigameRecords) -> Result<(), String> {
    let path = minigame_records_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let body = format!(
        "block_blast_best={}\nsnake_best={}\n",
        records.block_blast_best, records.snake_best
    );
    fs::write(path, body).map_err(|e| e.to_string())
}

#[tauri::command]
fn win_minimize(window: WebviewWindow) -> Result<(), String> {
    window.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
fn win_toggle_maximize(window: WebviewWindow) -> Result<(), String> {
    let maximized = window.is_maximized().map_err(|e| e.to_string())?;
    if maximized {
        window.unmaximize().map_err(|e| e.to_string())
    } else {
        window.maximize().map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn win_hide(window: WebviewWindow) -> Result<(), String> {
    let _ = window.emit("app://tray-sleep", true);
    let _ = window.minimize();
    window.hide().map_err(|e| e.to_string())
}

#[tauri::command]
fn win_start_drag(window: WebviewWindow) -> Result<(), String> {
    window.start_dragging().map_err(|e| e.to_string())
}

#[tauri::command]
fn win_is_maximized(window: WebviewWindow) -> Result<bool, String> {
    window.is_maximized().map_err(|e| e.to_string())
}

#[tauri::command]
fn win_is_minimized(window: WebviewWindow) -> Result<bool, String> {
    window.is_minimized().map_err(|e| e.to_string())
}

#[tauri::command]
fn win_is_visible(window: WebviewWindow) -> Result<bool, String> {
    window.is_visible().map_err(|e| e.to_string())
}

#[tauri::command]
fn win_start_resize(window: tauri::Window, direction: String) -> Result<(), String> {
    use tauri_runtime::ResizeDirection;
    let dir = match direction.as_str() {
        "North" => ResizeDirection::North,
        "NorthEast" => ResizeDirection::NorthEast,
        "East" => ResizeDirection::East,
        "SouthEast" => ResizeDirection::SouthEast,
        "South" => ResizeDirection::South,
        "SouthWest" => ResizeDirection::SouthWest,
        "West" => ResizeDirection::West,
        "NorthWest" => ResizeDirection::NorthWest,
        other => return Err(format!("unknown resize direction: {other}")),
    };
    window.start_resize_dragging(dir).map_err(|e| e.to_string())
}

#[tauri::command]
fn refresh_window_effect(window: WebviewWindow, dark: bool) {
    apply_window_effect(&window, dark);
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    graceful_quit(&app);
}

#[cfg(target_os = "windows")]
fn apply_window_effect(window: &WebviewWindow, dark: bool) {
    use window_vibrancy::{apply_acrylic, apply_mica};

    // Windows 11 Mica is the premium look; Windows 10 falls back to Acrylic.
    if apply_mica(window, Some(dark)).is_err() {
        let tint = if dark {
            (10, 14, 20, 188)
        } else {
            (236, 243, 250, 148)
        };
        let _ = apply_acrylic(window, Some(tint));
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_window_effect(window: &WebviewWindow, _dark: bool) {
    use window_vibrancy::{apply_blur, apply_vibrancy, NSVisualEffectMaterial};
    let _ = apply_vibrancy(window, NSVisualEffectMaterial::HudWindow, None, None);
    let _ = apply_blur(window, Some((18, 18, 18, 120)));
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        let _ = window.emit("app://tray-sleep", false);
    }
}

fn graceful_quit(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let (core, quitting) = {
            let state = app.state::<AppState>();
            (Arc::clone(&state.core), Arc::clone(&state.quitting))
        };
        quitting.store(true, Ordering::SeqCst);
        core.send(UiAction::Shutdown);
        let start = Instant::now();
        while !core.shutdown_done.load(Ordering::SeqCst)
            && start.elapsed() < Duration::from_millis(2200)
        {
            std::thread::sleep(Duration::from_millis(25));
        }
        rc_core::win_sys::emergency_cleanup();
        app.exit(0);
    });
}

fn main() {
    let _single = match rc_core::win_sys::acquire_single_instance() {
        Some(guard) => guard,
        None => return,
    };

    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        rc_core::win_sys::emergency_cleanup();
        prev_hook(info);
    }));

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            core_send_action,
            get_app_meta,
            load_minigame_records_cmd,
            save_minigame_records_cmd,
            win_minimize,
            win_toggle_maximize,
            win_hide,
            win_start_drag,
            win_is_maximized,
            win_is_minimized,
            win_is_visible,
            win_start_resize,
            refresh_window_effect,
            quit_app
        ])
        .setup(|app| {
            let core = match CoreHandle::start(Arc::new(|| {})) {
                Ok(handle) => Arc::new(handle),
                Err(err) => {
                    eprintln!("Startup failure: {err}");
                    return Err(Box::<dyn std::error::Error>::from(err));
                }
            };

            let quitting = Arc::new(AtomicBool::new(false));
            let toggle_item_slot: Arc<Mutex<Option<MenuItem<Wry>>>> = Arc::new(Mutex::new(None));
            app.manage(AppState {
                core: Arc::clone(&core),
                quitting: Arc::clone(&quitting),
            });

            let handle = app.handle().clone();
            let window = app
                .get_webview_window("main")
                .ok_or_else(|| "main window is missing".to_string())?;

            let snapshot = core.snapshot();
            apply_window_effect(&window, snapshot.settings.dark_mode);
            rc_core::win_sys::apply_window_rounding();

            // System tray with a live Connect/Disconnect item.
            let show_item = MenuItem::with_id(app, "show", "Показать окно", true, None::<&str>)?;
            let initial_active = matches!(
                snapshot.connection,
                rc_core::ConnectionState::Connected | rc_core::ConnectionState::Connecting
            );
            let toggle_item = MenuItem::with_id(
                app,
                "toggle",
                if initial_active {
                    "Отключить VPN"
                } else {
                    "Подключить VPN"
                },
                true,
                None::<&str>,
            )?;
            let quit_item = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
            let separator = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(
                app,
                &[&show_item, &toggle_item, &separator, &quit_item],
            )?;
            *toggle_item_slot.lock() = Some(toggle_item);

            if let Some(icon) = app.default_window_icon().cloned() {
                TrayIconBuilder::new()
                    .icon(icon)
                    .tooltip(APP_DISPLAY_NAME)
                    .menu(&menu)
                    .show_menu_on_left_click(false)
                    .on_menu_event(|app, event| match event.id.as_ref() {
                        "show" => show_main_window(app),
                        "toggle" => {
                            if let Some(state) = app.try_state::<AppState>() {
                                state.core.send(UiAction::QuickConnect);
                            }
                        }
                        "quit" => graceful_quit(app),
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let tauri::tray::TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            show_main_window(tray.app_handle());
                        }
                    })
                    .build(app)?;
            }

            // Snapshot bridge: coalesced `core://snapshot` events at 4 Hz.
            let emitter_app = handle.clone();
            let emitter_core = Arc::clone(&core);
            let emitter_quitting = Arc::clone(&quitting);
            let emitter_toggle = Arc::clone(&toggle_item_slot);
            std::thread::Builder::new()
                .name("rc-tauri-snapshot".into())
                .spawn(move || {
                    let mut last_json = String::new();
                    let mut last_active: Option<bool> = None;
                    loop {
                        if emitter_quitting.load(Ordering::SeqCst) {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(250));
                        let snap = emitter_core.snapshot();
                        let active = matches!(
                            snap.connection,
                            rc_core::ConnectionState::Connected | rc_core::ConnectionState::Connecting
                        );
                        if last_active != Some(active) {
                            last_active = Some(active);
                            if let Some(item) = emitter_toggle.lock().as_ref() {
                                let _ = item.set_text(if active {
                                    "Отключить VPN"
                                } else {
                                    "Подключить VPN"
                                });
                            }
                        }
                        let json = match serde_json::to_string(&snap) {
                            Ok(json) => json,
                            Err(_) => continue,
                        };
                        if json != last_json {
                            last_json = json;
                            let _ = emitter_app.emit("core://snapshot", &snap);
                        }
                    }
                })
                .ok();

            let start_minimized = snapshot.settings.start_minimized
                || std::env::args().any(|a| a == "--autostart");
            if start_minimized {
                let _ = window.emit("app://tray-sleep", true);
                let _ = window.minimize();
                let _ = window.hide();
            } else {
                let _ = window.show();
                let _ = window.set_focus();
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let quitting = app
                    .try_state::<AppState>()
                    .map(|s| s.quitting.load(Ordering::SeqCst))
                    .unwrap_or(false);
                if !quitting {
                    api.prevent_close();
                    let _ = window.emit("app://tray-sleep", true);
                    let _ = window.minimize();
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Remontyash Relay");

    rc_core::win_sys::emergency_cleanup();
}
