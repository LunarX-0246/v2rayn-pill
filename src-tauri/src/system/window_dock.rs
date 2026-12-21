//! Windows 悬浮窗底层样式、固定透明画布像素级鼠标穿透、多显示器智能贴边吸附模块
//! 完整继承 clash-pill 已反复验证的零闪烁引擎：
//! 1. 窗口全程维持固定透明画布（680 × 568），展开/收起/设置页绝不调整 HWND 尺寸；
//! 2. 独立 16ms 无锁 Win32 线程仅在启动时获取一次 hwnd 与初始 scale_factor，循环内仅调无锁 Win32 API，
//!    并仅在穿透状态边沿调用 window.set_ignore_cursor_events()，杜绝主线程队列阻塞；
//! 3. 拖拽/拖动滑块期间保持非穿透；卡片外部鼠标按下上升沿推送 outside-click 自动收起设置页。

use std::sync::Arc;
use tauri::{AppHandle, Emitter, LogicalPosition, Manager, WebviewWindow};

use crate::core::{HitRect, SharedState};

/// 固定透明画布逻辑尺寸（容纳最大 1.12x 缩放下的展开态、多订阅抽屉、设置面板与底部提示条）
pub const CANVAS_W: f64 = 680.0;
pub const CANVAS_H: f64 = 568.0;

/// 触发自动贴边吸附的边缘距离阈值（逻辑像素）
const SNAP_THRESHOLD: f64 = 64.0;
/// 命中检测外扩容差（逻辑像素），让边缘移入更跟手
const HIT_PADDING: f64 = 6.0;

/// 为主窗口应用 Windows 工具窗样式（隐藏任务栏按钮与 Alt+Tab 缩略图）
#[cfg(windows)]
pub fn apply_tool_window_style(window: &WebviewWindow) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowLongW, GWL_EXSTYLE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };

    if let Ok(raw) = window.hwnd() {
        let hwnd = HWND(raw.0 as _);
        unsafe {
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
            let next = (ex | WS_EX_TOOLWINDOW.0 as i32) & !(WS_EX_APPWINDOW.0 as i32);
            SetWindowLongW(hwnd, GWL_EXSTYLE, next);
        }
    }
}

#[cfg(not(windows))]
pub fn apply_tool_window_style(_window: &WebviewWindow) {}

/// 启动像素级鼠标穿透守护线程（纯无锁 Win32 检测，仅在状态边沿通知主线程）
pub fn spawn_hit_test_watcher(app: AppHandle, state: Arc<SharedState>) {
    #[cfg(windows)]
    std::thread::spawn(move || {
        use std::time::Duration;
        use windows::Win32::Foundation::{HWND, POINT, RECT};
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GetCursorPos, GetWindowRect, IsWindowVisible,
        };

        // 仅在启动时获取一次主窗口句柄与初始 DPI 缩放比
        let (window, hwnd_raw) = loop {
            if let Some(win) = app.get_webview_window("main") {
                if let Ok(raw) = win.hwnd() {
                    if let Ok(sf) = win.scale_factor() {
                        if let Ok(mut hr) = state.hit_rect.write() {
                            hr.scale_factor = sf;
                        }
                    }
                    break (win, raw.0 as isize);
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        };

        let hwnd = HWND(hwnd_raw as _);
        let mut last_inside = false;
        let mut last_passthrough: Option<bool> = None;
        let mut prev_click_down = false;

        loop {
            std::thread::sleep(Duration::from_millis(16));

            let visible = unsafe { IsWindowVisible(hwnd).as_bool() };
            if !visible {
                continue;
            }

            let mut win_rect = RECT::default();
            let mut cursor = POINT::default();
            let ok = unsafe {
                GetWindowRect(hwnd, &mut win_rect).is_ok() && GetCursorPos(&mut cursor).is_ok()
            };
            if !ok {
                continue;
            }

            let left_down =
                unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 };
            let right_down =
                unsafe { (GetAsyncKeyState(VK_RBUTTON.0 as i32) as u16 & 0x8000) != 0 };
            let any_click_down = left_down || right_down;

            // 左键按下且此前在卡片内（如拖拽窗口或拖动滑块）时保持非穿透不中断
            if left_down && last_inside {
                prev_click_down = any_click_down;
                continue;
            }

            let hr = state
                .hit_rect
                .read()
                .map(|g| *g)
                .unwrap_or_default();
            let scale = if hr.scale_factor > 0.0 {
                hr.scale_factor
            } else {
                1.0
            };

            let pad = (HIT_PADDING * scale).round() as i32;
            let left = win_rect.left + (hr.x * scale).round() as i32 - pad;
            let top = win_rect.top + (hr.y * scale).round() as i32 - pad;
            let right = win_rect.left + ((hr.x + hr.width) * scale).round() as i32 + pad;
            let bottom = win_rect.top + ((hr.y + hr.height) * scale).round() as i32 + pad;

            let inside = cursor.x >= left
                && cursor.x <= right
                && cursor.y >= top
                && cursor.y <= bottom;

            // 检测到在卡片外部按下鼠标（上升沿）：通知前端自动收起设置页或点击展开态
            if any_click_down && !prev_click_down && !inside {
                let _ = app.emit("outside-click", ());
            }
            prev_click_down = any_click_down;

            let want_passthrough = !inside;
            if last_passthrough != Some(want_passthrough) {
                let _ = window.set_ignore_cursor_events(want_passthrough);
                last_passthrough = Some(want_passthrough);
            }

            if inside != last_inside {
                last_inside = inside;
                let _ = app.emit("cursor-hover", inside);
            }
        }
    });
}

