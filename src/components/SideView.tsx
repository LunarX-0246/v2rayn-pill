/**
 * 侧边卡片态内容层（Side 模式，嵌套于 App 的统一单外壳 MorphShell 内部）
 * - SideCollapsedContent：严格固定 162×54px 的双行紧凑微卡片（上行状态灯+模式+代理/TUN徽章，下行双列等宽网速）
 * - SideExpandedContent：固定 336px 宽度的竖向四段式磨砂控制卡片
 */

import { ExternalLink, Settings } from "lucide-react";
import { BrandMark, SpeedArrow, StatusDot } from "@/components/BrandMark";
import { GlassToggle, TunStatusTile } from "@/components/GlassToggle";
import { ModeSegmented } from "@/components/ModeSegmented";
import { NodeRoutingCard } from "@/components/NodeRoutingCard";
import {
  MultiSubscriptionDrawer,
  SubscriptionCard,
} from "@/components/SubscriptionCard";
import { useAppStore } from "@/stores/useAppStore";
import { MODE_META, type ProxyMode } from "@/types";
import {
  computeSubscriptionMetrics,
  formatCompactSpeed,
  formatFullSpeed,
} from "@/utils/format";

/** 侧边微卡片收起态固定尺寸常量（与 clash-pill 严格一致） */
export const SIDE_COLLAPSED_WIDTH = 162;
export const SIDE_COLLAPSED_HEIGHT = 54;
export const SIDE_COLLAPSED_RADIUS = 15;

/** 独立订阅实时网速的微卡片下行区域（0px 抖动） */
function SideCompactSpeed() {
  const upSpeed = useAppStore((s) => s.status.upSpeed);
  const downSpeed = useAppStore((s) => s.status.downSpeed);
  const speedAvailable = useAppStore((s) => s.status.speedAvailable);

  return (
    <div
      className="flex items-center justify-center gap-2 text-[14.5px] leading-none font-semibold tabular-nums"
      style={{
        color: speedAvailable ? "var(--text-primary)" : "var(--text-muted)",
      }}
    >
      <span className="inline-flex w-[66px] items-center gap-0.5 whitespace-nowrap">
        <SpeedArrow direction="up" size={12.5} />
        <span>{speedAvailable ? formatCompactSpeed(upSpeed) : "--"}</span>
      </span>
      <span className="inline-flex w-[66px] items-center justify-end gap-0.5 whitespace-nowrap">
        <SpeedArrow direction="down" size={12.5} />
        <span>{speedAvailable ? formatCompactSpeed(downSpeed) : "--"}</span>
      </span>
    </div>
  );
}

function SideFullSpeed() {
  const upSpeed = useAppStore((s) => s.status.upSpeed);
  const downSpeed = useAppStore((s) => s.status.downSpeed);
  const speedAvailable = useAppStore((s) => s.status.speedAvailable);

  return (
    <div
      className="flex items-center gap-1 text-[14px] font-semibold tabular-nums"
      style={{
        color: speedAvailable ? "var(--text-primary)" : "var(--text-muted)",
      }}
    >
      <span className="inline-flex w-[78px] items-center gap-0.5 whitespace-nowrap">
        <SpeedArrow direction="up" size={12.5} />
        <span>{speedAvailable ? formatFullSpeed(upSpeed) : "--"}</span>
      </span>
      <span className="inline-flex w-[78px] items-center gap-0.5 whitespace-nowrap">
        <SpeedArrow direction="down" size={12.5} />
        <span>{speedAvailable ? formatFullSpeed(downSpeed) : "--"}</span>
      </span>
    </div>
  );
}

interface SideCollapsedContentProps {
  onHeaderMouseDown: (e: React.MouseEvent) => void;
  onCollapsedClick: () => void;
}

