//! 两层连通性检测 + sing-box Clash API 实时网速 WebSocket (/traffic) 与连接统计后台任务
//!
//! 两层状态探测设计（核心防坑：关闭 TUN 仅用 Xray + 系统代理时绝不误报「离线」）：
//! - 第 1 层（主核在线）：检测 v2rayN.exe / xray.exe / sing-box.exe 进程存活，且本地混合端口
//!   127.0.0.1:{Inbound[0].LocalPort} TCP 连通 -> connected = true, channel = "local-port"；
//! - 第 2 层（TUN & Clash API）：动态探测 configPre.json 暴露的 external_controller（或手动覆盖），
//!   连通后建立 ws://{controller}/traffic 订阅实时网速、周期同步 /configs（mode）与 /connections，
//!   并结合 TunModeItem.EnableTun / configPre.json 真实判定 tun_enabled。

use futures_util::StreamExt;
use serde::Deserialize;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;

use crate::core::clash_api::ClashApiEndpoint;
use crate::core::discovery::{probe_running_processes, ProcessProbe, V2raynSnapshot};
use crate::core::SharedState;

#[derive(Debug, Deserialize)]
struct TrafficFrame {
    #[serde(default)]
    up: u64,
    #[serde(default)]
    down: u64,
}

/// 轻量探测本地混合代理端口是否正在监听（350ms 超时，绝不阻塞）
pub async fn probe_local_port(port: u16) -> bool {
    if port == 0 {
        return false;
    }
    let addr = format!("127.0.0.1:{port}");
    tokio::time::timeout(Duration::from_millis(350), TcpStream::connect(addr))
        .await
        .map(|r| r.is_ok())
        .unwrap_or(false)
}

/// 执行一次完整的两层状态刷新（供启动、重连及 TUN 关闭后平滑降级复用）
pub async fn refresh_two_layer_status(app: &AppHandle, state: &Arc<SharedState>) {
    let settings = state
        .settings
        .read()
        .map(|s| s.clone())
        .unwrap_or_default();
    let procs = probe_running_processes();
    let snap = state.reload_v2rayn_snapshot_with_probe(&procs);

    if let Some((ep, cfg)) = state.clash_api.probe_endpoint(&settings, &snap).await {
        let conns = state.clash_api.get_connections().await.unwrap_or_default();
        let tun_active = compute_tun_active(&snap, &procs);
        apply_clash_api_online(
            app,
            state,
            &ep,
            &cfg.mode,
            tun_active,
            procs.core_label(),
            conns.total,
            conns.proxy,
            conns.direct,
        );
        return;
    }

    // 第 2 层未连通，回退评估第 1 层主核在线态
    let port_ok = probe_local_port(snap.local_port).await;
    apply_layer1_only_state(app, state, &snap, &procs, port_ok);
}

