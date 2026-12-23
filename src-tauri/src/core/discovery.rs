//! v2rayN (8.x) 自动目录探测与严格只读配置/数据库解析模块
//! 严格遵循「只读原则」：
//! - 绝不修改 guiConfigs\guiNConfig.json、guiConfigs\guiNDB.db、binConfigs\configPre.json；
//! - SQLite 使用 SQLITE_OPEN_READ_ONLY + busy_timeout 短连接查询，查询完毕立即释放句柄；
//! - 自动通过 Win32 PROCESS_QUERY_LIMITED_INFORMATION + QueryFullProcessImageNameW 零配置发现任意盘符
//!   绿色便携目录（兼容管理员提权运行的 v2rayN.exe）。

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// v2rayN 全局热键结构体（对应 guiNConfig.json 中的 GlobalHotkeys 元素）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct V2raynHotkey {
    pub alt: bool,
    pub control: bool,
    pub shift: bool,
    pub key_code: u16,
}

/// 当前活动节点与延迟摘要（只读查询自 guiNDB.db 的 ProfileItem + ProfileExItem）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ActiveNodeInfo {
    pub index_id: String,
    pub remarks: String,
    pub protocol: String,
    pub delay_ms: Option<i32>,
    pub sub_id: Option<String>,
    pub sub_name: Option<String>,
}

/// 订阅流量与到期信息（当 SubItem 包含远程订阅链接且服务器返回 Subscription-Userinfo 时填充）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionInfo {
    /// 订阅唯一标识（SubItem.Id）
    pub uid: String,
    /// 是否为当前活动节点所属订阅
    pub is_active: bool,
    pub name: String,
    pub upload: u64,
    pub download: u64,
    pub total: u64,
    pub expire: Option<i64>,
}

/// 进程探测结果（单次枚举快照即可获取全部内核存活与 v2rayN.exe 真实路径）
#[derive(Debug, Clone, Default)]
pub struct ProcessProbe {
    pub v2rayn_running: bool,
    pub xray_running: bool,
    pub sing_box_running: bool,
    pub v2rayn_exe: Option<PathBuf>,
    pub v2rayn_pids: Vec<u32>,
}

impl ProcessProbe {
    pub fn any_core_running(&self) -> bool {
        self.v2rayn_running || self.xray_running || self.sing_box_running
    }

    pub fn core_label(&self) -> &'static str {
        match (self.xray_running, self.sing_box_running, self.v2rayn_running) {
            (true, true, _) => "双核 (Xray + sing-box)",
            (true, false, _) => "Xray 主核",
            (false, true, _) => "sing-box 核心",
            (false, false, true) => "v2rayN",
            _ => "未运行",
        }
    }
}

