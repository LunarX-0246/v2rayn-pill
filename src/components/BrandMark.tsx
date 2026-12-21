/**
 * v2rayn-pill 品牌标识、发光状态灯与加粗矢量网速箭头组件
 * - 视觉语言与 clash-pill 同源统一，但通过「V 翼胶囊徽标」与「V 光核玻璃球」清晰辨识为 v2rayn-pill
 * - StatusDot：模式发光圆点（全局模式带琥珀橙呼吸光晕；仅 Xray 主核在线时稳定亮翠绿）
 * - SpeedArrow：加粗圆润矢量上传/下载箭头，替代细弱字体字符
 */

import { MODE_META, type ProxyMode } from "@/types";

interface SpeedArrowProps {
  direction: "up" | "down";
  size?: number;
}

/** 加粗圆润矢量网速箭头，与 semibold 数字笔画粗细保持一致 */
export function SpeedArrow({ direction, size = 12 }: SpeedArrowProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 12 12"
      fill="none"
      aria-hidden="true"
      className="shrink-0 opacity-85"
    >
      {direction === "up" ? (
        <path
          d="M6 10.2V2.2M2.6 5.4L6 2L9.4 5.4"
          stroke="currentColor"
          strokeWidth="2.15"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      ) : (
        <path
          d="M6 1.8V9.8M2.6 6.6L6 10L9.4 6.6"
          stroke="currentColor"
          strokeWidth="2.15"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      )}
    </svg>
  );
}

interface StatusDotProps {
  mode: ProxyMode;
  connected?: boolean;
  clashApiConnected?: boolean;
  size?: "sm" | "md";
}

export function StatusDot({
  mode,
  connected = true,
  clashApiConnected = true,
  size = "sm",
}: StatusDotProps) {
  // TUN 关闭但主核在线时使用稳定的规则翠绿色，绝不误显红色离线
  const effectiveMode: ProxyMode = clashApiConnected ? mode : "rule";
  const meta = MODE_META[effectiveMode];
  const color = connected ? meta.color : "#ef4444";
  const glow = connected ? meta.glow : "rgba(239, 68, 68, 0.55)";
  const dim = size === "sm" ? "h-[9px] w-[9px]" : "h-[11px] w-[11px]";

  return (
    <span
      className={`inline-block shrink-0 rounded-full transition-colors duration-300 ${dim} ${
        connected && clashApiConnected && mode === "global"
          ? "status-dot-global"
          : ""
      }`}
      style={{
        backgroundColor: color,
        boxShadow: `0 0 10px 1px ${glow}, inset 0 1px 2px rgba(255,255,255,0.55)`,
      }}
    />
  );
}

interface BrandMarkProps {
  variant: "pill" | "orb";
  mode: ProxyMode;
  connected?: boolean;
  clashApiConnected?: boolean;
}

export function BrandMark({
  variant,
  mode,
  connected = true,
  clashApiConnected = true,
}: BrandMarkProps) {
  const effectiveMode: ProxyMode = clashApiConnected ? mode : "rule";
  const meta = MODE_META[effectiveMode];
  const color = connected ? meta.color : "#ef4444";
  const glow = connected ? meta.glow : "rgba(239, 68, 68, 0.55)";

  if (variant === "orb") {
    // 侧边卡片态：3D 立体发光玻璃球 + 内嵌微 V 光翼（一眼区别于 clash-pill）
    return (
      <span
        className="relative inline-flex h-[22px] w-[22px] shrink-0 items-center justify-center rounded-full transition-all duration-300"
        style={{
          background: `radial-gradient(circle at 34% 30%, #ffffffdd 0%, ${color} 46%, #143766 100%)`,
          boxShadow: `0 0 12px ${glow}, inset 0 -2px 5px rgba(0,0,0,0.35)`,
        }}
      >
        <svg
          width="11"
          height="11"
          viewBox="0 0 12 12"
          fill="none"
          aria-hidden="true"
          className="drop-shadow-[0_1px_2px_rgba(0,0,0,0.35)]"
        >
          <path
            d="M2.6 3.6L6 8.8L9.4 3.6"
            stroke="#ffffff"
            strokeWidth="1.9"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      </span>
    );
  }

  // 灵动岛态：清透玻璃方标 + 水平发光胶囊内嵌几何 V 翼标
  return (
    <span
      className="relative inline-flex h-[26px] w-[26px] shrink-0 items-center justify-center rounded-[8px] border transition-all duration-300"
      style={{
        background: `${color}1e`,
        borderColor: `${color}55`,
        boxShadow: `0 0 12px ${glow}`,
      }}
    >
      <svg
        width="18"
        height="14"
        viewBox="0 0 20 14"
        fill="none"
        aria-hidden="true"
      >
        <rect
          x="1.2"
          y="1.5"
          width="17.6"
          height="11"
          rx="5.5"
          stroke={color}
          strokeWidth="1.65"
        />
        <path
          d="M6.4 4.7L10 9.6L13.6 4.7"
          stroke={color}
          strokeWidth="1.85"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </svg>
    </span>
  );
}
