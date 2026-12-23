/**
 * 轻量内嵌设置面板组件（在当前毛玻璃悬浮窗内原位切换，不额外弹出系统窗）
 * 打开后鼠标移出不会误关，点击外部任意区域或按 Esc 才收起。
 */

import { useState } from "react";
import { ArrowLeft, ChevronDown, ChevronUp, RefreshCw } from "lucide-react";
import type {
  AppSettings,
  ExpandTrigger,
  LayoutPreference,
  RuntimeStatus,
  ThemeMode,
  UiScale,
} from "@/types";

interface SettingsPanelProps {
  settings: AppSettings;
  status: RuntimeStatus;
  draggable: boolean;
  onUpdate: (patch: Partial<AppSettings>) => void;
  onBack: () => void;
  onReconnect: () => void;
  onOpenV2rayn: () => void;
  onHeaderMouseDown: (e: React.MouseEvent) => void;
}

function OptionTabs<T extends string>({
  value,
  options,
  onChange,
}: {
  value: T;
  options: { value: T; label: string }[];
  onChange: (next: T) => void;
}) {
  return (
    <div
      className="inline-flex rounded-full border p-[2px]"
      style={{
        background: "var(--glass-tile-bg)",
        borderColor: "var(--glass-border)",
      }}
    >
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            onClick={() => onChange(opt.value)}
            className="cursor-pointer rounded-full px-2.5 py-[3.5px] text-[13.5px] font-medium transition-all"
            style={{
              background: active
                ? "linear-gradient(135deg, #56b4ff 0%, #2b82f2 100%)"
                : "transparent",
              color: active ? "#ffffff" : "var(--text-secondary)",
            }}
          >
            {opt.label}
          </button>
        );
      })}
    </div>
  );
}

function MiniSwitch({
  checked,
  onChange,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <button
      type="button"
      onClick={() => onChange(!checked)}
      className="relative flex h-[20px] w-[36px] shrink-0 cursor-pointer items-center rounded-full p-[2px] transition-colors"
      style={{
        background: checked ? "#3898f8" : "var(--switch-off-bg)",
      }}
    >
      <span
        className={`h-[16px] w-[16px] rounded-full bg-white shadow transition-transform ${
          checked ? "translate-x-[16px]" : "translate-x-0"
        }`}
      />
    </button>
  );
}