/// 获取窗口所在显示器的工作区（逻辑坐标：x, y, width, height）
fn current_monitor_bounds(window: &WebviewWindow) -> Option<(f64, f64, f64, f64)> {
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())?;
    let scale = monitor.scale_factor();
    let pos = monitor.position();
    let size = monitor.size();
    Some((
        pos.x as f64 / scale,
        pos.y as f64 / scale,
        size.width as f64 / scale,
        size.height as f64 / scale,
    ))
}

/// 拖拽松手后基于「可见胶囊的真实屏幕边」判断距离最近的显示器边缘并自动吸附
/// 返回 (新 dock_edge, 新画布左上角逻辑坐标 X, Y)
pub fn snap_to_nearest_edge(
    window: &WebviewWindow,
    hit_rect: HitRect,
) -> Result<(String, f64, f64), String> {
    let scale = window.scale_factor().unwrap_or(1.0);
    let cur_pos = window
        .outer_position()
        .map_err(|e| format!("读取窗口位置失败: {e}"))?;

    let win_x = cur_pos.x as f64 / scale;
    let win_y = cur_pos.y as f64 / scale;

    let vis_left = win_x + hit_rect.x;
    let vis_right = vis_left + hit_rect.width;
    let vis_h = hit_rect.height.max(44.0);

    let (mon_x, mon_y, mon_w, mon_h) =
        current_monitor_bounds(window).unwrap_or((0.0, 0.0, 1920.0, 1080.0));

    let dist_left = (vis_left - mon_x).abs();
    let dist_right = ((mon_x + mon_w) - vis_right).abs();

    let max_y = (mon_y + mon_h - vis_h - 56.0).max(mon_y);

    let (edge, final_x, final_y) = if dist_left <= SNAP_THRESHOLD && dist_left <= dist_right {
        ("left".to_string(), mon_x, win_y.clamp(mon_y, max_y))
    } else if dist_right <= SNAP_THRESHOLD {
        (
            "right".to_string(),
            mon_x + mon_w - CANVAS_W,
            win_y.clamp(mon_y, max_y),
        )
    } else {
        // 自由悬浮：前端统一以右上角锚点向左下展开，反推 new_hit_x 保证松手零瞬移
        let pad = hit_rect.y.clamp(8.0, 20.0);
        let new_hit_x = (CANVAS_W - pad - hit_rect.width).max(pad);
        let aligned_win_x = vis_left - new_hit_x;
        let min_win_x = mon_x - new_hit_x + 8.0;
        let max_win_x = (mon_x + mon_w - CANVAS_W + pad - 8.0).max(min_win_x);
        (
            "free".to_string(),
            aligned_win_x.clamp(min_win_x, max_win_x),
            win_y.clamp(mon_y, max_y),
        )
    };

    let _ = window.set_position(LogicalPosition::new(final_x.round(), final_y.round()));
    Ok((edge, final_x.round(), final_y.round()))
}

/// 将固定画布悬浮窗重置到主显示器顶部居中位置（灵动岛模式锁定位置，支持自定义顶距偏移）
pub fn reset_window_to_top_center(window: &WebviewWindow, top_offset: f64) -> (f64, f64) {
    let (mon_x, mon_y, mon_w, _) =
        current_monitor_bounds(window).unwrap_or((0.0, 0.0, 1920.0, 1080.0));
    let x = (mon_x + (mon_w - CANVAS_W) / 2.0).round();
    let y = (mon_y + top_offset.clamp(0.0, 160.0)).round();
    let _ = window.set_position(LogicalPosition::new(x, y));
    (x, y)
}

/// 首次切换到侧边卡片模式时的默认停靠位置（当前显示器右缘约 28% 高度处）
pub fn dock_window_to_right_side(window: &WebviewWindow) -> (f64, f64) {
    let (mon_x, mon_y, mon_w, mon_h) =
        current_monitor_bounds(window).unwrap_or((0.0, 0.0, 1920.0, 1080.0));
    let x = (mon_x + mon_w - CANVAS_W).round();
    let y = (mon_y + mon_h * 0.28).round();
    let _ = window.set_position(LogicalPosition::new(x, y));
    (x, y)
}

/// 启动时按记忆的停靠边缘与坐标安全恢复侧边窗口（防止外接显示器插拔导致窗口偏出屏外）
pub fn restore_side_window_position(
    window: &WebviewWindow,
    dock_edge: &str,
    pos_x: Option<f64>,
    pos_y: Option<f64>,
) {
    let (mon_x, mon_y, mon_w, mon_h) =
        current_monitor_bounds(window).unwrap_or((0.0, 0.0, 1920.0, 1080.0));
    let max_y = (mon_y + mon_h - 120.0).max(mon_y);
    let safe_y = pos_y.unwrap_or(mon_y + mon_h * 0.28).clamp(mon_y, max_y);

    let safe_x = match dock_edge {
        "right" => mon_x + mon_w - CANVAS_W,
        "left" => mon_x,
        _ => {
            let fallback = mon_x + mon_w - CANVAS_W;
            let min_x = mon_x - CANVAS_W + 180.0;
            let max_x = (mon_x + mon_w - CANVAS_W + 12.0).max(min_x);
            pos_x.unwrap_or(fallback).clamp(min_x, max_x)
        }
    };

    let _ = window.set_position(LogicalPosition::new(safe_x.round(), safe_y.round()));
}
