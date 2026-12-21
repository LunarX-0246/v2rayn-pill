//! 小组件自身配置（AppSettings）的数据模型与原子持久化模块
//! 配置文件路径：%APPDATA%\io.github.lunarx0246.v2rayn-pill\settings.json
//! 与 clash-pill 严格目录隔离，两者可在同一台 Windows 设备上无冲突共存。

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// 应用持久化配置结构（字段名采用 camelCase 与前端 TypeScript 严格对齐）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    /// 形态模式："pill" | "side"
    #[serde(default = "default_layout")]
    pub layout_preference: String,
    /// 展开/收起交互方式："hover" | "click"
    #[serde(default = "default_expand_trigger")]
    pub expand_trigger: String,
    /// 主题模式："light" | "dark"（默认浅色）
    #[serde(default = "default_theme")]
    pub theme: String,
    /// 界面大小档位："compact"（紧凑 0.92x） | "normal"（舒适 1.0x） | "large"（偏大 1.12x）
    #[serde(default = "default_ui_scale")]
    pub ui_scale: String,
    /// 毛玻璃基底不透明度（0.65 ~ 0.98，默认 0.91 清透实感不发虚）
    #[serde(default = "default_glass_opacity")]
    pub glass_opacity: f64,
    /// 是否窗口始终置顶
    #[serde(default = "default_true")]
    pub always_on_top: bool,
    /// 是否启用开机自启
    #[serde(default)]
    pub auto_start: bool,
    /// 当前停靠边缘："top" | "left" | "right" | "free"
    #[serde(default = "default_dock_edge")]
    pub dock_edge: String,
    /// 记忆的窗口逻辑坐标 X
    #[serde(default)]
    pub pos_x: Option<f64>,
    /// 记忆的窗口逻辑坐标 Y
    #[serde(default)]
    pub pos_y: Option<f64>,
    /// 灵动岛模式距离屏幕顶部的垂直偏移（逻辑像素，默认 32px，避开浏览器标签栏并对齐网址栏）
    #[serde(default = "default_pill_top_offset")]
    pub pill_top_offset: f64,
    /// 订阅余量定时静默刷新间隔（分钟）：0 = 关闭，30 / 60 = 定时只读拉取
    #[serde(default)]
    pub sub_refresh_interval_mins: u32,
    /// 自定义 v2rayN 目录（留空则自动探测运行进程与常见路径）
    #[serde(default)]
    pub custom_v2rayn_dir: String,
    /// 手动覆盖 sing-box Clash API 外部控制器地址（如 http://127.0.0.1:10814）
    #[serde(default)]
    pub custom_controller_url: String,
    /// 手动覆盖外部控制器 Secret（可选）
    #[serde(default)]
    pub custom_secret: String,
}

fn default_layout() -> String {
    "pill".to_string()
}
fn default_expand_trigger() -> String {
    "hover".to_string()
}
fn default_theme() -> String {
    "light".to_string()
}
fn default_ui_scale() -> String {
    "normal".to_string()
}

/// 将界面大小档位映射为 WebView2 原生 DirectWrite 矢量缩放倍率（文字锐利不发虚）
pub fn ui_scale_factor(scale: &str) -> f64 {
    match scale {
        "compact" => 0.92,
        "large" => 1.12,
        _ => 1.0,
    }
}

fn default_glass_opacity() -> f64 {
    0.91
}
fn default_true() -> bool {
    true
}
fn default_dock_edge() -> String {
    "top".to_string()
}
fn default_pill_top_offset() -> f64 {
    32.0
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            layout_preference: default_layout(),
            expand_trigger: default_expand_trigger(),
            theme: default_theme(),
            ui_scale: default_ui_scale(),
            glass_opacity: default_glass_opacity(),
            always_on_top: true,
            auto_start: false,
            dock_edge: default_dock_edge(),
            pos_x: None,
            pos_y: None,
            pill_top_offset: default_pill_top_offset(),
            sub_refresh_interval_mins: 0,
            custom_v2rayn_dir: String::new(),
            custom_controller_url: String::new(),
            custom_secret: String::new(),
        }
    }
}

/// 获取 v2rayn-pill 独立配置文件绝对路径
pub fn settings_file_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("io.github.lunarx0246.v2rayn-pill")
        .join("settings.json")
}

/// 读取持久化配置；若文件不存在或损坏则平滑回退到默认配置
pub fn load_settings() -> AppSettings {
    let path = settings_file_path();
    let mut cfg = match fs::read_to_string(&path) {
        Ok(content) => serde_json::from_str::<AppSettings>(&content).unwrap_or_default(),
        Err(_) => AppSettings::default(),
    };
    if cfg.layout_preference != "pill" && cfg.layout_preference != "side" {
        cfg.layout_preference = "pill".to_string();
    }
    if cfg.theme != "light" && cfg.theme != "dark" {
        cfg.theme = "light".to_string();
    }
    if cfg.ui_scale != "compact" && cfg.ui_scale != "normal" && cfg.ui_scale != "large" {
        cfg.ui_scale = "normal".to_string();
    }
    cfg.glass_opacity = cfg.glass_opacity.clamp(0.65, 0.98);
    cfg.pill_top_offset = cfg.pill_top_offset.clamp(0.0, 120.0);
    cfg
}

/// 原子保存配置到磁盘（先写临时文件再替换，避免异常退出导致配置损坏）
pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    let path = settings_file_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("序列化配置失败: {e}"))?;
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json).map_err(|e| format!("写入临时配置失败: {e}"))?;
    fs::rename(&tmp_path, &path).map_err(|e| format!("替换配置文件失败: {e}"))?;
    Ok(())
}