/// v2rayN 配置与数据库只读快照
#[derive(Debug, Clone)]
pub struct V2raynSnapshot {
    /// 识别到的 v2rayN 根目录（例如 D:\Software\V2RayN）
    pub v2rayn_dir: Option<PathBuf>,
    /// 定位到的 v2rayN.exe 绝对路径
    pub v2rayn_exe: Option<PathBuf>,
    /// 当前活动节点 IndexId（来自 guiNConfig.json）
    pub index_id: Option<String>,
    /// 本地混合代理端口（来自 Inbound[0].LocalPort，默认 10808）
    pub local_port: u16,
    /// guiNConfig.json 中的系统代理类型（0=清除，1=自动配置，2=不改变，3=PAC）
    pub sys_proxy_type: i32,
    /// 系统代理绕过列表（来自 SystemProxyItem.SystemProxyExceptions）
    pub system_proxy_exceptions: Option<String>,
    /// 是否勾选跳过本地地址（来自 SystemProxyItem.NotProxyLocalAddress）
    pub not_proxy_local_address: bool,
    /// guiNConfig.json 中 TunModeItem.EnableTun
    pub config_tun_enabled: bool,
    /// guiNConfig.json 中 TunModeItem.EnableLegacyProtect（true=sing-box TUN，false=Xray 原生 TUN）
    pub enable_legacy_protect: bool,
    /// binConfigs\configPre.json 或 config.json 是否包含 tun 入站（兼容 sing-box 与 Xray 原生 TUN）
    pub config_has_tun_inbound: bool,
    /// 从 configPre.json / config.json 解析出的 TUN 虚拟网卡名（如 xray0 / singbox_tun）
    pub tun_interface_name: Option<String>,
    /// 动态读取自 binConfigs\configPre.json 或 config.json 的 experimental.clash_api.external_controller
    pub clash_api_controller: Option<String>,
    /// 动态读取自 binConfigs\configPre.json 或 config.json 的 experimental.clash_api.secret（可选）
    pub clash_api_secret: Option<String>,
    /// GlobalHotkeys: 0 = ShowForm
    pub hotkey_show_form: Option<V2raynHotkey>,
    /// GlobalHotkeys: 1 = SystemProxyClear
    pub hotkey_sys_proxy_clear: Option<V2raynHotkey>,
    /// GlobalHotkeys: 2 = SystemProxySet
    pub hotkey_sys_proxy_set: Option<V2raynHotkey>,
    /// GlobalHotkeys: 3 = SystemProxyUnchanged
    pub hotkey_sys_proxy_unchanged: Option<V2raynHotkey>,
    /// GlobalHotkeys: 4 = SystemProxyPac
    pub hotkey_sys_proxy_pac: Option<V2raynHotkey>,
    /// 当前活动节点与延迟信息
    pub active_node: Option<ActiveNodeInfo>,
    /// 当前生效的路由规则集名称（RoutingItem WHERE IsActive = 1）
    pub active_routing_name: Option<String>,
    /// 启用的远程订阅顺序（uid 列表）
    pub remote_sub_order: Vec<String>,
    /// 订阅 uid -> 名称映射
    pub remote_sub_names: HashMap<String, String>,
    /// 订阅 uid -> 远程 URL（严格保存在后端内存，绝不暴露给前端或日志）
    pub subscription_urls: HashMap<String, String>,
    /// 订阅 uid -> 自定义 UserAgent（如有）
    pub subscription_user_agents: HashMap<String, String>,
}

impl Default for V2raynSnapshot {
    fn default() -> Self {
        Self {
            v2rayn_dir: None,
            v2rayn_exe: None,
            index_id: None,
            local_port: 10808,
            sys_proxy_type: 0,
            system_proxy_exceptions: None,
            not_proxy_local_address: true,
            config_tun_enabled: false,
            enable_legacy_protect: false,
            config_has_tun_inbound: false,
            tun_interface_name: None,
            clash_api_controller: None,
            clash_api_secret: None,
            hotkey_show_form: None,
            hotkey_sys_proxy_clear: None,
            hotkey_sys_proxy_set: None,
            hotkey_sys_proxy_unchanged: None,
            hotkey_sys_proxy_pac: None,
            active_node: None,
            active_routing_name: None,
            remote_sub_order: Vec::new(),
            remote_sub_names: HashMap::new(),
            subscription_urls: HashMap::new(),
            subscription_user_agents: HashMap::new(),
        }
    }
}

impl V2raynSnapshot {
    /// 构造完整的 Windows 系统代理绕过列表（自动补齐 <local>）
    pub fn effective_proxy_bypass(&self) -> Option<String> {
        let raw = self.system_proxy_exceptions.as_deref()?.trim();
        if raw.is_empty() {
            return None;
        }
        if self.not_proxy_local_address && !raw.to_ascii_lowercase().contains("<local>") {
            Some(format!("{};<local>", raw.trim_end_matches(';')))
        } else {
            Some(raw.to_string())
        }
    }

    /// 系统代理是否同时识别到「自动配置 (2)」与「清除 (1)」热键，可走零冲突热键轨道 A
    pub fn can_hotkey_sync_proxy(&self) -> bool {
        self.hotkey_sys_proxy_set.is_some() && self.hotkey_sys_proxy_clear.is_some()
    }
}

