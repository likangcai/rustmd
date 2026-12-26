use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;
use tauri::{AppHandle, Manager};

use crate::plugins::manifest::{InstalledPlugins, PluginStatus};

pub fn plugins_root(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("plugins");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

pub fn plugin_dir(app: &AppHandle, id: &str, version: &str) -> Result<PathBuf, String> {
    let safe_id: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
    let safe_ver: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .collect();
    Ok(plugins_root(app)?.join(safe_id).join(safe_ver))
}

pub fn active_plugin(app: &AppHandle, id: &str) -> Option<(String, PathBuf)> {
    let state = app.state::<crate::state::AppState>();
    let plugins = state.installed_plugins.read().unwrap();
    match plugins.items.get(id) {
        Some(PluginStatus::Installed { version, path }) => Some((version.clone(), PathBuf::from(path))),
        _ => None,
    }
}

/// Run a plugin sidecar with a hard timeout. Returns stdout on success.
pub fn run_sidecar(
    dir: &std::path::Path,
    entry: &str,
    args: &[String],
    timeout: Duration,
) -> Result<String, String> {
    let exe = dir.join(entry);
    if !exe.exists() {
        return Err(format!("插件入口不存在: {}", exe.display()));
    }
    let mut child = Command::new(&exe)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动插件失败: {e}"))?;
    // 并行排空 stdout/stderr，避免 v1 插件输出超过管道缓冲区（约 64KB）时阻塞至超时
    let (out_tx, out_rx) = std::sync::mpsc::channel();
    let (err_tx, err_rx) = std::sync::mpsc::channel();
    let out_thread = child.stdout.take().map(|mut out| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = std::io::Read::read_to_end(&mut out, &mut buf);
            let _ = out_tx.send(());
            buf
        })
    });
    let err_thread = child.stderr.take().map(|mut err| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = std::io::Read::read_to_end(&mut err, &mut buf);
            let _ = err_tx.send(());
            buf
        })
    });
    let deadline = std::time::Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("插件执行超时".into());
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("插件状态查询失败: {e}"));
            }
        }
    };
    // 有界等待读取线程：若插件派生常驻孙进程持有管道，避免主线程无限期 join
    let wait_reader = |tx: std::sync::mpsc::Receiver<()>| {
        matches!(
            tx.recv_timeout(Duration::from_secs(5)),
            Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
        )
    };
    let out_done = wait_reader(out_rx);
    let err_done = wait_reader(err_rx);
    if !out_done || !err_done {
        return Err("插件输出管道未及时关闭，可能派生了常驻子进程".into());
    }
    let stdout = out_thread.and_then(|t| t.join().ok()).unwrap_or_default();
    let stderr = err_thread.and_then(|t| t.join().ok()).unwrap_or_default();
    let stdout = String::from_utf8_lossy(&stdout).to_string();
    if status.success() {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&stderr).to_string();
    let detail = if !stderr.trim().is_empty() { stderr.trim() } else { stdout.trim() };
    Err(format!("插件执行失败: {detail}"))
}

pub fn installed_version(app: &AppHandle, id: &str) -> Option<String> {
    let state = app.state::<crate::state::AppState>();
    let plugins = state.installed_plugins.read().unwrap();
    match plugins.items.get(id) {
        Some(PluginStatus::Installed { version, .. })
        | Some(PluginStatus::UpdateAvailable { installed: version, .. }) => Some(version.clone()),
        _ => None,
    }
}

pub fn is_installed(app: &AppHandle, id: &str) -> bool {
    installed_version(app, id).is_some()
}

pub fn plugin_status_map(app: &AppHandle) -> InstalledPlugins {
    let state = app.state::<crate::state::AppState>();
    let data = state.installed_plugins.read().unwrap().clone();
    data
}
