pub mod clash_api;
pub mod config_watcher;
pub mod discovery;
pub mod subscription_refresh;
pub mod traffic_ws;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use crate::config::app_settings::AppSettings;
use discovery::{ActiveNodeInfo, SubscriptionInfo, V2raynSnapshot};

/// 推送给前端的实时运行态快照（与前端 src/types/index.ts 中的 RuntimeStatus 严格对齐）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeStatus {
    /// 第 1 层主核、Xray 原生 TUN 或第 2 层 Clash API 任一在线即为 true
    pub connected: bool,
    /// 第 2 层 sing-box Clash API 是否连通（决定是否支持 Rule/Global/Direct 秒切与活跃连接管理）
    pub clash_api_connected: bool,
    /// 当前是否具备实时网速数据（sing-box Clash API /traffic 或 Xray 原生 TUN Wintun 虚拟网卡计数器）
    pub speed_available: bool,
    /// 当前通信通道："clash-api" | "xray-tun" | "local-port" | "disconnected"
    pub channel: String,
    /// 连接终端诊断描述
    pub endpoint_label: String,
    /// 运行内核摘要（如 "双核 (Xray + sing-box)"、"Xray 主核"）
    pub core_label: String,
    /// 本地混合代理端口（来自 guiNConfig.json Inbound[0].LocalPort）
    pub local_port: u16,
    /// 是否已自动定位到 v2rayN 目录
    pub v2rayn_dir_found: bool,
    /// 已定位到的 v2rayN 目录路径（供设置页诊断展示）
    pub v2rayn_dir_label: String,
    /// 出站模式："rule" | "global" | "direct"
    pub mode: String,
    /// 系统代理开关真实状态（来自 Windows 注册表）
    pub system_proxy: bool,
    /// TUN 虚拟网卡真实运行状态（由 Clash API 存活 + TunModeItem.EnableTun 联合判定）
    pub tun_enabled: bool,
    /// 实时上传网速（字节/秒，仅 TUN Clash API 连通时实时更新）
    pub up_speed: u64,
    /// 实时下载网速（字节/秒）
    pub down_speed: u64,
    /// 活跃连接总数（TUN Clash API 连通时周期更新）
    pub active_connections: usize,
    /// 走代理的活跃连接数
    pub proxy_connections: usize,
    /// 走直连的活跃连接数
    pub direct_connections: usize,
    /// 当前活动节点与延迟信息（只读自 guiNDB.db）
    pub active_node: Option<ActiveNodeInfo>,
    /// 当前生效的路由规则集名称（只读自 guiNDB.db RoutingItem）
    pub active_routing_name: Option<String>,
    /// 当前激活订阅流量信息（仅存在带 Subscription-Userinfo 的远程订阅时非空）
    pub subscription: Option<SubscriptionInfo>,
    /// 全部带流量信息的远程订阅列表
    pub subscriptions: Vec<SubscriptionInfo>,
    /// 数据库中是否存在启用的远程订阅 URL（供前端决定是否展示手动刷新入口）
    pub has_remote_subscriptions: bool,
    /// 系统代理同步策略："hotkey"（已绑定 Set+Clear 双热键） | "direct"（注册表直连兜底）
    pub system_proxy_sync: String,
    /// 是否已绑定 ShowForm(0) 热键（无视管理员 UIPI 稳定呼出主窗）
    pub show_form_hotkey_bound: bool,
    /// 已识别到的 v2rayN 联动热键数（0 ~ 3：ShowForm / SystemProxySet / SystemProxyClear）
    pub synced_hotkeys_count: u8,
}