/// 枚举当前运行中的 v2rayN / Xray / sing-box 进程，并提取 v2rayN.exe 真实路径
#[cfg(windows)]
pub fn probe_running_processes() -> ProcessProbe {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    let mut probe = ProcessProbe::default();

    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return probe;
        };

        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };

        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let nul_pos = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let exe_name = String::from_utf16_lossy(&entry.szExeFile[..nul_pos]);
                let lower = exe_name.to_ascii_lowercase();

                if lower == "v2rayn.exe" {
                    probe.v2rayn_running = true;
                    probe.v2rayn_pids.push(entry.th32ProcessID);
                    if probe.v2rayn_exe.is_none() {
                        if let Ok(hproc) = OpenProcess(
                            PROCESS_QUERY_LIMITED_INFORMATION,
                            false,
                            entry.th32ProcessID,
                        ) {
                            let mut buf = vec![0u16; 1024];
                            let mut len = buf.len() as u32;
                            let ok = QueryFullProcessImageNameW(
                                hproc,
                                PROCESS_NAME_WIN32,
                                PWSTR(buf.as_mut_ptr()),
                                &mut len,
                            )
                            .is_ok();
                            let _ = CloseHandle(hproc);
                            if ok && len > 0 {
                                let full = String::from_utf16_lossy(&buf[..len as usize]);
                                let p = PathBuf::from(full);
                                if p.exists() {
                                    probe.v2rayn_exe = Some(p);
                                }
                            }
                        }
                    }
                } else if lower == "xray.exe" {
                    probe.xray_running = true;
                } else if lower == "sing-box.exe" {
                    probe.sing_box_running = true;
                }

                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }

        let _ = CloseHandle(HANDLE(snapshot.0));
    }

    probe
}

#[cfg(not(windows))]
pub fn probe_running_processes() -> ProcessProbe {
    ProcessProbe::default()
}

/// 标准化路径并检查是否包含实际的 guiConfigs\guiNConfig.json
fn resolve_dir_with_config(raw: &Path) -> Option<PathBuf> {
    if !raw.exists() {
        return None;
    }
    let dir = if raw.is_file() { raw.parent()? } else { raw };
    if dir.join("guiConfigs").join("guiNConfig.json").exists() {
        return Some(dir.to_path_buf());
    }
    if dir.join("guiNConfig.json").exists() {
        if let Some(parent) = dir.parent() {
            if parent.join("guiConfigs").join("guiNConfig.json").exists() {
                return Some(parent.to_path_buf());
            }
        }
    }
    None
}

/// 标准化用户或进程解析出的路径，定位到 v2rayN 根目录（含 guiConfigs 或 v2rayN.exe）
fn normalize_v2rayn_root(raw: &Path) -> Option<PathBuf> {
    if let Some(p) = resolve_dir_with_config(raw) {
        return Some(p);
    }
    if !raw.exists() {
        return None;
    }
    let dir = if raw.is_file() { raw.parent()? } else { raw };
    if dir.join("guiConfigs").exists() || dir.join("v2rayN.exe").exists() {
        return Some(dir.to_path_buf());
    }
    None
}

