//! 三态连通性检测 + 实时网速引擎（全面兼容 sing-box TUN、Xray 原生 TUN 与纯系统代理）
//!
//! 1. **sing-box TUN（`channel = "clash-api"`）**：
//!    动态读取 configPre.json / config.json 暴露的 external_controller（及 sing-box 存活时的 LocalPort+6 兜底），
//!    接入 ws://{controller}/traffic 实时网速、周期同步 /configs（Rule/Global/Direct）与 /connections 活跃连接；
//! 2. **Xray 原生 TUN（`channel = "xray-tun"`，v2rayN 8.0.6「旧版 TUN 保护 = Off」默认模式）**：
//!    结合 guiNConfig.json TunModeItem.EnableTun + config.json tun 入站 + Windows GetIfTable2 虚拟网卡状态
//!    准确点亮 TUN 运行态，并直接读取 Wintun 虚拟网卡内核级 InOctets/OutOctets 每秒计算实时上下行网速；
//! 3. **仅主核 + 系统代理（`channel = "local-port"`）**：
//!    使用 Windows GetExtendedTcpTable 静默检测本地混合端口 LISTEN 状态，绝不发起 TCP 探活连接，
//!    既保证关闭 TUN 时绝不误报离线，也彻底消灭 Xray Info 日志中的 health check connection 刷屏。

use futures_util::StreamExt;
use serde::Deserialize;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;

use crate::core::clash_api::ClashApiEndpoint;
use crate::core::discovery::{probe_running_processes, ProcessProbe, V2raynSnapshot};
use crate::core::SharedState;
use crate::system::net_win::{
    is_local_tcp_port_listening, read_v2rayn_tun_counters, TunInterfaceSample,
};

#[derive(Debug, Deserialize)]
struct TrafficFrame {
    #[serde(default)]
    up: u64,
    #[serde(default)]
    down: u64,
}

/// 静默探测本地混合代理端口是否正在监听（Windows 下通过 GetExtendedTcpTable 零连接检测，不触发 Xray 日志）
pub async fn probe_local_port(port: u16) -> bool {
    if port == 0 {
        return false;
    }
    #[cfg(windows)]
    {
        is_local_tcp_port_listening(port)
    }
    #[cfg(not(windows))]
    {
        let addr = format!("127.0.0.1:{port}");
        tokio::time::timeout(Duration::from_millis(350), TcpStream::connect(addr))
            .await
            .map(|r| r.is_ok())
            .unwrap_or(false)
    }
}

