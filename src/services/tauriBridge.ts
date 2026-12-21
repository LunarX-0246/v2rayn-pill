/**
 * 前端与 Rust 后端之间的 Tauri IPC 桥接封装
 * 自动兼容纯浏览器预览（非 Tauri 环境安全降级，不抛异常）
 */

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppSettings, DockEdge, ProxyMode, RuntimeStatus } from "@/types";

export interface InitialPayload {
  settings: AppSettings;
  status: RuntimeStatus;
}

export interface ActionFeedback {
  ok: boolean;
  notice: string | null;
  status: RuntimeStatus;
}

export interface DockSnapResult {
  dockEdge: DockEdge;
  posX: number;
  posY: number;
}

/** 判断当前是否运行在 Tauri 桌面运行时中 */
export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function fetchInitialState(): Promise<InitialPayload | null> {
  if (!isTauriRuntime()) return null;
  return invoke<InitialPayload>("get_initial_state");
}

export async function persistAppSettings(
  next: AppSettings,
): Promise<AppSettings | null> {
  if (!isTauriRuntime()) return null;
  return invoke<AppSettings>("save_app_settings", { next });
}

export async function invokeSwitchMode(
  mode: ProxyMode,
): Promise<ActionFeedback | null> {
  if (!isTauriRuntime()) return null;
  return invoke<ActionFeedback>("switch_proxy_mode", { mode });
}

export async function invokeToggleSystemProxy(): Promise<ActionFeedback | null> {
  if (!isTauriRuntime()) return null;
  return invoke<ActionFeedback>("toggle_system_proxy");
}

export async function invokeOpenTunInV2rayn(): Promise<ActionFeedback | null> {
  if (!isTauriRuntime()) return null;
  return invoke<ActionFeedback>("open_tun_in_v2rayn");
}

export async function invokeCloseAllConnections(): Promise<ActionFeedback | null> {
  if (!isTauriRuntime()) return null;
  return invoke<ActionFeedback>("close_all_connections");
}

export async function invokeUpdateHitRect(
  x: number,
  y: number,
  width: number,
  height: number,
): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke("update_hit_rect", { x, y, width, height });
}

export async function invokeDockWindowForMode(
  targetMode: "pill" | "side",
): Promise<DockSnapResult | null> {
  if (!isTauriRuntime()) return null;
  return invoke<DockSnapResult>("dock_window_for_mode", { targetMode });
}

export async function invokeFinishWindowDrag(): Promise<DockSnapResult | null> {
  if (!isTauriRuntime()) return null;
  return invoke<DockSnapResult>("finish_window_drag");
}

export async function invokeReconnectV2rayn(): Promise<RuntimeStatus | null> {
  if (!isTauriRuntime()) return null;
  return invoke<RuntimeStatus>("reconnect_v2rayn");
}

export async function invokeRefreshSubscriptions(
  uid?: string,
): Promise<ActionFeedback | null> {
  if (!isTauriRuntime()) return null;
  return invoke<ActionFeedback>("refresh_subscriptions", {
    uid: uid ?? null,
  });
}

export async function invokeOpenV2rayn(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  return invoke<string>("open_v2rayn");
}

/** 订阅 Rust 端广播的实时运行态快照 */
export async function subscribeRuntimeStatus(
  handler: (status: RuntimeStatus) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<RuntimeStatus>("runtime-status", (event) => {
    handler(event.payload);
  });
}

/** 订阅托盘菜单等后端触发的配置更新事件 */
export async function subscribeSettingsUpdated(
  handler: (settings: AppSettings) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<AppSettings>("settings-updated", (event) => {
    handler(event.payload);
  });
}

/** 订阅后端 Win32 像素级光标命中状态变化 */
export async function subscribeCursorHover(
  handler: (inside: boolean) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen<boolean>("cursor-hover", (event) => {
    handler(event.payload);
  });
}

/** 订阅在卡片外部任意处按下鼠标的事件 */
export async function subscribeOutsideClick(
  handler: () => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen("outside-click", () => {
    handler();
  });
}
