# 更新日志（Changelog）

本项目版本号遵循 [语义化版本（Semantic Versioning）](https://semver.org/zh-CN/)。

## [0.1.1] - 2026-12-23

### 新增与修复（Added & Fixed）
- **全面兼容 Xray 原生 TUN（v2rayN 8.x「旧版 TUN 保护 = Off」默认模式）**：
  - 同时只读解析 `binConfigs\configPre.json` 与 `binConfigs\config.json` 的 `tun` 入站与 `clash_api` 配置（兼容双核 sing-box、单核 sing-box 与 Xray 原生 TUN）；
  - 新增 Windows 原生 `GetIfTable2` Wintun 虚拟网卡实时字节计数器（严格排除 Clash/Mihomo/WireGuard/Tailscale 网卡以保持零冲突共存），Xray 原生 TUN 下不仅准确点亮 `TUN` 徽章与「运行中」状态，还直接提供每秒实时上传/下载网速；
  - 新增 `sing-box` 运行时的 `LocalPort + 6` Clash API 兜底探测，以及安装版 `%APPDATA%\v2rayN` 与程序目录分离场景的配置目录优先匹配。
- **彻底消除 Xray Info 日志刷屏**：
  - 本地混合端口存活探测改用 Windows 原生 `GetExtendedTcpTable` 静默查询 TCP LISTEN 表，不再每 2 秒发起 TCP 探活连接，彻底消灭 v2rayN 日志窗中的 `proxy/socks: Connection closed immediately, likely health check connection` 刷屏。

## [0.1.0] - 2026-12-21

### 新增（Added）
- **面向 Windows 版 v2rayN 8.x（Xray + sing-box 双核 / 单核）的完整适配**：
  - 零配置进程目录探测（`PROCESS_QUERY_LIMITED_INFORMATION` + `QueryFullProcessImageNameW` 兼容管理员提权与任意盘符绿色便携目录），兜底扫描注册表与常见目录；
  - 严格只读监听 `guiConfigs\guiNConfig.json`、`guiConfigs\guiNDB.db`（`SQLITE_OPEN_READ_ONLY` + `busy_timeout` 短连接）与 `binConfigs\configPre.json`；
  - 两层在线探测：仅开 Xray + 系统代理时通过主核进程与本地混合端口保持在线绝不误报离线；开启 TUN 时动态接入 sing-box Clash API 的 `/traffic` 实时网速、`/configs`（自动匹配 `mode-list` 大小写秒切 `Rule / Global / Direct`）与 `/connections` 活跃连接统计及一键清理；
  - 系统代理双轨协同（`RegNotifyChangeKeyValue` 零轮询监听 + `SystemProxySet/Clear` 热键优先 + 注册表直连兜底），TUN 诚实状态卡片点击一键呼出 v2rayN（优先 `ShowForm` 热键绕过 UIPI）；
  - 智能自适应信息卡：存在带 `Subscription-Userinfo` 流量头远程 `SubItem` 时展示订阅余量进度条、圆环与多订阅速览抽屉；自建单节点场景自动切换为「当前节点与路由信息卡」（节点别名、协议标签、延迟、活动路由规则集与连接清理）。
- **继承并隔离 `clash-pill` 零闪烁双形态毛玻璃引擎**：
  - 独立产品标识 `io.github.lunarx0246.v2rayn-pill`、独立配置目录、独立托盘与单实例互斥锁，可与 `clash-pill` 无冲突共存；
  - 固定 `680 × 568` 透明画布 + 90ms 防白闪 + 单外壳 `MorphShell` + 无锁 16ms Win32 鼠标穿透与 `outside-click` 收起 + 三档 WebView2 原生矢量缩放 + 双形态（灵动岛 / 侧边微卡片）+ 专属 `V`-胶囊品牌徽标与多分辨率 Windows 图标。
