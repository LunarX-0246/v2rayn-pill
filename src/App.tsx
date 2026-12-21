/**
 * v2rayn-pill 应用根容器
 * 完整继承 clash-pill「零闪烁固定 680×568 透明画布」+「单外壳一体形变 MorphShell」架构：
 * 1. 全程仅渲染唯一一个连续的 .glass-surface 外壳，顶边 100% 钉死在 y = 0；
 * 2. 原子 Zustand 选择器刻意不订阅 upSpeed / downSpeed，杜绝每秒网速推送干扰形变动画；
 * 3. anchorSide 唯一真相源同步外壳、内容层、hit_rect（乘以 scaleFactor）与底部独立 Toast。
 */

import { useCallback, useEffect, useRef } from "react";
import { AnimatePresence, motion } from "framer-motion";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  getPillCollapsedWidth,
  PillCollapsedContent,
  PillExpandedContent,
} from "@/components/PillView";
import { SettingsPanel } from "@/components/SettingsPanel";
import {
  SIDE_COLLAPSED_HEIGHT,
  SIDE_COLLAPSED_RADIUS,
  SIDE_COLLAPSED_WIDTH,
  SideCollapsedContent,
  SideExpandedContent,
} from "@/components/SideView";
import {
  invokeDockWindowForMode,
  invokeFinishWindowDrag,
  invokeUpdateHitRect,
  isTauriRuntime,
  subscribeCursorHover,
  subscribeOutsideClick,
} from "@/services/tauriBridge";
import { useAppStore } from "@/stores/useAppStore";
import { MODE_META, UI_SCALE_FACTOR } from "@/types";
import { computeSubscriptionMetrics } from "@/utils/format";

/** 固定透明画布宽度与内边距（与 Rust window_dock.rs CANVAS_W / CANVAS_H 严格对齐） */
const CANVAS_W = 680;
const CANVAS_PAD = 10;

/** 悬停触发防误触延迟（毫秒） */
const HOVER_OPEN_DELAY_MS = 130;
/** 鼠标移出后延迟收起时间（毫秒） */
const HOVER_CLOSE_DELAY_MS = 280;
/** 区分拖拽与点击的像素移动阈值 */
const DRAG_THRESHOLD_PX = 4;

/** 单外壳丝滑形变曲线（快起柔收，无多余回弹晃动） */
const SHELL_TRANSITION = {
  duration: 0.24,
  ease: [0.22, 1, 0.36, 1] as const,
};

