//! v2rayN 无冲突协同模块
//! 职责：
//! 1. 热键原生协同（轨道 A）：将 guiNConfig.json 中 GlobalHotkeys 的结构化热键
//!    （ShowForm=0、SystemProxyClear=1、SystemProxySet=2）通过 Win32 SendInput + MapVirtualKeyW
//!    硬件扫描码触发，实现与 v2rayN 主界面下拉框及右下角红/蓝托盘图标 100% 实时同步；
//! 2. 一键呼出 v2rayN 主窗口：
//!    - 优先触发 ShowForm(0) 全局热键（可无视管理员提权 UIPI 限制稳定恢复托盘隐藏窗口）；
//!    - 未绑定时回退枚举属于 v2rayN.exe 进程且带 WS_CAPTION 的主窗口执行 ShowWindow / SetForegroundWindow；
//!    - 若仍藏于托盘则用已定位的 v2rayN.exe 路径通过单实例机制唤起。

use std::path::PathBuf;
use std::process::Command;

use crate::core::discovery::{
    locate_v2rayn_dir, probe_running_processes, V2raynHotkey, V2raynSnapshot,
};

/// 将 v2rayN 7.x/8.x（Avalonia UI）写入 guiNConfig.json 的 Avalonia.Input.Key 枚举值
/// 转换为 Win32 SendInput 所需的虚拟键码（VK_*）。
pub fn avalonia_key_to_win32_vk(key: u16) -> Option<u16> {
    match key {
        2 => Some(0x08),                       // Back
        3 => Some(0x09),                       // Tab
        6 => Some(0x0D),                       // Return / Enter
        7 => Some(0x13),                       // Pause
        8 => Some(0x14),                       // CapsLock
        13 => Some(0x1B),                      // Escape
        18 => Some(0x20),                      // Space
        19 => Some(0x21),                      // PageUp
        20 => Some(0x22),                      // PageDown
        21 => Some(0x23),                      // End
        22 => Some(0x24),                      // Home
        23 => Some(0x25),                      // Left
        24 => Some(0x26),                      // Up
        25 => Some(0x27),                      // Right
        26 => Some(0x28),                      // Down
        31 => Some(0x2D),                      // Insert
        32 => Some(0x2E),                      // Delete
        34..=43 => Some(0x30 + (key - 34)),    // D0..=D9 -> '0'..='9'
        44..=69 => Some(0x41 + (key - 44)),    // A..=Z -> VK_A..=VK_Z
        74..=83 => Some(0x60 + (key - 74)),    // NumPad0..=NumPad9
        84 => Some(0x6A),                      // Multiply
        85 => Some(0x6B),                      // Add
        86 => Some(0x6C),                      // Separator
        87 => Some(0x6D),                      // Subtract
        88 => Some(0x6E),                      // Decimal
        89 => Some(0x6F),                      // Divide
        90..=113 => Some(0x70 + (key - 90)),   // F1..=F24 -> VK_F1..=VK_F24
        140 => Some(0xBA),                     // OemSemicolon (;)
        141 => Some(0xBB),                     // OemPlus (=)
        142 => Some(0xBC),                     // OemComma (,)
        143 => Some(0xBD),                     // OemMinus (-)
        144 => Some(0xBE),                     // OemPeriod (.)
        145 => Some(0xBF),                     // OemQuestion (/)
        146 => Some(0xC0),                     // OemTilde (`)
        149 => Some(0xDB),                     // OemOpenBrackets ([)
        150 => Some(0xDC),                     // OemPipe (\)
        151 => Some(0xDD),                     // OemCloseBrackets (])
        152 => Some(0xDE),                     // OemQuotes (')
        _ => None,
    }
}

