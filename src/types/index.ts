/**
 * v2rayn-pill 核心领域类型与前后端 IPC 契约定义
 */

/** sing-box Clash API 出站分流模式 */
export type ProxyMode = "rule" | "global" | "direct";

/** 悬浮窗形态模式：灵动岛横向态（顶置居中锁定） / 侧边卡片态（可自由拖拽） */
export type LayoutPreference = "pill" | "side";

/** 实际渲染形态 */
export type ActiveFormFactor = "pill" | "side";

/** 屏幕停靠边缘：顶部居中 / 左侧边缘 / 右侧边缘 / 自由悬浮 */
export type DockEdge = "top" | "left" | "right" | "free";

/** 展开/收起触发方式：悬停自动展开 / 左键点击展开 */
export type ExpandTrigger = "hover" | "click";

/** 主题外观模式（手动切换：浅色 / 深色，默认浅色） */
export type ThemeMode = "light" | "dark";

/** 界面大小档位：紧凑 (0.92x) / 舒适 (1.0x，默认) / 偏大 (1.12x) */
export type UiScale = "compact" | "normal" | "large";

/** 界面大小档位对应的 WebView2 矢量缩放倍率（与 Rust ui_scale_factor 保持完全一致） */
export const UI_SCALE_FACTOR: Record<UiScale, number> = {
  compact: 0.92,
  normal: 1,
  large: 1.12,
};

/** 三态在线探测通道：sing-box TUN Clash API / Xray 原生 TUN / 仅本地主核端口 / 离线 */
export type ConnectionChannel =
  | "clash-api"
  | "xray-tun"
  | "local-port"
  | "disconnected";

/** 系统代理同步控制轨道：热键原生协同 / 注册表直连兜底 */
export type SyncStrategy = "hotkey" | "direct";

/** 当前活动节点摘要（只读查询自 guiNDB.db ProfileItem + ProfileExItem） */
export interface ActiveNodeInfo {
  indexId: string;
  remarks: string;
  protocol: string;
  delayMs: number | null;
  subId: string | null;
  subName: string | null;
}

/** 远程订阅流量与到期信息（通过只读拉取 SubItem 响应头 Subscription-Userinfo 填充） */
export interface SubscriptionInfo {
  uid: string;
  isActive: boolean;
  name: string;
  upload: number;
  download: number;
  total: number;
  expire: number | null;
}

/** 从 Rust 后端推送的实时运行态快照 */
export interface RuntimeStatus {
  /** 第 1 层主核或第 2 层 Clash API 任一在线即为 true（绝不在仅开系统代理时误报离线） */
  connected: boolean;
  /** 第 2 层 sing-box Clash API 是否连通（决定秒切模式与活跃连接统计） */
  clashApiConnected: boolean;
  /** 当前是否具备实时网速数据（sing-box /traffic 或 Xray 原生 TUN Wintun 计数器） */
  speedAvailable: boolean;
  /** 当前通道类型 */
  channel: ConnectionChannel;
  /** 连接诊断提示信息 */
  endpointLabel: string;
  /** 运行内核摘要（如 "双核 (Xray + sing-box)"、"Xray 主核"） */
  coreLabel: string;
  /** 本地混合代理端口（来自 guiNConfig.json Inbound[0].LocalPort） */
  localPort: number;
  /** 是否成功定位到 v2rayN 目录 */
  v2raynDirFound: boolean;
  /** 定位到的 v2rayN 目录绝对路径 */
  v2raynDirLabel: string;
  /** 当前出站分流模式 */
  mode: ProxyMode;
  /** Windows 系统代理真实状态（来自注册表零轮询监听） */
  systemProxy: boolean;
  /** TUN 虚拟网卡真实运行状态 */
  tunEnabled: boolean;
  /** 实时上传速率（字节/秒） */
  upSpeed: number;
  /** 实时下载速率（字节/秒） */
  downSpeed: number;
  /** 活跃连接总数 */
  activeConnections: number;
  /** 代理连接数 */
  proxyConnections: number;
  /** 直连连接数 */
  directConnections: number;
  /** 当前活动节点信息 */
  activeNode: ActiveNodeInfo | null;
  /** 当前生效路由规则集名称（RoutingItem WHERE IsActive = 1） */
  activeRoutingName: string | null;
  /** 当前主订阅流量信息（无流量头时为 null，智能切换为节点与路由信息卡） */
  subscription: SubscriptionInfo | null;
  /** 全部含流量信息的远程订阅列表 */
  subscriptions: SubscriptionInfo[];
  /** guiNDB.db 中是否存在启用的远程订阅 URL */
  hasRemoteSubscriptions: boolean;
  /** 系统代理同步策略 */
  systemProxySync: SyncStrategy;
  /** 是否已绑定 ShowForm(0) 热键 */
  showFormHotkeyBound: boolean;
  /** 已识别的联动热键数量（0 ~ 3） */
  syncedHotkeysCount: number;
  /** 是否处于纯浏览器预览演示模式 */
  isMock?: boolean;
}

/** 持久化应用配置（与 Rust config/app_settings.rs 字段一一对应） */
export interface AppSettings {
  layoutPreference: LayoutPreference;
  expandTrigger: ExpandTrigger;
  theme: ThemeMode;
  uiScale: UiScale;
  glassOpacity: number;
  alwaysOnTop: boolean;
  autoStart: boolean;
  dockEdge: DockEdge;
  posX: number | null;
  posY: number | null;
  pillTopOffset: number;
  subRefreshIntervalMins: number;
  customV2raynDir: string;
  customControllerUrl: string;
  customSecret: string;
}

/** 模式视觉元数据 */
export interface ModeMeta {
  key: ProxyMode;
  label: string;
  color: string;
  glow: string;
}

export const MODE_META: Record<ProxyMode, ModeMeta> = {
  rule: {
    key: "rule",
    label: "规则",
    color: "#3898f8",
    glow: "rgba(56, 152, 248, 0.5)",
  },
  global: {
    key: "global",
    label: "全局",
    color: "#f59e0b",
    glow: "rgba(245, 158, 11, 0.58)",
  },
  direct: {
    key: "direct",
    label: "直连",
    color: "#94a3b8",
    glow: "rgba(148, 163, 184, 0.45)",
  },
};

export const MODE_LIST: ModeMeta[] = [
  MODE_META.rule,
  MODE_META.global,
  MODE_META.direct,
];