/// 启动后台两层探测、实时网速流与配置/连接统计同步协程
pub fn spawn_background_sync(app: AppHandle, state: Arc<SharedState>) {
    // 任务 1：Clash API 探测 + /traffic 实时网速 WebSocket 订阅（指数退避重连）
    let app_ws = app.clone();
    let state_ws = state.clone();
    tauri::async_runtime::spawn(async move {
        let mut backoff_secs = 1u64;
        loop {
            let settings = state_ws
                .settings
                .read()
                .map(|s| s.clone())
                .unwrap_or_default();
            let procs = probe_running_processes();
            let snap = state_ws.reload_v2rayn_snapshot_with_probe(&procs);

            let Some((endpoint, cfg)) = state_ws.clash_api.probe_endpoint(&settings, &snap).await
            else {
                // TUN / Clash API 未运行，评估第 1 层主核在线态（避免仅开系统代理时误报离线）
                let port_ok = probe_local_port(snap.local_port).await;
                let layer1_online = procs.any_core_running() && port_ok;
                apply_layer1_only_state(&app_ws, &state_ws, &snap, &procs, port_ok);

                // 主核在线时缩短探测上限为 3s，便于用户刚打开 TUN 时快速接入实时网速
                let max_backoff = if layer1_online { 3 } else { 5 };
                tokio::time::sleep(Duration::from_secs(backoff_secs.min(max_backoff))).await;
                backoff_secs = (backoff_secs * 2).min(max_backoff);
                continue;
            };

            // 第 2 层 Clash API 连通，重置退避并推送完整状态
            backoff_secs = 1;
            let conns = state_ws
                .clash_api
                .get_connections()
                .await
                .unwrap_or_default();
            let tun_active = compute_tun_active(&snap, &procs);
            apply_clash_api_online(
                &app_ws,
                &state_ws,
                &endpoint,
                &cfg.mode,
                tun_active,
                procs.core_label(),
                conns.total,
                conns.proxy,
                conns.direct,
            );

            // 进入 /traffic 实时网速流循环，直到 TUN 关闭或内核重启
            if let Err(err) = stream_traffic_loop(&app_ws, &state_ws, &endpoint).await {
                tracing::debug!("sing-box /traffic 实时网速流断开，将自动重探: {err}");
            }

            state_ws.clash_api.clear_endpoint();

            // 断开瞬间立刻评估第 1 层：若只是关闭了 TUN 而 Xray 仍在线，直接平滑降级不闪「离线」
            let after_procs = probe_running_processes();
            let after_snap = state_ws.reload_v2rayn_snapshot_with_probe(&after_procs);
            let after_port = probe_local_port(after_snap.local_port).await;
            apply_layer1_only_state(&app_ws, &state_ws, &after_snap, &after_procs, after_port);

            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });

    // 任务 2：每 2 秒轻量校验运行态
    // - Clash API 在线时：同步 /configs (mode) 与 /connections (活跃连接统计)
    // - Clash API 离线时：持续刷新第 1 层进程与本地混合端口存活状态
    let app_poll = app;
    let state_poll = state;
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(2));
        loop {
            interval.tick().await;
            let procs = probe_running_processes();
            let core_label = procs.core_label().to_string();

            if let Some(ep) = state_poll.clash_api.current_endpoint() {
                let cfg_res = state_poll.clash_api.get_configs().await;
                let conn_res = state_poll.clash_api.get_connections().await;
                if let Ok(cfg) = cfg_res {
                    let mode_norm = normalize_mode(&cfg.mode);
                    let mode_locked = state_poll.is_mode_locked();
                    let snap = state_poll.v2rayn.read().map(|v| v.clone()).unwrap_or_default();
                    let tun_now = compute_tun_active(&snap, &procs);

                    let changed = if let Ok(mut st) = state_poll.status.write() {
                        let mut diff = !st.connected || !st.clash_api_connected;
                        st.connected = true;
                        st.clash_api_connected = true;
                        st.channel = "clash-api".to_string();
                        st.endpoint_label = ep.base_url.clone();
                        if st.core_label != core_label {
                            st.core_label = core_label;
                            diff = true;
                        }
                        if st.tun_enabled != tun_now {
                            st.tun_enabled = tun_now;
                            diff = true;
                        }
                        if !mode_locked && st.mode != mode_norm {
                            st.mode = mode_norm;
                            diff = true;
                        }
                        if let Ok(conns) = conn_res {
                            if st.active_connections != conns.total
                                || st.proxy_connections != conns.proxy
                                || st.direct_connections != conns.direct
                            {
                                st.active_connections = conns.total;
                                st.proxy_connections = conns.proxy;
                                st.direct_connections = conns.direct;
                                diff = true;
                            }
                        }
                        diff
                    } else {
                        false
                    };
                    if changed {
                        emit_status(&app_poll, &state_poll);
                    }
                }
            } else {
                let local_port = state_poll
                    .v2rayn
                    .read()
                    .map(|v| v.local_port)
                    .unwrap_or(10808);
                let port_ok = probe_local_port(local_port).await;
                let layer1_online = procs.any_core_running() && port_ok;
                let next_channel = if layer1_online {
                    "local-port"
                } else {
                    "disconnected"
                };
                let next_label = if layer1_online {
                    format!("127.0.0.1:{local_port}（主核在线，TUN 未开启）")
                } else {
                    "未检测到运行中的 v2rayN".to_string()
                };

                let changed = if let Ok(mut st) = state_poll.status.write() {
                    let diff = st.connected != layer1_online
                        || st.clash_api_connected
                        || st.tun_enabled
                        || st.channel != next_channel
                        || st.core_label != core_label;
                    st.connected = layer1_online;
                    st.clash_api_connected = false;
                    st.tun_enabled = false;
                    st.channel = next_channel.to_string();
                    st.endpoint_label = next_label;
                    st.core_label = core_label;
                    st.up_speed = 0;
                    st.down_speed = 0;
                    st.active_connections = 0;
                    st.proxy_connections = 0;
                    st.direct_connections = 0;
                    diff
                } else {
                    false
                };
                if changed {
                    emit_status(&app_poll, &state_poll);
                }
            }
        }
    });
}

