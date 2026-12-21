/**
 * 远程订阅流量进度卡片与多订阅余量速览抽屉
 * - 仅在 guiNDB.db 存在启用远程订阅且服务器返回 Subscription-Userinfo 响应头时展示；
 * - 悬停展示 ↻ 只读刷新按钮（直连优先 + 本地端口兜底，绝不改写 guiNDB.db）；
 * - 当存在 >=2 个带流量订阅时自动显示 1/N ▾ 角标，原地展开多订阅余量速览与「全部刷新」。
 */

import { RefreshCw } from "lucide-react";
import type { SubscriptionInfo } from "@/types";
import { computeSubscriptionMetrics } from "@/utils/format";

function getQuotaBarStyle(remainPercent: number) {
  if (remainPercent > 30) {
    return {
      barColor: "linear-gradient(90deg, #56b4ff 0%, #2b82f2 100%)",
      barGlow: "rgba(56, 152, 248, 0.48)",
    };
  }
  if (remainPercent > 10) {
    return {
      barColor: "linear-gradient(90deg, #fbbf24 0%, #ea8a0a 100%)",
      barGlow: "rgba(245, 158, 11, 0.52)",
    };
  }
  return {
    barColor: "linear-gradient(90deg, #fb7185 0%, #e11d48 100%)",
    barGlow: "rgba(244, 63, 94, 0.52)",
  };
}

interface SubscriptionCardProps {
  subscription: SubscriptionInfo | null;
  variant: "horizontal" | "vertical";
  totalCount: number;
  multiSubOpen: boolean;
  refreshing: boolean;
  onRefresh: () => void;
  onToggleMulti: () => void;
}

