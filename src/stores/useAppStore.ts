/**
 * 全局应用状态管理（Zustand）
 * 统一管理 v2rayN 两层实时运行态、乐观防回弹保护、展开/设置状态及防抖配置持久化
 */

import { create } from "zustand";
import {
  fetchInitialState,
  invokeCloseAllConnections,
  invokeOpenTunInV2rayn,
  invokeOpenV2rayn,
  invokeReconnectV2rayn,
  invokeRefreshSubscriptions,
  invokeSwitchMode,
  invokeToggleSystemProxy,
  isTauriRuntime,
  persistAppSettings,
  subscribeRuntimeStatus,
  subscribeSettingsUpdated,
} from "@/services/tauriBridge";
import type {
  ActiveFormFactor,
  AppSettings,
  DockEdge,
  ProxyMode,
  RuntimeStatus,
} from "@/types";

/** 默认用户配置（首次启动默认灵动岛横向态 + 浅色毛玻璃） */
export const DEFAULT_SETTINGS: AppSettings = {
  layoutPreference: "pill",
  expandTrigger: "hover",
  theme: "light",
  uiScale: "normal",
  glassOpacity: 0.91,
  alwaysOnTop: true,
  autoStart: false,
  dockEdge: "top",
  posX: null,
  posY: null,
  pillTopOffset: 32,
  subRefreshIntervalMins: 0,
  customV2raynDir: "",
  customControllerUrl: "",
  customSecret: "",
};

/** 仅在纯浏览器预览非 Tauri 环境时使用的演示数据 */
const MOCK_BROWSER_STATUS: RuntimeStatus = {
  connected: true,
  clashApiConnected: true,
  speedAvailable: true,
  channel: "clash-api",
  endpointLabel: "http://127.0.0.1:10814",
  coreLabel: "双核 (Xray + sing-box)",
  localPort: 10808,
  v2raynDirFound: true,
  v2raynDirLabel: "D:\\Software\\V2RayN",
  mode: "rule",
  systemProxy: false,
  tunEnabled: true,
  upSpeed: 14_200,
  downSpeed: 4_850_000,
  activeConnections: 64,
  proxyConnections: 48,
  directConnections: 16,
  activeNode: {
    indexId: "mock-node-1",
    remarks: "Tokyo Reality · 自建主力",
    protocol: "VLESS",
    delayMs: 128,
    subId: null,
    subName: null,
  },
  activeRoutingName: "全局+指定直连",
  subscription: null,
  subscriptions: [],
  hasRemoteSubscriptions: false,
  systemProxySync: "direct",
  showFormHotkeyBound: false,
  syncedHotkeysCount: 0,
  isMock: true,
};

/** Tauri 桌面端启动瞬间的真实初始占位态（几毫秒内会被 Rust 真实快照覆盖） */
const INITIAL_DESKTOP_STATUS: RuntimeStatus = {
  connected: false,
  clashApiConnected: false,
  speedAvailable: false,
  channel: "disconnected",
  endpointLabel: "正在探测 v2rayN...",
  coreLabel: "未运行",
  localPort: 10808,
  v2raynDirFound: false,
  v2raynDirLabel: "",
  mode: "rule",
  systemProxy: false,
  tunEnabled: false,
  upSpeed: 0,
  downSpeed: 0,
  activeConnections: 0,
  proxyConnections: 0,
  directConnections: 0,
  activeNode: null,
  activeRoutingName: null,
  subscription: null,
  subscriptions: [],
  hasRemoteSubscriptions: false,
  systemProxySync: "direct",
  showFormHotkeyBound: false,
  syncedHotkeysCount: 0,
  isMock: false,
};

interface AppStore {
  status: RuntimeStatus;
  settings: AppSettings;
  expanded: boolean;
  settingsOpen: boolean;
  multiSubOpen: boolean;
  toastMessage: string | null;
  busyAction: string | null;
  refreshingSubKey: string | null;

  getActiveFormFactor: () => ActiveFormFactor;
  bootstrap: () => Promise<() => void>;

  setExpanded: (expanded: boolean) => void;
  setSettingsOpen: (open: boolean) => void;
  setMultiSubOpen: (open: boolean) => void;
  showToast: (message: string, durationMs?: number) => void;
  setRuntimeStatus: (patch: Partial<RuntimeStatus>) => void;
  updateSettings: (patch: Partial<AppSettings>) => void;
  setDockEdge: (edge: DockEdge, posX?: number, posY?: number) => void;