export function SideCollapsedContent({
  onHeaderMouseDown,
  onCollapsedClick,
}: SideCollapsedContentProps) {
  const connected = useAppStore((s) => s.status.connected);
  const clashApiConnected = useAppStore((s) => s.status.clashApiConnected);
  const mode = useAppStore((s) => s.status.mode);
  const systemProxy = useAppStore((s) => s.status.systemProxy);
  const tunEnabled = useAppStore((s) => s.status.tunEnabled);

  const modeMeta = MODE_META[mode];
  const hasAnyBadge = systemProxy || tunEnabled;
  const statusLabel = !connected
    ? "离线"
    : clashApiConnected
      ? modeMeta.label
      : "在线";

  return (
    <div
      onMouseDown={onHeaderMouseDown}
      onClick={onCollapsedClick}
      className="flex h-[54px] w-[162px] cursor-pointer flex-col justify-center gap-[4px] px-2.5 active:cursor-grabbing"
    >
      {/* 上行：模式状态灯 + 模式/在线文案 + 代理/TUN 徽章（代理在前、TUN 在后） */}
      <div className="flex items-center justify-between gap-1">
        <div className="flex shrink-0 items-center gap-1.5">
          <StatusDot
            mode={mode}
            connected={connected}
            clashApiConnected={clashApiConnected}
            size="sm"
          />
          <span
            className="whitespace-nowrap text-[15.5px] leading-none font-semibold tracking-wide"
            style={{ color: "var(--text-primary)" }}
          >
            {statusLabel}
          </span>
        </div>

        {hasAnyBadge ? (
          <div className="flex shrink-0 items-center gap-1">
            {systemProxy && (
              <span
                className="inline-flex w-[38px] shrink-0 items-center justify-center rounded-[5px] border py-[2px] text-[12.5px] leading-none font-bold tracking-wide"
                style={{
                  background: "var(--badge-bg)",
                  borderColor: "var(--badge-border)",
                  color: "var(--text-primary)",
                }}
              >
                代理
              </span>
            )}
            {tunEnabled && (
              <span
                className="inline-flex w-[38px] shrink-0 items-center justify-center rounded-[5px] border py-[2px] text-[12.5px] leading-none font-bold tracking-wide"
                style={{
                  background: "var(--badge-bg)",
                  borderColor: "var(--badge-border)",
                  color: "var(--text-primary)",
                }}
              >
                TUN
              </span>
            )}
          </div>
        ) : (
          <span
            className="whitespace-nowrap text-[12px] leading-none font-medium"
            style={{ color: "var(--text-muted)" }}
          >
            未开启代理
          </span>
        )}
      </div>

      {/* 居中对称细分隔线 */}
      <div
        className="h-px w-full shrink-0"
        style={{ background: "var(--glass-divider)" }}
      />

      {/* 下行：独立原子订阅的双列等宽实时网速 */}
      <SideCompactSpeed />
    </div>
  );
}

interface SideExpandedContentProps {
  busyAction: string | null;
  onHeaderMouseDown: (e: React.MouseEvent) => void;
  onModeChange: (mode: ProxyMode) => void;
  onToggleSystemProxy: () => void;
  onOpenTun: () => void;
  onClearConnections: () => void;
  onOpenV2rayn: () => void;
  onOpenSettings: () => void;
}

