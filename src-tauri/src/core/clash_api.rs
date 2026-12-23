//! sing-box Clash API 客户端（HTTP + 活跃连接管理）
//! 关键适配点（实测 v2rayN 8.x sing-box）：
//! 1. 动态读取 binConfigs\configPre.json 中的 experimental.clash_api.external_controller，绝不硬编码端口；
//! 2. sing-box GET /configs 的 mode-list 通常为首字母大写 ["Rule", "Global", "Direct"]，
//!    PATCH /configs 时自动按 mode-list 原大小写匹配，确保准确命中 configPre.json 的 clash_mode 规则；
//! 3. 支持读取 /connections 汇总活跃代理/直连连接数及一键 DELETE /connections 清理连接。

use serde::Deserialize;
use std::sync::RwLock;
use std::time::Duration;

use crate::config::app_settings::AppSettings;
use crate::core::discovery::{normalize_http_base, V2raynSnapshot};

/// 已锁定的 sing-box Clash API 终端
#[derive(Debug, Clone)]
pub struct ClashApiEndpoint {
    pub base_url: String,
    pub secret: String,
}

/// sing-box GET /configs 关键字段
#[derive(Debug, Clone, Deserialize)]
pub struct ClashApiConfigs {
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default, rename = "mode-list")]
    pub mode_list: Vec<String>,
}

fn default_mode() -> String {
    "Rule".to_string()
}

/// sing-box GET /connections 汇总统计
#[derive(Debug, Clone, Copy, Default)]
pub struct ConnectionSummary {
    pub total: usize,
    pub proxy: usize,
    pub direct: usize,
}

#[derive(Debug, Deserialize)]
struct ConnectionsResponse {
    #[serde(default)]
    connections: Option<Vec<ConnectionItem>>,
}

#[derive(Debug, Deserialize)]
struct ConnectionItem {
    #[serde(default)]
    chains: Vec<String>,
}

/// 线程安全的 sing-box Clash API HTTP 客户端
pub struct ClashApiClient {
    endpoint: RwLock<Option<ClashApiEndpoint>>,
    mode_list: RwLock<Vec<String>>,
    http_client: reqwest::Client,
}