export function SubscriptionCard({
  subscription,
  variant,
  totalCount,
  multiSubOpen,
  refreshing,
  onRefresh,
  onToggleMulti,
}: SubscriptionCardProps) {
  const metrics = computeSubscriptionMetrics(subscription);
  if (!metrics) {
    return null;
  }

  const { barColor, barGlow } = getQuotaBarStyle(metrics.remainPercent);
  const visualWidth = metrics.used === 0 ? 0 : Math.max(metrics.usedPercent, 4);
  const showMultiBadge = totalCount >= 2;

  if (variant === "horizontal") {
    const tooltip = [
      metrics.name,
      `已用 ${metrics.usedText} / ${metrics.totalText}（剩余 ${metrics.remainPercentText}）`,
      metrics.expireText ? `到期时间：${metrics.expireText}` : null,
    ]
      .filter(Boolean)
      .join(" · ");

    return (
      <div
        title={tooltip}
        onMouseDown={(e) => e.stopPropagation()}
        className="glass-tile group flex h-[56px] flex-col justify-center gap-1.5 rounded-[14px] px-2.5"
      >
        <div className="flex items-center justify-between gap-1.5">
          <div className="flex min-w-0 items-center gap-1.5">
            <span
              className="truncate text-[15px] font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              {metrics.name}
            </span>
            {showMultiBadge && (
              <button
                type="button"
                onClick={onToggleMulti}
                title={
                  multiSubOpen
                    ? "收起多订阅余量速览"
                    : `查看全部 ${totalCount} 个订阅余量`
                }
                className="shrink-0 cursor-pointer rounded-full px-1.5 py-[1px] text-[12px] font-semibold transition-colors"
                style={{
                  background: "var(--status-ok-bg)",
                  color: "var(--status-ok)",
                }}
              >
                1/{totalCount} {multiSubOpen ? "▴" : "▾"}
              </button>
            )}
          </div>

          <div className="flex shrink-0 items-center gap-1">
            <span
              className="text-[14px] font-semibold tabular-nums"
              style={{ color: "var(--text-secondary)" }}
            >
              {metrics.usedText.replace(" GB", "")} / {metrics.totalText}
            </span>
            <button
              type="button"
              disabled={refreshing}
              onClick={onRefresh}
              title="只读刷新此订阅最新余量（不改动 v2rayN 配置或数据库）"
              className={`flex h-[20px] w-[20px] cursor-pointer items-center justify-center rounded-full transition-all hover:bg-white/10 disabled:cursor-wait ${
                refreshing
                  ? "opacity-100"
                  : "opacity-35 group-hover:opacity-100"
              }`}
              style={{ color: "var(--text-primary)" }}
            >
              <RefreshCw
                className={`h-[12px] w-[12px] ${refreshing ? "animate-spin" : ""}`}
              />
            </button>
          </div>
        </div>

        <div
          className="h-[5px] w-full overflow-hidden rounded-full"
          style={{ background: "var(--glass-track)" }}
        >
          <div
            className="h-full rounded-full transition-all duration-500"
            style={{
              width: `${visualWidth}%`,
              background: barColor,
              boxShadow: `0 0 8px ${barGlow}`,
            }}
          />
        </div>
      </div>
    );
  }

  return (
    <div
      onMouseDown={(e) => e.stopPropagation()}
      className="glass-tile group flex flex-col gap-2 rounded-[14px] px-3 py-2.5"
    >
      <div className="flex items-center justify-between gap-1.5">
        <div className="flex min-w-0 items-center gap-1.5">
          <span
            className="truncate text-[15.5px] font-semibold"
            style={{ color: "var(--text-primary)" }}
          >
            {metrics.name}
          </span>
          {showMultiBadge && (
            <button
              type="button"
              onClick={onToggleMulti}
              title={`查看全部 ${totalCount} 个订阅余量`}
              className="shrink-0 cursor-pointer rounded-full px-1.5 py-[1px] text-[12px] font-semibold transition-colors"
              style={{
                background: "var(--status-ok-bg)",
                color: "var(--status-ok)",
              }}
            >
              1/{totalCount} {multiSubOpen ? "▴" : "▾"}
            </button>
          )}
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          {metrics.expireText && (
            <span
              className="text-[13.5px] font-semibold tabular-nums"
              style={{ color: "var(--text-secondary)" }}
            >
              {metrics.expireText}
            </span>
          )}
          <button
            type="button"
            disabled={refreshing}
            onClick={onRefresh}
            title="只读刷新此订阅最新余量"
            className={`flex h-[21px] w-[21px] cursor-pointer items-center justify-center rounded-full transition-all hover:bg-white/10 disabled:cursor-wait ${
              refreshing ? "opacity-100" : "opacity-35 group-hover:opacity-100"
            }`}
            style={{ color: "var(--text-primary)" }}
          >
            <RefreshCw
              className={`h-[12px] w-[12px] ${refreshing ? "animate-spin" : ""}`}
            />
          </button>
        </div>
      </div>

      <div
        className="h-[6px] w-full overflow-hidden rounded-full"
        style={{ background: "var(--glass-track)" }}
      >
        <div
          className="h-full rounded-full transition-all duration-500"
          style={{
            width: `${visualWidth}%`,
            background: barColor,
            boxShadow: `0 0 10px ${barGlow}`,
          }}
        />
      </div>

      <div
        className="text-[14px] font-semibold tabular-nums"
        style={{ color: "var(--text-secondary)" }}
      >
        已用 {metrics.usedText} / {metrics.totalText}（剩余{" "}
        {metrics.remainPercentText}）
      </div>
    </div>
  );
}

interface MultiSubscriptionDrawerProps {
  subscriptions: SubscriptionInfo[];
  refreshingKey: string | null;
  onRefreshOne: (uid: string) => void;
  onRefreshAll: () => void;
  onClose: () => void;
  compact?: boolean;
}