/// 自动定位 v2rayN 根目录（绿色便携优先，同时兼容安装版配置目录与程序目录分离）：
/// 1. 优先命中真实包含 guiConfigs\guiNConfig.json 的目录（自定义目录 > 进程目录 > AppData > 注册表 > 常见路径）；
/// 2. 若均未找到配置文件，再回退到包含 v2rayN.exe 或 guiConfigs 的目录。
pub fn locate_v2rayn_dir(custom_dir: &str, proc_probe: Option<&ProcessProbe>) -> Option<PathBuf> {
    let owned_probe;
    let probe = match proc_probe {
        Some(p) => p,
        None => {
            owned_probe = probe_running_processes();
            &owned_probe
        }
    };

    let mut ordered_candidates: Vec<PathBuf> = Vec::new();
    let trimmed = custom_dir.trim().trim_matches('"');
    if !trimmed.is_empty() {
        ordered_candidates.push(PathBuf::from(trimmed));
    }
    if let Some(exe) = &probe.v2rayn_exe {
        ordered_candidates.push(exe.clone());
    }
    // 安装版 v2rayN 常将 guiConfigs 放在 Roaming/Local AppData 中
    if let Some(roaming) = dirs::config_dir() {
        ordered_candidates.push(roaming.join("v2rayN"));
    }
    if let Some(local_app) = dirs::data_local_dir() {
        ordered_candidates.push(local_app.join("v2rayN"));
        ordered_candidates.push(local_app.join("Programs").join("v2rayN"));
    }
    #[cfg(windows)]
    if let Some(exe) = find_v2rayn_exe_from_registry() {
        ordered_candidates.push(exe);
    }

    ordered_candidates.extend([
        PathBuf::from(r"D:\Software\V2RayN"),
        PathBuf::from(r"D:\Software\v2rayN"),
        PathBuf::from(r"C:\Software\v2rayN"),
        PathBuf::from(r"C:\v2rayN"),
        PathBuf::from(r"D:\v2rayN"),
        PathBuf::from(r"E:\Software\v2rayN"),
        PathBuf::from(r"E:\v2rayN"),
        PathBuf::from(r"D:\Tools\v2rayN"),
        PathBuf::from(r"C:\Program Files\v2rayN"),
    ]);
    if let Some(home) = dirs::home_dir() {
        ordered_candidates.push(home.join("v2rayN"));
        ordered_candidates.push(home.join("Desktop").join("v2rayN"));
    }

    // 第一轮：严格优先选择真正包含 guiConfigs\guiNConfig.json 的目录
    for dir in &ordered_candidates {
        if let Some(root) = resolve_dir_with_config(dir) {
            return Some(root);
        }
    }
    // 第二轮：兜底匹配含 guiConfigs 或 v2rayN.exe 的目录
    for dir in &ordered_candidates {
        if let Some(root) = normalize_v2rayn_root(dir) {
            return Some(root);
        }
    }

    None
}

/// 扫描 HKCU / HKLM 的开机自启 Run 项寻找 v2rayN.exe 路径
#[cfg(windows)]
fn find_v2rayn_exe_from_registry() -> Option<PathBuf> {
    use windows::core::{w, PWSTR};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
        KEY_READ,
    };

    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(
                root,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
                0,
                KEY_READ,
                &mut hkey,
            )
            .is_err()
            {
                continue;
            }

            let mut idx: u32 = 0;
            loop {
                let mut name_buf = vec![0u16; 256];
                let mut name_len = name_buf.len() as u32;
                let mut data_buf = vec![0u8; 2048];
                let mut data_len = data_buf.len() as u32;
                let mut val_type: u32 = 0;

                let status = RegEnumValueW(
                    hkey,
                    idx,
                    PWSTR(name_buf.as_mut_ptr()),
                    &mut name_len,
                    None,
                    Some(&mut val_type),
                    Some(data_buf.as_mut_ptr()),
                    Some(&mut data_len),
                );
                if status.is_err() {
                    break;
                }
                idx += 1;

                let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                if data_len >= 2 {
                    let wide: Vec<u16> = data_buf[..data_len as usize]
                        .chunks_exact(2)
                        .map(|c| u16::from_le_bytes([c[0], c[1]]))
                        .collect();
                    let raw = String::from_utf16_lossy(&wide)
                        .trim_end_matches('\0')
                        .trim()
                        .to_string();
                    if name.to_ascii_lowercase().contains("v2rayn")
                        || raw.to_ascii_lowercase().contains("v2rayn.exe")
                    {
                        if let Some(p) = extract_exe_path(&raw) {
                            let _ = RegCloseKey(hkey);
                            return Some(p);
                        }
                    }
                }
            }
            let _ = RegCloseKey(hkey);
        }
    }

    None
}

