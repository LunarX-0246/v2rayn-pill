/**
 * 灵动岛横向态内容层（Pill 模式，嵌套于 App 的统一单外壳 MorphShell 内部）
 * - PillCollapsedContent：严格等宽防抖动的 42px 单行胶囊（状态灯 + 代理/TUN 徽章 + 等宽实时网速 + 剩余流量圆环/精简状态徽标）
 * - PillExpandedContent：固定 576px 宽度的两排横向控制面板（外壳形变期间内部零折行重排）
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
import { TrafficRing } from "@/components/TrafficRing";
import { useAppStore } from "@/stores/useAppStore";
import { MODE_META, type ProxyMode } from "@/types";
import {
  computeSubscriptionMetrics,
  formatCompactSpeed,
  formatFullSpeed,
  getDelayColor,
} from "@/utils/format";

/** 计算灵动岛收起态的精确锁定宽度（按徽章与右侧组件显隐锁定，网速变化 0px 抖动） */
export function getPillCollapsedWidth(
  systemProxy: boolean,
  tunEnabled: boolean,
  hasSubscription: boolean,
  hasStatusChip: boolean,
): number {
  const badgeCount = (systemProxy ? 1 : 0) + (tunEnabled ? 1 : 0);
  const badgeWidth = badgeCount === 2 ? 106 : badgeCount === 1 ? 60 : 0;
  const rightWidth = hasSubscription ? 92 : hasStatusChip ? 84 : 0;
  return 250 + badgeWidth + rightWidth;
}

/** 独立订阅实时网速的紧凑展示子组件（仅本组件订阅 upSpeed/downSpeed，杜绝干扰动画帧率） */
function CompactSpeedPair() {
  const upSpeed = useAppStore((s) => s.status.upSpeed);
  const downSpeed = useAppStore((s) => s.status.downSpeed);
  const speedAvailable = useAppStore((s) => s.status.speedAvailable);
  const channel = useAppStore((s) => s.status.channel);

  return (
    <div
      className="flex items-center gap-1.5 text-[15.5px] font-semibold tabular-nums"
      style={{
        color: speedAvailable ? "var(--text-primary)" : "var(--text-muted)",
      }}
      title={
        channel === "xray-tun"
          ? "Xray 原生 TUN 实时网速（Windows Wintun 虚拟网卡计数器）"
          : speedAvailable
            ? "sing-box TUN 实时代理网速"
            : "开启 TUN 后显示实时网速"
      }
    >
      <span className="inline-flex w-[72px] items-center gap-0.5 whitespace-nowrap">
        <SpeedArrow direction="up" size={14} />
        <span>{speedAvailable ? formatCompactSpeed(upSpeed) : "--"}</span>
      </span>
      <span className="inline-flex w-[72px] items-center gap-0.5 whitespace-nowrap">
        <SpeedArrow direction="down" size={14} />
        <span>{speedAvailable ? formatCompactSpeed(downSpeed) : "--"}</span>
      </span>
    </div>
  );
}

/** 展开态固定宽度完整网速子组件 */
function FullSpeedPair() {
  const upSpeed = useAppStore((s) => s.status.upSpeed);
  const downSpeed = useAppStore((s) => s.status.downSpeed);
  const speedAvailable = useAppStore((s) => s.status.speedAvailable);
  const channel = useAppStore((s) => s.status.channel);

  return (
    <div
      className="flex items-center gap-1.5 text-[14.5px] font-semibold tabular-nums"
      style={{
        color: speedAvailable ? "var(--text-primary)" : "var(--text-muted)",
      }}
      title={
        channel === "xray-tun"
          ? "Xray 原生 TUN 实时网速（Windows Wintun 虚拟网卡计数器）"
          : speedAvailable
            ? "sing-box TUN 实时代理网速"
            : "开启 TUN 后显示实时网速"
      }
    >
      <span className="inline-flex w-[84px] items-center gap-0.5 whitespace-nowrap">
        <SpeedArrow direction="up" size={13} />
        <span>{speedAvailable ? formatFullSpeed(upSpeed) : "--"}</span>
      </span>
      <span className="inline-flex w-[84px] items-center gap-0.5 whitespace-nowrap">
        <SpeedArrow direction="down" size={13} />
        <span>{speedAvailable ? formatFullSpeed(downSpeed) : "--"}</span>
      </span>
    </div>
  );
}

interface PillCollapsedContentProps {
  onCollapsedClick: () => void;
}

