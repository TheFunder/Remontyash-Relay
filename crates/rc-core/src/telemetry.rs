use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde::Deserialize;
use tokio::net::TcpStream;

use crate::{APP_VERSION, AppTrafficRow, GITHUB_REPO, UpdateInfo};

#[derive(Debug, Deserialize)]
struct ClashConnectionsResp {
    #[serde(rename = "downloadTotal", default)]
    download_total: u64,
    #[serde(rename = "uploadTotal", default)]
    upload_total: u64,
    #[serde(default)]
    connections: Option<Vec<ClashConnection>>,
}

#[derive(Debug, Deserialize)]
struct ClashConnection {
    #[serde(default)]
    download: u64,
    #[serde(default)]
    upload: u64,
    metadata: Option<ClashMetadata>,
}

#[derive(Debug, Deserialize)]
struct ClashMetadata {
    #[serde(rename = "process", default)]
    process: String,
    #[serde(rename = "processPath", default)]
    process_path: String,
}

#[derive(Default)]
pub struct TelemetryState {
    prev_down: u64,
    prev_up: u64,
    prev_at: Option<Instant>,
}

pub struct TelemetrySample {
    pub download_bps: u64,
    pub upload_bps: u64,
    pub session_down: u64,
    pub session_up: u64,
    pub app_traffic: Vec<AppTrafficRow>,
}

impl TelemetryState {
    pub fn reset(&mut self) {
        self.prev_down = 0;
        self.prev_up = 0;
        self.prev_at = None;
    }