impl Default for RuntimeStatus {
    fn default() -> Self {
        Self {
            connected: false,
            clash_api_connected: false,
            speed_available: false,
            channel: "disconnected".to_string(),
            endpoint_label: "正在探测 v2rayN...".to_string(),
            core_label: "未运行".to_string(),
            local_port: 10808,
            v2rayn_dir_found: false,
            v2rayn_dir_label: String::new(),
            mode: "rule".to_string(),
            system_proxy: false,
            tun_enabled: false,
            up_speed: 0,
            down_speed: 0,
            active_connections: 0,
            proxy_connections: 0,
            direct_connections: 0,
            active_node: None,
            active_routing_name: None,
            subscription: None,
            subscriptions: Vec::new(),
            has_remote_subscriptions: false,
            system_proxy_sync: "direct".to_string(),
            show_form_hotkey_bound: false,
            synced_hotkeys_count: 0,
        }
    }
}

/// 前端上报的可见玻璃主体矩形（相对主窗口左上角的逻辑像素坐标）及当前显示器缩放比
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HitRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default = "default_scale")]
    pub scale_factor: f64,
}

fn default_scale() -> f64 {
    1.0
}

impl Default for HitRect {
    fn default() -> Self {
        Self {
            x: 100.0,
            y: 10.0,
            width: 384.0,
            height: 44.0,
            scale_factor: 1.0,
        }
    }
}

/// 切换期乐观保护锁（防止期间后台轮询或每秒推送将旧状态回写导致滑块/开关回弹）
#[derive(Debug, Default)]
pub struct PendingLocks {
    pub mode_until: Option<Instant>,
    pub proxy_until: Option<Instant>,
}

/// 只读在线刷新后缓存在内存中的最新订阅余量（绝不写回 v2rayN 磁盘或数据库）
#[derive(Debug, Clone, Copy)]
pub struct FreshQuota {
    pub upload: u64,
    pub download: u64,
    pub total: u64,
    pub expire: Option<i64>,
}

/// 跨线程共享的全局应用状态容器
pub struct SharedState {
    pub settings: RwLock<AppSettings>,
    pub status: RwLock<RuntimeStatus>,
    pub v2rayn: RwLock<V2raynSnapshot>,
    pub hit_rect: RwLock<HitRect>,
    pub locks: RwLock<PendingLocks>,
    pub fresh_quotas: RwLock<HashMap<String, FreshQuota>>,
    pub clash_api: clash_api::ClashApiClient,
}

impl SharedState {
    pub fn new(settings: AppSettings) -> Arc<Self> {
        let snap = discovery::read_v2rayn_snapshot(&settings.custom_v2rayn_dir);
        let mut status = RuntimeStatus::default();
        apply_v2rayn_meta_to_status(&mut status, &snap, &HashMap::new());

        Arc::new(Self {
            settings: RwLock::new(settings),
            status: RwLock::new(status),
            v2rayn: RwLock::new(snap),
            hit_rect: RwLock::new(HitRect::default()),
            locks: RwLock::new(PendingLocks::default()),
            fresh_quotas: RwLock::new(HashMap::new()),
            clash_api: clash_api::ClashApiClient::new(),
        })
    }

    pub fn set_fresh_quota(&self, uid: String, quota: FreshQuota) {
        if let Ok(mut map) = self.fresh_quotas.write() {
            map.insert(uid, quota);
        }
    }

    pub fn apply_fresh_quotas_to_status(&self) {
        let snap = self.v2rayn.read().map(|v| v.clone()).unwrap_or_default();
        let quotas = self
            .fresh_quotas
            .read()
            .map(|q| q.clone())
            .unwrap_or_default();
        if let Ok(mut st) = self.status.write() {
            apply_v2rayn_meta_to_status(&mut st, &snap, &quotas);
        }
    }

    pub fn lock_mode_for(&self, dur: Duration) {
        if let Ok(mut l) = self.locks.write() {
            l.mode_until = Some(Instant::now() + dur);
        }
    }

    pub fn is_mode_locked(&self) -> bool {
        self.locks
            .read()
            .ok()
            .and_then(|l| l.mode_until)
            .map(|t| Instant::now() < t)
            .unwrap_or(false)
    }

    pub fn lock_proxy_for(&self, dur: Duration) {
        if let Ok(mut l) = self.locks.write() {
            l.proxy_until = Some(Instant::now() + dur);
        }
    }

