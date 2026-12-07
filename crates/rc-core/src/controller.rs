use std::collections::{HashMap, VecDeque};
use std::fs;
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::Duration;

use chrono::Local;
use futures_bridge::forward_channel;
use parking_lot::{Mutex, RwLock};
use tokio::sync::mpsc::UnboundedSender;

use crate::config_builder::build_citrus_config;
use crate::runner::{LogBuffer, ProcessRunner, discover_zapret_presets, push_log};
use crate::subs::{
    SubscriptionFetchResult, fetch_subscription_nodes, load_or_migrate_config, now_label,
    parse_subscription_payload, save_config, stable_id,
};
use crate::telemetry::{
    TelemetryState, check_github_updates, graceful_disable_tun, measure_citrus_proxy_delay,
    measure_tcp_delay, select_citrus_proxy,
};
use crate::win_sys::{
    ProcessJob, cleanup_stale_proxy_on_startup, disable_system_proxy, enable_system_proxy,
    is_elevated, relaunch_elevated,
};
use crate::{
    CLASH_API_ADDR, ConnectionMode, ConnectionState, LogLevel, ServerNode, StoredConfig,
    Subscription, UiAction, UiSnapshot, UpdateState, paths,
};

mod futures_bridge {
    use std::sync::mpsc::Receiver;
    use tokio::sync::mpsc::UnboundedSender;

    pub fn forward_channel<T: Send + 'static>(rx: Receiver<T>, tx: UnboundedSender<T>) {
        std::thread::Builder::new()
            .name("rc-action-bridge".into())
            .spawn(move || {
                while let Ok(msg) = rx.recv() {
                    if tx.send(msg).is_err() {
                        break;
                    }
                }
            })
            .ok();
    }
}

pub struct CoreHandle {
    pub snapshot: Arc<RwLock<UiSnapshot>>,
    pub tx: Sender<UiAction>,
    _job: Arc<ProcessJob>,
}

impl CoreHandle {
    pub fn start(on_ui_wake: Arc<dyn Fn() + Send + Sync>) -> Result<Self, String> {
        cleanup_stale_proxy_on_startup();
        let job = Arc::new(ProcessJob::new()?);
        let (stored, migration_notice) = load_or_migrate_config();
        let presets = discover_zapret_presets();
        let admin = is_elevated();

        let initial_snap = UiSnapshot {
            connection: ConnectionState::Disconnected,
            is_admin: admin,
            settings: stored.settings.clone(),
            subscriptions: stored.subscriptions.clone(),
            nodes: stored.nodes.clone(),
            zapret_presets: presets,
            migration_notice: migration_notice.clone(),
            ..Default::default()
        };

        let snapshot = Arc::new(RwLock::new(initial_snap));
        let (std_tx, std_rx) = mpsc::channel::<UiAction>();
        let (tokio_tx, tokio_rx) = tokio::sync::mpsc::unbounded_channel::<UiAction>();
        forward_channel(std_rx, tokio_tx.clone());

        let snap_clone = Arc::clone(&snapshot);
        let job_clone = Arc::clone(&job);
        let wake_clone = Arc::clone(&on_ui_wake);

        std::thread::Builder::new()
            .name("rc-core-runtime".into())
            .spawn(move || {
                let rt = tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .worker_threads(2)
                    .build()
                    .expect("failed to build tokio runtime");
                rt.block_on(run_backend_loop(
                    stored,
                    snap_clone,
                    job_clone,
                    tokio_tx,
                    tokio_rx,
                    wake_clone,
                ));
            })
            .map_err(|e| format!("Не удалось запустить фоновый поток: {e}"))?;

        Ok(Self {
            snapshot,
            tx: std_tx,
            _job: job,
        })
    }

    pub fn send(&self, action: UiAction) {
        let _ = self.tx.send(action);
    }

    pub fn snapshot(&self) -> UiSnapshot {
        self.snapshot.read().clone()
    }
}

enum InternalEvent {
    SubFinished {
        sub_id: String,
        res: Result<SubscriptionFetchResult, String>,
    },
    AllDelaysFinished(Vec<(String, Option<u32>)>),
    UpdatesFinished(Result<crate::UpdateInfo, String>),
}

