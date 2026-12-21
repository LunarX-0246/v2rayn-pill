//! v2rayN 配置文件与数据库只读监听器
//! 监听 guiConfigs（guiNConfig.json / guiNDB.db）与 binConfigs（configPre.json / config.json）：
//! - 切换节点、切换路由规则集、修改全局热键、开关 TUN 时实时触发只读重载；
//! - 支持自动重挂载：若启动时 v2rayN 尚未运行或用户在高级设置修改了目录，自动切换到新目录监听。

use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::AppHandle;

use crate::core::discovery::locate_v2rayn_dir;
use crate::core::traffic_ws::emit_status;
use crate::core::SharedState;

/// 启动只读文件监听后台线程（350ms 防抖 + 120ms 写盘稳定等待，绝不写入任何 v2rayN 文件）
pub fn spawn_config_watcher(app: AppHandle, state: Arc<SharedState>) {
    std::thread::spawn(move || loop {
        let custom_dir = state
            .settings
            .read()
            .map(|s| s.custom_v2rayn_dir.clone())
            .unwrap_or_default();

        let Some(root_dir) = locate_v2rayn_dir(&custom_dir, None) else {
            std::thread::sleep(Duration::from_secs(3));
            continue;
        };

        let (tx, rx) = channel::<notify::Result<Event>>();
        let Ok(mut watcher) = RecommendedWatcher::new(tx, Config::default()) else {
            tracing::warn!("创建 v2rayN 配置文件监听器失败");
            std::thread::sleep(Duration::from_secs(5));
            continue;
        };

        let gui_dir = root_dir.join("guiConfigs");
        let bin_dir = root_dir.join("binConfigs");
        let mut watching_any = false;

        if gui_dir.exists() && watcher.watch(&gui_dir, RecursiveMode::NonRecursive).is_ok() {
            watching_any = true;
        }
        if bin_dir.exists() && watcher.watch(&bin_dir, RecursiveMode::NonRecursive).is_ok() {
            watching_any = true;
        }
        if !watching_any {
            std::thread::sleep(Duration::from_secs(3));
            continue;
        }

        let watched_root: PathBuf = root_dir;
        let mut last_reload = Instant::now() - Duration::from_secs(5);

        loop {
            match rx.recv_timeout(Duration::from_secs(3)) {
                Ok(Ok(event)) => {
                    let relevant = event.paths.iter().any(|p| {
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .map(|name| {
                                matches!(
                                    name,
                                    "guiNConfig.json"
                                        | "guiNDB.db"
                                        | "guiNDB.db-wal"
                                        | "configPre.json"
                                        | "config.json"
                                )
                            })
                            .unwrap_or(false)
                    });
                    if !relevant {
                        continue;
                    }
                    if last_reload.elapsed() < Duration::from_millis(350) {
                        continue;
                    }
                    // 等待 v2rayN 完成落盘与 SQLite 事务提交后再只读读取
                    std::thread::sleep(Duration::from_millis(120));
                    last_reload = Instant::now();
                    state.reload_v2rayn_snapshot();
                    emit_status(&app, &state);
                }
                Ok(Err(_)) => {}
                Err(RecvTimeoutError::Timeout) => {
                    // 检查用户是否在设置中更换了 v2rayN 目录，若变更则跳出外层重新挂载监听
                    let latest_custom = state
                        .settings
                        .read()
                        .map(|s| s.custom_v2rayn_dir.clone())
                        .unwrap_or_default();
                    let latest_root = locate_v2rayn_dir(&latest_custom, None);
                    if latest_root.as_ref() != Some(&watched_root) {
                        break;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });
}
