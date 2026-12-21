/**
 * 剩余流量 SVG 小圆环组件（用于存在远程订阅流量头时的灵动岛收起态）
 */

interface TrafficRingProps {
  remainPercent: number;
  size?: number;
}

export function TrafficRing({ remainPercent, size = 16 }: TrafficRingProps) {
  const clamped = Math.min(100, Math.max(0, remainPercent));
  const strokeWidth = 2.2;
  const radius = (size - strokeWidth) / 2;
  const circumference = 2 * Math.PI * radius;
  const dashOffset = circumference * (1 - clamped / 100);

  const ringColor =
    clamped > 30 ? "#3898f8" : clamped > 10 ? "#f59e0b" : "#f43f5e";

  return (
    <svg
      width={size}
      height={size}
      viewBox={`0 0 ${size} ${size}`}
      className="-rotate-90 shrink-0"
      aria-label={`剩余流量 ${clamped.toFixed(1)}%`}
    >
      <circle
        cx={size / 2}
        cy={size / 2}
        r={radius}
        fill="none"
        stroke="var(--glass-track)"
        strokeWidth={strokeWidth}
      />
      <circle
        cx={size / 2}
        cy={size / 2}
        r={radius}
        fill="none"
        stroke={ringColor}
        strokeWidth={strokeWidth}
        strokeLinecap="round"
        strokeDasharray={circumference}
        strokeDashoffset={dashOffset}
        style={{
          transition: "stroke-dashoffset 0.45s ease, stroke 0.3s ease",
          filter: `drop-shadow(0 0 3px ${ringColor})`,
        }}
      />
    </svg>
  );
}
