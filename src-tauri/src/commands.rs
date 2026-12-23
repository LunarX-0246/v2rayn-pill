//! 暴露给前端的全部 Tauri Commands 接口层
//! 包含：初始状态获取、配置保存与自启/原生缩放同步、模式切换（含 TUN 关闭优雅降级）、
//! 系统代理双轨同步（热键优先 + 注册表兜底 + 乐观保护锁）、TUN 诚实呼出、清理活跃连接、
//! 命中区上报、拖拽吸附、手动重连、订阅余量只读刷新与一键呼出 v2rayN。

use serde::Serialize;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;

use crate::config::app_settings::{save_settings, ui_scale_factor, AppSettings};
use crate::core::subscription_refresh::refresh_subscriptions_now;
use crate::core::traffic_ws::{emit_status, normalize_mode, refresh_two_layer_status};
use crate::core::{HitRect, RuntimeStatus, SharedState};
use crate::system::proxy_win::{read_system_proxy_enabled, set_system_proxy};
use crate::system::v2rayn_sync::{open_v2rayn_window, trigger_v2rayn_hotkey};
use crate::system::window_dock::{
    dock_window_to_right_side, reset_window_to_top_center, snap_to_nearest_edge,
};

/// 初始化返回载荷
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialPayload {
    pub settings: AppSettings,
    pub status: RuntimeStatus,
}

/// 操作反馈（含可选的轻量提示文案与最新状态快照）
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionFeedback {
    pub ok: bool,
    pub notice: Option<String>,
    pub status: RuntimeStatus,
}

/// 拖拽贴边吸附返回的新停靠状态
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockSnapResult {
    pub dock_edge: String,
    pub pos_x: f64,
    pub pos_y: f64,
}

/// 获取应用初始配置与实时运行态快照
#[tauri::command]
pub fn get_initial_state(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<InitialPayload, String> {
    let actual_autostart = app.autolaunch().is_enabled().unwrap_or(false);
    let mut settings = state
        .settings
        .read()
        .map_err(|_| "读取配置锁失败".to_string())?
        .clone();
    settings.auto_start = actual_autostart;

    let status = state
        .status
        .read()
        .map_err(|_| "读取运行态锁失败".to_string())?
        .clone();

    Ok(InitialPayload { settings, status })
}

/// 保存用户偏好设置并立即应用置顶、开机自启、WebView2 原生缩放与连接配置变更
#[tauri::command]
pub async fn save_app_settings(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    next: AppSettings,
) -> Result<AppSettings, String> {
    let (prev_dir, prev_ctrl, prev_secret, prev_autostart, prev_top_offset, prev_ui_scale) = {
        let cur = state
            .settings
            .read()
            .map_err(|_| "读取配置失败".to_string())?;
        (
            cur.custom_v2rayn_dir.clone(),
            cur.custom_controller_url.clone(),
            cur.custom_secret.clone(),
            cur.auto_start,
            cur.pill_top_offset,
            cur.ui_scale.clone(),
        )
    };

    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_always_on_top(next.always_on_top);
        if next.ui_scale != prev_ui_scale {
            let _ = win.set_zoom(ui_scale_factor(&next.ui_scale));
        }
        if next.layout_preference == "pill"
            && (next.pill_top_offset - prev_top_offset).abs() > 0.1
        {
            let _ = reset_window_to_top_center(&win, next.pill_top_offset);
        }
    }

    if next.auto_start != prev_autostart {
        let launcher = app.autolaunch();
        let res = if next.auto_start {
            launcher.enable()
        } else {
            launcher.disable()
        };
        if let Err(e) = res {
            tracing::warn!("设置开机自启失败: {e}");
        }
    }

    {
        let mut guard = state
            .settings
            .write()
            .map_err(|_| "写入配置失败".to_string())?;
        *guard = next.clone();
    }
    save_settings(&next)?;

    if next.custom_v2rayn_dir != prev_dir
        || next.custom_controller_url != prev_ctrl
        || next.custom_secret != prev_secret
    {
        state.clash_api.clear_endpoint();
        refresh_two_layer_status(&app, &state).await;
    }

    Ok(next)
}