/// 执行一次完整的状态探测刷新（供启动、配置变更、手动重连及断开降级复用）
pub async fn refresh_two_layer_status(app: &AppHandle, state: &Arc<SharedState>) {
    let settings = state
        .settings
        .read()
        .map(|s| s.clone())
        .unwrap_or_default();
    let procs = probe_running_processes();
    let snap = state.reload_v2rayn_snapshot_with_probe(&procs);

    if let Some((ep, cfg)) = state
        .clash_api
        .probe_endpoint(&settings, &snap, procs.sing_box_running)
        .await
    {
        let conns = state.clash_api.get_connections().await.unwrap_or_default();
        let tun_active = compute_clash_api_tun_active(&snap, &procs);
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

    let port_ok = probe_local_port(snap.local_port).await;
    apply_non_clash_state(app, state, &snap, &procs, port_ok, None);
}

/// 启动后台探测、实时网速流与状态同步协程
pub fn spawn_background_sync(app: AppHandle, state: Arc<SharedState>) {
    // 任务 1：sing-box Clash API 探测 + /traffic 实时网速 WebSocket 订阅（指数退避重连）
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

            // 若既无 sing-box 进程运行、又无用户自定义控制器地址，跳过无效 HTTP 探测（由任务 2 维护 Xray TUN / 主核态）
            let should_probe_clash = procs.sing_box_running
                || !settings.custom_controller_url.trim().is_empty()
                || (snap.enable_legacy_protect && snap.config_tun_enabled);

            let probed = if should_probe_clash {
                state_ws
                    .clash_api
                    .probe_endpoint(&settings, &snap, procs.sing_box_running)
                    .await
            } else {
                state_ws.clash_api.clear_endpoint();
                None
            };

            let Some((endpoint, cfg)) = probed else {
                let port_ok = probe_local_port(snap.local_port).await;
                let layer1_online = procs.any_core_running() && port_ok;
                apply_non_clash_state(&app_ws, &state_ws, &snap, &procs, port_ok, None);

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
            let tun_active = compute_clash_api_tun_active(&snap, &procs);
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

            // 断开瞬间立刻平滑评估 Xray 原生 TUN / 本地主核状态，不误闪「离线」
            let after_procs = probe_running_processes();
            let after_snap = state_ws.reload_v2rayn_snapshot_with_probe(&after_procs);
            let after_port = probe_local_port(after_snap.local_port).await;
            apply_non_clash_state(&app_ws, &state_ws, &after_snap, &after_procs, after_port, None);

            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });

    // 任务 2：每 1 秒轻量运行态同步与 Xray 原生 TUN Wintun 实时网速采样
    // - Clash API 在线时：每 2 秒校对 /configs (mode) 与 /connections (活跃连接统计)
    // - Clash API 未连接时：每秒静默检查端口与 Xray 原生 TUN 网卡，直接计算实时上下行网速
    let app_poll = app;
    let state_poll = state;
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        let mut tick_count: u64 = 0;
        let mut prev_tun_sample: Option<(TunInterfaceSample, Instant)> = None;

        loop {
            interval.tick().await;
            tick_count = tick_count.wrapping_add(1);

            if let Some(ep) = state_poll.clash_api.current_endpoint() {
                prev_tun_sample = None;
                // Clash API 模式下每 2 秒校对一次 /configs 与 /connections 即可
                if tick_count % 2 != 0 {
                    continue;
                }
                let procs = probe_running_processes();
                let core_label = procs.core_label().to_string();
                let cfg_res = state_poll.clash_api.get_configs().await;
                let conn_res = state_poll.clash_api.get_connections().await;
                if let Ok(cfg) = cfg_res {
                    let mode_norm = normalize_mode(&cfg.mode);
                    let mode_locked = state_poll.is_mode_locked();
                    let snap = state_poll.v2rayn.read().map(|v| v.clone()).unwrap_or_default();
                    let tun_now = compute_clash_api_tun_active(&snap, &procs);

                    let changed = if let Ok(mut st) = state_poll.status.write() {
                        let mut diff = !st.connected || !st.clash_api_connected || !st.speed_available;
                        st.connected = true;
                        st.clash_api_connected = true;
                        st.speed_available = true;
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
                let procs = probe_running_processes();
                let snap = state_poll
                    .v2rayn
                    .read()
                    .map(|v| v.clone())
                    .unwrap_or_default();
                let port_ok = probe_local_port(snap.local_port).await;
                let layer1_online = procs.any_core_running() && port_ok;

                let tun_sample = if layer1_online && snap.config_tun_enabled {
                    read_v2rayn_tun_counters(snap.tun_interface_name.as_deref())
                } else {
                    None
                };

                let speeds = match (&prev_tun_sample, &tun_sample) {
                    (Some((prev, prev_t)), Some(cur)) if prev.alias == cur.alias => {
                        let dt = prev_t.elapsed().as_secs_f64();
                        if dt >= 0.2 {
                            // TUN 虚拟网卡方向：OutOctets = 发往 TUN（上传），InOctets = 从 TUN 收回（下载）
                            let up = ((cur.out_octets.saturating_sub(prev.out_octets)) as f64 / dt)
                                .round() as u64;
                            let down = ((cur.in_octets.saturating_sub(prev.in_octets)) as f64 / dt)
                                .round() as u64;
                            Some((up, down))
                        } else {
                            None
                        }
                    }
                    _ => None,
                };

                prev_tun_sample = tun_sample.as_ref().map(|s| (s.clone(), Instant::now()));

                apply_non_clash_state(
                    &app_poll,
                    &state_poll,
                    &snap,
                    &procs,
                    port_ok,
                    Some((tun_sample, speeds)),
                );
            }
        }
    });
}