    pub fn is_proxy_locked(&self) -> bool {
        self.locks
            .read()
            .ok()
            .and_then(|l| l.proxy_until)
            .map(|t| Instant::now() < t)
            .unwrap_or(false)
    }

    /// 重新只读加载 v2rayN 配置文件与 SQLite 数据库并刷新运行态元数据
    pub fn reload_v2rayn_snapshot(&self) -> V2raynSnapshot {
        let custom_dir = self
            .settings
            .read()
            .map(|s| s.custom_v2rayn_dir.clone())
            .unwrap_or_default();
        let snap = discovery::read_v2rayn_snapshot(&custom_dir);
        self.store_v2rayn_snapshot(snap.clone());
        snap
    }

    pub fn reload_v2rayn_snapshot_with_probe(
        &self,
        probe: &discovery::ProcessProbe,
    ) -> V2raynSnapshot {
        let custom_dir = self
            .settings
            .read()
            .map(|s| s.custom_v2rayn_dir.clone())
            .unwrap_or_default();
        let snap = discovery::read_v2rayn_snapshot_with_probe(&custom_dir, probe);
        self.store_v2rayn_snapshot(snap.clone());
        snap
    }

    fn store_v2rayn_snapshot(&self, snap: V2raynSnapshot) {
        if let Ok(mut v) = self.v2rayn.write() {
            *v = snap.clone();
        }
        let quotas = self
            .fresh_quotas
            .read()
            .map(|q| q.clone())
            .unwrap_or_default();
        if let Ok(mut st) = self.status.write() {
            apply_v2rayn_meta_to_status(&mut st, &snap, &quotas);
        }
    }
}

/// 将 V2raynSnapshot 中的节点、路由、热键与已拉取的订阅流量元数据写入 RuntimeStatus
fn apply_v2rayn_meta_to_status(
    st: &mut RuntimeStatus,
    snap: &V2raynSnapshot,
    quotas: &HashMap<String, FreshQuota>,
) {
    st.local_port = snap.local_port;
    st.v2rayn_dir_found = snap.v2rayn_dir.is_some();
    st.v2rayn_dir_label = snap
        .v2rayn_dir
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    st.active_node = snap.active_node.clone();
    st.active_routing_name = snap.active_routing_name.clone();
    st.has_remote_subscriptions = !snap.subscription_urls.is_empty();

    let active_sub_id = snap
        .active_node
        .as_ref()
        .and_then(|n| n.sub_id.as_deref());

    let mut subs: Vec<SubscriptionInfo> = Vec::new();
    for uid in &snap.remote_sub_order {
        let Some(q) = quotas.get(uid) else {
            continue;
        };
        if q.total == 0 {
            continue;
        }
        let name = snap
            .remote_sub_names
            .get(uid)
            .cloned()
            .unwrap_or_else(|| "远程订阅".to_string());
        let is_active = active_sub_id.map(|id| id == uid).unwrap_or(false);
        subs.push(SubscriptionInfo {
            uid: uid.clone(),
            is_active,
            name,
            upload: q.upload,
            download: q.download,
            total: q.total,
            expire: q.expire,
        });
    }

    // 将当前节点所属订阅稳定置顶
    subs.sort_by_key(|item| !item.is_active);
    let primary_sub = subs
        .iter()
        .find(|s| s.is_active)
        .cloned()
        .or_else(|| subs.first().cloned());

    st.subscription = primary_sub;
    st.subscriptions = subs;

    st.system_proxy_sync = if snap.can_hotkey_sync_proxy() {
        "hotkey".to_string()
    } else {
        "direct".to_string()
    };
    st.show_form_hotkey_bound = snap.hotkey_show_form.is_some();
    st.synced_hotkeys_count = [
        snap.hotkey_show_form.is_some(),
        snap.hotkey_sys_proxy_set.is_some(),
        snap.hotkey_sys_proxy_clear.is_some(),
    ]
    .into_iter()
    .filter(|&b| b)
    .count() as u8;
}
