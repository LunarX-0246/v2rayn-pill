# 二次开发、架构说明与构建指南

本文档面向希望参与贡献、二次定制或本地编译打包 `v2rayn-pill` 的开发者。

---

## 一、技术栈总览

- **桌面容器与系统层**：[Tauri v2](https://v2.tauri.app/) + Rust (`tokio`, `tokio-tungstenite`, `reqwest`, `notify`, `rusqlite [bundled]`, `windows 0.58`)
- **前端界面与动效**：React 18 + TypeScript + Tailwind CSS v4 + Framer Motion + Zustand + Lucide Icons
- **构建工具**：Vite 6（开发端口 `1421`，与 `clash-pill` 的 `1420` 隔离）+ Cargo (MSVC)

---

## 二、目录结构与模块职责

```text
v2rayn-pill/
├── .github/workflows/
│   ├── ci.yml                          # Push / PR 自动校验前端构建与 Rust 编译
│   └── release.yml                     # 推送 v* 标签自动打包 NSIS 安装包 + 绿色便携 zip
├── docs/
│   └── DEVELOPMENT.md                  # 本文档
├── src/                                # 前端渲染层
│   ├── components/
│   │   ├── BrandMark.tsx               # 发光状态灯、V-翼胶囊方标、3D V-光球与加粗 SVG 网速箭头
│   │   ├── GlassToggle.tsx             # 毛玻璃系统代理开关与诚实边界 TUN 状态瓷砖
│   │   ├── ModeSegmented.tsx           # 规则/全局/直连 弹簧滑块（支持 TUN 关闭只读降级）
│   │   ├── NodeRoutingCard.tsx         # 当前节点、协议、延迟、路由规则集与连接清理信息卡
│   │   ├── PillView.tsx                # 灵动岛横向态（42px 固定等宽胶囊 + 576px 两排展开面板）
│   │   ├── SideView.tsx                # 侧边微卡片态（162×54 双行微卡 + 336px 四段竖向卡片）
│   │   ├── SubscriptionCard.tsx        # 远程订阅流量进度卡片 + 多订阅余量速览抽屉（只读刷新）
│   │   ├── TrafficRing.tsx             # 剩余流量 SVG 圆环
│   │   └── SettingsPanel.tsx           # 原位毛玻璃内嵌设置面板
│   ├── services/
│   │   └── tauriBridge.ts              # 前端与 Rust 后端 IPC 封装（纯浏览器预览自动降级）
│   ├── stores/
│   │   └── useAppStore.ts              # Zustand 全局运行态、乐观合并保护与 220ms 防抖设置写盘
│   ├── styles/
│   │   └── index.css                   # 无外阴影、无 backdrop-filter 的浅/深色毛玻璃令牌
│   ├── types/
│   │   └── index.ts                    # 与 Rust 后端严格对齐的 TypeScript 契约
│   ├── utils/
│   │   └── format.ts                   # K/s 紧凑网速、KB/s 完整网速、流量体积、延迟色与到期日格式化
│   └── App.tsx                         # 单外壳一体形变 MorphShell 根容器（anchorSide 真相源）
└── src-tauri/                          # Rust 后端与 Windows 原生层
    ├── Cargo.toml                      # 库名 v2rayn_pill_lib，启用 rusqlite(bundled) 与 windows 0.58
    ├── tauri.conf.json                 # 固定 680×568 透明无阴影窗口、独立 identifier 与 NSIS 配置
    ├── capabilities/default.json       # 最小窗口与自启权限集合
    ├── icons/                          # 专属 SVG 源文件及 32/128/256 PNG 与多分辨率 ICO
    └── src/
        ├── config/app_settings.rs      # 独立 %APPDATA%\io.github.lunarx0246.v2rayn-pill 原子持久化
        ├── core/
        │   ├── discovery.rs            # 进程路径探测、guiNConfig/configPre 解析与只读 SQLite 查询
        │   ├── clash_api.rs            # sing-box Clash API 客户端（mode-list 大小写匹配 + /connections）
        │   ├── traffic_ws.rs           # 两层在线探测 + /traffic WS 实时网速 + /connections 轮询
        │   ├── config_watcher.rs       # notify 监听 guiConfigs 与 binConfigs 变更（支持动态切换目录）
        │   └── subscription_refresh.rs # 远程 SubItem Subscription-Userinfo 响应头轻量只读刷新
        ├── system/
        │   ├── proxy_win.rs            # Windows 系统代理注册表读写与 RegNotifyChangeKeyValue 零轮询监听
        │   ├── v2rayn_sync.rs          # GlobalHotkeys SendInput 扫描码触发与跨权限呼出 v2rayN 主窗口
        │   ├── window_dock.rs          # WS_EX_TOOLWINDOW、无锁 16ms 穿透守护、多屏吸附与零瞬移补偿
        │   └── tray.rs                 # 原生 Windows 系统托盘菜单（ID: v2rayn-pill-tray）
        ├── commands.rs                 # 全部 Tauri Commands（含乐观保护锁与原生 DirectWrite 缩放）
        └── lib.rs                      # 应用装配、90ms 延迟显窗防白闪与五大后台守护任务启动
```

---

## 三、针对 v2rayN 8.x 的关键架构与防坑设计

1. **严格只读与短连接防锁冲突**
   - 对 v2rayN 目录下的 `guiConfigs\guiNConfig.json`、`guiConfigs\guiNDB.db`、`binConfigs\configPre.json` 与 `binConfigs\config.json` 始终严格只读。
   - SQLite 使用 `OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX` + `busy_timeout(250ms)` + `PRAGMA query_only = ON` 打开，查询 `ProfileItem`、`ProfileExItem`、`RoutingItem`、`SubItem` 后立即释放连接句柄，绝不长时间持有文件锁。
2. **跨提权边界的零配置目录探测**
   - v2rayN 开启 TUN 时常以管理员权限运行，普通 `PROCESS_QUERY_INFORMATION` 会被拒绝访问。`discovery.rs` 使用 `CreateToolhelp32Snapshot` + `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` + `QueryFullProcessImageNameW` 获取任意盘符下的 `v2rayN.exe` 绝对路径，无需手动配置。
3. **两层连通性探测**
   - **第 1 层**：`v2rayN.exe / xray.exe / sing-box.exe` 进程存活且 `127.0.0.1:{Inbound[0].LocalPort}` TCP 连通 -> `connected = true`（`channel = "local-port"`），关闭 TUN 仅开系统代理时绝不误报离线。
   - **第 2 层**：动态读取 `configPre.json` 中 `experimental.clash_api.external_controller`（如 `127.0.0.1:10814`），`GET /configs` 成功后切换至 `channel = "clash-api"` 并建立 `ws://{controller}/traffic` 订阅实时网速。
   - **sing-box 差异处理**：实测 sing-box `GET /configs` 返回的 `tun` 为 `null`、`mixed-port` 为 `0`、`mode-list` 为首字母大写的 `["Rule", "Global", "Direct"]`。因此 TUN 状态由「Clash API 存活 + `TunModeItem.EnableTun` / `configPre.json` tun 入站」联合判定，本地端口取自 `guiNConfig.json`，`PATCH /configs` 时自动按 `mode-list` 原始大小写提交确保命中 `clash_mode` 规则。
4. **零冲突协同边界**
   - **系统代理**：注册表 `RegNotifyChangeKeyValue` 零轮询监听保证 100% 真实；切换时优先检测 `GlobalHotkeys` 是否同时绑定 `SystemProxySet (2)` 与 `SystemProxyClear (1)`，将 v2rayN 8.x（Avalonia UI）写入的 `Avalonia.Input.Key` 枚举值自动转换为 Win32 虚拟键码后通过 `SendInput` + `MapVirtualKeyW` 硬件扫描码触发，未绑定时直连注册表并广播 `InternetSetOptionW`。
   - **TUN 网卡**：因 v2rayN 无外部 TUN 热开关接口，绝不强行改写配置或杀进程重启，点击瓷砖提示并呼出 v2rayN 主窗口。
   - **一键呼出主窗**：优先触发 `ShowForm (0)` 全局热键（绕过管理员 UIPI 限制），其次枚举归属 `v2rayN.exe` PID 且带 `WS_CAPTION` 的窗口恢复置前，最后通过定位到的 `v2rayN.exe` 路径单实例唤起。
5. **零闪烁单外壳与无锁鼠标穿透**
   - 完整沿用 `clash-pill` 固定 `680 × 568` 透明画布、90ms 延迟显窗、单 `.glass-surface` 外壳形变、16ms 无锁 Win32 穿透守护、`outside-click` 外部点击收起、无外层 `backdrop-filter` / 无外围投影、WebView2 `set_zoom` 原生矢量缩放与原子 Zustand 选择器，杜绝掉帧、闪白与位置瞬移。

---

## 四、常用本地开发与构建命令

```powershell
# 安装前端依赖
npm install

# 浏览器纯前端快速调试（自动加载演示数据，端口 1421）
npm run dev

# 完整 Tauri 桌面端实时调试（自动连接本机 v2rayN）
npm run tauri:dev

# TypeScript 类型检查 + Vite 前端生产构建
npm run build

# Rust 后端编译与静态检查
cargo check --manifest-path src-tauri/Cargo.toml

# 打包发布版（NSIS 安装包 + 独立便携 exe）
npm run tauri:build
```

打包产物路径：
- 独立便携可执行文件：`src-tauri/target/release/v2rayn-pill.exe`
- Windows NSIS 安装包：`src-tauri/target/release/bundle/nsis/v2rayn-pill_<version>_x64-setup.exe`