#[cfg(windows)]
fn extract_exe_path(cmd: &str) -> Option<PathBuf> {
    let trimmed = cmd.trim();
    let candidate = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next()?
    } else if let Some(idx) = trimmed.to_ascii_lowercase().find(".exe") {
        &trimmed[..idx + 4]
    } else {
        trimmed.split_whitespace().next()?
    };
    let path = PathBuf::from(candidate.trim());
    if path.exists() {
        Some(path)
    } else {
        None
    }
}

/// 读取并汇总 v2rayN 全部只读配置快照（guiNConfig.json + configPre.json + guiNDB.db）
pub fn read_v2rayn_snapshot(custom_dir: &str) -> V2raynSnapshot {
    let proc_probe = probe_running_processes();
    read_v2rayn_snapshot_with_probe(custom_dir, &proc_probe)
}

pub fn read_v2rayn_snapshot_with_probe(
    custom_dir: &str,
    proc_probe: &ProcessProbe,
) -> V2raynSnapshot {
    let mut snap = V2raynSnapshot::default();
    let Some(root_dir) = locate_v2rayn_dir(custom_dir, Some(proc_probe)) else {
        return snap;
    };

    snap.v2rayn_dir = Some(root_dir.clone());
    let candidate_exe = root_dir.join("v2rayN.exe");
    if candidate_exe.exists() {
        snap.v2rayn_exe = Some(candidate_exe);
    } else if let Some(exe) = &proc_probe.v2rayn_exe {
        snap.v2rayn_exe = Some(exe.clone());
    }

    // 1. 只读解析 guiConfigs\guiNConfig.json
    let gui_cfg_path = root_dir.join("guiConfigs").join("guiNConfig.json");
    if let Some(val) = read_json(&gui_cfg_path) {
        snap.index_id = val
            .get("IndexId")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        if let Some(port) = val
            .get("Inbound")
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.first())
            .and_then(|item| item.get("LocalPort"))
            .and_then(|v| v.as_u64())
        {
            if (1..=65535).contains(&port) {
                snap.local_port = port as u16;
            }
        }

        if let Some(sp) = val.get("SystemProxyItem") {
            snap.sys_proxy_type = sp
                .get("SysProxyType")
                .and_then(|v| v.as_i64())
                .unwrap_or(0) as i32;
            snap.system_proxy_exceptions = sp
                .get("SystemProxyExceptions")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            snap.not_proxy_local_address = sp
                .get("NotProxyLocalAddress")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
        }

        if let Some(tun) = val.get("TunModeItem") {
            snap.config_tun_enabled = tun
                .get("EnableTun")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            snap.enable_legacy_protect = tun
                .get("EnableLegacyProtect")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
        }

        if let Some(hotkeys) = val.get("GlobalHotkeys").and_then(|v| v.as_array()) {
            for item in hotkeys {
                let kind = item
                    .get("EGlobalHotkey")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(-1);
                let key_code = item
                    .get("KeyCode")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(0) as u16;
                if key_code == 0 {
                    continue;
                }
                let hk = V2raynHotkey {
                    alt: item.get("Alt").and_then(|v| v.as_bool()).unwrap_or(false),
                    control: item
                        .get("Control")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                    shift: item.get("Shift").and_then(|v| v.as_bool()).unwrap_or(false),
                    key_code,
                };
                match kind {
                    0 => snap.hotkey_show_form = Some(hk),
                    1 => snap.hotkey_sys_proxy_clear = Some(hk),
                    2 => snap.hotkey_sys_proxy_set = Some(hk),
                    3 => snap.hotkey_sys_proxy_unchanged = Some(hk),
                    4 => snap.hotkey_sys_proxy_pac = Some(hk),
                    _ => {}
                }
            }
        }
    }

    // 2. 同时只读解析 binConfigs\configPre.json（双核 sing-box）与 binConfigs\config.json（单核 sing-box / Xray 原生 TUN）
    //    - 优先从 configPre.json 提取 Clash API，缺失时自动回退至 config.json；
    //    - 任一配置存在 type=="tun"（sing-box）或 protocol=="tun"（Xray 原生 TUN）均标记 config_has_tun_inbound，
    //      并提取对应的 TUN 网卡名称供 Windows GetIfTable2 实时网速统计使用。
    for filename in ["configPre.json", "config.json"] {
        let cfg_path = root_dir.join("binConfigs").join(filename);
        let Some(val) = read_json(&cfg_path) else {
            continue;
        };

        if snap.clash_api_controller.is_none() {
            if let Some(clash_api) = val.get("experimental").and_then(|e| e.get("clash_api")) {
                snap.clash_api_controller = clash_api
                    .get("external_controller")
                    .and_then(|v| v.as_str())
                    .and_then(normalize_http_base);
                if snap.clash_api_secret.is_none() {
                    snap.clash_api_secret = clash_api
                        .get("secret")
                        .and_then(|v| v.as_str())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                }
            }
        }

        if let Some(inbounds) = val.get("inbounds").and_then(|v| v.as_array()) {
            for item in inbounds {
                let is_singbox_tun = item
                    .get("type")
                    .and_then(|t| t.as_str())
                    .map(|s| s.eq_ignore_ascii_case("tun"))
                    .unwrap_or(false);
                let is_xray_tun = item
                    .get("protocol")
                    .and_then(|t| t.as_str())
                    .map(|s| s.eq_ignore_ascii_case("tun"))
                    .unwrap_or(false);
                if is_singbox_tun || is_xray_tun {
                    snap.config_has_tun_inbound = true;
                    // 当使用 Xray 原生 TUN 时优先记录 config.json 中的 settings.name（如 xray0）
                    let parsed_name = item
                        .get("settings")
                        .and_then(|s| s.get("name"))
                        .and_then(|v| v.as_str())
                        .or_else(|| item.get("interface_name").and_then(|v| v.as_str()))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    if let Some(name) = parsed_name {
                        if filename == "config.json" || snap.tun_interface_name.is_none() {
                            snap.tun_interface_name = Some(name);
                        }
                    }
                }
            }
        }
    }

    // 3. 严格只读短连接查询 guiConfigs\guiNDB.db（查询后立即释放连接）
    let db_path = root_dir.join("guiConfigs").join("guiNDB.db");
    if db_path.exists() {
        read_guindb_readonly(&db_path, &mut snap);
    }

    snap
}