export function PillCollapsedContent({
  onCollapsedClick,
}: PillCollapsedContentProps) {
  const connected = useAppStore((s) => s.status.connected);
  const clashApiConnected = useAppStore((s) => s.status.clashApiConnected);
  const mode = useAppStore((s) => s.status.mode);
  const systemProxy = useAppStore((s) => s.status.systemProxy);
  const tunEnabled = useAppStore((s) => s.status.tunEnabled);
  const subscription = useAppStore((s) => s.status.subscription);
  const activeNode = useAppStore((s) => s.status.activeNode);

  const modeMeta = MODE_META[mode];
  const subMetrics = computeSubscriptionMetrics(subscription);
  const hasAnyBadge = systemProxy || tunEnabled;

  // 在线且无订阅流量头时展示固定宽度精简状态徽标（优先展示延迟 ms，否则展示协议标签）
  const delayMs = activeNode?.delayMs ?? null;
  const protocolShort = activeNode?.protocol ?? null;
  const showStatusChip =
    !subMetrics && connected && (delayMs !== null || protocolShort !== null);

  const statusLabel = !connected
    ? "离线"
    : clashApiConnected
      ? modeMeta.label
      : "在线";

  return (
    <div
      onClick={onCollapsedClick}
      className="flex h-[42px] w-full cursor-pointer items-center justify-center gap-2 px-3 text-[16px]"
    >
      {/* 状态灯 + 固定宽度模式/在线文案 */}
      <div className="flex w-[54px] shrink-0 items-center gap-1.5">
        <StatusDot
          mode={mode}
          connected={connected}
          clashApiConnected={clashApiConnected}
          size="md"
        />
        <span
          className="whitespace-nowrap font-semibold tracking-wide"
          style={{ color: "var(--text-primary)" }}
        >
          {statusLabel}
        </span>
      </div>

      {/* 系统代理与 TUN 徽章组（代理在前、TUN 在后，均在开启时展示） */}
      {hasAnyBadge && (
        <>
          <span
            className="h-4 w-px shrink-0"
            style={{ background: "var(--glass-divider)" }}
          />
          <div className="flex shrink-0 items-center gap-1">
            {systemProxy && (
              <span
                className="inline-flex w-[42px] shrink-0 items-center justify-center rounded-[6px] border py-[2px] text-[13.5px] leading-none font-bold tracking-wide"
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
                className="inline-flex w-[42px] shrink-0 items-center justify-center rounded-[6px] border py-[2px] text-[13.5px] leading-none font-bold tracking-wide"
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
        </>
      )}

      {/* 严格固定宽度网速区（数字任意变动绝不改变胶囊宽度） */}
      <span
        className="h-4 w-px shrink-0"
        style={{ background: "var(--glass-divider)" }}
      />
      <CompactSpeedPair />

      {/* 右侧插槽：有订阅流量头展示剩余流量圆环，否则展示精简状态徽标（延迟 / 协议） */}
      {subMetrics ? (
        <>
          <span
            className="h-4 w-px shrink-0"
            style={{ background: "var(--glass-divider)" }}
          />
          <div className="flex w-[74px] shrink-0 items-center justify-end gap-1.5">
            <TrafficRing remainPercent={subMetrics.remainPercent} size={19} />
            <span
              className="w-[50px] text-right text-[15.5px] font-semibold tabular-nums"
              style={{ color: "var(--text-primary)" }}
            >
              {subMetrics.remainPercentText}
            </span>
          </div>
        </>
      ) : (
        showStatusChip && (
          <>
            <span
              className="h-4 w-px shrink-0"
              style={{ background: "var(--glass-divider)" }}
            />
            <div className="flex w-[66px] shrink-0 items-center justify-center">
              {delayMs !== null ? (
                <span
                  className="inline-flex w-full items-center justify-center rounded-full border px-2 py-[2.5px] text-[13px] leading-none font-bold tabular-nums"
                  style={{
                    background: "var(--badge-bg)",
                    borderColor: "var(--badge-border)",
                    color: getDelayColor(delayMs),
                  }}
                >
                  {delayMs}ms
                </span>
              ) : (
                <span
                  className="inline-flex w-full items-center justify-center truncate rounded-full border px-2 py-[2.5px] text-[12.5px] leading-none font-bold"
                  style={{
                    background: "var(--badge-bg)",
                    borderColor: "var(--badge-border)",
                    color: "var(--text-secondary)",
                  }}
                >
                  {protocolShort}
                </span>
              )}
            </div>
          </>
        )
      )}
    </div>
  );
}

interface PillExpandedContentProps {
  busyAction: string | null;
  onModeChange: (mode: ProxyMode) => void;
  onToggleSystemProxy: () => void;
  onOpenTun: () => void;
  onClearConnections: () => void;
  onOpenV2rayn: () => void;
  onOpenSettings: () => void;
}

export function PillExpandedContent({
  busyAction,
  onModeChange,
  onToggleSystemProxy,
  onOpenTun,
  onClearConnections,
  onOpenV2rayn,
  onOpenSettings,
}: PillExpandedContentProps) {
  const connected = useAppStore((s) => s.status.connected);
  const clashApiConnected = useAppStore((s) => s.status.clashApiConnected);
  const mode = useAppStore((s) => s.status.mode);
  const systemProxy = useAppStore((s) => s.status.systemProxy);
  const tunEnabled = useAppStore((s) => s.status.tunEnabled);
  const subscription = useAppStore((s) => s.status.subscription);
  const subscriptions = useAppStore((s) => s.status.subscriptions);
  const systemProxySync = useAppStore((s) => s.status.systemProxySync);
  const activeNode = useAppStore((s) => s.status.activeNode);
  const activeRoutingName = useAppStore((s) => s.status.activeRoutingName);
  const activeConnections = useAppStore((s) => s.status.activeConnections);
  const proxyConnections = useAppStore((s) => s.status.proxyConnections);
  const directConnections = useAppStore((s) => s.status.directConnections);
  const multiSubOpen = useAppStore((s) => s.multiSubOpen);
  const setMultiSubOpen = useAppStore((s) => s.setMultiSubOpen);
  const refreshingSubKey = useAppStore((s) => s.refreshingSubKey);
  const refreshSubscriptions = useAppStore((s) => s.refreshSubscriptions);

  const subMetrics = computeSubscriptionMetrics(subscription);
  const showNodeCard =
    !subMetrics && Boolean(connected || activeNode || activeRoutingName);
  const hasThirdTile = Boolean(subMetrics || showNodeCard);
  const isActiveSubRefreshing =
    refreshingSubKey === "all" ||
    (subscription !== null && refreshingSubKey === subscription.uid);

  return (
    <div className="flex w-[576px] flex-col gap-2.5 p-2.5">
      {/* 第一排：品牌徽标与名称 + 模式分段条 + 固定宽网速 + 角落极简图标 */}
      <div className="flex items-center justify-between gap-2">
        <div className="flex shrink-0 items-center gap-1.5">
          <BrandMark
            variant="pill"
            mode={mode}
            connected={connected}
            clashApiConnected={clashApiConnected}
          />
          <span
            className="text-[16px] font-semibold tracking-tight"
            style={{ color: "var(--text-primary)" }}
          >
            v2rayn-pill
          </span>
        </div>

        <ModeSegmented
          mode={mode}
          onChange={onModeChange}
          compact
          layoutGroup="pill"
          readOnly={!clashApiConnected}
        />

        <div className="flex shrink-0 items-center gap-1.5">
          <FullSpeedPair />

          <div
            className="ml-0.5 flex items-center gap-0.5"
            onMouseDown={(e) => e.stopPropagation()}
          >
            <button
              type="button"
              onClick={onOpenV2rayn}
              title="呼出 v2rayN 主界面"
              className="flex h-[24px] w-[24px] cursor-pointer items-center justify-center rounded-full opacity-45 transition-all hover:bg-white/10 hover:opacity-100"
              style={{ color: "var(--text-primary)" }}
            >
              <ExternalLink className="h-[13px] w-[13px]" />
            </button>
            <button
              type="button"
              onClick={onOpenSettings}
              title="小组件设置"
              className="flex h-[24px] w-[24px] cursor-pointer items-center justify-center rounded-full opacity-45 transition-all hover:bg-white/10 hover:opacity-100"
              style={{ color: "var(--text-primary)" }}
            >
              <Settings className="h-[13.5px] w-[13.5px]" />
            </button>
          </div>
        </div>
      </div>

      {/* 第二排：系统代理开关 + TUN 真实状态瓷砖 + 订阅进度卡 / 当前节点与路由信息卡 */}
      <div
        className={`grid gap-2.5 ${
          hasThirdTile ? "grid-cols-[0.9fr_0.9fr_1.6fr]" : "grid-cols-2"
        }`}
      >
        <GlassToggle
          label="系统代理"
          checked={systemProxy}
          onToggle={onToggleSystemProxy}
          loading={busyAction === "system-proxy"}
          title={
            systemProxySync === "hotkey"
              ? "热键原生同步模式（已识别 v2rayN 清除/设置热键，托盘红蓝图标实时同步）"
              : "注册表直连模式（已秒级生效；在 v2rayN 绑定清除/设置系统代理热键可同步托盘图标）"
          }
        />
        <TunStatusTile
          running={tunEnabled}
          loading={busyAction === "tun"}
          onOpenV2rayn={onOpenTun}
        />
        {subMetrics && subscription ? (
          <SubscriptionCard
            subscription={subscription}
            variant="horizontal"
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
              variant="horizontal"
              onClearConnections={onClearConnections}
            />
          )
        )}
      </div>

      {/* 多订阅余量速览抽屉 */}
      {multiSubOpen && subscriptions.length >= 2 && (
        <MultiSubscriptionDrawer
          subscriptions={subscriptions}
          refreshingKey={refreshingSubKey}
          onRefreshOne={(uid) => void refreshSubscriptions(uid)}
          onRefreshAll={() => void refreshSubscriptions()}
          onClose={() => setMultiSubOpen(false)}
        />
      )}
    </div>
  );
}