export function SettingsPanel({
  settings,
  status,
  draggable,
  onUpdate,
  onBack,
  onReconnect,
  onOpenV2rayn,
  onHeaderMouseDown,
}: SettingsPanelProps) {
  const [showAdvanced, setShowAdvanced] = useState(false);

  const channelText =
    status.channel === "clash-api"
      ? "双核在线"
      : status.channel === "xray-tun"
        ? "Xray TUN"
        : status.channel === "local-port"
          ? "主核在线"
          : "内核未连接";

  const channelDetail = [
    status.coreLabel,
    status.endpointLabel,
    status.v2raynDirFound ? `目录：${status.v2raynDirLabel}` : "未定位到 v2rayN 目录",
  ]
    .filter(Boolean)
    .join(" · ");

  const isProxyHotkeySynced = status.systemProxySync === "hotkey";

  return (
    <div className="flex h-[456px] w-[372px] flex-col p-3">
      {/* 顶部标题栏（仅侧边模式下允许拖拽） */}
      <div
        onMouseDown={draggable ? onHeaderMouseDown : undefined}
        className={`mb-2 flex items-center justify-between pb-2 ${
          draggable ? "cursor-grab active:cursor-grabbing" : ""
        }`}
        style={{ borderBottom: "1px solid var(--glass-divider)" }}
      >
        <div className="flex items-center gap-2">
          <button
            type="button"
            onMouseDown={(e) => e.stopPropagation()}
            onClick={onBack}
            title="返回主面板"
            className="flex h-[26px] w-[26px] cursor-pointer items-center justify-center rounded-full transition-colors hover:bg-white/10"
            style={{ color: "var(--text-primary)" }}
          >
            <ArrowLeft className="h-[15px] w-[15px]" />
          </button>
          <span
            className="text-[16.5px] font-semibold"
            style={{ color: "var(--text-primary)" }}
          >
            v2rayn-pill 设置
          </span>
        </div>

        {/* 两层运行状态与一键重新探测 */}
        <button
          type="button"
          onMouseDown={(e) => e.stopPropagation()}
          onClick={onReconnect}
          title={`${channelDetail}（点击重新探测）`}
          className="inline-flex cursor-pointer items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[13px] font-medium transition-colors hover:bg-white/10"
          style={{
            background: "var(--badge-bg)",
            borderColor: "var(--badge-border)",
            color: status.connected ? "var(--status-ok)" : "var(--status-err)",
          }}
        >
          <span
            className="h-1.5 w-1.5 rounded-full"
            style={{
              backgroundColor: status.connected
                ? "var(--status-ok)"
                : "var(--status-err)",
            }}
          />
          <span>{channelText}</span>
          <RefreshCw className="h-3 w-3 opacity-80" />
        </button>
      </div>

      {/* 可滚动设置项区域 */}
      <div
        className="thin-scroll flex flex-col gap-2.5 overflow-y-auto pr-0.5 text-[15px] font-medium"
        onMouseDown={(e) => e.stopPropagation()}
      >
        {/* 形态模式 */}
        <div className="flex items-center justify-between">
          <span style={{ color: "var(--text-secondary)" }}>悬浮形态</span>
          <OptionTabs<LayoutPreference>
            value={settings.layoutPreference === "side" ? "side" : "pill"}
            options={[
              { value: "pill", label: "灵动岛" },
              { value: "side", label: "侧边卡" },
            ]}
            onChange={(layoutPreference) => onUpdate({ layoutPreference })}
          />
        </div>

        {/* 展开/收起触发方式 */}
        <div className="flex items-center justify-between">
          <span style={{ color: "var(--text-secondary)" }}>展开方式</span>
          <OptionTabs<ExpandTrigger>
            value={settings.expandTrigger}
            options={[
              { value: "hover", label: "悬停展开" },
              { value: "click", label: "点击展开" },
            ]}
            onChange={(expandTrigger) => onUpdate({ expandTrigger })}
          />
        </div>

        {/* 主题外观（仅手动浅色 / 深色） */}
        <div className="flex items-center justify-between">
          <span style={{ color: "var(--text-secondary)" }}>外观主题</span>
          <OptionTabs<ThemeMode>
            value={settings.theme === "dark" ? "dark" : "light"}
            options={[
              { value: "light", label: "浅色" },
              { value: "dark", label: "深色" },
            ]}
            onChange={(theme) => onUpdate({ theme })}
          />
        </div>

        {/* 界面大小（WebView2 原生 DirectWrite 矢量缩放） */}
        <div className="flex items-center justify-between">
          <span style={{ color: "var(--text-secondary)" }}>界面大小</span>
          <OptionTabs<UiScale>
            value={settings.uiScale || "normal"}
            options={[
              { value: "compact", label: "紧凑" },
              { value: "normal", label: "舒适" },
              { value: "large", label: "偏大" },
            ]}
            onChange={(uiScale) => onUpdate({ uiScale })}
          />
        </div>

        {/* 毛玻璃透明度调节 */}
        <div className="flex items-center justify-between gap-3">
          <span style={{ color: "var(--text-secondary)" }}>
            玻璃浓度 ({Math.round(settings.glassOpacity * 100)}%)
          </span>
          <input
            type="range"
            min={0.65}
            max={0.98}
            step={0.01}
            value={settings.glassOpacity}
            onChange={(e) =>
              onUpdate({ glassOpacity: parseFloat(e.target.value) })
            }
            className="glass-range w-[148px]"
          />
        </div>

        {/* 灵动岛顶距偏移（默认 32px 避开浏览器标签栏） */}
        {settings.layoutPreference !== "side" && (
          <div className="flex items-center justify-between gap-3">
            <span style={{ color: "var(--text-secondary)" }}>
              顶距偏移 ({Math.round(settings.pillTopOffset)}px)
            </span>
            <input
              type="range"
              min={0}
              max={120}
              step={2}
              value={settings.pillTopOffset}
              onChange={(e) =>
                onUpdate({ pillTopOffset: parseFloat(e.target.value) })
              }
              className="glass-range w-[148px]"
            />
          </div>
        )}

        <div
          className="my-0.5 h-px w-full"
          style={{ background: "var(--glass-divider)" }}
        />

        {/* 窗口行为开关 */}
        <div className="flex items-center justify-between">
          <span style={{ color: "var(--text-secondary)" }}>窗口始终置顶</span>
          <MiniSwitch
            checked={settings.alwaysOnTop}
            onChange={(alwaysOnTop) => onUpdate({ alwaysOnTop })}
          />
        </div>

        <div className="flex items-center justify-between">
          <span style={{ color: "var(--text-secondary)" }}>开机自动启动</span>
          <MiniSwitch
            checked={settings.autoStart}
            onChange={(autoStart) => onUpdate({ autoStart })}
          />
        </div>

        {/* 订阅余量定时静默刷新间隔（兼容远程 SubItem） */}
        <div className="flex items-center justify-between">
          <span style={{ color: "var(--text-secondary)" }}>余量自动刷新</span>
          <OptionTabs<string>
            value={String(settings.subRefreshIntervalMins || 0)}
            options={[
              { value: "0", label: "关闭" },
              { value: "30", label: "30分" },
              { value: "60", label: "60分" },
            ]}
            onChange={(val) =>
              onUpdate({ subRefreshIntervalMins: Number(val) })
            }
          />
        </div>

        {/* v2rayN 热键与托盘同步状态卡片 */}
        <div
          className="mt-0.5 flex flex-col gap-1.5 rounded-xl border p-2.5 text-[13px] font-normal"
          style={{
            borderColor: "var(--glass-border)",
            background: "var(--glass-tile-bg)",
          }}
        >
          <div className="flex items-center justify-between gap-2">
            <span
              className="font-semibold"
              style={{ color: "var(--text-primary)" }}
            >
              v2rayN 热键与托盘同步
            </span>
            <span
              className="shrink-0 rounded-full px-2 py-[1px] text-[12px] font-semibold"
              style={{
                background: isProxyHotkeySynced
                  ? "var(--status-ok-bg)"
                  : "var(--status-warn-bg)",
                color: isProxyHotkeySynced
                  ? "var(--status-ok)"
                  : "var(--status-warn)",
              }}
            >
              {isProxyHotkeySynced
                ? `热键同步 (${status.syncedHotkeysCount}/3)`
                : `注册表直连 (${status.syncedHotkeysCount}/3)`}
            </span>
          </div>

          <p
            className="leading-relaxed"
            style={{ color: "var(--text-secondary)" }}
          >
            {isProxyHotkeySynced
              ? status.showFormHotkeyBound
                ? "已识别系统代理双热键与显隐窗口热键，切换系统代理与呼出主窗将与 v2rayN 托盘 100% 实时同步。"
                : "已识别系统代理双热键（托盘红蓝图标实时同步）；建议顺手绑定「显示/隐藏主窗」热键以兼容管理员权限呼出。"
              : "在 v2rayN「设置 → 全局热键设置」绑定清除/自动配置系统代理热键，可让托盘红蓝图标实时同步。"}
          </p>

          {status.v2raynDirFound && (
            <div
              className="truncate text-[11.5px]"
              style={{ color: "var(--text-muted)" }}
              title={status.v2raynDirLabel}
            >
              已探测目录：{status.v2raynDirLabel}（端口 {status.localPort}）
            </div>
          )}

          {(!isProxyHotkeySynced || !status.showFormHotkeyBound) && (
            <button
              type="button"
              onClick={onOpenV2rayn}
              className="mt-0.5 self-start cursor-pointer rounded-lg border px-2.5 py-1 text-[12px] font-medium transition-colors hover:bg-white/10"
              style={{
                borderColor: "var(--glass-border)",
                color: "var(--text-primary)",
              }}
            >
              打开 v2rayN 配置热键 →
            </button>
          )}
        </div>

        {/* 可折叠的高级目录与 Clash API 覆盖项 */}
        <button
          type="button"
          onClick={() => setShowAdvanced((v) => !v)}
          className="mt-0.5 flex cursor-pointer items-center justify-between rounded-lg px-1 py-1 text-[13.5px] font-normal transition-colors hover:bg-white/5"
          style={{ color: "var(--text-muted)" }}
        >
          <span>高级：自定义 v2rayN 目录 / Clash API 地址</span>
          {showAdvanced ? (
            <ChevronUp className="h-3.5 w-3.5" />
          ) : (
            <ChevronDown className="h-3.5 w-3.5" />
          )}
        </button>

        {showAdvanced && (
          <div
            className="flex flex-col gap-2 rounded-xl border p-2.5 text-[12.5px]"
            style={{
              borderColor: "var(--glass-border)",
              background: "var(--glass-tile-bg)",
            }}
          >
            <label className="flex flex-col gap-1">
              <span style={{ color: "var(--text-secondary)" }}>
                v2rayN 安装/便携目录（留空自动从运行进程探测）
              </span>
              <input
                type="text"
                placeholder="例如 D:\Software\V2RayN"
                value={settings.customV2raynDir}
                onChange={(e) => onUpdate({ customV2raynDir: e.target.value })}
                className="rounded-lg border px-2.5 py-1.5 text-[12.5px] outline-none"
                style={{
                  background: "var(--input-bg)",
                  borderColor: "var(--glass-border)",
                  color: "var(--text-primary)",
                }}
              />
            </label>

            <label className="flex flex-col gap-1">
              <span style={{ color: "var(--text-secondary)" }}>
                sing-box Clash API 覆盖地址（留空自动读取 configPre.json）
              </span>
              <input
                type="text"
                placeholder="例如 http://127.0.0.1:10814"
                value={settings.customControllerUrl}
                onChange={(e) =>
                  onUpdate({ customControllerUrl: e.target.value })
                }
                className="rounded-lg border px-2.5 py-1.5 text-[12.5px] outline-none"
                style={{
                  background: "var(--input-bg)",
                  borderColor: "var(--glass-border)",
                  color: "var(--text-primary)",
                }}
              />
            </label>

            <label className="flex flex-col gap-1">
              <span style={{ color: "var(--text-secondary)" }}>
                Clash API Secret（可选）
              </span>
              <input
                type="password"
                placeholder="留空则自动读取 configPre.json"
                value={settings.customSecret}
                onChange={(e) => onUpdate({ customSecret: e.target.value })}
                className="rounded-lg border px-2.5 py-1.5 text-[12.5px] outline-none"
                style={{
                  background: "var(--input-bg)",
                  borderColor: "var(--glass-border)",
                  color: "var(--text-primary)",
                }}
              />
            </label>
          </div>
        )}
      </div>
    </div>
  );
}
