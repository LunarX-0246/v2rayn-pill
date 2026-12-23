<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="v2rayn-pill icon" width="84" height="84" />

# v2rayn-pill

**专为 Windows 版 v2rayN（8.x，Xray + sing-box 双核 / 单核架构）打造的双形态毛玻璃悬浮小组件**

[![License: MIT](https://img.shields.io/badge/License-MIT-3898f8.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11-0078d4.svg)](#安装与使用)
[![Built with Tauri v2](https://img.shields.io/badge/Built%20with-Tauri%20v2-ffc131.svg)](https://v2.tauri.app/)
[![v2rayN Core](https://img.shields.io/badge/Core-v2rayN%208.x%20%2F%20Xray%20%2B%20sing--box-2b82f2.svg)](https://github.com/2dust/v2rayN)

简体中文 · [二次开发与架构指南](docs/DEVELOPMENT.md) · [更新日志](CHANGELOG.md)

</div>

---

## 核心亮点

- **一眼看清 TUN 与系统代理真实状态（直击 v2rayN 托盘痛点）**
  - v2rayN 原生托盘图标仅随「系统代理」变红，仅开 TUN 不开系统代理时很难确认代理是否生效。`v2rayn-pill` 独立并行展示 `代理` / `TUN` 双徽章（代理在前、TUN 在后），结合 `binConfigs\configPre.json` 的 sing-box Clash API 存活状态与 `guiNConfig.json` 联合判定，真实状态一目了然。
- **两层连通性探测：仅用 Xray + 系统代理绝不误报「离线」**
  - **第 1 层（主核在线）**：自动枚举 `v2rayN.exe` / `xray.exe` / `sing-box.exe` 进程，并探测 `guiNConfig.json` 中 `Inbound[0].LocalPort`（默认 `10808`）本地混合端口连通性；关闭 TUN 仅开系统代理时稳稳保持在线态，清晰显示活动节点、延迟与当前路由规则集名称。
  - **第 2 层（TUN & sing-box Clash API）**：动态读取 `binConfigs\configPre.json` 的 `experimental.clash_api.external_controller`（绝不硬编码端口），自动接入 `ws://{controller}/traffic` 实时代理网速、支持 `Rule / Global / Direct` 秒切分流模式、实时统计代理/直连活跃连接数并支持一键清理活跃连接。
- **零配置便携目录探测 + 严格只读绝不损毁配置**
  - 通过 Win32 `PROCESS_QUERY_LIMITED_INFORMATION` + `QueryFullProcessImageNameW` 自动从运行中的 `v2rayN.exe`（含管理员提权运行）反推任意盘符绿色便携目录，并兜底扫描开机自启注册表与常见目录。
  - 对 `guiNConfig.json`、`guiNDB.db`、`configPre.json` 全程**严格只读**；SQLite 采用 `SQLITE_OPEN_READ_ONLY` + `busy_timeout` 短连接查询即用即关，绝不与运行中的 v2rayN 产生数据库写锁冲突。
- **智能自适应信息卡（自建单节点 & 机场订阅双场景均饱满）**
  - 当检测到带 `Subscription-Userinfo` 流量头的远程 `SubItem` 订阅时，自动展示订阅剩余流量圆环、进度条、到期日、悬停 `↻` 只读刷新与多订阅 `1/N ▾` 速览抽屉（订阅 URL 严格留在后端内存绝不外泄）。
  - 当使用自建单节点或无流量响应头的订阅时，原地智能切换为 **「当前节点与路由信息卡」**，清晰展示活动节点别名、协议标签（`VLESS` / `VMess` / `Trojan` / `Hysteria2` 等）、最新测试延迟、当前生效路由规则集名与活跃连接统计/清理入口。
- **双形态零闪烁毛玻璃引擎（与 `clash-pill` 严格隔离，可共存）**
  - **灵动岛横向态（Pill，默认）**：锁定屏幕顶部正中防误拖，默认顶距偏移 `32px`（避开浏览器标签栏）支持 `0~120px` 实时微调；收起态 `42px` 单行等宽 `0px` 不抖动，展开为 `576px` 两排控制面板。
  - **侧边微卡片态（Side）**：`162 × 54px` 双行微卡片，支持自由拖拽、左右 `64px` 自动吸附与多显示器安全归位；贴左锚定左上角向右下方展开，贴右与自由悬浮统一锚定右上角向左下方展开且松手零瞬移。
  - 固定 `680 × 568` 透明画布 + 无锁 16ms Win32 鼠标穿透守护 + `WS_EX_TOOLWINDOW` + 无 `backdrop-filter` / 无外阴影净边毛玻璃 + 三档 WebView2 原生 DirectWrite 矢量缩放（紧凑 `0.92x` / 舒适 `1.0x` / 偏大 `1.12x`）。
  - 独立应用标识 `io.github.lunarx0246.v2rayn-pill`、独立配置目录与单实例互斥锁，可与 `clash-pill` 在同一台电脑上无冲突共存。

---

## 安装与使用

### 方式一：从 Releases 直接下载（推荐）

前往 [GitHub Releases](https://github.com/LunarX-0246/v2rayn-pill/releases) 下载最新版本：

- **安装版**：`v2rayn-pill_x.x.x_x64-setup.exe`（标准 Windows 安装向导，支持一键卸载）
- **便携版**：`v2rayn-pill_x.x.x_x64-portable.zip`（解压后直接双击 `v2rayn-pill.exe` 运行）

> **运行要求**：Windows 10 (1903+) 或 Windows 11 64 位（Windows 11 已自带 WebView2 Runtime），并已运行 [v2rayN 8.x](https://github.com/2dust/v2rayN)（绿色便携版或安装版均可）。

### 方式二：配置热键实现系统代理托盘红/蓝图标 100% 同步（推荐）

`v2rayn-pill` 开箱即可运行（系统代理未绑定热键时会自动通过 Windows 注册表 + `InternetSetOptionW` 广播秒级生效）。若希望在小组件切换「系统代理」时，**v2rayN 主界面下拉框与右下角托盘红/蓝图标实时同步变化**，并可在 v2rayN 管理员提权模式下稳定一键呼出主窗口，只需在 v2rayN 中配置一次热键：

1. 打开 v2rayN → **设置** → **全局热键设置**；
2. 绑定以下 3 项不常用快捷键（例如 `Ctrl+Alt+Shift+V/S/C`）：
   - **显示主界面**（`ShowForm`）
   - **清除系统代理**（`SystemProxyClear`）
   - **自动配置系统代理**（`SystemProxySet`）
3. 点击 **确定** 并**重启一次 v2rayN** 使热键生效；`v2rayn-pill` 会自动监听 `guiNConfig.json` 识别热键（可在设置页查看 `热键同步 (3/3)` 蓝色徽章）。

### 快捷操作速览

| 操作 | 效果 |
| :--- | :--- |
| 设置页 / 托盘切换「灵动岛 / 侧边卡」 | 在顶部居中锁定灵动岛与可自由拖拽双行侧边微卡片之间一键切换 |
| 右键点击悬浮窗 / 点击右上角齿轮 | 原位开关内嵌设置面板（形态、悬停/点击展开、浅/深色、界面大小、顶距偏移、玻璃浓度等） |
| 打开设置页后点击外部任意区域 / 按 `Esc` | 平滑收起设置页回到胶囊态（单纯鼠标移出不会误关） |
| 点击「TUN 网卡」瓷砖 | 诚实展示 TUN 运行态（绝不强改 v2rayN 配置），点击弹出提示并一键呼出 v2rayN 主窗口左下角切换 |
| 点击节点信息卡右侧垃圾桶 /「清理」 | TUN 开启时一键调用 sing-box `DELETE /connections` 清理活跃连接 |
| 点击右上角外链小图标 | 优先走 `ShowForm` 热键（兼容管理员提权）一键呼出 / 恢复 v2rayN 主窗口 |
| 单击 / 右键系统托盘图标 | 单击快速显隐悬浮窗；右键重置位置、切换模式/形态、打开 v2rayN、退出程序 |

---

## 常见问题排查（FAQ）

<details>
<summary><b>1. 为什么在 Xray 原生 TUN 或关闭 TUN 时，规则 / 全局 / 直连按钮是只读的？</b></summary>

- **Xray 原生 TUN（v2rayN 8.x「Tun 模式设置 → 旧版 TUN 保护 = Off」）**：`v2rayn-pill` 会自动点亮 `TUN` 徽章并通过 Windows 原生 Wintun 虚拟网卡计数器显示实时上下行网速；但因 Xray 原生 TUN 不暴露 Clash API，无法热切 `Rule/Global/Direct` 模式（若希望在悬浮窗里秒切模式并管理活跃连接，在 v2rayN「参数设置 → Tun 模式设置」中开启 **「旧版 TUN 保护」** 切为 `sing-box` TUN 即可）。
- **关闭 TUN（仅 Xray + 系统代理）**：底层无虚拟网卡与 Clash API，`v2rayn-pill` 仍通过本地端口静默探测保持「在线」并正常控制系统代理、展示当前节点与路由规则集，网速优雅显示 `--`。
</details>

<details>
<summary><b>2. 为什么点击「TUN 网卡」不会直接开关 TUN，而是呼出 v2rayN 主窗口？</b></summary>

v2rayN 未提供外部 API 或全局热键来热开关 TUN 网卡。为了严格遵守只读原则、绝不强行篡改 `guiNConfig.json` 或暴力杀进程重启 v2rayN 引发配置损坏，`v2rayn-pill` 诚实呈现 TUN 真实运行态并在点击时一键唤起 v2rayN，让你在主窗口左下角原生安全切换。
</details>

<details>
<summary><b>3. 如果 v2rayN 放在自定义路径或未启动导致自动探测失败怎么办？</b></summary>

打开 `v2rayn-pill` 设置 → 展开底部「高级：自定义 v2rayN 目录 / Clash API 地址」→ 填入你的 v2rayN 根目录（如 `D:\Software\V2RayN`），点击顶部状态徽章重新探测即可。
</details>

---

## 本地开发与构建

完整架构说明与模块解析请查阅 **[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md)**。

```powershell
# 1. 安装前端依赖
npm install

# 2. 启动本地开发模式（前端热重载 + Rust 桌面窗口）
npm run tauri:dev

# 3. 校验 TypeScript + Vite 前端构建与 Rust 后端编译
npm run build
cargo check --manifest-path src-tauri/Cargo.toml

# 4. 打包 Windows 发布版（NSIS 安装包 + 独立便携 exe）
npm run tauri:build
```

---

## 开源协议

本项目基于 [MIT License](LICENSE) 开源。