/// 以严格只读模式（SQLITE_OPEN_READ_ONLY + busy_timeout）打开 guiNDB.db，查询后立即 drop 释放锁
fn read_guindb_readonly(db_path: &Path, snap: &mut V2raynSnapshot) {
    let Ok(conn) = Connection::open_with_flags(
        db_path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        tracing::debug!("只读打开 guiNDB.db 失败: {}", db_path.display());
        return;
    };
    let _ = conn.busy_timeout(Duration::from_millis(250));
    let _ = conn.execute_batch("PRAGMA query_only = ON;");

    // 1. 查询 SubItem（仅保存启用的远程订阅 URL 于后端内存）
    if let Ok(mut stmt) = conn.prepare(
        "SELECT Id, Remarks, Url, Enabled, UserAgent FROM SubItem ORDER BY Sort ASC",
    ) {
        let rows = stmt.query_map([], |row| {
            let id: String = row.get(0)?;
            let remarks: Option<String> = row.get(1)?;
            let url: Option<String> = row.get(2)?;
            let enabled: Option<i64> = row.get(3)?;
            let user_agent: Option<String> = row.get(4)?;
            Ok((id, remarks, url, enabled, user_agent))
        });

        if let Ok(iter) = rows {
            for item in iter.flatten() {
                let (id, remarks, url, enabled, user_agent) = item;
                if enabled.unwrap_or(1) == 0 {
                    continue;
                }
                let name = remarks
                    .as_deref()
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("远程订阅")
                    .to_string();
                snap.remote_sub_names.insert(id.clone(), name);

                if let Some(u) = url
                    .as_deref()
                    .map(|s| s.trim())
                    .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
                {
                    snap.remote_sub_order.push(id.clone());
                    snap.subscription_urls.insert(id.clone(), u.to_string());
                    if let Some(ua) = user_agent
                        .as_deref()
                        .map(|s| s.trim())
                        .filter(|s| !s.is_empty())
                    {
                        snap.subscription_user_agents.insert(id, ua.to_string());
                    }
                }
            }
        }
    }

    // 2. 查询当前活动节点（ProfileItem + ProfileExItem）
    if let Some(index_id) = snap.index_id.clone() {
        let profile_row: Option<(Option<String>, Option<i64>, Option<String>)> = conn
            .query_row(
                "SELECT Remarks, ConfigType, Subid FROM ProfileItem WHERE IndexId = ?1 LIMIT 1",
                [&index_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .ok();

        let delay_ms: Option<i32> = conn
            .query_row(
                "SELECT Delay FROM ProfileExItem WHERE IndexId = ?1 LIMIT 1",
                [&index_id],
                |row| row.get::<_, Option<i32>>(0),
            )
            .ok()
            .flatten()
            .filter(|&d| d > 0);

        if let Some((remarks, config_type, sub_id)) = profile_row {
            let clean_remarks = remarks
                .as_deref()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("当前节点")
                .to_string();
            let clean_sub_id = sub_id
                .as_deref()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let sub_name = clean_sub_id
                .as_ref()
                .and_then(|sid| snap.remote_sub_names.get(sid).cloned());

            snap.active_node = Some(ActiveNodeInfo {
                index_id,
                remarks: clean_remarks,
                protocol: map_config_type(config_type.unwrap_or(0)).to_string(),
                delay_ms,
                sub_id: clean_sub_id,
                sub_name,
            });
        }
    }

    // 3. 查询当前生效的路由规则集名称（RoutingItem WHERE IsActive = 1）
    if let Ok(remarks) = conn.query_row(
        "SELECT Remarks FROM RoutingItem WHERE IsActive = 1 LIMIT 1",
        [],
        |row| row.get::<_, Option<String>>(0),
    ) {
        snap.active_routing_name = remarks
            .as_deref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
    }
}

/// 将 v2rayN 的 EConfigType 枚举值映射为人类可读协议标签
pub fn map_config_type(code: i64) -> &'static str {
    match code {
        1 => "VMess",
        2 => "Custom",
        3 => "SS",
        4 => "SOCKS",
        5 => "VLESS",
        6 => "Trojan",
        7 => "Hysteria2",
        8 => "TUIC",
        9 => "WireGuard",
        10 => "HTTP",
        11 => "AnyTLS",
        12 => "Naive",
        13 => "Juicity",
        14 => "Mieru",
        101 => "PolicyGroup",
        102 => "ProxyChain",
        _ => "Node",
    }
}

/// 标准化 HTTP External Controller 地址（兼容 ":10814"、"127.0.0.1:10814"、"0.0.0.0:10814"、"http://..."）
pub fn normalize_http_base(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        Some(trimmed.to_string())
    } else if let Some(port_only) = trimmed.strip_prefix(':') {
        Some(format!("http://127.0.0.1:{port_only}"))
    } else if let Some(rest) = trimmed.strip_prefix("0.0.0.0:") {
        Some(format!("http://127.0.0.1:{rest}"))
    } else {
        Some(format!("http://{trimmed}"))
    }
}

fn read_json(path: &Path) -> Option<Value> {
    let content = fs::read_to_string(path).ok()?;
    let trimmed = content.trim_start_matches('\u{feff}');
    serde_json::from_str::<Value>(trimmed).ok()
}
