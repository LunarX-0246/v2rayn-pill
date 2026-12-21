/**
 * 毛玻璃瓷砖开关组件与诚实边界 TUN 状态瓷砖
 * - GlassToggle：用于系统代理一键切换（支持双轨协同与乐观防回弹）
 * - TunStatusTile：用于 v2rayN TUN 网卡真实运行态展示（绝不强改 guiNConfig.json，点击提示并呼出 v2rayN）
 */

import { motion } from "framer-motion";
import { ArrowUpRight } from "lucide-react";

interface GlassToggleProps {
  label: string;
  checked: boolean;
  onToggle: () => void;
  loading?: boolean;
  activeColor?: string;
  title?: string;
}

export function GlassToggle({
  label,
  checked,
  onToggle,
  loading = false,
  activeColor = "#42a4ff",
  title,
}: GlassToggleProps) {
  return (
    <button
      type="button"
      title={title}
      disabled={loading}
      onMouseDown={(e) => e.stopPropagation()}
      onClick={onToggle}
      className="glass-tile group flex h-[56px] w-full cursor-pointer items-center justify-between rounded-[14px] px-3 text-left disabled:cursor-wait disabled:opacity-70"
    >
      <span
        className="truncate text-[15.5px] font-semibold tracking-tight"
        style={{ color: "var(--text-primary)" }}
      >
        {label}
      </span>

      <span
        className="relative flex h-[22px] w-[40px] shrink-0 items-center rounded-full p-[2.5px] transition-all duration-250"
        style={{
          background: checked
            ? `linear-gradient(135deg, ${activeColor} 0%, #2578eb 100%)`
            : "var(--switch-off-bg)",
          boxShadow: checked
            ? `0 0 10px ${activeColor}66`
            : "inset 0 1px 2px rgba(0,0,0,0.22)",
        }}
      >
        <motion.span
          layout
          transition={{ type: "spring", stiffness: 560, damping: 32 }}
          className={`h-[17px] w-[17px] rounded-full bg-white shadow-[0_1px_4px_rgba(0,0,0,0.35)] ${
            checked ? "ml-auto" : "ml-0"
          }`}
        />
      </span>
    </button>
  );
}

interface TunStatusTileProps {
  running: boolean;
  loading?: boolean;
  onOpenV2rayn: () => void;
}

/** v2rayN TUN 网卡真实状态瓷砖（诚实展示运行中/未开启，点击一键唤起 v2rayN 主窗口切换） */
export function TunStatusTile({
  running,
  loading = false,
  onOpenV2rayn,
}: TunStatusTileProps) {
  return (
    <button
      type="button"
      disabled={loading}
      onMouseDown={(e) => e.stopPropagation()}
      onClick={onOpenV2rayn}
      title={
        running
          ? "TUN 虚拟网卡运行中（点击呼出 v2rayN 主窗口，可在左下角切换）"
          : "TUN 虚拟网卡未开启（点击呼出 v2rayN 主窗口，在左下角一键开启）"
      }
      className="glass-tile group flex h-[56px] w-full cursor-pointer items-center justify-between gap-1.5 rounded-[14px] px-3 text-left disabled:cursor-wait disabled:opacity-70"
    >
      <div className="flex min-w-0 flex-col justify-center gap-[3px]">
        <span
          className="truncate text-[15px] leading-none font-semibold tracking-tight"
          style={{ color: "var(--text-primary)" }}
        >
          TUN 网卡
        </span>
        <span className="inline-flex items-center gap-1.5 text-[12px] leading-none font-semibold">
          <span
            className="h-[7px] w-[7px] shrink-0 rounded-full transition-colors duration-300"
            style={{
              backgroundColor: running ? "#3898f8" : "var(--text-muted)",
              boxShadow: running ? "0 0 8px rgba(56, 152, 248, 0.7)" : "none",
            }}
          />
          <span
            style={{
              color: running ? "var(--status-ok)" : "var(--text-muted)",
            }}
          >
            {running ? "运行中" : "未开启"}
          </span>
        </span>
      </div>

      <span
        className="flex h-[22px] w-[22px] shrink-0 items-center justify-center rounded-full opacity-45 transition-all group-hover:bg-white/10 group-hover:opacity-100"
        style={{ color: "var(--text-primary)" }}
      >
        <ArrowUpRight className="h-[14px] w-[14px]" />
      </span>
    </button>
  );
}
