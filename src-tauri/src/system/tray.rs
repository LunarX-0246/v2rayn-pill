//! Windows 原生系统托盘菜单模块（与 clash-pill 托盘 ID 严格隔离）
//! 提供：显隐悬浮窗、重置位置到顶部居中、快捷切换出站模式、切换形态、打开 v2rayN、退出应用

use std::sync::Arc;
use std::time::Duration;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

use crate::config::app_settings::save_settings;
use crate::core::traffic_ws::emit_status;
use crate::core::SharedState;
use crate::system::v2rayn_sync::open_v2rayn_window;
use crate::system::window_dock::{dock_window_to_right_side, reset_window_to_top_center};

/// 初始化系统托盘图标与右键菜单
pub fn setup_tray(app: &AppHandle, state: Arc<SharedState>) -> tauri::Result<()> {
    let toggle_show = MenuItem::with_id(app, "toggle_show", "显示 / 隐藏悬浮窗", true, None::<&str>)?;
    let reset_pos = MenuItem::with_id(app, "reset_pos", "重置位置到顶部居中", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;

    let mode_rule = MenuItem::with_id(app, "mode_rule", "模式：规则（Rule）", true, None::<&str>)?;
    let mode_global = MenuItem::with_id(app, "mode_global", "模式：全局（Global）", true, None::<&str>)?;
    let mode_direct = MenuItem::with_id(app, "mode_direct", "模式：直连（Direct）", true, None::<&str>)?;
    let sep2 = PredefinedMenuItem::separator(app)?;

    let layout_pill = MenuItem::with_id(app, "layout_pill", "形态：灵动岛（顶部居中）", true, None::<&str>)?;
    let layout_side = MenuItem::with_id(app, "layout_side", "形态：侧边卡片（自由拖拽）", true, None::<&str>)?;
    let sep3 = PredefinedMenuItem::separator(app)?;

    let open_v2rayn = MenuItem::with_id(app, "open_v2rayn", "打开 v2rayN", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出 v2rayn-pill", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &toggle_show,
            &reset_pos,
            &sep1,
            &mode_rule,
            &mode_global,
            &mode_direct,
            &sep2,
            &layout_pill,
            &layout_side,
            &sep3,
            &open_v2rayn,
            &quit,
        ],
    )?;

    let state_menu = state.clone();
    let mut builder = TrayIconBuilder::with_id("v2rayn-pill-tray")
        .tooltip("v2rayn-pill · v2rayN 桌面悬浮组件")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| {
            let id = event.id().as_ref();
            match id {
                "toggle_show" => {
                    if let Some(win) = app.get_webview_window("main") {
                        if win.is_visible().unwrap_or(false) {
                            let _ = win.hide();
                        } else {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                }
                "reset_pos" => {
                    if let Some(win) = app.get_webview_window("main") {
                        let top_offset = state_menu
                            .settings
                            .read()
                            .map(|s| s.pill_top_offset)
                            .unwrap_or(32.0);
                        let (x, y) = reset_window_to_top_center(&win, top_offset);
                        let _ = win.show();
                        if let Ok(mut s) = state_menu.settings.write() {
                            s.dock_edge = "top".to_string();
                            s.pos_x = Some(x);
                            s.pos_y = Some(y);
                            let _ = save_settings(&s);
                            let _ = app.emit("settings-updated", s.clone());
                        }
                    }
                }
                "mode_rule" | "mode_global" | "mode_direct" => {
                    let target = id.trim_start_matches("mode_").to_string();
                    let app_c = app.clone();
                    let st_c = state_menu.clone();
                    tauri::async_runtime::spawn(async move {
                        st_c.lock_mode_for(Duration::from_millis(1200));
                        if st_c.clash_api.patch_mode(&target).await.is_ok() {
                            if let Ok(mut st) = st_c.status.write() {
                                st.mode = target;
                            }
                            emit_status(&app_c, &st_c);
                        }
                    });
                }
                "layout_pill" | "layout_side" => {
                    let pref = id.trim_start_matches("layout_").to_string();
                    if let Ok(mut s) = state_menu.settings.write() {
                        s.layout_preference = pref.clone();
                        if let Some(win) = app.get_webview_window("main") {
                            if pref == "pill" {
                                let (x, y) = reset_window_to_top_center(&win, s.pill_top_offset);
                                s.dock_edge = "top".to_string();
                                s.pos_x = Some(x);
                                s.pos_y = Some(y);
                            } else if pref == "side" && s.dock_edge == "top" {
                                let (x, y) = dock_window_to_right_side(&win);
                                s.dock_edge = "right".to_string();
                                s.pos_x = Some(x);
                                s.pos_y = Some(y);
                            }
                        }
                        let _ = save_settings(&s);
                        let _ = app.emit("settings-updated", s.clone());
                    }
                }
                "open_v2rayn" => {
                    let snap = state_menu.reload_v2rayn_snapshot();
                    let custom_dir = state_menu
                        .settings
                        .read()
                        .map(|s| s.custom_v2rayn_dir.clone())
                        .unwrap_or_default();
                    let _ = open_v2rayn_window(&snap, &custom_dir);
                }
                "quit" => {
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            // 左键单击托盘图标快速显隐悬浮窗
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(win) = app.get_webview_window("main") {
                    if win.is_visible().unwrap_or(false) {
                        let _ = win.hide();
                    } else {
                        let _ = win.show();
                        let _ = win.set_focus();
                    }
                }
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}
