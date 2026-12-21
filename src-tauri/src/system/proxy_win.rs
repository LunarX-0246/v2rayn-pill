//! Windows 系统代理注册表读写与零轮询事件监听模块
//! - 读取：HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings
//! - 监听：使用 Win32 RegNotifyChangeKeyValue 阻塞事件驱动（平时 0% CPU 占用）
//! - 生效：修改后广播 WinInet INTERNET_OPTION_SETTINGS_CHANGED + REFRESH 使浏览器秒级生效

use std::sync::Arc;
use tauri::AppHandle;

use crate::core::traffic_ws::emit_status;
use crate::core::SharedState;

/// Windows 默认本地绕过地址列表（当 v2rayN 未配置 SystemProxyExceptions 时使用）
const DEFAULT_PROXY_BYPASS: &str = "localhost;127.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;172.24.*;172.25.*;172.26.*;172.27.*;172.28.*;172.29.*;172.30.*;172.31.*;192.168.*;<local>";

/// 读取当前 Windows 系统代理是否处于启用状态
#[cfg(windows)]
pub fn read_system_proxy_enabled() -> bool {
    use windows::core::w;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    };

    unsafe {
        let mut hkey = HKEY::default();
        let status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings"),
            0,
            KEY_READ,
            &mut hkey,
        );
        if status.is_err() {
            return false;
        }

        let mut enable_val: u32 = 0;
        let mut data_size = std::mem::size_of::<u32>() as u32;
        let q = RegQueryValueExW(
            hkey,
            w!("ProxyEnable"),
            None,
            None,
            Some(&mut enable_val as *mut u32 as *mut u8),
            Some(&mut data_size),
        );
        let _ = RegCloseKey(hkey);
        q.is_ok() && enable_val == 1
    }
}

#[cfg(not(windows))]
pub fn read_system_proxy_enabled() -> bool {
    false
}

/// 写入 Windows 系统代理配置并立即通知 WinInet 刷新全局网络设置
#[cfg(windows)]
pub fn set_system_proxy(enable: bool, port: u16, bypass: Option<&str>) -> Result<(), String> {
    use windows::core::{w, HSTRING};
    use windows::Win32::Networking::WinInet::{
        InternetSetOptionW, INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED,
    };
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE,
        REG_DWORD, REG_SZ,
    };

    unsafe {
        let mut hkey = HKEY::default();
        let open_res = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings"),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        );
        if open_res.is_err() {
            return Err(format!("打开系统代理注册表项失败: {:?}", open_res));
        }

        let enable_dword: u32 = if enable { 1 } else { 0 };
        let res_enable = RegSetValueExW(
            hkey,
            w!("ProxyEnable"),
            0,
            REG_DWORD,
            Some(&enable_dword.to_le_bytes()),
        );

        if res_enable.is_ok() && enable {
            let server = HSTRING::from(format!("127.0.0.1:{port}"));
            let server_bytes = wide_null_bytes(server.as_wide());
            let _ = RegSetValueExW(hkey, w!("ProxyServer"), 0, REG_SZ, Some(&server_bytes));

            let bypass_str = bypass
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or(DEFAULT_PROXY_BYPASS);
            let bypass_h = HSTRING::from(bypass_str);
            let bypass_bytes = wide_null_bytes(bypass_h.as_wide());
            let _ = RegSetValueExW(hkey, w!("ProxyOverride"), 0, REG_SZ, Some(&bypass_bytes));
        }

        let _ = RegCloseKey(hkey);

        if res_enable.is_err() {
            return Err(format!("写入 ProxyEnable 失败: {:?}", res_enable));
        }

        let _ = InternetSetOptionW(None, INTERNET_OPTION_SETTINGS_CHANGED, None, 0);
        let _ = InternetSetOptionW(None, INTERNET_OPTION_REFRESH, None, 0);
        Ok(())
    }
}

#[cfg(not(windows))]
pub fn set_system_proxy(_enable: bool, _port: u16, _bypass: Option<&str>) -> Result<(), String> {
    Err("仅支持 Windows 系统代理控制".to_string())
}

#[cfg(windows)]
fn wide_null_bytes(wide: &[u16]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity((wide.len() + 1) * 2);
    for &ch in wide {
        bytes.extend_from_slice(&ch.to_le_bytes());
    }
    bytes.extend_from_slice(&0u16.to_le_bytes());
    bytes
}

/// 启动零轮询 Windows 注册表事件监听线程，毫秒级同步系统代理状态
pub fn spawn_proxy_registry_watcher(app: AppHandle, state: Arc<SharedState>) {
    let initial = read_system_proxy_enabled();
    if let Ok(mut st) = state.status.write() {
        st.system_proxy = initial;
    }
    emit_status(&app, &state);

    #[cfg(windows)]
    std::thread::spawn(move || {
        use windows::core::w;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegNotifyChangeKeyValue, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER,
            KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET,
        };

        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings"),
                0,
                KEY_NOTIFY,
                &mut hkey,
            )
            .is_err()
            {
                return;
            }

            loop {
                let wait = RegNotifyChangeKeyValue(
                    hkey,
                    false,
                    REG_NOTIFY_CHANGE_LAST_SET,
                    None,
                    false,
                );
                if wait.is_err() {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    continue;
                }
                let now = read_system_proxy_enabled();
                if state.is_proxy_locked() {
                    continue;
                }
                let changed = if let Ok(mut st) = state.status.write() {
                    let diff = st.system_proxy != now;
                    st.system_proxy = now;
                    diff
                } else {
                    false
                };
                if changed {
                    emit_status(&app, &state);
                }
            }

            #[allow(unreachable_code)]
            let _ = RegCloseKey(hkey);
        }
    });
}