/// 切换出站模式（Rule / Global / Direct）
/// - TUN 开启（Clash API 在线）时：乐观加锁 1.2s + PATCH /configs + 二次 GET /configs 校验；
/// - TUN 关闭时：诚实返回提示，绝不伪造切换成功。
#[tauri::command]
pub async fn switch_proxy_mode(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    mode: String,
) -> Result<ActionFeedback, String> {
    if state.clash_api.current_endpoint().is_none() {
        let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
        let notice = if status.channel == "xray-tun" {
            "Xray 原生 TUN 不支持热切模式；在 v2rayN「Tun 模式设置」开启「旧版 TUN 保护」切换为 sing-box 后支持秒切"
                .to_string()
        } else {
            "需在 v2rayN 开启 TUN 模式后支持秒切分流模式".to_string()
        };
        return Ok(ActionFeedback {
            ok: false,
            notice: Some(notice),
            status,
        });
    }

    let target = normalize_mode(&mode);
    let prev_mode = state
        .status
        .read()
        .map(|s| s.mode.clone())
        .unwrap_or_else(|_| "rule".to_string());

    state.lock_mode_for(Duration::from_millis(1200));
    if let Ok(mut st) = state.status.write() {
        st.mode = target.clone();
    }

    if let Err(err) = state.clash_api.patch_mode(&target).await {
        if let Ok(mut st) = state.status.write() {
            st.mode = prev_mode;
        }
        emit_status(&app, &state);
        let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
        return Ok(ActionFeedback {
            ok: false,
            notice: Some(format!("切换模式失败：{err}")),
            status,
        });
    }

    // 二次校验 sing-box /configs 真实生效模式
    tokio::time::sleep(Duration::from_millis(80)).await;
    let verified = match state.clash_api.get_configs().await {
        Ok(cfg) => normalize_mode(&cfg.mode),
        Err(_) => target.clone(),
    };
    if let Ok(mut st) = state.status.write() {
        st.mode = verified.clone();
    }
    emit_status(&app, &state);

    let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
    Ok(ActionFeedback {
        ok: verified == target,
        notice: None,
        status,
    })
}