    pub async fn poll(
        &mut self,
        client: &reqwest::Client,
        api_addr: &str,
    ) -> Option<TelemetrySample> {
        let url = format!("http://{api_addr}/connections");
        let resp = client
            .get(&url)
            .bearer_auth(crate::CLASH_API_SECRET)
            .timeout(Duration::from_millis(450))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let data = resp.json::<ClashConnectionsResp>().await.ok()?;
        let now = Instant::now();

        let (down_bps, up_bps) = match self.prev_at {
            Some(prev) => {
                let dt = now.duration_since(prev).as_secs_f64().max(0.05);
                let d_down = data.download_total.saturating_sub(self.prev_down);
                let d_up = data.upload_total.saturating_sub(self.prev_up);
                ((d_down as f64 / dt) as u64, (d_up as f64 / dt) as u64)
            }
            None => (0, 0),
        };
        self.prev_down = data.download_total;
        self.prev_up = data.upload_total;
        self.prev_at = Some(now);

        let mut by_app: HashMap<String, (usize, u64, u64)> = HashMap::new();
        for conn in data.connections.unwrap_or_default() {
            let name = conn
                .metadata
                .as_ref()
                .and_then(|m| {
                    if !m.process.trim().is_empty() {
                        Some(m.process.trim().to_string())
                    } else if !m.process_path.trim().is_empty() {
                        std::path::Path::new(&m.process_path)
                            .file_name()
                            .and_then(|s| s.to_str())
                            .map(str::to_string)
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| "System".to_string());

            let entry = by_app.entry(name).or_insert((0, 0, 0));
            entry.0 += 1;
            entry.1 = entry.1.saturating_add(conn.download);
            entry.2 = entry.2.saturating_add(conn.upload);
        }

        let mut app_traffic: Vec<AppTrafficRow> = by_app
            .into_iter()
            .map(|(process_name, (active_connections, down_bytes, up_bytes))| AppTrafficRow {
                process_name,
                active_connections,
                down_bytes,
                up_bytes,
            })
            .collect();
        app_traffic.sort_by(|a, b| {
            (b.down_bytes + b.up_bytes)
                .cmp(&(a.down_bytes + a.up_bytes))
                .then_with(|| a.process_name.cmp(&b.process_name))
        });
        app_traffic.truncate(16);

        Some(TelemetrySample {
            download_bps: down_bps,
            upload_bps: up_bps,
            session_down: data.download_total,
            session_up: data.upload_total,
            app_traffic,
        })
    }
}

pub async fn measure_tcp_delay(server: &str, port: u16) -> Option<u32> {
    let addr = format!("{server}:{port}");
    let start = Instant::now();
    match tokio::time::timeout(Duration::from_millis(2400), TcpStream::connect(&addr)).await {
        Ok(Ok(_stream)) => Some(start.elapsed().as_millis().max(1) as u32),
        _ => None,
    }
}

#[derive(Deserialize)]
struct CitrusDelayResp {
    #[serde(default)]
    delay: u32,
}

/// Measures true end-to-end proxy delay through Citrus REST API (`GET /proxies/{name}/delay`).
pub async fn measure_citrus_proxy_delay(
    client: &reqwest::Client,
    api_addr: &str,
    proxy_name: &str,
) -> Option<u32> {
    let encoded: String = url::form_urlencoded::byte_serialize(proxy_name.as_bytes()).collect();
    let encoded_path = encoded.replace('+', "%20");
    let url = format!(
        "http://{api_addr}/proxies/{encoded_path}/delay?timeout=5000&url=http%3A%2F%2Fcp.cloudflare.com%2Fgenerate_204"
    );
    let resp = client
        .get(&url)
        .bearer_auth(crate::CLASH_API_SECRET)
        .timeout(Duration::from_millis(5500))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let parsed = resp.json::<CitrusDelayResp>().await.ok()?;
    (parsed.delay > 0).then_some(parsed.delay)
}

/// Switches the active node inside a running Citrus `select` group (`PUT /proxies/{group}`)
/// without restarting `citrus.exe` or tearing down TUN.
pub async fn select_citrus_proxy(
    client: &reqwest::Client,
    api_addr: &str,
    group: &str,
    proxy_name: &str,
) -> Result<(), String> {
    let encoded_group: String = url::form_urlencoded::byte_serialize(group.as_bytes())
        .collect::<String>()
        .replace('+', "%20");
    let url = format!("http://{api_addr}/proxies/{encoded_group}");
    let body = serde_json::json!({ "name": proxy_name });
    let resp = client
        .put(&url)
        .bearer_auth(crate::CLASH_API_SECRET)
        .json(&body)
        .timeout(Duration::from_secs(4))
        .send()
        .await
        .map_err(|e| format!("Ошибка переключения узла через Citrus API: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "Citrus API отклонил переключение узла (HTTP {})",
            resp.status().as_u16()
        ));
    }
    Ok(())
}

/// Gracefully disables TUN via `PATCH /configs` and closes active connections
/// before stopping `citrus.exe`, preventing orphan Wintun adapters on Windows.
pub async fn graceful_disable_tun(client: &reqwest::Client, api_addr: &str) {
    let cfg_url = format!("http://{api_addr}/configs");
    let _ = client
        .patch(&cfg_url)
        .bearer_auth(crate::CLASH_API_SECRET)
        .json(&serde_json::json!({ "tun": { "enable": false } }))
        .timeout(Duration::from_millis(1200))
        .send()
        .await;
    let conn_url = format!("http://{api_addr}/connections");
    let _ = client
        .delete(&conn_url)
        .bearer_auth(crate::CLASH_API_SECRET)
        .timeout(Duration::from_millis(600))
        .send()
        .await;
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

/// Checks GitHub Releases (`TheFunder/RemontyashConnect`) for a newer version,
/// returning clean localized status errors instead of raw HTTP/TLS error dumps.
pub async fn check_github_updates(client: &reqwest::Client) -> Result<UpdateInfo, String> {
    let url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let resp = client
        .get(&url)
        .header("User-Agent", format!("RemontyashRelay/{APP_VERSION}"))
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                "Сервер GitHub не ответил вовремя. Повторите попытку позже.".to_string()
            } else {
                "Нет подключения к серверу обновлений GitHub.".to_string()
            }
        })?;

    if resp.status().as_u16() == 404 {
        return Ok(UpdateInfo {
            tag: format!("v{APP_VERSION}"),
            current_version: APP_VERSION.to_string(),
            has_update: false,
            release_url: format!("https://github.com/{GITHUB_REPO}/releases"),
            asset_url: None,
            notes: "Установлена актуальная версия.".to_string(),
        });
    }

    if !resp.status().is_success() {
        return Err(format!(
            "Сервис обновлений временно недоступен (код {}).",
            resp.status().as_u16()
        ));
    }

    let rel = resp
        .json::<GhRelease>()
        .await
        .map_err(|_| "Некорректный формат ответа от GitHub Releases.".to_string())?;

    let latest_ver = parse_semver(&rel.tag_name);
    let cur_ver = parse_semver(APP_VERSION);
    let has_update = latest_ver > cur_ver;
    let asset_url = rel
        .assets
        .into_iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        .map(|a| a.browser_download_url);

    Ok(UpdateInfo {
        tag: rel.tag_name,
        current_version: APP_VERSION.to_string(),
        has_update,
        release_url: rel.html_url,
        asset_url,
        notes: rel.body,
    })
}

fn parse_semver(tag: &str) -> (u32, u32, u32) {
    let clean = tag.trim().trim_start_matches('v');
    let mut parts = clean.split('.').map(|p| {
        p.chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u32>()
            .unwrap_or(0)
    });
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}
