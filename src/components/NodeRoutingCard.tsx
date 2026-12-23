/**
 * 当前节点与路由信息卡（无远程订阅流量头时的智能自适应信息卡）
 * 适配自建单节点或无流量响应头的订阅场景：
 * - 展示当前活动节点别名、协议标签（VLESS/VMess/Trojan/SS/Hy2 等）、最近延迟（ms）与生效路由规则集名称；
 * - TUN 开启时展示实时活跃连接数（含代理/直连 tooltip）与悬停一键清理连接按钮；
 * - TUN 关闭时在底部优雅提示「开启 TUN 后显示实时网速并支持秒切模式」。
 */

import { Activity, Route, Trash2 } from "lucide-react";
import type { ActiveNodeInfo } from "@/types";
import { getDelayColor } from "@/utils/format";

interface NodeRoutingCardProps {
  activeNode: ActiveNodeInfo | null;
  activeRoutingName: string | null;
  clashApiConnected: boolean;
  tunEnabled: boolean;
  activeConnections: number;
  proxyConnections: number;
  directConnections: number;
  clearingConnections: boolean;
  variant: "horizontal" | "vertical";
  onClearConnections: () => void;
}

export function NodeRoutingCard({
  activeNode,
  activeRoutingName,
  clashApiConnected,
  tunEnabled,
  activeConnections,
  proxyConnections,
  directConnections,
  clearingConnections,
  variant,
  onClearConnections,
}: NodeRoutingCardProps) {
  const nodeName = activeNode?.remarks || "未读取到活动节点";
  const protocol = activeNode?.protocol || null;
  const delayMs = activeNode?.delayMs ?? null;
  const routingLabel = activeRoutingName || "默认路由规则";
  const isXrayNativeTun = !clashApiConnected && tunEnabled;

  const connTooltip = `活跃连接 ${activeConnections}（代理 ${proxyConnections} · 直连 ${directConnections}）`;
  const cardTooltip = [
    protocol ? `[${protocol}] ${nodeName}` : nodeName,
    delayMs ? `延迟 ${delayMs}ms` : null,
    `路由：${routingLabel}`,
    clashApiConnected
      ? connTooltip
      : isXrayNativeTun
        ? "Xray 原生 TUN 运行中（Wintun 实时测速；开启「旧版 TUN 保护」后支持秒切分流模式）"
        : "开启 TUN 后显示实时网速并支持秒切模式",
  ]
    .filter(Boolean)
    .join(" · ");

  if (variant === "horizontal") {
    return (
      <div
        title={cardTooltip}
        onMouseDown={(e) => e.stopPropagation()}
        className="glass-tile group flex h-[56px] min-w-0 flex-col justify-center gap-1 rounded-[14px] px-2.5"
      >
        {/* 上行：活动节点名 + 协议徽标 + 最近延迟 */}
        <div className="flex min-w-0 items-center justify-between gap-1.5">
          <div className="flex min-w-0 items-center gap-1.5">
            {protocol && (
              <span
                className="shrink-0 rounded-[5px] px-1.5 py-[1.5px] text-[11px] leading-none font-bold tracking-wide"
                style={{
                  background: "var(--status-ok-bg)",
                  color: "var(--status-ok)",
                }}
              >
                {protocol}
              </span>
            )}
            <span
              className="truncate text-[14px] leading-tight font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              {nodeName}
            </span>
          </div>

          {delayMs !== null && (
            <span
              className="shrink-0 text-[12.5px] leading-none font-bold tabular-nums"
              style={{ color: getDelayColor(delayMs) }}
            >
              {delayMs}ms
            </span>
          )}
        </div>

        {/* 下行：路由规则集名 + 活跃连接数（含一键清理）或 TUN 引导小字 */}
        <div className="flex min-w-0 items-center justify-between gap-1.5 text-[12px] leading-none">
          <div
            className="flex min-w-0 items-center gap-1"
            style={{ color: "var(--text-secondary)" }}
          >
            <Route className="h-[11.5px] w-[11.5px] shrink-0 opacity-75" />
            <span className="truncate font-medium">{routingLabel}</span>
          </div>

          {clashApiConnected ? (
            <div className="flex shrink-0 items-center gap-1">
              <span
                title={connTooltip}
                className="inline-flex items-center gap-0.5 font-semibold tabular-nums"
                style={{ color: "var(--text-muted)" }}
              >
                <Activity className="h-[11px] w-[11px] opacity-80" />
                <span>{activeConnections}</span>
              </span>
              <button
                type="button"
                disabled={clearingConnections}
                onClick={onClearConnections}
                title="一键清理全部活跃连接"
                className="flex h-[18px] w-[18px] cursor-pointer items-center justify-center rounded-full opacity-35 transition-all hover:bg-white/10 hover:opacity-100 group-hover:opacity-85 disabled:cursor-wait"
                style={{ color: "var(--text-primary)" }}
              >
                <Trash2 className="h-[11px] w-[11px]" />
              </button>
            </div>
          ) : isXrayNativeTun ? (
            <span
              title="Xray 原生 TUN 运行中（实时网速来自 Windows Wintun 虚拟网卡；开启 v2rayN「旧版 TUN 保护」可支持秒切分流模式）"
              className="shrink-0 rounded-full px-1.5 py-[1.5px] text-[11px] font-semibold"
              style={{
                background: "var(--status-ok-bg)",
                color: "var(--status-ok)",
              }}
            >
              Xray TUN
            </span>
          ) : (
            <span
              title="开启 TUN 后显示实时网速并支持秒切模式"
              className="shrink-0 text-[11px] font-medium"
              style={{ color: "var(--text-muted)" }}
            >
              开 TUN 看网速
            </span>
          )}
        </div>
      </div>
    );
  }

  // 侧边卡片竖向形态（三行饱满结构，与 SubscriptionCard vertical 高度严格对齐）
  return (
    <div
      title={cardTooltip}
      onMouseDown={(e) => e.stopPropagation()}
      className="glass-tile group flex flex-col gap-1.5 rounded-[14px] px-3 py-2.5"
    >
      {/* 第 1 行：协议徽标 + 节点别名 + 延迟 */}
      <div className="flex min-w-0 items-center justify-between gap-1.5">
        <div className="flex min-w-0 items-center gap-1.5">
          {protocol && (
            <span
              className="shrink-0 rounded-[5px] px-1.5 py-[2px] text-[11.5px] leading-none font-bold tracking-wide"
              style={{
                background: "var(--status-ok-bg)",
                color: "var(--status-ok)",
              }}
            >
              {protocol}
            </span>
          )}
          <span
            className="truncate text-[14.5px] font-semibold"
            style={{ color: "var(--text-primary)" }}
          >
            {nodeName}
          </span>
        </div>

        {delayMs !== null && (
          <span
            className="shrink-0 text-[13px] font-bold tabular-nums"
            style={{ color: getDelayColor(delayMs) }}
          >
            {delayMs}ms
          </span>
        )}
      </div>

      {/* 第 2 行：当前生效路由规则集 */}
      <div
        className="flex min-w-0 items-center gap-1.5 text-[13px] font-medium"
        style={{ color: "var(--text-secondary)" }}
      >
        <Route className="h-[13px] w-[13px] shrink-0 opacity-75" />
        <span className="truncate">路由：{routingLabel}</span>
      </div>

      {/* 第 3 行：TUN 开启时展示代理/直连活跃连接与清理按钮；TUN 关闭时给出柔和引导 */}
      <div className="flex items-center justify-between gap-2 text-[12.5px]">
        {clashApiConnected ? (
          <>
            <span
              className="inline-flex items-center gap-1 font-medium tabular-nums"
              style={{ color: "var(--text-muted)" }}
            >
              <Activity className="h-[12px] w-[12px]" />
              <span>
                连接 {activeConnections}（代理 {proxyConnections} · 直连{" "}
                {directConnections}）
              </span>
            </span>
            <button
              type="button"
              disabled={clearingConnections}
              onClick={onClearConnections}
              title="一键清理全部活跃连接"
              className="inline-flex shrink-0 cursor-pointer items-center gap-1 rounded-full border px-2 py-[1.5px] text-[11.5px] font-semibold transition-colors hover:bg-white/10 disabled:cursor-wait"
              style={{
                borderColor: "var(--glass-border)",
                color: "var(--text-secondary)",
              }}
            >
              <Trash2 className="h-[11px] w-[11px]" />
              <span>清理</span>
            </button>
          </>
        ) : isXrayNativeTun ? (
          <span
            className="truncate text-[12px] font-medium"
            style={{ color: "var(--status-ok)" }}
          >
            Xray 原生 TUN 运行中（Wintun 实时测速）
          </span>
        ) : (
          <span
            className="truncate text-[12px] font-medium"
            style={{ color: "var(--text-muted)" }}
          >
            开启 TUN 后显示实时网速并支持秒切模式
          </span>
        )}
      </div>
    </div>
  );
}