export function SideExpandedContent({
  busyAction,
  onHeaderMouseDown,
  onModeChange,
  onToggleSystemProxy,
  onOpenTun,
  onClearConnections,
  onOpenV2rayn,
  onOpenSettings,
}: SideExpandedContentProps) {
  const connected = useAppStore((s) => s.status.connected);
  const clashApiConnected = useAppStore((s) => s.status.clashApiConnected);
  const mode = useAppStore((s) => s.status.mode);
  const systemProxy = useAppStore((s) => s.status.systemProxy);
  const tunEnabled = useAppStore((s) => s.status.tunEnabled);
  const systemProxySync = useAppStore((s) => s.status.systemProxySync);
  const activeNode = useAppStore((s) => s.status.activeNode);
  const activeRoutingName = useAppStore((s) => s.status.activeRoutingName);
  const activeConnections = useAppStore((s) => s.status.activeConnections);
  const proxyConnections = useAppStore((s) => s.status.proxyConnections);
  const directConnections = useAppStore((s) => s.status.directConnections);
  const subscription = useAppStore((s) => s.status.subscription);
  const subscriptions = useAppStore((s) => s.status.subscriptions);
  const multiSubOpen = useAppStore((s) => s.multiSubOpen);
  const setMultiSubOpen = useAppStore((s) => s.setMultiSubOpen);
  const refreshingSubKey = useAppStore((s) => s.refreshingSubKey);
  const refreshSubscriptions = useAppStore((s) => s.refreshSubscriptions);

  const subMetrics = computeSubscriptionMetrics(subscription);
  const showNodeCard =
    !subMetrics && Boolean(connected || activeNode || activeRoutingName);
  const isActiveSubRefreshing =
    refreshingSubKey === "all" ||
    (subscription !== null && refreshingSubKey === subscription.uid);

  return (
    <div className="flex w-[336px] flex-col gap-2.5 p-2.5">
      {/* 第 1 段：3D V-光球 + v2rayn-pill + 固定宽网速 + 角落微图标 */}
      <div
        onMouseDown={onHeaderMouseDown}
        className="flex cursor-grab items-center justify-between gap-1 pb-1.5 active:cursor-grabbing"
        style={{ borderBottom: "1px solid var(--glass-divider)" }}
      >
        <div className="flex shrink-0 items-center gap-1.5">
          <BrandMark
            variant="orb"
            mode={mode}
            connected={connected}
            clashApiConnected={clashApiConnected}
          />
          <span
            className="text-[15.5px] font-semibold tracking-tight"
            style={{ color: "var(--text-primary)" }}
          >
            v2rayn-pill
          </span>
        </div>

        <div className="flex items-center gap-1">
          <SideFullSpeed />

          <div
            className="flex items-center"
            onMouseDown={(e) => e.stopPropagation()}
          >
            <button
              type="button"
              onClick={onOpenV2rayn}
              title="呼出 v2rayN 主界面"
              className="flex h-[22px] w-[22px] cursor-pointer items-center justify-center rounded-full opacity-45 transition-all hover:bg-white/10 hover:opacity-100"
              style={{ color: "var(--text-primary)" }}
            >
              <ExternalLink className="h-[12.5px] w-[12.5px]" />
            </button>
            <button
              type="button"
              onClick={onOpenSettings}
              title="小组件设置"
              className="flex h-[22px] w-[22px] cursor-pointer items-center justify-center rounded-full opacity-45 transition-all hover:bg-white/10 hover:opacity-100"
              style={{ color: "var(--text-primary)" }}
            >
              <Settings className="h-[13px] w-[13px]" />
            </button>
          </div>
        </div>
      </div>

      {/* 第 2 段：通栏出站模式滑动分段器（TUN 关闭时优雅降级只读） */}
      <ModeSegmented
        mode={mode}
        onChange={onModeChange}
        layoutGroup="side"
        readOnly={!clashApiConnected}
      />

      {/* 第 3 段：系统代理开关 + TUN 真实状态瓷砖 */}
      <div className="grid grid-cols-2 gap-2.5">
        <GlassToggle
          label="系统代理"
          checked={systemProxy}
          onToggle={onToggleSystemProxy}
          loading={busyAction === "system-proxy"}
          title={
            systemProxySync === "hotkey"
              ? "热键原生同步模式（与 v2rayN 主界面及托盘红蓝图标实时同步）"
              : "注册表直连模式（已秒级生效；在 v2rayN 绑定清除/设置热键可同步托盘图标）"
          }
        />
        <TunStatusTile
          running={tunEnabled}
          loading={busyAction === "tun"}
          onOpenV2rayn={onOpenTun}
        />
      </div>

      {/* 第 4 段：订阅流量卡片 或 智能「当前节点与路由信息卡」 */}
      {subMetrics && subscription ? (
        <SubscriptionCard
          subscription={subscription}
          variant="vertical"
          totalCount={subscriptions.length}
          multiSubOpen={multiSubOpen}
          refreshing={isActiveSubRefreshing}
          onRefresh={() => void refreshSubscriptions(subscription.uid)}
          onToggleMulti={() => setMultiSubOpen(!multiSubOpen)}
        />
      ) : (
        showNodeCard && (
          <NodeRoutingCard
            activeNode={activeNode}
            activeRoutingName={activeRoutingName}
            clashApiConnected={clashApiConnected}
            tunEnabled={tunEnabled}
            activeConnections={activeConnections}
            proxyConnections={proxyConnections}
            directConnections={directConnections}
            clearingConnections={busyAction === "connections"}
            variant="vertical"
            onClearConnections={onClearConnections}
          />
        )
      )}

      {/* 多订阅余量速览抽屉 */}
      {multiSubOpen && subscriptions.length >= 2 && (
        <MultiSubscriptionDrawer
          subscriptions={subscriptions}
          refreshingKey={refreshingSubKey}
          onRefreshOne={(uid) => void refreshSubscriptions(uid)}
          onRefreshAll={() => void refreshSubscriptions()}
          onClose={() => setMultiSubOpen(false)}
          compact
        />
      )}
    </div>
  );
}