export function MultiSubscriptionDrawer({
  subscriptions,
  refreshingKey,
  onRefreshOne,
  onRefreshAll,
  onClose,
  compact = false,
}: MultiSubscriptionDrawerProps) {
  if (subscriptions.length < 2) {
    return null;
  }

  const refreshingAll = refreshingKey === "all";

  return (
    <div
      onMouseDown={(e) => e.stopPropagation()}
      className="mt-1 flex flex-col gap-2 pt-2.5"
      style={{ borderTop: "1px solid var(--glass-divider)" }}
    >
      <div className="flex items-center justify-between text-[14px]">
        <span className="font-semibold" style={{ color: "var(--text-primary)" }}>
          全部订阅余量速览（共 {subscriptions.length} 个）
        </span>

        <div className="flex items-center gap-2">
          <button
            type="button"
            disabled={refreshingKey !== null}
            onClick={onRefreshAll}
            className="inline-flex cursor-pointer items-center gap-1 rounded-full px-2.5 py-0.5 text-[13px] font-semibold transition-opacity hover:opacity-90 disabled:cursor-wait disabled:opacity-60"
            style={{
              background: "var(--status-ok-bg)",
              color: "var(--status-ok)",
            }}
          >
            <RefreshCw
              className={`h-[12px] w-[12px] ${refreshingAll ? "animate-spin" : ""}`}
            />
            <span>全部刷新</span>
          </button>
          <button
            type="button"
            onClick={onClose}
            className="cursor-pointer text-[13px] opacity-75 transition-opacity hover:opacity-100"
            style={{ color: "var(--text-secondary)" }}
          >
            收起 ▴
          </button>
        </div>
      </div>

      <div
        className={`thin-scroll flex flex-col gap-1.5 overflow-y-auto pr-0.5 ${
          compact ? "max-h-[136px]" : "max-h-[228px]"
        }`}
      >
        {subscriptions.map((sub) => {
          const m = computeSubscriptionMetrics(sub);
          if (!m) return null;
          const { barColor } = getQuotaBarStyle(m.remainPercent);
          const visualWidth = m.used === 0 ? 0 : Math.max(m.usedPercent, 4);
          const isSpinning = refreshingAll || refreshingKey === sub.uid;

          return (
            <div
              key={sub.uid}
              className="glass-tile group flex flex-col gap-1.5 rounded-[12px] px-2.5 py-2 text-[13.5px]"
            >
              <div className="flex items-center justify-between gap-2">
                <div className="flex min-w-0 items-center gap-1.5">
                  <span
                    className="h-[7px] w-[7px] shrink-0 rounded-full"
                    style={{
                      backgroundColor: sub.isActive
                        ? "#3898f8"
                        : "var(--text-muted)",
                      boxShadow: sub.isActive
                        ? "0 0 6px rgba(56, 152, 248, 0.6)"
                        : "none",
                    }}
                  />
                  <span
                    className="truncate font-semibold"
                    style={{ color: "var(--text-primary)" }}
                  >
                    {m.name}
                  </span>
                  {sub.isActive && (
                    <span
                      className="shrink-0 rounded px-1.5 py-[1px] text-[12px] font-semibold"
                      style={{
                        background: "var(--status-ok-bg)",
                        color: "var(--status-ok)",
                      }}
                    >
                      当前生效
                    </span>
                  )}
                </div>

                <div className="flex shrink-0 items-center gap-1.5">
                  <span
                    className="text-[13.5px] font-semibold tabular-nums"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    {compact
                      ? `${m.usedText.replace(" GB", "")}/${m.totalText} · 剩${m.remainPercentText}`
                      : `${m.usedText} / ${m.totalText} · 剩 ${m.remainPercentText}${m.expireText ? ` · ${m.expireText}` : ""}`}
                  </span>
                  <button
                    type="button"
                    disabled={refreshingKey !== null}
                    onClick={() => onRefreshOne(sub.uid)}
                    title={`刷新「${m.name}」最新余量`}
                    className={`flex h-[20px] w-[20px] cursor-pointer items-center justify-center rounded-full transition-all hover:bg-white/10 disabled:cursor-wait ${
                      isSpinning
                        ? "opacity-100"
                        : "opacity-35 group-hover:opacity-100"
                    }`}
                    style={{ color: "var(--text-primary)" }}
                  >
                    <RefreshCw
                      className={`h-[11.5px] w-[11.5px] ${isSpinning ? "animate-spin" : ""}`}
                    />
                  </button>
                </div>
              </div>

              <div
                className="h-[4px] w-full overflow-hidden rounded-full"
                style={{ background: "var(--glass-track)" }}
              >
                <div
                  className="h-full rounded-full transition-all duration-500"
                  style={{ width: `${visualWidth}%`, background: barColor }}
                />
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