fn compute_tun_active(snap: &V2raynSnapshot, procs: &ProcessProbe) -> bool {
    // Clash API 已经连通的前提下，只要配置启用 TUN、configPre 包含 tun 入站或 sing-box 进程存活，即判定 TUN 运行中
    snap.config_tun_enabled || snap.config_pre_has_tun || procs.sing_box_running
}

async fn stream_traffic_loop(
    app: &AppHandle,
    state: &Arc<SharedState>,
    endpoint: &ClashApiEndpoint,
) -> Result<(), String> {
    let stripped = endpoint
        .base_url
        .trim_start_matches("http://")
        .trim_start_matches("https://");
    let host_port = stripped
        .split('/')
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "无效的 Clash API 地址".to_string())?;

    let tcp = TcpStream::connect(host_port)
        .await
        .map_err(|e| format!("TCP 连接 {host_port} 失败: {e}"))?;

    let ws_url = format!("ws://{host_port}/traffic");
    let mut req = ws_url
        .into_client_request()
        .map_err(|e| format!("构造 WS 请求失败: {e}"))?;
    if !endpoint.secret.is_empty() {
        if let Ok(val) = HeaderValue::from_str(&format!("Bearer {}", endpoint.secret)) {
            req.headers_mut().insert("Authorization", val);
        }
    }

    let (mut ws, _) = tokio_tungstenite::client_async(req, tcp)
        .await
        .map_err(|e| format!("WS 握手失败: {e}"))?;

    while let Some(msg) = ws.next().await {
        match msg {
            Ok(Message::Text(txt)) => handle_traffic_text(app, state, &txt),
            Ok(Message::Close(_)) => break,
            Err(e) => return Err(format!("WS 读取异常: {e}")),
            _ => {}
        }
    }
    Ok(())
}

fn handle_traffic_text(app: &AppHandle, state: &Arc<SharedState>, text: &str) {
    if let Ok(frame) = serde_json::from_str::<TrafficFrame>(text) {
        if let Ok(mut st) = state.status.write() {
            st.up_speed = frame.up;
            st.down_speed = frame.down;
        }
        emit_status(app, state);
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_clash_api_online(
    app: &AppHandle,
    state: &Arc<SharedState>,
    endpoint: &ClashApiEndpoint,
    mode: &str,
    tun_enabled: bool,
    core_label: &str,
    total_conns: usize,
    proxy_conns: usize,
    direct_conns: usize,
) {
    let mode_locked = state.is_mode_locked();
    if let Ok(mut st) = state.status.write() {
        st.connected = true;
        st.clash_api_connected = true;
        st.channel = "clash-api".to_string();
        st.endpoint_label = endpoint.base_url.clone();
        st.core_label = core_label.to_string();
        st.tun_enabled = tun_enabled;
        if !mode_locked {
            st.mode = normalize_mode(mode);
        }
        st.active_connections = total_conns;
        st.proxy_connections = proxy_conns;
        st.direct_connections = direct_conns;
    }
    emit_status(app, state);
}

fn apply_layer1_only_state(
    app: &AppHandle,
    state: &Arc<SharedState>,
    snap: &V2raynSnapshot,
    procs: &ProcessProbe,
    port_ok: bool,
) {
    let online = procs.any_core_running() && port_ok;
    if let Ok(mut st) = state.status.write() {
        st.connected = online;
        st.clash_api_connected = false;
        st.tun_enabled = false;
        st.channel = if online {
            "local-port".to_string()
        } else {
            "disconnected".to_string()
        };
        st.endpoint_label = if online {
            format!("127.0.0.1:{}（主核在线，TUN 未开启）", snap.local_port)
        } else {
            "未检测到运行中的 v2rayN".to_string()
        };
        st.core_label = procs.core_label().to_string();
        st.up_speed = 0;
        st.down_speed = 0;
        st.active_connections = 0;
        st.proxy_connections = 0;
        st.direct_connections = 0;
    }
    emit_status(app, state);
}

pub fn normalize_mode(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "global" => "global".to_string(),
        "direct" => "direct".to_string(),
        _ => "rule".to_string(),
    }
}

/// 将最新运行态快照广播到前端窗口
pub fn emit_status(app: &AppHandle, state: &Arc<SharedState>) {
    if let Ok(st) = state.status.read() {
        let _ = app.emit("runtime-status", st.clone());
    }
}