/// 触发 v2rayN 结构化全局热键（Avalonia Key 自动转 Win32 VK + MapVirtualKeyW 硬件扫描码）
#[cfg(windows)]
pub fn trigger_v2rayn_hotkey(hk: &V2raynHotkey) -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
        MAPVK_VK_TO_VSC, VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_SHIFT,
    };

    let Some(vk_main) = avalonia_key_to_win32_vk(hk.key_code) else {
        return Err(format!("不支持的 v2rayN 热键编码: {}", hk.key_code));
    };

    let mut vks: Vec<u16> = Vec::with_capacity(4);
    if hk.control {
        vks.push(VK_CONTROL.0);
    }
    if hk.alt {
        vks.push(VK_MENU.0);
    }
    if hk.shift {
        vks.push(VK_SHIFT.0);
    }
    vks.push(vk_main);

    let make_input = |vk: u16, up: bool| -> INPUT {
        let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16 };
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    wScan: scan,
                    dwFlags: if up {
                        KEYEVENTF_KEYUP
                    } else {
                        Default::default()
                    },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    };

    let down_inputs: Vec<INPUT> = vks.iter().map(|&vk| make_input(vk, false)).collect();
    let up_inputs: Vec<INPUT> = vks.iter().rev().map(|&vk| make_input(vk, true)).collect();

    unsafe {
        let sent_down = SendInput(&down_inputs, std::mem::size_of::<INPUT>() as i32);
        if sent_down == 0 {
            return Err("触发系统热键被 Windows 拦截".to_string());
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(20));
    unsafe {
        let _ = SendInput(&up_inputs, std::mem::size_of::<INPUT>() as i32);
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn trigger_v2rayn_hotkey(_hk: &V2raynHotkey) -> Result<(), String> {
    Err("非 Windows 平台暂不支持热键桥接".to_string())
}

/// 一键呼出 / 恢复 v2rayN 主窗口
#[cfg(windows)]
pub fn open_v2rayn_window(snap: &V2raynSnapshot, custom_dir: &str) -> Result<String, String> {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowLongW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
        SetForegroundWindow, ShowWindow, GWL_STYLE, SW_RESTORE, SW_SHOW, WS_CAPTION,
    };

    let procs = probe_running_processes();

    // 1. 优先触发 ShowForm(0) 全局热键（即使 v2rayN 以管理员权限运行也能无视 UIPI 限制恢复托盘窗口）
    if procs.v2rayn_running {
        if let Some(hk) = &snap.hotkey_show_form {
            if trigger_v2rayn_hotkey(hk).is_ok() {
                return Ok("已呼出 v2rayN 主界面".to_string());
            }
        }
    }

    // 2. 回退枚举属于 v2rayN.exe 进程且带 WS_CAPTION 样式的主窗口
    if !procs.v2rayn_pids.is_empty() {
        struct SearchCtx<'a> {
            pids: &'a [u32],
            found: Option<HWND>,
        }

        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = &mut *(lparam.0 as *mut SearchCtx<'_>);
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            if (style & WS_CAPTION.0) == 0 {
                return BOOL(1);
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != 0 && ctx.pids.contains(&pid) {
                ctx.found = Some(hwnd);
                return BOOL(0);
            }
            BOOL(1)
        }

        let mut ctx = SearchCtx {
            pids: &procs.v2rayn_pids,
            found: None,
        };
        let mut restored = false;

        unsafe {
            let _ = EnumWindows(Some(enum_cb), LPARAM(&mut ctx as *mut _ as isize));
            if let Some(hwnd) = ctx.found {
                let was_iconic = IsIconic(hwnd).as_bool();
                let was_visible = IsWindowVisible(hwnd).as_bool();
                if was_iconic {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                } else {
                    let _ = ShowWindow(hwnd, SW_SHOW);
                }
                let _ = SetForegroundWindow(hwnd);
                if (was_visible || IsWindowVisible(hwnd).as_bool()) && !IsIconic(hwnd).as_bool() {
                    restored = true;
                }
            }
        }

        if restored {
            return Ok("已打开 v2rayN 主界面".to_string());
        }
    }

    // 3. 兜底：通过已定位的 v2rayN.exe 路径单实例唤起（兼容隐藏到托盘或未启动场景）
    if let Some(exe) = locate_v2rayn_exe(snap, custom_dir, &procs.v2rayn_exe) {
        Command::new(&exe)
            .spawn()
            .map_err(|e| format!("启动 v2rayN 失败: {e}"))?;
        return Ok("已唤起 v2rayN 主界面".to_string());
    }

    Err("未找到 v2rayN.exe，请在高级设置中指定 v2rayN 目录或手动从系统托盘打开".to_string())
}

#[cfg(not(windows))]
pub fn open_v2rayn_window(_snap: &V2raynSnapshot, _custom_dir: &str) -> Result<String, String> {
    Err("仅支持 Windows 平台唤起 v2rayN".to_string())
}

#[cfg(windows)]
fn locate_v2rayn_exe(
    snap: &V2raynSnapshot,
    custom_dir: &str,
    running_exe: &Option<PathBuf>,
) -> Option<PathBuf> {
    if let Some(p) = running_exe {
        if p.exists() {
            return Some(p.clone());
        }
    }
    if let Some(p) = &snap.v2rayn_exe {
        if p.exists() {
            return Some(p.clone());
        }
    }
    if let Some(dir) = locate_v2rayn_dir(custom_dir, None) {
        let exe = dir.join("v2rayN.exe");
        if exe.exists() {
            return Some(exe);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::avalonia_key_to_win32_vk;

    #[test]
    fn maps_avalonia_keys_to_win32_vk() {
        assert_eq!(avalonia_key_to_win32_vk(44), Some(0x41)); // A
        assert_eq!(avalonia_key_to_win32_vk(46), Some(0x43)); // C
        assert_eq!(avalonia_key_to_win32_vk(62), Some(0x53)); // S
        assert_eq!(avalonia_key_to_win32_vk(65), Some(0x56)); // V
        assert_eq!(avalonia_key_to_win32_vk(69), Some(0x5A)); // Z
        assert_eq!(avalonia_key_to_win32_vk(34), Some(0x30)); // 0
        assert_eq!(avalonia_key_to_win32_vk(43), Some(0x39)); // 9
        assert_eq!(avalonia_key_to_win32_vk(90), Some(0x70)); // F1
        assert_eq!(avalonia_key_to_win32_vk(101), Some(0x7B)); // F12
        assert_eq!(avalonia_key_to_win32_vk(0), None);
    }
}