/// 切换系统代理（双轨协同 + 乐观保护锁防回弹）
/// - 轨道 A（优先）：若同时识别到 SystemProxySet(2) 与 SystemProxyClear(1) 热键，走 SendInput 原生触发，
///   实现与 v2rayN 主界面下拉框及托盘红/蓝图标 100% 同步；
/// - 轨道 B（兜底）：直接写 Windows Internet Settings 注册表（端口取 Inbound[0].LocalPort，
///   绕过列表取 SystemProxyExceptions）并广播 InternetSetOptionW 秒生效。
#[tauri::command]
pub async fn toggle_system_proxy(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<ActionFeedback, String> {
    let snap = state.reload_v2rayn_snapshot();
    let current = read_system_proxy_enabled();
    let target = !current;

    state.lock_proxy_for(Duration::from_millis(1200));
    if let Ok(mut st) = state.status.write() {
        st.system_proxy = target;
    }

    // 轨道 A：双热键同步
    if snap.can_hotkey_sync_proxy() {
        let hk = if target {
            snap.hotkey_sys_proxy_set
        } else {
            snap.hotkey_sys_proxy_clear
        };
        if let Some(combo) = hk {
            if trigger_v2rayn_hotkey(&combo).is_ok() {
                for _ in 0..5 {
                    tokio::time::sleep(Duration::from_millis(90)).await;
                    if read_system_proxy_enabled() == target {
                        emit_status(&app, &state);
                        let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
                        return Ok(ActionFeedback {
                            ok: true,
                            notice: None,
                            status,
                        });
                    }
                }
            }
        }
    }

    // 轨道 B：直接读写 Windows 注册表并广播 WinInet 刷新
    let bypass = snap.effective_proxy_bypass();
    if let Err(err) = set_system_proxy(target, snap.local_port, bypass.as_deref()) {
        if let Ok(mut st) = state.status.write() {
            st.system_proxy = current;
        }
        emit_status(&app, &state);
        let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
        return Ok(ActionFeedback {
            ok: false,
            notice: Some(format!("切换系统代理失败：{err}")),
            status,
        });
    }

    let actual = read_system_proxy_enabled();
    if let Ok(mut st) = state.status.write() {
        st.system_proxy = actual;
    }
    emit_status(&app, &state);

    let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
    Ok(ActionFeedback {
        ok: actual == target,
        notice: None,
        status,
    })
}

/// 点击 TUN 网卡卡片：绝不改写 guiNConfig.json 或重启 v2rayN，而是诚实提示并一键唤起 v2rayN 主窗口
#[tauri::command]
pub fn open_tun_in_v2rayn(state: State<'_, Arc<SharedState>>) -> Result<ActionFeedback, String> {
    let snap = state.reload_v2rayn_snapshot();
    let custom_dir = state
        .settings
        .read()
        .map(|s| s.custom_v2rayn_dir.clone())
        .unwrap_or_default();
    let status = state.status.read().map(|s| s.clone()).unwrap_or_default();

    match open_v2rayn_window(&snap, &custom_dir) {
        Ok(_) => Ok(ActionFeedback {
            ok: true,
            notice: Some("已唤起 v2rayN，请在主窗口左下角一键切换 TUN 模式".to_string()),
            status,
        }),
        Err(err) => Ok(ActionFeedback {
            ok: false,
            notice: Some(format!("请在 v2rayN 左下角切换 TUN（{err}）")),
            status,
        }),
    }
}

/// 一键清理 sing-box 当前活跃连接（DELETE /connections）
#[tauri::command]
pub async fn close_all_connections(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<ActionFeedback, String> {
    if let Err(err) = state.clash_api.close_all_connections().await {
        let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
        return Ok(ActionFeedback {
            ok: false,
            notice: Some(err),
            status,
        });
    }

    tokio::time::sleep(Duration::from_millis(120)).await;
    let conns = state.clash_api.get_connections().await.unwrap_or_default();
    if let Ok(mut st) = state.status.write() {
        st.active_connections = conns.total;
        st.proxy_connections = conns.proxy;
        st.direct_connections = conns.direct;
    }
    emit_status(&app, &state);

    let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
    Ok(ActionFeedback {
        ok: true,
        notice: Some("已清理活跃连接".to_string()),
        status,
    })
}

/// 上报可见玻璃主体在固定画布中的逻辑矩形，并同步刷新当前屏幕 DPI 缩放比
#[tauri::command]
pub fn update_hit_rect(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> Result<(), String> {
    if width <= 0.0 || height <= 0.0 {
        return Ok(());
    }
    let scale_factor = app
        .get_webview_window("main")
        .and_then(|w| w.scale_factor().ok())
        .unwrap_or(1.0);
    if let Ok(mut guard) = state.hit_rect.write() {
        *guard = HitRect {
            x,
            y,
            width,
            height,
            scale_factor,
        };
    }
    Ok(())
}

/// 根据目标形态自动归位（灵动岛锁定顶部居中 / 侧边卡停靠右侧边缘）
#[tauri::command]
pub fn dock_window_for_mode(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    target_mode: String,
) -> Result<DockSnapResult, String> {
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| "主窗口不存在".to_string())?;

    if target_mode == "pill" {
        let top_offset = state
            .settings
            .read()
            .map(|s| s.pill_top_offset)
            .unwrap_or(32.0);
        let (x, y) = reset_window_to_top_center(&win, top_offset);
        if let Ok(mut s) = state.settings.write() {
            s.dock_edge = "top".to_string();
            s.pos_x = Some(x);
            s.pos_y = Some(y);
            let _ = save_settings(&s);
        }
        return Ok(DockSnapResult {
            dock_edge: "top".to_string(),
            pos_x: x,
            pos_y: y,
        });
    }

    let (cur_edge, cur_x, cur_y) = state
        .settings
        .read()
        .map(|s| (s.dock_edge.clone(), s.pos_x, s.pos_y))
        .unwrap_or_else(|_| ("top".to_string(), None, None));

    if cur_edge == "top" || cur_x.is_none() || cur_y.is_none() {
        let (x, y) = dock_window_to_right_side(&win);
        if let Ok(mut s) = state.settings.write() {
            s.dock_edge = "right".to_string();
            s.pos_x = Some(x);
            s.pos_y = Some(y);
            let _ = save_settings(&s);
        }
        Ok(DockSnapResult {
            dock_edge: "right".to_string(),
            pos_x: x,
            pos_y: y,
        })
    } else {
        let x = cur_x.unwrap_or(0.0);
        let y = cur_y.unwrap_or(0.0);
        let _ = win.set_position(tauri::LogicalPosition::new(x, y));
        Ok(DockSnapResult {
            dock_edge: cur_edge,
            pos_x: x,
            pos_y: y,
        })
    }
}

/// 拖拽松手后执行多显示器智能贴边吸附并持久化记忆位置
#[tauri::command]
pub fn finish_window_drag(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<DockSnapResult, String> {
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| "主窗口不存在".to_string())?;
    let hit_rect = state.hit_rect.read().map(|g| *g).unwrap_or_default();
    let (dock_edge, pos_x, pos_y) = snap_to_nearest_edge(&win, hit_rect)?;

    if let Ok(mut s) = state.settings.write() {
        s.dock_edge = dock_edge.clone();
        s.pos_x = Some(pos_x);
        s.pos_y = Some(pos_y);
        let _ = save_settings(&s);
    }

    Ok(DockSnapResult {
        dock_edge,
        pos_x,
        pos_y,
    })
}

/// 手动触发重新探测 v2rayN 目录、主核端口与 sing-box Clash API
#[tauri::command]
pub async fn reconnect_v2rayn(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
) -> Result<RuntimeStatus, String> {
    state.clash_api.clear_endpoint();
    refresh_two_layer_status(&app, &state).await;
    Ok(state.status.read().map(|s| s.clone()).unwrap_or_default())
}

/// 手动只读刷新单个远程订阅（传 uid）或全部远程订阅（uid 为 None）的最新剩余流量
#[tauri::command]
pub async fn refresh_subscriptions(
    app: AppHandle,
    state: State<'_, Arc<SharedState>>,
    uid: Option<String>,
) -> Result<ActionFeedback, String> {
    match refresh_subscriptions_now(&app, &state, uid.clone()).await {
        Ok((ok_count, total)) => {
            let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
            let notice = if uid.is_some() {
                "余量已刷新".to_string()
            } else if ok_count == total {
                format!("已刷新 {ok_count} 个订阅")
            } else {
                format!("已刷新 {ok_count}/{total} 订阅")
            };
            Ok(ActionFeedback {
                ok: true,
                notice: Some(notice),
                status,
            })
        }
        Err(err) => {
            let status = state.status.read().map(|s| s.clone()).unwrap_or_default();
            Ok(ActionFeedback {
                ok: false,
                notice: Some(format!("刷新余量失败：{err}")),
                status,
            })
        }
    }
}

/// 一键唤起 v2rayN 主窗口
#[tauri::command]
pub fn open_v2rayn(state: State<'_, Arc<SharedState>>) -> Result<String, String> {
    let snap = state.reload_v2rayn_snapshot();
    let custom_dir = state
        .settings
        .read()
        .map(|s| s.custom_v2rayn_dir.clone())
        .unwrap_or_default();
    open_v2rayn_window(&snap, &custom_dir)
}