fn compute_clash_api_tun_active(snap: &V2raynSnapshot, procs: &ProcessProbe) -> bool {
    snap.config_tun_enabled || snap.config_has_tun_inbound || procs.sing_box_running
}

/// 评估非 Clash API 模式下的状态（自动区分 Xray 原生 TUN / 仅主核端口 / 离线）
fn apply_non_clash_state(
    app: &AppHandle,
    state: &Arc<SharedState>,
    snap: &V2raynSnapshot,
    procs: &ProcessProbe,
    port_ok: bool,
    sampled: Option<(Option<TunInterfaceSample>, Option<(u64, u64)>)>,
) {
    let online = procs.any_core_running() && port_ok;
    let (tun_sample, speed_pair) = match sampled {
        Some((sample, sp)) => (sample, sp),
        None => {
            let sample = if online && snap.config_tun_enabled {
                read_v2rayn_tun_counters(snap.tun_interface_name.as_deref())
            } else {
                None
            };
            (sample, None)
        }
    };

    // Xray 原生 TUN（旧版 TUN 保护 = Off）或未暴露 Clash API 的 TUN：
    // 主核在线 + EnableTun == true + (配置含 tun 入站 OR 检测到活跃 Wintun 网卡 OR 明确为非旧版保护 Xray TUN)
    let xray_tun_active = online
        && snap.config_tun_enabled
        && (snap.config_has_tun_inbound
            || tun_sample.is_some()
            || (!snap.enable_legacy_protect && procs.xray_running));

    let next_channel = if xray_tun_active {
        "xray-tun"
    } else if online {
        "local-port"
    } else {
        "disconnected"
    };

    let next_core_label = if xray_tun_active {
        "Xray 原生 TUN".to_string()
    } else {
        procs.core_label().to_string()
    };

    let next_endpoint_label = if xray_tun_active {
        if let Some(ref nic) = tun_sample {
            format!("127.0.0.1:{}（Xray 原生 TUN · {}）", snap.local_port, nic.alias)
        } else {
            format!("127.0.0.1:{}（Xray 原生 TUN 运行中）", snap.local_port)
        }
    } else if online {
        format!("127.0.0.1:{}（主核在线，TUN 未开启）", snap.local_port)
    } else {
        "未检测到运行中的 v2rayN".to_string()
    };

    let speed_ready = xray_tun_active && tun_sample.is_some();

    let changed = if let Ok(mut st) = state.status.write() {
        let mut diff = st.connected != online
            || st.clash_api_connected
            || st.tun_enabled != xray_tun_active
            || st.speed_available != speed_ready
            || st.channel != next_channel
            || st.core_label != next_core_label
            || st.endpoint_label != next_endpoint_label;

        st.connected = online;
        st.clash_api_connected = false;
        st.tun_enabled = xray_tun_active;
        st.speed_available = speed_ready;
        st.channel = next_channel.to_string();
        st.core_label = next_core_label;
        st.endpoint_label = next_endpoint_label;
        st.active_connections = 0;
        st.proxy_connections = 0;
        st.direct_connections = 0;

        if speed_ready {
            if let Some((up, down)) = speed_pair {
                if st.up_speed != up || st.down_speed != down {
                    st.up_speed = up;
                    st.down_speed = down;
                    diff = true;
                }
            }
        } else if st.up_speed != 0 || st.down_speed != 0 {
            st.up_speed = 0;
            st.down_speed = 0;
            diff = true;
        }
        diff
    } else {
        false
    };

    if changed {
        emit_status(app, state);
    }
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
        st.speed_available = true;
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
