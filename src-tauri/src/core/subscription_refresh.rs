//! 远程订阅余量轻量只读刷新模块（沿用 clash-pill 设计，精准适配 v2rayN SubItem）
//! 特性：
//! - 严格只读：仅请求 SubItem 远程 URL 的 HTTP 响应头解析 Subscription-Userinfo，绝不改写 guiNDB.db；
//! - 隐私安全：订阅 URL 严格留在后端内存，绝不暴露给前端、日志或磁盘；
//! - 网络自适应：直连优先（兼容国内 CDN 与 TUN 模式），失败自动走 127.0.0.1:{LocalPort} 代理兜底；
//! - 智能降级：若用户使用自建单节点（无 SubItem 或无流量响应头），前端自动呈现「当前节点与路由信息卡」。

use futures_util::future::join_all;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::AppHandle;

use crate::core::traffic_ws::emit_status;
use crate::core::{FreshQuota, SharedState};

/// 解析后的订阅流量响应头数据
#[derive(Debug, Clone, Copy)]
pub struct ParsedUserInfo {
    pub upload: u64,
    pub download: u64,
    pub total: u64,
    pub expire: Option<i64>,
}

/// 刷新单个远程订阅（uid = Some）或并行刷新全部启用远程订阅（uid = None）
pub async fn refresh_subscriptions_now(
    app: &AppHandle,
    state: &Arc<SharedState>,
    target_uid: Option<String>,
) -> Result<(usize, usize), String> {
    let snap = state.reload_v2rayn_snapshot();
    let proxy_port = snap.local_port;

    let targets: Vec<(String, String, Option<String>)> = match target_uid {
        Some(uid) => match snap.subscription_urls.get(&uid) {
            Some(url) => vec![(
                uid.clone(),
                url.clone(),
                snap.subscription_user_agents.get(&uid).cloned(),
            )],
            None => return Err("当前未找到可在线刷新的远程订阅链接".to_string()),
        },
        None => snap
            .remote_sub_order
            .iter()
            .filter_map(|uid| {
                snap.subscription_urls.get(uid).map(|url| {
                    (
                        uid.clone(),
                        url.clone(),
                        snap.subscription_user_agents.get(uid).cloned(),
                    )
                })
            })
            .collect(),
    };

    if targets.is_empty() {
        return Err("v2rayN 中暂无启用的远程订阅链接".to_string());
    }

    let total_targets = targets.len();
    let tasks = targets.into_iter().map(|(uid, url, ua)| async move {
        let res = fetch_subscription_userinfo(&url, ua.as_deref(), proxy_port).await;
        (uid, res)
    });

    let results = join_all(tasks).await;
    let mut ok_count = 0usize;
    let mut last_err = String::new();

    for (uid, res) in results {
        match res {
            Ok(parsed) => {
                ok_count += 1;
                state.set_fresh_quota(
                    uid,
                    FreshQuota {
                        upload: parsed.upload,
                        download: parsed.download,
                        total: parsed.total,
                        expire: parsed.expire,
                    },
                );
            }
            Err(e) => {
                last_err = e;
            }
        }
    }

    state.apply_fresh_quotas_to_status();
    emit_status(app, state);

    if ok_count == 0 {
        return Err(if last_err.is_empty() {
            "订阅服务器未返回 Subscription-Userinfo 流量信息".to_string()
        } else {
            last_err
        });
    }

    Ok((ok_count, total_targets))
}

async fn fetch_subscription_userinfo(
    url: &str,
    user_agent: Option<&str>,
    proxy_port: u16,
) -> Result<ParsedUserInfo, String> {
    // 1. 直连优先（适配国内中转地址与已启用的 TUN 模式）
    if let Ok(info) = try_fetch_with_client(url, user_agent, None).await {
        return Ok(info);
    }
    // 2. 直连受阻时自动经由本地 v2rayN 混合端口代理兜底
    try_fetch_with_client(url, user_agent, Some(proxy_port)).await
}

async fn try_fetch_with_client(
    url: &str,
    user_agent: Option<&str>,
    proxy_port: Option<u16>,
) -> Result<ParsedUserInfo, String> {
    let ua = user_agent
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or("v2rayN/8.0");

    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent(ua);

    if let Some(port) = proxy_port.filter(|&p| p > 0) {
        let proxy_url = format!("http://127.0.0.1:{port}");
        let proxy =
            reqwest::Proxy::all(&proxy_url).map_err(|e| format!("构造代理客户端失败: {e}"))?;
        builder = builder.proxy(proxy);
    } else {
        builder = builder.no_proxy();
    }

    let client = builder
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))?;

    // 仅获取 HTTP 响应头解析 Subscription-Userinfo，收到响应头后直接丢弃正文
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("请求订阅地址失败: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("订阅服务器返回状态码 {}", resp.status()));
    }

    let header_val = resp
        .headers()
        .get("subscription-userinfo")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| "响应头中未包含 Subscription-Userinfo 流量字段".to_string())?;

    parse_userinfo_header(header_val)
}

fn parse_userinfo_header(raw: &str) -> Result<ParsedUserInfo, String> {
    let mut upload = 0u64;
    let mut download = 0u64;
    let mut total = 0u64;
    let mut expire: Option<i64> = None;

    for part in raw.split(';') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        match key.as_str() {
            "upload" => {
                if let Ok(n) = val.parse::<u64>() {
                    upload = n;
                }
            }
            "download" => {
                if let Ok(n) = val.parse::<u64>() {
                    download = n;
                }
            }
            "total" => {
                if let Ok(n) = val.parse::<u64>() {
                    total = n;
                }
            }
            "expire" => {
                if let Ok(n) = val.parse::<i64>() {
                    if n > 0 {
                        expire = Some(n);
                    }
                }
            }
            _ => {}
        }
    }

    if total == 0 {
        return Err("订阅返回的流量总额为 0".to_string());
    }

    Ok(ParsedUserInfo {
        upload,
        download,
        total,
        expire,
    })
}

/// 启动后台远程订阅探测与定时静默刷新任务：
/// - 启动 2 秒后若检测到 guiNDB.db 存在启用的远程订阅，静默探测一次 Subscription-Userinfo 响应头；
/// - 之后遵循用户设置的 sub_refresh_interval_mins（关闭 / 30分 / 60分）按周期刷新。
pub fn spawn_subscription_auto_refresh(app: AppHandle, state: Arc<SharedState>) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let has_remote = state
            .status
            .read()
            .map(|s| s.has_remote_subscriptions)
            .unwrap_or(false);
        if has_remote {
            let _ = refresh_subscriptions_now(&app, &state, None).await;
        }

        let mut last_refresh = Instant::now();
        let mut ticker = tokio::time::interval(Duration::from_secs(60));
        loop {
            ticker.tick().await;
            let mins = state
                .settings
                .read()
                .map(|s| s.sub_refresh_interval_mins)
                .unwrap_or(0);
            if mins == 0 {
                continue;
            }
            let has_remote_now = state
                .status
                .read()
                .map(|s| s.has_remote_subscriptions)
                .unwrap_or(false);
            if !has_remote_now {
                continue;
            }
            if last_refresh.elapsed() >= Duration::from_secs(mins as u64 * 60) {
                last_refresh = Instant::now();
                let _ = refresh_subscriptions_now(&app, &state, None).await;
            }
        }
    });
}