  switchMode: (mode: ProxyMode) => Promise<void>;
  toggleSystemProxy: () => Promise<void>;
  openTunInV2rayn: () => Promise<void>;
  closeAllConnections: () => Promise<void>;
  reconnect: () => Promise<void>;
  refreshSubscriptions: (uid?: string) => Promise<void>;
  openV2rayn: () => Promise<void>;
}

let toastTimer: number | null = null;
let saveDebounceTimer: number | null = null;

export const useAppStore = create<AppStore>((set, get) => ({
  status: isTauriRuntime() ? INITIAL_DESKTOP_STATUS : MOCK_BROWSER_STATUS,
  settings: DEFAULT_SETTINGS,
  expanded: false,
  settingsOpen: false,
  multiSubOpen: false,
  toastMessage: null,
  busyAction: null,
  refreshingSubKey: null,

  getActiveFormFactor: () => {
    const { layoutPreference } = get().settings;
    return layoutPreference === "side" ? "side" : "pill";
  },

  bootstrap: async () => {
    if (!isTauriRuntime()) {
      return () => {};
    }

    try {
      const init = await fetchInitialState();
      if (init) {
        set({
          settings: { ...DEFAULT_SETTINGS, ...init.settings },
          status: { ...init.status, isMock: false },
        });
      }
    } catch (err) {
      get().showToast(`初始化读取状态失败：${String(err)}`);
    }

    const unlistenStatus = await subscribeRuntimeStatus((nextStatus) => {
      // 乐观保护期：保留正在切换字段的乐观值防止滑块/开关回弹
      set((state) => {
        const merged: RuntimeStatus = { ...nextStatus, isMock: false };
        if (state.busyAction === "mode") {
          merged.mode = state.status.mode;
        } else if (state.busyAction === "system-proxy") {
          merged.systemProxy = state.status.systemProxy;
        }
        return { status: merged };
      });
    });

    const unlistenSettings = await subscribeSettingsUpdated((nextSettings) => {
      set({ settings: { ...DEFAULT_SETTINGS, ...nextSettings } });
    });

    return () => {
      unlistenStatus();
      unlistenSettings();
    };
  },

  setExpanded: (expanded) =>
    set((state) => ({
      expanded,
      settingsOpen: expanded ? state.settingsOpen : false,
      multiSubOpen: expanded ? state.multiSubOpen : false,
    })),

  setSettingsOpen: (open) =>
    set({
      settingsOpen: open,
      multiSubOpen: false,
      expanded: open ? true : get().expanded,
    }),

  setMultiSubOpen: (open) => set({ multiSubOpen: open }),

  showToast: (message, durationMs = 3200) => {
    if (toastTimer !== null) {
      window.clearTimeout(toastTimer);
    }
    set({ toastMessage: message });
    toastTimer = window.setTimeout(() => {
      set({ toastMessage: null });
      toastTimer = null;
    }, durationMs);
  },

  setRuntimeStatus: (patch) =>
    set((state) => ({
      status: { ...state.status, ...patch },
    })),

  updateSettings: (patch) => {
    const merged: AppSettings = { ...get().settings, ...patch };
    set({ settings: merged });

    if (!isTauriRuntime()) return;
    if (saveDebounceTimer !== null) {
      window.clearTimeout(saveDebounceTimer);
    }
    // 220ms 轻防抖写盘，避免拖动玻璃浓度或顶距偏移滑块时频繁落盘
    saveDebounceTimer = window.setTimeout(() => {
      void persistAppSettings(useAppStore.getState().settings).catch((err) => {
        get().showToast(`保存设置失败：${String(err)}`);
      });
    }, 220);
  },

  setDockEdge: (edge, posX, posY) =>
    set((state) => ({
      settings: {
        ...state.settings,
        dockEdge: edge,
        posX: posX ?? state.settings.posX,
        posY: posY ?? state.settings.posY,
      },
    })),

  switchMode: async (mode) => {
    const curStatus = get().status;
    if (!curStatus.clashApiConnected) {
      get().showToast(
        curStatus.channel === "xray-tun"
          ? "Xray 原生 TUN 不支持热切模式；在 v2rayN「Tun 模式设置」开启「旧版 TUN 保护」后支持秒切"
          : "需在 v2rayN 开启 TUN 模式后支持秒切分流模式",
        3800,
      );
      return;
    }
    if (!isTauriRuntime()) {
      set((state) => ({ status: { ...state.status, mode } }));
      return;
    }

    const prevMode = get().status.mode;
    set((state) => ({
      status: { ...state.status, mode },
      busyAction: "mode",
    }));
    try {
      const res = await invokeSwitchMode(mode);
      if (res) {
        set({ status: { ...res.status, isMock: false } });
        if (!res.ok) {
          set((state) => ({ status: { ...state.status, mode: prevMode } }));
        }
        if (res.notice) {
          get().showToast(res.notice);
        }
      }
    } catch (err) {
      set((state) => ({ status: { ...state.status, mode: prevMode } }));
      get().showToast(`切换模式失败：${String(err)}`);
    } finally {
      set({ busyAction: null });
    }
  },

  toggleSystemProxy: async () => {
    if (!isTauriRuntime()) {
      set((state) => ({
        status: { ...state.status, systemProxy: !state.status.systemProxy },
      }));
      return;
    }
    const nextProxy = !get().status.systemProxy;
    set((state) => ({
      status: { ...state.status, systemProxy: nextProxy },
      busyAction: "system-proxy",
    }));
    try {
      const res = await invokeToggleSystemProxy();
      if (res) {
        set({ status: { ...res.status, isMock: false } });
        if (res.notice) {
          get().showToast(res.notice, 4200);
        }
      }
    } catch (err) {
      get().showToast(`系统代理切换异常：${String(err)}`);
    } finally {
      set({ busyAction: null });
    }
  },

  openTunInV2rayn: async () => {
    if (!isTauriRuntime()) {
      get().showToast("请在 v2rayN 主窗口左下角切换 TUN 模式", 3200);
      return;
    }
    set({ busyAction: "tun" });
    try {
      const res = await invokeOpenTunInV2rayn();
      if (res?.notice) {
        get().showToast(res.notice, 3600);
      }
    } catch (err) {
      get().showToast(`唤起 v2rayN 失败：${String(err)}`, 3600);
    } finally {
      set({ busyAction: null });
    }
  },

  closeAllConnections: async () => {
    if (!get().status.clashApiConnected) {
      get().showToast("需在 v2rayN 开启 TUN 模式后才能清理连接", 2600);
      return;
    }
    if (!isTauriRuntime()) {
      set((state) => ({
        status: {
          ...state.status,
          activeConnections: 0,
          proxyConnections: 0,
          directConnections: 0,
        },
      }));
      get().showToast("已清理活跃连接", 2000);
      return;
    }
    set({ busyAction: "connections" });
    try {
      const res = await invokeCloseAllConnections();
      if (res) {
        set({ status: { ...res.status, isMock: false } });
        if (res.notice) {
          get().showToast(res.notice, 2200);
        }
      }
    } catch (err) {
      get().showToast(`清理连接失败：${String(err)}`);
    } finally {
      set({ busyAction: null });
    }
  },

  reconnect: async () => {
    if (!isTauriRuntime()) {
      get().showToast("当前为浏览器预览模式");
      return;
    }
    get().showToast("正在重新探测 v2rayN...", 1800);
    try {
      const next = await invokeReconnectV2rayn();
      if (next) {
        set({ status: { ...next, isMock: false } });
        get().showToast(
          next.clashApiConnected
            ? "双核已连接（sing-box TUN 在线）"
            : next.channel === "xray-tun"
              ? "Xray 原生 TUN 已在线"
              : next.connected
                ? "主核已在线（TUN 未开启）"
                : "未检测到运行中的 v2rayN",
        );
      }
    } catch (err) {
      get().showToast(`重新探测失败：${String(err)}`);
    }
  },

  refreshSubscriptions: async (uid) => {
    const key = uid ?? "all";
    if (get().refreshingSubKey !== null) return;
    if (!isTauriRuntime()) {
      get().showToast("浏览器预览模式无法在线拉取订阅余量");
      return;
    }
    set({ refreshingSubKey: key });
    try {
      const res = await invokeRefreshSubscriptions(uid);
      if (res) {
        set({ status: { ...res.status, isMock: false } });
        if (res.notice) {
          get().showToast(res.notice, 2600);
        }
      }
    } catch (err) {
      get().showToast(`刷新订阅余量失败：${String(err)}`, 3600);
    } finally {
      set({ refreshingSubKey: null });
    }
  },

  openV2rayn: async () => {
    if (!isTauriRuntime()) {
      get().showToast("浏览器预览模式无法呼出桌面窗口");
      return;
    }
    try {
      const msg = await invokeOpenV2rayn();
      if (msg) get().showToast(msg, 1800);
    } catch (err) {
      get().showToast(String(err), 3800);
    }
  },
}));