impl ClashApiClient {
    pub fn new() -> Self {
        // 严禁本地 127.0.0.1 API 绕行系统代理形成死循环
        let http_client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_millis(2500))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            endpoint: RwLock::new(None),
            mode_list: RwLock::new(Vec::new()),
            http_client,
        }
    }

    pub fn current_endpoint(&self) -> Option<ClashApiEndpoint> {
        self.endpoint.read().ok().and_then(|g| g.clone())
    }

    pub fn clear_endpoint(&self) {
        if let Ok(mut g) = self.endpoint.write() {
            *g = None;
        }
    }

    /// 动态探测可用的 sing-box Clash API 终端：
    /// 1. 优先使用用户在高级设置中填写的 customControllerUrl；
    /// 2. 其次使用从 configPre.json / config.json 动态解析的 external_controller；
    /// 3. 若 sing-box.exe 正在运行但未解析到地址，兜底探测 v2rayN 标准偏移端口 LocalPort + 6（如 10814）。
    pub async fn probe_endpoint(
        &self,
        settings: &AppSettings,
        snap: &V2raynSnapshot,
        sing_box_running: bool,
    ) -> Option<(ClashApiEndpoint, ClashApiConfigs)> {
        let mut candidates: Vec<ClashApiEndpoint> = Vec::new();
        let effective_secret = if !settings.custom_secret.trim().is_empty() {
            settings.custom_secret.trim().to_string()
        } else {
            snap.clash_api_secret.clone().unwrap_or_default()
        };

        if let Some(custom_url) = normalize_http_base(&settings.custom_controller_url) {
            candidates.push(ClashApiEndpoint {
                base_url: custom_url,
                secret: effective_secret.clone(),
            });
        }

        if let Some(auto_url) = &snap.clash_api_controller {
            if !candidates.iter().any(|c| c.base_url == *auto_url) {
                candidates.push(ClashApiEndpoint {
                    base_url: auto_url.clone(),
                    secret: effective_secret.clone(),
                });
            }
        }

        // 仅在 sing-box 进程真实运行时兜底探测 v2rayN 标准 Clash API 端口（LocalPort + 6），绝不误连其他客户端
        if sing_box_running && snap.local_port > 0 && snap.local_port <= 65529 {
            let fallback_url = format!("http://127.0.0.1:{}", snap.local_port + 6);
            if !candidates.iter().any(|c| c.base_url == fallback_url) {
                candidates.push(ClashApiEndpoint {
                    base_url: fallback_url,
                    secret: effective_secret,
                });
            }
        }

        for ep in candidates {
            if let Ok(cfg) = self.fetch_configs_on(&ep).await {
                if let Ok(mut g) = self.endpoint.write() {
                    *g = Some(ep.clone());
                }
                if !cfg.mode_list.is_empty() {
                    if let Ok(mut ml) = self.mode_list.write() {
                        *ml = cfg.mode_list.clone();
                    }
                }
                return Some((ep, cfg));
            }
        }

        self.clear_endpoint();
        None
    }

    pub async fn get_configs(&self) -> Result<ClashApiConfigs, String> {
        let ep = self
            .current_endpoint()
            .ok_or_else(|| "TUN Clash API 未连接".to_string())?;
        let cfg = self.fetch_configs_on(&ep).await?;
        if !cfg.mode_list.is_empty() {
            if let Ok(mut ml) = self.mode_list.write() {
                *ml = cfg.mode_list.clone();
            }
        }
        Ok(cfg)
    }

    /// 热切换 sing-box 出站模式（自动按 mode-list 原始大小写匹配 Rule / Global / Direct）
    pub async fn patch_mode(&self, mode: &str) -> Result<(), String> {
        let ep = self
            .current_endpoint()
            .ok_or_else(|| "需在 v2rayN 开启 TUN 模式后支持秒切分流模式".to_string())?;

        let target_lower = match mode.trim().to_ascii_lowercase().as_str() {
            "rule" => "rule",
            "global" => "global",
            "direct" => "direct",
            other => return Err(format!("不支持的出站模式: {other}")),
        };

        // 优先匹配 sing-box 返回的 mode-list 原大小写，否则使用 v2rayN configPre.json 默认首字母大写
        let exact_mode = self
            .mode_list
            .read()
            .ok()
            .and_then(|list| {
                list.iter()
                    .find(|item| item.eq_ignore_ascii_case(target_lower))
                    .cloned()
            })
            .unwrap_or_else(|| match target_lower {
                "global" => "Global".to_string(),
                "direct" => "Direct".to_string(),
                _ => "Rule".to_string(),
            });

        let payload = serde_json::json!({ "mode": exact_mode }).to_string();
        let url = format!("{}/configs", ep.base_url);
        let mut req = self
            .http_client
            .patch(&url)
            .header("Content-Type", "application/json")
            .body(payload);
        if !ep.secret.is_empty() {
            req = req.bearer_auth(&ep.secret);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| format!("请求 sing-box Clash API 失败: {e}"))?;
        if resp.status().is_success() {
            Ok(())
        } else {
            let code = resp.status();
            let body = resp.text().await.unwrap_or_default();
            Err(format!("sing-box 拒绝切换模式 ({code}): {body}"))
        }
    }

    /// 读取当前活跃连接统计（总连接数 / 代理数 / 直连数）
    pub async fn get_connections(&self) -> Result<ConnectionSummary, String> {
        let ep = self
            .current_endpoint()
            .ok_or_else(|| "TUN Clash API 未连接".to_string())?;
        let url = format!("{}/connections", ep.base_url);
        let mut req = self.http_client.get(&url);
        if !ep.secret.is_empty() {
            req = req.bearer_auth(&ep.secret);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| format!("读取活跃连接失败: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("GET /connections 返回状态码 {}", resp.status()));
        }
        let parsed = resp
            .json::<ConnectionsResponse>()
            .await
            .map_err(|e| format!("解析 /connections 失败: {e}"))?;

        let list = parsed.connections.unwrap_or_default();
        let total = list.len();
        let mut direct = 0usize;
        for item in &list {
            let is_direct = item
                .chains
                .first()
                .map(|c| c.eq_ignore_ascii_case("direct"))
                .unwrap_or(false)
                || item
                    .chains
                    .last()
                    .map(|c| c.eq_ignore_ascii_case("direct"))
                    .unwrap_or(false);
            if is_direct {
                direct += 1;
            }
        }
        let proxy = total.saturating_sub(direct);
        Ok(ConnectionSummary {
            total,
            proxy,
            direct,
        })
    }

    /// 一键清理全部活跃连接（DELETE /connections）
    pub async fn close_all_connections(&self) -> Result<(), String> {
        let ep = self
            .current_endpoint()
            .ok_or_else(|| "需在 v2rayN 开启 TUN 模式后才能清理连接".to_string())?;
        let url = format!("{}/connections", ep.base_url);
        let mut req = self.http_client.delete(&url);
        if !ep.secret.is_empty() {
            req = req.bearer_auth(&ep.secret);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| format!("清理连接失败: {e}"))?;
        if resp.status().is_success() {
            Ok(())
        } else {
            Err(format!("DELETE /connections 返回状态码 {}", resp.status()))
        }
    }

    async fn fetch_configs_on(&self, ep: &ClashApiEndpoint) -> Result<ClashApiConfigs, String> {
        let url = format!("{}/configs", ep.base_url);
        let mut req = self.http_client.get(&url);
        if !ep.secret.is_empty() {
            req = req.bearer_auth(&ep.secret);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| format!("连接 {url} 失败: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("GET /configs 返回状态码 {}", resp.status()));
        }
        resp.json::<ClashApiConfigs>()
            .await
            .map_err(|e| format!("解析 /configs JSON 失败: {e}"))
    }
}
