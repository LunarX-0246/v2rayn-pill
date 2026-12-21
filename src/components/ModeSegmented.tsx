/**
 * 三段式滑动出站模式选择器：规则 / 全局 / 直连
 * - TUN 开启（Clash API 在线）时支持 Framer Motion 弹性滑块秒切 Rule / Global / Direct；
 * - TUN 关闭时优雅降级为柔和只读态，点击触发轻提示引导开启 TUN。
 */

import { motion } from "framer-motion";
import { MODE_LIST, type ProxyMode } from "@/types";

interface ModeSegmentedProps {
  mode: ProxyMode;
  onChange: (mode: ProxyMode) => void;
  compact?: boolean;
  layoutGroup: string;
  /** TUN 未开启时进入只读降级态（点击仍弹出友好提示） */
  readOnly?: boolean;
}

export function ModeSegmented({
  mode,
  onChange,
  compact = false,
  layoutGroup,
  readOnly = false,
}: ModeSegmentedProps) {
  return (
    <div
      title={
        readOnly
          ? "需在 v2rayN 开启 TUN 模式后支持秒切分流模式"
          : "实时切换 sing-box 出站分流模式"
      }
      className={`relative inline-grid grid-cols-3 items-center rounded-full border p-[3px] transition-opacity duration-200 ${
        compact ? "h-[34px] min-w-[174px]" : "h-[38px] w-full"
      } ${readOnly ? "opacity-60" : ""}`}
      style={{
        background: "var(--glass-tile-bg)",
        borderColor: "var(--glass-border)",
      }}
      onMouseDown={(e) => e.stopPropagation()}
    >
      {MODE_LIST.map((item) => {
        const active = !readOnly && item.key === mode;
        return (
          <button
            key={item.key}
            type="button"
            onClick={() => onChange(item.key)}
            className={`relative z-10 flex h-full cursor-pointer items-center justify-center rounded-full font-semibold transition-colors duration-200 ${
              compact ? "px-2.5 text-[15px]" : "px-3 text-[15.5px]"
            }`}
            style={{
              color: active ? "#ffffff" : "var(--text-secondary)",
            }}
          >
            {active && (
              <motion.span
                layoutId={`mode-thumb-${layoutGroup}`}
                transition={{
                  type: "spring",
                  stiffness: 540,
                  damping: 40,
                  mass: 0.7,
                }}
                className="absolute inset-0 -z-10 rounded-full"
                style={{
                  background:
                    item.key === "rule"
                      ? "linear-gradient(135deg, #56b4ff 0%, #2b82f2 100%)"
                      : item.key === "global"
                        ? "linear-gradient(135deg, #fbbf24 0%, #ea8a0a 100%)"
                        : "linear-gradient(135deg, #94a3b8 0%, #64748b 100%)",
                  boxShadow: `0 2px 12px ${item.glow}`,
                }}
              />
            )}
            <span>{item.label}</span>
          </button>
        );
      })}
    </div>
  );
}