async fn run_backend_loop(
    mut cfg: StoredConfig,
    snapshot: Arc<RwLock<UiSnapshot>>,
    job: Arc<ProcessJob>,
    _action_tx: UnboundedSender<UiAction>,
    mut action_rx: tokio::sync::mpsc::UnboundedReceiver<UiAction>,
    wake: Arc<dyn Fn() + Send + Sync>,
) {
    let logs: LogBuffer = Arc::new(Mutex::new(VecDeque::with_capacity(256)));
    push_log(
        &logs,
        "core",
        LogLevel::Info,
        "Remontyash Relay запущен (Citrus + Zapret 2.0.0)",
    );

    if let Some(note) = &snapshot.read().migration_notice {
        push_log(&logs, "subs", LogLevel::Info, note.clone());
    }

    let mut runner = ProcessRunner::new(job, Arc::clone(&logs));
    let mut telemetry = TelemetryState::default();
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap_or_default();

    let (ev_tx, mut ev_rx) = tokio::sync::mpsc::unbounded_channel::<InternalEvent>();
    let mut conn_state = ConnectionState::Disconnected;
    let mut connected_since: Option<i64> = None;
    let mut connected_server: Option<ServerNode> = None;
    let mut active_proxy_map: HashMap<String, String> = HashMap::new();
    let mut active_zapret: Option<String> = None;
    let mut tick = tokio::time::interval(Duration::from_millis(250));

    // Auto-start Zapret or VPN if enabled in settings
    if cfg.settings.zapret_enabled {
        if !is_elevated() {
            cfg.settings.zapret_enabled = false;
            let _ = save_config(&cfg);
            push_log(
                &logs,
                "zapret",
                LogLevel::Warn,
                "Автозапуск Zapret 2.0.0 пропущен: требуются права администратора (UAC)",
            );
        } else {
            match runner.start_zapret(&cfg.settings.selected_zapret_preset, cfg.settings.game_filter) {
                Ok(()) => active_zapret = Some(cfg.settings.selected_zapret_preset.clone()),
                Err(e) => {
                    cfg.settings.zapret_enabled = false;
                    let _ = save_config(&cfg);
                    push_log(&logs, "zapret", LogLevel::Warn, e);
                }
            }
        }
    }
    if cfg.settings.auto_connect_on_start {
        if let Some(node) = select_node_for_connect(&cfg) {
            let _ = start_connection(
                &node,
                &cfg,
                &mut runner,
                &mut telemetry,
                &mut conn_state,
                &mut connected_since,
                &mut connected_server,
                &mut active_proxy_map,
                &logs,
            );
        }
    }

    sync_snapshot(
        &snapshot,
        &cfg,
        &conn_state,
        connected_since,
        &connected_server,
        &mut runner,
        active_zapret.clone(),
        &logs,
        None,
    );
    wake();

    loop {
        tokio::select! {
            _ = tick.tick() => {
                // Detect unexpected core or zapret exit.
                if matches!(conn_state, ConnectionState::Connected | ConnectionState::Connecting) && !runner.is_citrus_running() {
                    let reason = logs
                        .lock()
                        .iter()
                        .rev()
                        .find(|e| e.source == "citrus" && matches!(e.level, LogLevel::Error | LogLevel::Warn))
                        .map(|e| format!("Ядро остановлено: {}", e.message))
                        .unwrap_or_else(|| "Процесс ядра завершился неожиданно".to_string());
                    conn_state = ConnectionState::Error(reason.clone());
                    push_log(&logs, "core", LogLevel::Error, reason);
                    connected_since = None;
                    connected_server = None;
                    let _ = disable_system_proxy();
                    telemetry.reset();
                } else if conn_state == ConnectionState::Connecting && runner.is_citrus_running() {
                    // Transition to Connected once Clash API answers.
                    if let Some(sample) = telemetry.poll(&http, CLASH_API_ADDR).await {
                        conn_state = ConnectionState::Connected;
                        connected_since = Some(Local::now().timestamp());
                        sync_snapshot(
                            &snapshot,
                            &cfg,
                            &conn_state,
                            connected_since,
                            &connected_server,
                            &mut runner,
                            active_zapret.clone(),
                            &logs,
                            Some(sample),
                        );
                        wake();
                        continue;
                    }
                }

                if active_zapret.is_some() && !runner.is_zapret_running() {
                    active_zapret = None;
                    cfg.settings.zapret_enabled = false;
                }

                let sample = if conn_state == ConnectionState::Connected {
                    telemetry.poll(&http, CLASH_API_ADDR).await
                } else {
                    None
                };

                sync_snapshot(
                    &snapshot,
                    &cfg,
                    &conn_state,
                    connected_since,
                    &connected_server,
                    &mut runner,
                    active_zapret.clone(),
                    &logs,
                    sample,
                );
                wake();
            }

            Some(ev) = ev_rx.recv() => {
                match ev {
                    InternalEvent::SubFinished { sub_id, res } => {
                        if let Some(sub) = cfg.subscriptions.iter_mut().find(|s| s.id == sub_id) {
                            match res {
                                Ok(fetched) => {
                                    let old_grp = sub.name.clone();
                                    if let Some(h) = fetched.title {
                                        sub.name = h;
                                    }
                                    if fetched.is_mikan_panel {
                                        sub.is_mikan_panel = true;
                                    }
                                    if fetched.mikan_conn.is_some() {
                                        sub.mikan_conn = fetched.mikan_conn;
                                    }
                                    if fetched.update_interval_hours.is_some() {
                                        sub.update_interval_hours = fetched.update_interval_hours;
                                    }
                                    if fetched.used_bytes.is_some() {
                                        sub.used_bytes = fetched.used_bytes;
                                    }
                                    if fetched.total_bytes.is_some() {
                                        sub.total_bytes = fetched.total_bytes;
                                    }
                                    if fetched.expire_ts.is_some() {
                                        sub.expire_ts = fetched.expire_ts;
                                    }
                                    if fetched.web_page_url.is_some() {
                                        sub.web_page_url = fetched.web_page_url;
                                    }
                                    let grp = sub.name.clone();
                                    let count = fetched.nodes.len();
                                    cfg.nodes.retain(|n| n.group != old_grp && n.group != grp);
                                    for mut n in fetched.nodes {
                                        n.group = grp.clone();
                                        cfg.nodes.push(n);
                                    }
                                    sub.node_count = count;
                                    sub.updated_at = Some(now_label());
                                    sub.last_error = None;
                                    let sel_valid = cfg
                                        .settings
                                        .selected_server_id
                                        .as_deref()
                                        .is_some_and(|id| cfg.nodes.iter().any(|n| n.id == id));
                                    if !sel_valid {
                                        cfg.settings.selected_server_id =
                                            cfg.nodes.first().map(|n| n.id.clone());
                                    }
                                    let mikan_tag = if sub.is_mikan_panel { " [Mikan]" } else { "" };
                                    push_log(
                                        &logs,
                                        "subs",
                                        LogLevel::Info,
                                        format!("Обновлена подписка «{grp}»{mikan_tag}: {count} серв."),
                                    );
                                }
                                Err(err) => {
                                    sub.last_error = Some(err.clone());
                                    push_log(&logs, "subs", LogLevel::Error, err);
                                }
                            }
                            let _ = save_config(&cfg);
                        }
                        snapshot.write().updating_subs = false;
                    }
                    InternalEvent::AllDelaysFinished(results) => {
                        for (id, delay) in results {
                            if let Some(node) = cfg.nodes.iter_mut().find(|n| n.id == id) {
                                node.delay_ms = delay;
                            }
                        }
                        let _ = save_config(&cfg);
                        snapshot.write().testing_delays = false;
                        push_log(&logs, "ping", LogLevel::Info, "Замер задержки серверов завершён");
                    }
                    InternalEvent::UpdatesFinished(res) => {
                        snapshot.write().update_state = match res {
                            Ok(info) => UpdateState::Ready(info),
                            Err(msg) => UpdateState::Failed(msg),
                        };
                    }
                }
                sync_snapshot(
                    &snapshot,
                    &cfg,
                    &conn_state,
                    connected_since,
                    &connected_server,
                    &mut runner,
                    active_zapret.clone(),
                    &logs,
                    None,
                );
                wake();
            }

            Some(act) = action_rx.recv() => {
                match act {
                    UiAction::ConnectSelected => {
                        if let Some(node) = select_node_for_connect(&cfg) {
                            if cfg.settings.connection_mode == ConnectionMode::VpnTun
                                && matches!(conn_state, ConnectionState::Connected | ConnectionState::Connecting)
                            {
                                graceful_disable_tun(&http, CLASH_API_ADDR).await;
                            }
                            let _ = start_connection(
                                &node,
                                &cfg,
                                &mut runner,
                                &mut telemetry,
                                &mut conn_state,
                                &mut connected_since,
                                &mut connected_server,
                                &mut active_proxy_map,
                                &logs,
                            );
                        } else {
                            conn_state = ConnectionState::Error("Сначала добавьте сервер или подписку".to_string());
                        }
                    }
                    UiAction::QuickConnect => {
                        if matches!(conn_state, ConnectionState::Connected | ConnectionState::Connecting) {
                            if cfg.settings.connection_mode == ConnectionMode::VpnTun {
                                graceful_disable_tun(&http, CLASH_API_ADDR).await;
                            }
                            stop_connection(&mut runner, &mut telemetry, &mut conn_state, &mut connected_since, &mut connected_server, &mut active_proxy_map);
                        } else if let Some(node) = pick_fastest_or_selected(&cfg) {
                            cfg.settings.selected_server_id = Some(node.id.clone());
                            let _ = save_config(&cfg);
                            let _ = start_connection(
                                &node,
                                &cfg,
                                &mut runner,
                                &mut telemetry,
                                &mut conn_state,
                                &mut connected_since,
                                &mut connected_server,
                                &mut active_proxy_map,
                                &logs,
                            );
                        } else {
                            conn_state = ConnectionState::Error("Нет доступных серверов".to_string());
                        }
                    }
                    UiAction::Disconnect => {
                        if cfg.settings.connection_mode == ConnectionMode::VpnTun
                            && matches!(conn_state, ConnectionState::Connected | ConnectionState::Connecting)
                        {
                            graceful_disable_tun(&http, CLASH_API_ADDR).await;
                        }
                        stop_connection(&mut runner, &mut telemetry, &mut conn_state, &mut connected_since, &mut connected_server, &mut active_proxy_map);
                    }
                    UiAction::SelectServer(id) => {
                        cfg.settings.selected_server_id = Some(id.clone());
                        let _ = save_config(&cfg);
                        if conn_state == ConnectionState::Connected {
                            if let (Some(node), Some(proxy_name)) = (
                                cfg.nodes.iter().find(|n| n.id == id).cloned(),
                                active_proxy_map.get(&id).cloned(),
                            ) {
                                match select_citrus_proxy(&http, CLASH_API_ADDR, "PROXY", &proxy_name).await {
                                    Ok(()) => {
                                        connected_server = Some(node.clone());
                                        push_log(
                                            &logs,
                                            "core",
                                            LogLevel::Info,
                                            format!("Узел переключён без перезапуска: {}", node.name),
                                        );
                                    }
                                    Err(e) => {
                                        push_log(&logs, "core", LogLevel::Warn, e);
                                    }
                                }
                            }
                        }
                    }
                    UiAction::ToggleFavoriteServer(id) => {
                        if let Some(pos) = cfg.settings.favorite_server_ids.iter().position(|x| x == &id) {
                            cfg.settings.favorite_server_ids.remove(pos);
                        } else {
                            cfg.settings.favorite_server_ids.push(id);
                        }
                        let _ = save_config(&cfg);
                    }
                    UiAction::DeleteServer(id) => {
                        cfg.nodes.retain(|n| n.id != id);
                        cfg.settings.favorite_server_ids.retain(|x| x != &id);
                        if cfg.settings.selected_server_id.as_deref() == Some(&id) {
                            cfg.settings.selected_server_id = cfg.nodes.first().map(|n| n.id.clone());
                        }
                        let _ = save_config(&cfg);
                    }
                    UiAction::RestartCore => {
                        let node_opt = connected_server.clone().or_else(|| select_node_for_connect(&cfg));
                        if let Some(node) = node_opt {
                            if cfg.settings.connection_mode == ConnectionMode::VpnTun
                                && matches!(conn_state, ConnectionState::Connected | ConnectionState::Connecting)
                            {
                                graceful_disable_tun(&http, CLASH_API_ADDR).await;
                            }
                            if start_connection(
                                &node,
                                &cfg,
                                &mut runner,
                                &mut telemetry,
                                &mut conn_state,
                                &mut connected_since,
                                &mut connected_server,
                                &mut active_proxy_map,
                                &logs,
                            )
                            .is_ok()
                            {
                                push_log(&logs, "core", LogLevel::Info, "Запуск/перезапуск ядра выполнен");
                            }
                        } else {
                            let msg = "Невозможно запустить ядро: сначала добавьте сервер или подписку".to_string();
                            conn_state = ConnectionState::Error(msg.clone());
                            push_log(&logs, "core", LogLevel::Error, msg);
                        }
                    }
                    UiAction::MarkAnnouncementRead(id) => {
                        cfg.settings.seen_announcement_id = Some(id);
                        let _ = save_config(&cfg);
                    }
                    UiAction::ImportTextOrUri(text) => {
                        let trimmed = text.trim();
                        let single_line = !trimmed.contains('\n') && !trimmed.contains('\r');
                        if single_line
                            && (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
                        {
                            let clean_url = trimmed.to_string();
                            let id = stable_id("sub", &clean_url);
                            let sub = Subscription {
                                id: id.clone(),
                                name: "Подписка".to_string(),
                                url: clean_url,
                                ..Default::default()
                            };
                            cfg.subscriptions.retain(|s| s.id != id);
                            cfg.subscriptions.push(sub.clone());
                            let _ = save_config(&cfg);
                            snapshot.write().updating_subs = true;
                            let hc = http.clone();
                            let etx = ev_tx.clone();
                            tokio::spawn(async move {
                                let res = fetch_subscription_nodes(&hc, &sub).await;
                                let _ = etx.send(InternalEvent::SubFinished { sub_id: id, res });
                            });
                        } else {
                            let parsed = parse_subscription_payload(trimmed, "Импорт");
                            let count = parsed.len();
                            if count == 0 {
                                push_log(&logs, "subs", LogLevel::Warn, "Не удалось распознать ссылки узлов");
                            } else {
                                for n in parsed {
                                    if !cfg.nodes.iter().any(|ex| ex.id == n.id) {
                                        cfg.nodes.push(n);
                                    }
                                }
                                let sel_valid = cfg
                                    .settings
                                    .selected_server_id
                                    .as_deref()
                                    .is_some_and(|id| cfg.nodes.iter().any(|n| n.id == id));
                                if !sel_valid {
                                    cfg.settings.selected_server_id =
                                        cfg.nodes.first().map(|n| n.id.clone());
                                }
                                let _ = save_config(&cfg);
                                push_log(&logs, "subs", LogLevel::Info, format!("Импортировано серверов: {count}"));
                            }
                        }
                    }
                    UiAction::AddSubscription { name, url } => {
                        let clean_url = url.trim().to_string();
                        if !clean_url.is_empty() {
                            let sub_name = if name.trim().is_empty() {
                                "Подписка".to_string()
                            } else {
                                name.trim().to_string()
                            };
                            let is_http = clean_url.starts_with("http://")
                                || clean_url.starts_with("https://");
                            let direct_parsed = if !is_http {
                                parse_subscription_payload(&clean_url, &sub_name)
                            } else {
                                Vec::new()
                            };
                            if !direct_parsed.is_empty() {
                                let count = direct_parsed.len();
                                for n in direct_parsed {
                                    if !cfg.nodes.iter().any(|ex| ex.id == n.id) {
                                        cfg.nodes.push(n);
                                    }
                                }
                                let sel_valid = cfg
                                    .settings
                                    .selected_server_id
                                    .as_deref()
                                    .is_some_and(|id| cfg.nodes.iter().any(|n| n.id == id));
                                if !sel_valid {
                                    cfg.settings.selected_server_id =
                                        cfg.nodes.first().map(|n| n.id.clone());
                                }
                                let _ = save_config(&cfg);
                                push_log(&logs, "subs", LogLevel::Info, format!("Импортировано серверов: {count}"));
                            } else {
                                let id = stable_id("sub", &clean_url);
                                let sub = Subscription {
                                    id: id.clone(),
                                    name: sub_name,
                                    url: clean_url,
                                    ..Default::default()
                                };
                                cfg.subscriptions.retain(|s| s.id != id);
                                cfg.subscriptions.push(sub.clone());
                                let _ = save_config(&cfg);
                                snapshot.write().updating_subs = true;
                                let hc = http.clone();
                                let etx = ev_tx.clone();
                                tokio::spawn(async move {
                                    let res = fetch_subscription_nodes(&hc, &sub).await;
                                    let _ = etx.send(InternalEvent::SubFinished { sub_id: id, res });
                                });
                            }
                        }
                    }
                    UiAction::RefreshSubscription(id) => {
                        if let Some(sub) = cfg.subscriptions.iter().find(|s| s.id == id).cloned() {
                            snapshot.write().updating_subs = true;
                            let hc = http.clone();
                            let etx = ev_tx.clone();
                            tokio::spawn(async move {
                                let res = fetch_subscription_nodes(&hc, &sub).await;
                                let _ = etx.send(InternalEvent::SubFinished { sub_id: id, res });
                            });
                        }
                    }
                    UiAction::RefreshAllSubscriptions => {
                        if !cfg.subscriptions.is_empty() {
                            snapshot.write().updating_subs = true;
                            for sub in cfg.subscriptions.clone() {
                                let hc = http.clone();
                                let etx = ev_tx.clone();
                                let id = sub.id.clone();
                                tokio::spawn(async move {
                                    let res = fetch_subscription_nodes(&hc, &sub).await;
                                    let _ = etx.send(InternalEvent::SubFinished { sub_id: id, res });
                                });
                            }
                        }
                    }
                    UiAction::DeleteSubscription(id) => {
                        if let Some(pos) = cfg.subscriptions.iter().position(|s| s.id == id) {
                            let grp = cfg.subscriptions[pos].name.clone();
                            cfg.subscriptions.remove(pos);
                            cfg.nodes.retain(|n| n.group != grp);
                            if let Some(sel) = &cfg.settings.selected_server_id {
                                if !cfg.nodes.iter().any(|n| &n.id == sel) {
                                    cfg.settings.selected_server_id = cfg.nodes.first().map(|n| n.id.clone());
                                }
                            }
                            let _ = save_config(&cfg);
                        }
                    }
                    UiAction::TestAllDelays => {
                        if !cfg.nodes.is_empty() {
                            snapshot.write().testing_delays = true;
                            let core_up = conn_state == ConnectionState::Connected;
                            let targets: Vec<(String, String, u16, Option<String>)> = cfg
                                .nodes
                                .iter()
                                .map(|n| {
                                    (
                                        n.id.clone(),
                                        n.server.clone(),
                                        n.port,
                                        if core_up {
                                            active_proxy_map.get(&n.id).cloned()
                                        } else {
                                            None
                                        },
                                    )
                                })
                                .collect();
                            let hc = http.clone();
                            let etx = ev_tx.clone();
                            tokio::spawn(async move {
                                let mut handles = Vec::new();
                                for (id, host, port, proxy_name) in targets {
                                    let c = hc.clone();
                                    handles.push(tokio::spawn(async move {
                                        let api_delay = match proxy_name {
                                            Some(name) => {
                                                measure_citrus_proxy_delay(&c, CLASH_API_ADDR, &name).await
                                            }
                                            None => None,
                                        };
                                        let d = match api_delay {
                                            Some(ms) => Some(ms),
                                            None => measure_tcp_delay(&host, port).await,
                                        };
                                        (id, d)
                                    }));
                                }
                                let mut res = Vec::with_capacity(handles.len());
                                for h in handles {
                                    if let Ok(pair) = h.await {
                                        res.push(pair);
                                    }
                                }
                                let _ = etx.send(InternalEvent::AllDelaysFinished(res));
                            });
                        }
                    }
                    UiAction::SetConnectionMode(mode) => {
                        let changed = cfg.settings.connection_mode != mode;
                        let was_tun = cfg.settings.connection_mode == ConnectionMode::VpnTun;
                        cfg.settings.connection_mode = mode;
                        let _ = save_config(&cfg);
                        if changed && matches!(conn_state, ConnectionState::Connected | ConnectionState::Connecting) {
                            if was_tun {
                                graceful_disable_tun(&http, CLASH_API_ADDR).await;
                            }
                            if let Some(node) = connected_server.clone().or_else(|| select_node_for_connect(&cfg)) {
                                let _ = start_connection(
                                    &node,
                                    &cfg,
                                    &mut runner,
                                    &mut telemetry,
                                    &mut conn_state,
                                    &mut connected_since,
                                    &mut connected_server,
                                    &mut active_proxy_map,
                                    &logs,
                                );
                            }
                        }
                    }
                    UiAction::SetRoutingMode(routing) => {
                        let changed = cfg.settings.routing_mode != routing;
                        cfg.settings.routing_mode = routing;
                        let _ = save_config(&cfg);
                        if changed && matches!(conn_state, ConnectionState::Connected | ConnectionState::Connecting) {
                            if cfg.settings.connection_mode == ConnectionMode::VpnTun {
                                graceful_disable_tun(&http, CLASH_API_ADDR).await;
                            }
                            if let Some(node) = connected_server.clone().or_else(|| select_node_for_connect(&cfg)) {
                                let _ = start_connection(
                                    &node,
                                    &cfg,
                                    &mut runner,
                                    &mut telemetry,
                                    &mut conn_state,
                                    &mut connected_since,
                                    &mut connected_server,
                                    &mut active_proxy_map,
                                    &logs,
                                );
                            }
                        }
                    }
                    UiAction::SetDarkMode(dark) => {
                        cfg.settings.dark_mode = dark;
                        let _ = save_config(&cfg);
                    }
                    UiAction::SetBackdropPreset(preset) => {
                        cfg.settings.backdrop_preset = preset;
                        let _ = save_config(&cfg);
                    }
                    UiAction::SetBackdropIntensity(val) => {
                        cfg.settings.backdrop_intensity = val.min(100);
                        let _ = save_config(&cfg);
                    }
                    UiAction::SetBackdropAnimated(v) => {
                        cfg.settings.backdrop_animated = v;
                        let _ = save_config(&cfg);
                    }
                    UiAction::SetShowMascot(v) => {
                        cfg.settings.show_mascot = v;
                        let _ = save_config(&cfg);
                    }
                    UiAction::SetSnowEnabled(v) => {
                        cfg.settings.snow_enabled = v;
                        let _ = save_config(&cfg);
                    }
                    UiAction::SetAutoConnect(v) => {
                        cfg.settings.auto_connect_on_start = v;
                        let _ = save_config(&cfg);
                    }
                    UiAction::SetStartMinimized(v) => {
                        cfg.settings.start_minimized = v;
                        let _ = save_config(&cfg);
                    }
                    UiAction::SetGameFilter(v) => {
                        cfg.settings.game_filter = v;
                        let _ = save_config(&cfg);
                    }
                    UiAction::ToggleZapret(enable) => {
                        cfg.settings.zapret_enabled = enable;
                        let _ = save_config(&cfg);
                        if enable {
                            match runner.start_zapret(&cfg.settings.selected_zapret_preset, cfg.settings.game_filter) {
                                Ok(()) => active_zapret = Some(cfg.settings.selected_zapret_preset.clone()),
                                Err(e) => {
                                    cfg.settings.zapret_enabled = false;
                                    let _ = save_config(&cfg);
                                    push_log(&logs, "zapret", LogLevel::Error, e);
                                }
                            }
                        } else {
                            runner.stop_zapret();
                            active_zapret = None;
                        }
                    }
                    UiAction::SelectZapretPreset(preset_id) => {
                        cfg.settings.selected_zapret_preset = preset_id.clone();
                        let _ = save_config(&cfg);
                        if cfg.settings.zapret_enabled {
                            match runner.start_zapret(&preset_id, cfg.settings.game_filter) {
                                Ok(()) => active_zapret = Some(preset_id),
                                Err(e) => push_log(&logs, "zapret", LogLevel::Error, e),
                            }
                        }
                    }
                    UiAction::ClearLogs => {
                        logs.lock().clear();
                    }
                    UiAction::ResetSystemProxy => {
                        match disable_system_proxy() {
                            Ok(()) => push_log(&logs, "sys", LogLevel::Info, "Системный прокси Windows сброшен"),
                            Err(e) => push_log(&logs, "sys", LogLevel::Error, e),
                        }
                    }
                    UiAction::OpenDataDir => {
                        let dir = paths::app_data_dir();
                        let _ = fs::create_dir_all(&dir);
                        crate::win_sys::open_folder(&dir);
                    }
                    UiAction::CheckUpdates => {
                        snapshot.write().update_state = UpdateState::Checking;
                        let hc = http.clone();
                        let etx = ev_tx.clone();
                        tokio::spawn(async move {
                            let res = check_github_updates(&hc).await;
                            let _ = etx.send(InternalEvent::UpdatesFinished(res));
                        });
                    }
                    UiAction::RelaunchElevated => {
                        if let Err(e) = relaunch_elevated() {
                            push_log(&logs, "sys", LogLevel::Error, e);
                        } else {
                            if cfg.settings.connection_mode == ConnectionMode::VpnTun
                                && matches!(conn_state, ConnectionState::Connected | ConnectionState::Connecting)
                            {
                                graceful_disable_tun(&http, CLASH_API_ADDR).await;
                            }
                            stop_connection(&mut runner, &mut telemetry, &mut conn_state, &mut connected_since, &mut connected_server, &mut active_proxy_map);
                            runner.stop_zapret();
                            std::process::exit(0);
                        }
                    }
                    UiAction::Shutdown => {
                        if cfg.settings.connection_mode == ConnectionMode::VpnTun
                            && matches!(conn_state, ConnectionState::Connected | ConnectionState::Connecting)
                        {
                            graceful_disable_tun(&http, CLASH_API_ADDR).await;
                        }
                        stop_connection(&mut runner, &mut telemetry, &mut conn_state, &mut connected_since, &mut connected_server, &mut active_proxy_map);
                        runner.stop_zapret();
                        break;
                    }
                }
                sync_snapshot(
                    &snapshot,
                    &cfg,
                    &conn_state,
                    connected_since,
                    &connected_server,
                    &mut runner,
                    active_zapret.clone(),
                    &logs,
                    None,
                );
                wake();
            }
        }
    }
}

fn select_node_for_connect(cfg: &StoredConfig) -> Option<ServerNode> {
    if let Some(id) = &cfg.settings.selected_server_id {
        if let Some(found) = cfg.nodes.iter().find(|n| &n.id == id) {
            return Some(found.clone());
        }
    }
    cfg.nodes.first().cloned()
}

fn pick_fastest_or_selected(cfg: &StoredConfig) -> Option<ServerNode> {
    cfg.nodes
        .iter()
        .filter(|n| n.delay_ms.is_some())
        .min_by_key(|n| n.delay_ms.unwrap_or(u32::MAX))
        .cloned()
        .or_else(|| select_node_for_connect(cfg))
}

#[allow(clippy::too_many_arguments)]
fn start_connection(
    node: &ServerNode,
    cfg: &StoredConfig,
    runner: &mut ProcessRunner,
    telemetry: &mut TelemetryState,
    conn_state: &mut ConnectionState,
    connected_since: &mut Option<i64>,
    connected_server: &mut Option<ServerNode>,
    active_proxy_map: &mut HashMap<String, String>,
    logs: &LogBuffer,
) -> Result<(), String> {
    if cfg.settings.connection_mode == ConnectionMode::VpnTun && !is_elevated() {
        let msg = "Для режима VPN (TUN) требуются права администратора".to_string();
        *conn_state = ConnectionState::Error(msg.clone());
        push_log(logs, "sys", LogLevel::Error, &msg);
        return Err(msg);
    }

    let rdir = paths::runtime_dir();
    if let Err(e) = fs::create_dir_all(&rdir) {
        let msg = format!("Ошибка создания runtime: {e}");
        *conn_state = ConnectionState::Error(msg.clone());
        push_log(logs, "core", LogLevel::Error, &msg);
        return Err(msg);
    }
    let runtime_cfg_path = paths::citrus_runtime_config();
    let (cfg_json, proxy_map) = build_citrus_config(
        node,
        &cfg.nodes,
        cfg.settings.connection_mode,
        cfg.settings.routing_mode,
    );
    let pretty = serde_json::to_string_pretty(&cfg_json).unwrap_or_default();
    if let Err(e) = fs::write(&runtime_cfg_path, pretty) {
        let msg = format!("Не удалось записать citrus.json: {e}");
        *conn_state = ConnectionState::Error(msg.clone());
        push_log(logs, "core", LogLevel::Error, &msg);
        return Err(msg);
    }

    if let Err(e) = runner.start_citrus(&runtime_cfg_path) {
        *conn_state = ConnectionState::Error(e.clone());
        push_log(logs, "core", LogLevel::Error, &e);
        return Err(e);
    }

    if cfg.settings.connection_mode == ConnectionMode::SystemProxy {
        if let Err(e) = enable_system_proxy() {
            push_log(logs, "sys", LogLevel::Error, e.clone());
        }
    } else {
        let _ = disable_system_proxy();
    }

    telemetry.reset();
    *active_proxy_map = proxy_map;
    *connected_server = Some(node.clone());
    *connected_since = None;
    *conn_state = ConnectionState::Connecting;
    push_log(logs, "core", LogLevel::Info, format!("Подключение к {}", node.name));
    Ok(())
}

fn stop_connection(
    runner: &mut ProcessRunner,
    telemetry: &mut TelemetryState,
    conn_state: &mut ConnectionState,
    connected_since: &mut Option<i64>,
    connected_server: &mut Option<ServerNode>,
    active_proxy_map: &mut HashMap<String, String>,
) {
    runner.stop_citrus();
    let _ = disable_system_proxy();
    telemetry.reset();
    active_proxy_map.clear();
    *conn_state = ConnectionState::Disconnected;
    *connected_since = None;
    *connected_server = None;
}

#[allow(clippy::too_many_arguments)]
fn sync_snapshot(
    snapshot: &Arc<RwLock<UiSnapshot>>,
    cfg: &StoredConfig,
    conn_state: &ConnectionState,
    connected_since: Option<i64>,
    connected_server: &Option<ServerNode>,
    runner: &mut ProcessRunner,
    active_zapret: Option<String>,
    logs: &LogBuffer,
    sample: Option<crate::telemetry::TelemetrySample>,
) {
    let mut s = snapshot.write();
    s.connection = conn_state.clone();
    s.connected_since = connected_since;
    s.connected_server = connected_server.clone();
    s.zapret_running = active_zapret.is_some() && runner.is_zapret_running();
    s.active_zapret_preset = active_zapret;
    s.settings = cfg.settings.clone();
    s.subscriptions = cfg.subscriptions.clone();
    s.nodes = cfg.nodes.clone();
    s.logs = logs.lock().iter().cloned().collect();

    if *conn_state != ConnectionState::Connected {
        s.download_bps = 0;
        s.upload_bps = 0;
        s.session_down = 0;
        s.session_up = 0;
        s.app_traffic.clear();
    } else if let Some(sm) = sample {
        s.download_bps = sm.download_bps;
        s.upload_bps = sm.upload_bps;
        s.session_down = sm.session_down;
        s.session_up = sm.session_up;
        s.app_traffic = sm.app_traffic;
    }
}
