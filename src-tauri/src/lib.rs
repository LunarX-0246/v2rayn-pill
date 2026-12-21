//! v2rayn-pill 后端主入口
//! 负责模块装配、单实例保护、开机自启初始化、系统托盘挂载及五大后台守护任务启动。

mod commands;
mod config;
mod core;
mod system;

use tauri::{LogicalSize, Manager};

use crate::config::app_settings::{load_settings, ui_scale_factor};
use crate::core::config_watcher::spawn_config_watcher;
use crate::core::subscription_refresh::spawn_subscription_auto_refresh;
use crate::core::traffic_ws::spawn_background_sync;
use crate::core::SharedState;
use crate::system::proxy_win::spawn_proxy_registry_watcher;
use crate::system::tray::setup_tray;
use crate::system::window_dock::{
    apply_tool_window_style, reset_window_to_top_center, restore_side_window_position,
    spawn_hit_test_watcher, CANVAS_H, CANVAS_W,
};

/// 启动 v2rayn-pill Tauri v2 桌面应用
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();

    let initial_settings = load_settings();
    let shared_state = SharedState::new(initial_settings.clone());

    tauri::Builder::default()
        .manage(shared_state.clone())
        // 单实例保护：重复启动时自动显示已有悬浮窗（独立于 clash-pill 互斥锁）
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        // Windows 开机自启支持
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--silent"]),
        ))
        .invoke_handler(tauri::generate_handler![
            commands::get_initial_state,
            commands::save_app_settings,
            commands::switch_proxy_mode,
            commands::toggle_system_proxy,
            commands::open_tun_in_v2rayn,
            commands::close_all_connections,
            commands::update_hit_rect,
            commands::dock_window_for_mode,
            commands::finish_window_drag,
            commands::reconnect_v2rayn,
            commands::refresh_subscriptions,
            commands::open_v2rayn,
        ])
        .setup(move |app| {
            let app_handle = app.handle().clone();

            // 1. 挂载 Windows 原生系统托盘图标与右键菜单
            if let Err(err) = setup_tray(&app_handle, shared_state.clone()) {
                tracing::error!("初始化系统托盘失败: {err}");
            }

            // 2. 初始化固定 680×568 透明画布悬浮窗（永不在展开/收起时改尺寸，彻底消灭白闪与重绘闪烁）
            if let Some(window) = app.get_webview_window("main") {
                apply_tool_window_style(&window);
                let _ = window.set_always_on_top(initial_settings.always_on_top);
                let _ = window.set_size(LogicalSize::new(CANVAS_W, CANVAS_H));
                let _ = window.set_zoom(ui_scale_factor(&initial_settings.ui_scale));
                let _ = window.set_ignore_cursor_events(true);

                let is_side_startup = initial_settings.layout_preference == "side";
                if is_side_startup {
                    restore_side_window_position(
                        &window,
                        &initial_settings.dock_edge,
                        initial_settings.pos_x,
                        initial_settings.pos_y,
                    );
                } else {
                    reset_window_to_top_center(&window, initial_settings.pill_top_offset);
                }

                // 延迟 90ms 等待前端首帧透明层就绪再显示，彻底消除启动白闪
                let win_clone = window.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(90)).await;
                    let _ = win_clone.show();
                });
            }

            // 3. 启动五大后台守护任务：
            //    - Win32 无锁 16ms 像素级鼠标穿透与外部点击守护
            //    - Windows 系统代理注册表 RegNotifyChangeKeyValue 零轮询监听
            //    - v2rayN guiConfigs / binConfigs 只读文件监听
            //    - 远程 SubItem Subscription-Userinfo 只读探测与定时静默刷新
            //    - 两层在线探测 + sing-box Clash API /traffic 实时网速与 /connections 统计
            spawn_hit_test_watcher(app_handle.clone(), shared_state.clone());
            spawn_proxy_registry_watcher(app_handle.clone(), shared_state.clone());
            spawn_config_watcher(app_handle.clone(), shared_state.clone());
            spawn_subscription_auto_refresh(app_handle.clone(), shared_state.clone());
            spawn_background_sync(app_handle, shared_state);

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("启动 v2rayn-pill 应用失败");
}
