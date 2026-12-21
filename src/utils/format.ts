/**
 * 网速、流量体积、节点延迟与订阅到期时间的统一格式化工具
 */

import type { SubscriptionInfo } from "@/types";

/** 格式化实时网速（紧凑版，最小单位 K/s，用于收起态超薄胶囊，如 "0.0K/s"、"12K/s"、"4.8M/s"） */
export function formatCompactSpeed(bytesPerSec: number): string {
  const v = Math.max(0, Number.isFinite(bytesPerSec) ? bytesPerSec : 0);
  const kb = v / 1024;
  if (kb < 1024) {
    return kb < 10 ? `${kb.toFixed(1)}K/s` : `${Math.round(kb)}K/s`;
  }
  const mb = kb / 1024;
  if (mb < 1024) {
    return mb < 100 ? `${mb.toFixed(1)}M/s` : `${Math.round(mb)}M/s`;
  }
  const gb = mb / 1024;
  return `${gb.toFixed(2)}G/s`;
}

/** 格式化实时网速（完整版，最小单位 KB/s，用于展开态面板） */
export function formatFullSpeed(bytesPerSec: number): string {
  const v = Math.max(0, Number.isFinite(bytesPerSec) ? bytesPerSec : 0);
  const kb = v / 1024;
  if (kb < 1024) {
    return `${kb < 100 ? kb.toFixed(1) : Math.round(kb)} KB/s`;
  }
  const mb = kb / 1024;
  if (mb < 1024) {
    return `${mb < 100 ? mb.toFixed(1) : Math.round(mb)} MB/s`;
  }
  const gb = mb / 1024;
  return `${gb.toFixed(2)} GB/s`;
}

/** 格式化流量字节数（如 "2.29 GB"、"100 GB"） */
export function formatTrafficBytes(bytes: number): string {
  const v = Math.max(0, Number.isFinite(bytes) ? bytes : 0);
  const GB = 1024 ** 3;
  const TB = 1024 ** 4;
  const MB = 1024 ** 2;

  if (v >= TB) {
    const val = v / TB;
    return `${val >= 10 ? val.toFixed(1) : val.toFixed(2)} TB`;
  }
  if (v >= GB) {
    const val = v / GB;
    if (Math.abs(val - Math.round(val)) < 0.01) {
      return `${Math.round(val)} GB`;
    }
    return `${val >= 100 ? val.toFixed(1) : val.toFixed(2)} GB`;
  }
  if (v >= MB) {
    return `${(v / MB).toFixed(1)} MB`;
  }
  return `${Math.round(v / 1024)} KB`;
}

/** 根据节点延迟返回语义状态色（绿 / 琥珀 / 珊瑚红） */
export function getDelayColor(delayMs: number): string {
  if (delayMs <= 200) return "var(--status-ok)";
  if (delayMs <= 450) return "var(--status-warn)";
  return "var(--status-err)";
}

/** 计算订阅流量衍生指标（已用、剩余百分比、进度百分比、格式化的到期日） */
export function computeSubscriptionMetrics(sub: SubscriptionInfo | null) {
  if (!sub || sub.total <= 0) {
    return null;
  }
  const used = Math.max(0, sub.upload + sub.download);
  const usedRatio = Math.min(1, Math.max(0, used / sub.total));
  const remainPercent = Math.max(0, (1 - usedRatio) * 100);
  const usedPercent = Math.min(100, usedRatio * 100);

  let expireText: string | null = null;
  if (sub.expire && sub.expire > 0) {
    const date = new Date(sub.expire * 1000);
    if (!Number.isNaN(date.getTime())) {
      const y = date.getFullYear();
      const m = String(date.getMonth() + 1).padStart(2, "0");
      const d = String(date.getDate()).padStart(2, "0");
      expireText = `${y}-${m}-${d}`;
    }
  }

  return {
    name: sub.name || "远程订阅",
    used,
    total: sub.total,
    usedText: formatTrafficBytes(used),
    totalText: formatTrafficBytes(sub.total),
    usedPercent,
    remainPercent,
    remainPercentText: `${remainPercent.toFixed(1)}%`,
    expireText,
  };
}
