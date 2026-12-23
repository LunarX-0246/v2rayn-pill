//! Windows 原生网络探测模块（零 TCP 探活刷屏 + Wintun/TUN 虚拟网卡实时字节计数器）
//! 职责：
//! 1. is_local_tcp_port_listening：通过 GetExtendedTcpTable 查询本地 TCP LISTEN 表，
//!    不建立任何 Socket 连接，彻底消灭 Xray Info 日志中每 2 秒一条的 health check connection 刷屏；
//! 2. read_v2rayn_tun_counters：通过 GetIfTable2 直接读取 Xray 原生 TUN（Wintun）或 sing-box TUN
//!    虚拟网卡的内核级 InOctets / OutOctets，为 Xray 原生 TUN 提供实时上下行网速与真实运行态校验，
//!    同时严格排除 Clash / Mihomo / WireGuard / Tailscale 等其他虚拟网卡以保证无冲突共存。

#[derive(Debug, Clone)]
pub struct TunInterfaceSample {
    pub alias: String,
    pub in_octets: u64,
    pub out_octets: u64,
}

/// 静默检测本地指定 TCP 端口是否处于 LISTEN 状态（绝不发起连接，不产生 Xray 健康检查日志）
#[cfg(windows)]
pub fn is_local_tcp_port_listening(port: u16) -> bool {
    use std::ffi::c_void;
    use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
    use windows::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCPTABLE, MIB_TCP_STATE_LISTEN, TCP_TABLE_BASIC_LISTENER,
    };
    use windows::Win32::Networking::WinSock::AF_INET;

    if port == 0 {
        return false;
    }

    unsafe {
        let mut size: u32 = 0;
        let first = GetExtendedTcpTable(
            None,
            &mut size,
            false,
            AF_INET.0 as u32,
            TCP_TABLE_BASIC_LISTENER,
            0,
        );
        if first != ERROR_INSUFFICIENT_BUFFER.0 && first != 0 {
            return false;
        }
        if size < std::mem::size_of::<MIB_TCPTABLE>() as u32 {
            return false;
        }

        let mut buf = vec![0u8; size as usize];
        let res = GetExtendedTcpTable(
            Some(buf.as_mut_ptr() as *mut c_void),
            &mut size,
            false,
            AF_INET.0 as u32,
            TCP_TABLE_BASIC_LISTENER,
            0,
        );
        if res != 0 {
            return false;
        }

        let table = &*(buf.as_ptr() as *const MIB_TCPTABLE);
        let count = table.dwNumEntries as usize;
        let rows_ptr = table.table.as_ptr();
        let rows = std::slice::from_raw_parts(rows_ptr, count);

        for row in rows {
            if row.Anonymous.dwState == MIB_TCP_STATE_LISTEN.0 as u32 {
                // dwLocalPort 低 16 位为网络字节序（大端）端口号
                let local_port = u16::from_be((row.dwLocalPort & 0xFFFF) as u16);
                if local_port == port {
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(not(windows))]
pub fn is_local_tcp_port_listening(_port: u16) -> bool {
    false
}

/// 通过 GetIfTable2 读取当前处于 Up 状态的 v2rayN 相关 TUN 虚拟网卡实时字节计数
/// - preferred_name：从 config.json / configPre.json 解析出的 TUN 网卡名（如 xray0、singbox_tun）
/// - 严格排除 clash / mihomo / verge / tailscale / wireguard / zerotier，避免与 clash-pill 等冲突
#[cfg(windows)]
pub fn read_v2rayn_tun_counters(preferred_name: Option<&str>) -> Option<TunInterfaceSample> {
    use windows::Win32::NetworkManagement::IpHelper::{
        FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2,
    };
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;

    let preferred_lower = preferred_name
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    unsafe {
        let mut table_ptr: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table_ptr).is_err() || table_ptr.is_null() {
            return None;
        }

        let table = &*table_ptr;
        let count = table.NumEntries as usize;
        let rows: &[MIB_IF_ROW2] = std::slice::from_raw_parts(table.Table.as_ptr(), count);

        let mut best: Option<(u8, TunInterfaceSample)> = None;

        for row in rows {
            if row.OperStatus != IfOperStatusUp {
                continue;
            }
            let alias = utf16_z_to_string(&row.Alias);
            let desc = utf16_z_to_string(&row.Description);
            let alias_l = alias.to_ascii_lowercase();
            let desc_l = desc.to_ascii_lowercase();

            // 严格排除第三方代理/VPN 网卡，防止与 clash-pill (Clash Verge Rev) 或 WireGuard 误匹配
            if is_excluded_adapter(&alias_l, &desc_l) {
                continue;
            }

            let priority = match_tun_priority(preferred_lower.as_deref(), &alias_l, &desc_l);
            if priority == 0 {
                continue;
            }

            let sample = TunInterfaceSample {
                alias,
                in_octets: row.InOctets,
                out_octets: row.OutOctets,
            };

            let should_replace = best
                .as_ref()
                .map(|(best_p, _)| priority > *best_p)
                .unwrap_or(true);
            if should_replace {
                best = Some((priority, sample));
            }
        }

        FreeMibTable(table_ptr as *const _);
        best.map(|(_, s)| s)
    }
}

#[cfg(not(windows))]
pub fn read_v2rayn_tun_counters(_preferred_name: Option<&str>) -> Option<TunInterfaceSample> {
    None
}

#[cfg(windows)]
fn utf16_z_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

#[cfg(windows)]
fn is_excluded_adapter(alias: &str, desc: &str) -> bool {
    let alias_l = alias.to_ascii_lowercase();
    let desc_l = desc.to_ascii_lowercase();
    const EXCLUDE_KEYWORDS: &[&str] = &[
        "clash",
        "mihomo",
        "verge",
        "meta",
        "tailscale",
        "wireguard",
        "zerotier",
        "openvpn",
        "tap-windows",
        "teredo",
        "isatap",
        "loopback",
    ];
    EXCLUDE_KEYWORDS
        .iter()
        .any(|kw| alias_l.contains(kw) || desc_l.contains(kw))
}

#[cfg(windows)]
fn match_tun_priority(preferred_lower: Option<&str>, alias: &str, desc: &str) -> u8 {
    let alias_l = alias.to_ascii_lowercase();
    let desc_l = desc.to_ascii_lowercase();
    if let Some(pref) = preferred_lower {
        if alias_l == pref {
            return 100;
        }
        if alias_l.contains(pref) || desc_l.contains(pref) {
            return 90;
        }
    }
    if alias_l.contains("xray")
        || desc_l.contains("xray")
        || alias_l.contains("v2rayn")
        || desc_l.contains("v2rayn")
        || alias_l.contains("singbox")
        || desc_l.contains("sing-tun")
    {
        return 80;
    }
    if desc_l.contains("wintun") {
        return 60;
    }
    0
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    use super::{is_excluded_adapter, match_tun_priority};

    #[cfg(windows)]
    #[test]
    fn tun_adapter_matching_respects_coexistence() {
        assert_eq!(
            match_tun_priority(Some("xray0"), "xray0", "Wintun Userspace Tunnel"),
            100
        );
        assert_eq!(
            match_tun_priority(None, "singbox_tun", "sing-tun Tunnel"),
            80
        );
        assert_eq!(
            match_tun_priority(None, "v2rayN-tun", "Wintun Userspace Tunnel"),
            80
        );
        assert_eq!(
            match_tun_priority(None, "Local Area Connection", "Wintun Userspace Tunnel"),
            60
        );
        assert!(is_excluded_adapter("mihomo", "Wintun Userspace Tunnel"));
        assert!(is_excluded_adapter("Clash", "Meta Tunnel"));
        assert!(is_excluded_adapter("Tailscale", "Wintun Userspace Tunnel"));
    }
}