export function App() {
  // 原子选择器：严禁订阅 upSpeed / downSpeed，彻底杜绝每秒网速推送干扰形变动画
  const connected = useAppStore((s) => s.status.connected);
  const clashApiConnected = useAppStore((s) => s.status.clashApiConnected);
  const mode = useAppStore((s) => s.status.mode);
  const systemProxy = useAppStore((s) => s.status.systemProxy);
  const tunEnabled = useAppStore((s) => s.status.tunEnabled);
  const subscription = useAppStore((s) => s.status.subscription);
  const subscriptionsCount = useAppStore((s) => s.status.subscriptions.length);
  const activeNode = useAppStore((s) => s.status.activeNode);
  const activeRoutingName = useAppStore((s) => s.status.activeRoutingName);
  const isMock = useAppStore((s) => s.status.isMock);
  const statusForSettings = useAppStore((s) =>
    s.settingsOpen ? s.status : null,
  );

  const settings = useAppStore((s) => s.settings);
  const expanded = useAppStore((s) => s.expanded);
  const settingsOpen = useAppStore((s) => s.settingsOpen);
  const multiSubOpen = useAppStore((s) => s.multiSubOpen);
  const toastMessage = useAppStore((s) => s.toastMessage);
  const busyAction = useAppStore((s) => s.busyAction);

  const bootstrap = useAppStore((s) => s.bootstrap);
  const setExpanded = useAppStore((s) => s.setExpanded);
  const setSettingsOpen = useAppStore((s) => s.setSettingsOpen);
  const updateSettings = useAppStore((s) => s.updateSettings);
  const setDockEdge = useAppStore((s) => s.setDockEdge);
  const setRuntimeStatus = useAppStore((s) => s.setRuntimeStatus);
  const switchMode = useAppStore((s) => s.switchMode);
  const toggleSystemProxy = useAppStore((s) => s.toggleSystemProxy);
  const openTunInV2rayn = useAppStore((s) => s.openTunInV2rayn);
  const closeAllConnections = useAppStore((s) => s.closeAllConnections);
  const reconnect = useAppStore((s) => s.reconnect);
  const openV2rayn = useAppStore((s) => s.openV2rayn);
  const getActiveFormFactor = useAppStore((s) => s.getActiveFormFactor);

  const formFactor = getActiveFormFactor();
  const hasSubscription = Boolean(computeSubscriptionMetrics(subscription));
  const hasCompactStatusChip =
    !hasSubscription &&
    connected &&
    Boolean(activeNode?.delayMs !== null || activeNode?.protocol);
  const hasSideInfoCard = Boolean(
    hasSubscription || connected || activeNode || activeRoutingName,
  );

  const openTimerRef = useRef<number | null>(null);
  const closeTimerRef = useRef<number | null>(null);
  const prevFormFactorRef = useRef<string | null>(null);
  const draggedRecentlyRef = useRef(false);

  const clearHoverTimers = useCallback(() => {
    if (openTimerRef.current !== null) {
      window.clearTimeout(openTimerRef.current);
      openTimerRef.current = null;
    }
    if (closeTimerRef.current !== null) {
      window.clearTimeout(closeTimerRef.current);
      closeTimerRef.current = null;
    }
  }, []);

  // 启动时初始化 Rust 状态快照与事件订阅（带 disposed 标记防 StrictMode/HMR 竞态）
  useEffect(() => {
    let disposed = false;
    let cleanup: (() => void) | undefined;
    void bootstrap().then((fn) => {
      if (disposed) {
        fn();
      } else {
        cleanup = fn;
      }
    });
    return () => {
      disposed = true;
      cleanup?.();
    };
  }, [bootstrap]);

  // 形态切换时自动归位：切灵动岛锁定顶部正中，切侧边卡停靠右侧偏上便于拖拽
  useEffect(() => {
    if (!isTauriRuntime()) return;
    if (prevFormFactorRef.current === null) {
      prevFormFactorRef.current = formFactor;
      return;
    }
    if (prevFormFactorRef.current === formFactor) return;
    prevFormFactorRef.current = formFactor;

    void invokeDockWindowForMode(formFactor).then((snap) => {
      if (snap) {
        setDockEdge(snap.dockEdge, snap.posX, snap.posY);
      }
    });
  }, [formFactor, setDockEdge]);

  // 当前 WebView2 矢量缩放倍率（紧凑 0.92 / 舒适 1.0 / 偏大 1.12）
  const scaleFactor = UI_SCALE_FACTOR[settings.uiScale] ?? 1;

  // 计算唯一毛玻璃外壳在当前状态下的精确目标宽高与圆角
  const shellW = settingsOpen
    ? 372
    : formFactor === "pill"
      ? expanded
        ? 576
        : getPillCollapsedWidth(
            systemProxy,
            tunEnabled,
            hasSubscription,
            hasCompactStatusChip,
          )
      : expanded
        ? 336
        : SIDE_COLLAPSED_WIDTH;

  const pillMultiExtra =
    multiSubOpen && subscriptionsCount >= 2
      ? Math.min(subscriptionsCount, 4) * 56 + 52
      : 0;
  const sideMultiExtra =
    multiSubOpen && subscriptionsCount >= 2
      ? Math.min(subscriptionsCount, 2) * 56 + 54
      : 0;

  const shellH = settingsOpen
    ? 456
    : formFactor === "pill"
      ? expanded
        ? 134 + pillMultiExtra
        : 42
      : expanded
        ? (hasSideInfoCard ? 296 : 192) + sideMultiExtra
        : SIDE_COLLAPSED_HEIGHT;

  const shellRadius =
    settingsOpen || expanded
      ? 22
      : formFactor === "pill"
        ? 21
        : SIDE_COLLAPSED_RADIUS;

  // 统一边角锚点（唯一真相源，确保外壳、内部内容层、命中矩形与轻提示 100% 同步）
  const anchorSide: "left" | "right" | "center" =
    formFactor === "pill"
      ? "center"
      : settings.dockEdge === "left"
        ? "left"
        : "right";

  // 上报外壳精确窗口逻辑矩形给 Rust Win32 无锁穿透守护（必须乘以 scaleFactor）
  useEffect(() => {
    if (!isTauriRuntime()) return;

    const pad = CANVAS_PAD * scaleFactor;
    const hitW = shellW * scaleFactor;
    const hitH = shellH * scaleFactor;
    let x: number;
    if (anchorSide === "center") {
      x = (CANVAS_W - hitW) / 2;
    } else if (anchorSide === "right") {
      x = CANVAS_W - pad - hitW;
    } else {
      x = pad;
    }

    void invokeUpdateHitRect(x, pad, hitW, hitH);
  }, [shellW, shellH, scaleFactor, anchorSide]);

  // 同步深/浅色主题（仅手动切换，默认浅色，不读取系统偏好）
  useEffect(() => {
    document.documentElement.dataset.theme =
      settings.theme === "dark" ? "dark" : "light";
  }, [settings.theme]);

  // 同步毛玻璃不透明度与模式环境溢光
  useEffect(() => {
    const root = document.documentElement;
    const effectiveMode = clashApiConnected ? mode : "rule";
    const meta = MODE_META[effectiveMode];
    root.style.setProperty("--glass-opacity", String(settings.glassOpacity));
    root.style.setProperty("--accent-color", meta.color);
    const ambientGlow =
      effectiveMode === "rule"
        ? "rgba(56, 176, 255, 0.18)"
        : effectiveMode === "global"
          ? "rgba(245, 158, 11, 0.24)"
          : "rgba(148, 163, 184, 0.15)";
    root.style.setProperty("--accent-glow", ambientGlow);
  }, [settings.glassOpacity, mode, clashApiConnected]);

  // 仅在纯浏览器预览模式下模拟柔和网速跳动
  useEffect(() => {
    if (!isMock) return;
    const timer = window.setInterval(() => {
      const up = 8_000 + Math.round(Math.random() * 14_000);
      const down = 2_400_000 + Math.round(Math.random() * 3_800_000);
      setRuntimeStatus({ upSpeed: up, downSpeed: down });
    }, 1400);
    return () => window.clearInterval(timer);
  }, [isMock, setRuntimeStatus]);

  // 窗口失焦自动收起（设置页打开时不误关）
  useEffect(() => {
    const onBlur = () => {
      clearHoverTimers();
      if (!settingsOpen) {
        setExpanded(false);
      }
    };
    window.addEventListener("blur", onBlur);
    return () => window.removeEventListener("blur", onBlur);
  }, [clearHoverTimers, setExpanded, settingsOpen]);

  const handleHoverEnter = useCallback(() => {
    clearHoverTimers();

    const cur = useAppStore.getState();
    if (cur.settings.expandTrigger === "hover" && !cur.expanded) {
      openTimerRef.current = window.setTimeout(() => {
        setExpanded(true);
      }, HOVER_OPEN_DELAY_MS);
    }
  }, [clearHoverTimers, setExpanded]);

  const handleHoverLeave = useCallback(() => {
    clearHoverTimers();
    const cur = useAppStore.getState();
    if (
      cur.settings.expandTrigger === "hover" &&
      cur.expanded &&
      !cur.settingsOpen
    ) {
      closeTimerRef.current = window.setTimeout(() => {
        setExpanded(false);
      }, HOVER_CLOSE_DELAY_MS);
    }
  }, [clearHoverTimers, setExpanded]);

  // 桌面端由 Rust Win32 无锁光标守护驱动悬停进出与外部点击收起
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let disposed = false;
    let unlistenHover: (() => void) | undefined;
    let unlistenOutside: (() => void) | undefined;

    void subscribeCursorHover((inside) => {
      if (inside) {
        handleHoverEnter();
      } else {
        handleHoverLeave();
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenHover = fn;
      }
    });

    // 打开设置页后鼠标移出不误关，仅在外部真实按下鼠标或按 Esc 才收起
    void subscribeOutsideClick(() => {
      const cur = useAppStore.getState();
      if (cur.settingsOpen || cur.expanded) {
        clearHoverTimers();
        setSettingsOpen(false);
        setExpanded(false);
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenOutside = fn;
      }
    });

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && useAppStore.getState().settingsOpen) {
        setSettingsOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);

    return () => {
      disposed = true;
      unlistenHover?.();
      unlistenOutside?.();
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [
    clearHoverTimers,
    handleHoverEnter,
    handleHoverLeave,
    setExpanded,
    setSettingsOpen,
  ]);

  // 仅侧边卡片模式允许自由拖拽，灵动岛模式锁定顶部居中防误触
  const canDrag = formFactor === "side";

  const handleHeaderMouseDown = useCallback(
    (e: React.MouseEvent) => {
      if (!canDrag || e.button !== 0) return;
      draggedRecentlyRef.current = false;
      const startX = e.screenX;
      const startY = e.screenY;

      const onMove = (moveEvent: MouseEvent) => {
        const dx = Math.abs(moveEvent.screenX - startX);
        const dy = Math.abs(moveEvent.screenY - startY);
        if (dx > DRAG_THRESHOLD_PX || dy > DRAG_THRESHOLD_PX) {
          draggedRecentlyRef.current = true;
          clearHoverTimers();
          cleanup();
          if (isTauriRuntime()) {
            void getCurrentWindow()
              .startDragging()
              .then(async () => {
                const snap = await invokeFinishWindowDrag();
                if (snap) {
                  setDockEdge(snap.dockEdge, snap.posX, snap.posY);
                }
              });
          }
        }
      };

      const cleanup = () => {
        window.removeEventListener("mousemove", onMove);
        window.removeEventListener("mouseup", cleanup);
      };

      window.addEventListener("mousemove", onMove);
      window.addEventListener("mouseup", cleanup);
    },
    [canDrag, clearHoverTimers, setDockEdge],
  );

  const handleCollapsedClick = useCallback(() => {
    if (draggedRecentlyRef.current) {
      draggedRecentlyRef.current = false;
      return;
    }
    clearHoverTimers();
    setExpanded(true);
  }, [clearHoverTimers, setExpanded]);

  const shellAlignClass =
    anchorSide === "right"
      ? "justify-end"
      : anchorSide === "left"
        ? "justify-start"
        : "justify-center";

  const innerAnchorClass =
    anchorSide === "right"
      ? "right-0"
      : anchorSide === "left"
        ? "left-0"
        : "inset-x-0 mx-auto w-max";

  const transformOrigin =
    anchorSide === "right"
      ? "top right"
      : anchorSide === "left"
        ? "top left"
        : "top center";

  const toastAlignClass =
    anchorSide === "right"
      ? "right-[10px]"
      : anchorSide === "left"
        ? "left-[10px]"
        : "inset-x-0 mx-auto";

  const isExpandedLayer = settingsOpen || expanded;
  const layerEnterOffsetX =
    isExpandedLayer && anchorSide === "right"
      ? 10
      : isExpandedLayer && anchorSide === "left"
        ? -10
        : 0;

  const activeLayerKey = settingsOpen
    ? "settings"
    : `${formFactor}-${expanded ? "expanded" : "collapsed"}`;

  return (
    <div
      className={`relative flex h-full w-full items-start p-[10px] ${shellAlignClass}`}
      onContextMenu={(e) => {
        e.preventDefault();
        setSettingsOpen(!settingsOpen);
      }}
      onMouseEnter={!isTauriRuntime() ? handleHoverEnter : undefined}
      onMouseLeave={!isTauriRuntime() ? handleHoverLeave : undefined}
    >
      {/* 唯一连续毛玻璃外壳 MorphShell */}
      <motion.div
        initial={false}
        animate={{
          width: shellW,
          height: shellH,
          borderRadius: shellRadius,
        }}
        transition={SHELL_TRANSITION}
        style={{ transformOrigin }}
        onMouseEnter={handleHoverEnter}
        className="glass-surface gpu-morph relative overflow-hidden"
      >
        <AnimatePresence initial={false}>
          <motion.div
            key={activeLayerKey}
            initial={{
              opacity: 0,
              scale: isExpandedLayer ? 0.95 : 1,
              x: layerEnterOffsetX,
              y: isExpandedLayer ? -4 : 0,
            }}
            animate={{ opacity: 1, scale: 1, x: 0, y: 0 }}
            exit={{
              opacity: 0,
              scale: isExpandedLayer ? 0.96 : 1,
              x: layerEnterOffsetX,
              pointerEvents: "none",
            }}
            transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}
            style={{ transformOrigin }}
            className={`absolute top-0 ${innerAnchorClass}`}
          >
            {settingsOpen && statusForSettings ? (
              <SettingsPanel
                settings={settings}
                status={statusForSettings}
                draggable={canDrag}
                onUpdate={updateSettings}
                onBack={() => setSettingsOpen(false)}
                onReconnect={() => void reconnect()}
                onOpenV2rayn={() => void openV2rayn()}
                onHeaderMouseDown={handleHeaderMouseDown}
              />
            ) : formFactor === "pill" ? (
              expanded ? (
                <PillExpandedContent
                  busyAction={busyAction}
                  onModeChange={(next) => void switchMode(next)}
                  onToggleSystemProxy={() => void toggleSystemProxy()}
                  onOpenTun={() => void openTunInV2rayn()}
                  onClearConnections={() => void closeAllConnections()}
                  onOpenV2rayn={() => void openV2rayn()}
                  onOpenSettings={() => setSettingsOpen(true)}
                />
              ) : (
                <div style={{ width: shellW }}>
                  <PillCollapsedContent
                    onCollapsedClick={handleCollapsedClick}
                  />
                </div>
              )
            ) : expanded ? (
              <SideExpandedContent
                busyAction={busyAction}
                onHeaderMouseDown={handleHeaderMouseDown}
                onModeChange={(next) => void switchMode(next)}
                onToggleSystemProxy={() => void toggleSystemProxy()}
                onOpenTun={() => void openTunInV2rayn()}
                onClearConnections={() => void closeAllConnections()}
                onOpenV2rayn={() => void openV2rayn()}
                onOpenSettings={() => setSettingsOpen(true)}
              />
            ) : (
              <SideCollapsedContent
                onHeaderMouseDown={handleHeaderMouseDown}
                onCollapsedClick={handleCollapsedClick}
              />
            )}
          </motion.div>
        </AnimatePresence>
      </motion.div>

      {/* 底部轻提示条（独立绝对定位，绝不挤压主外壳） */}
      <AnimatePresence>
        {toastMessage && (
          <motion.div
            initial={{ opacity: 0, y: -4, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -4, scale: 0.96 }}
            transition={{ duration: 0.16 }}
            style={{ position: "absolute", top: shellH + 16 }}
            className={`glass-surface gpu-morph pointer-events-none w-max rounded-full px-2.5 py-1 text-center text-[13.5px] font-semibold ${
              formFactor === "side" ? "max-w-[260px]" : "max-w-[360px]"
            } ${toastAlignClass}`}
          >
            {toastMessage}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}

export default App;
