use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use once_cell::sync::Lazy;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

static WATCHER: Lazy<Mutex<Option<(RecommendedWatcher, PathBuf)>>> = Lazy::new(|| Mutex::new(None));

pub fn watch_file(app: AppHandle, raw_path: &str) -> Result<(), String> {
    let path = crate::io::path::normalize_path(raw_path)?;
    let mut guard = WATCHER.lock().map_err(|e| e.to_string())?;
    if let Some((_, current)) = guard.as_ref() {
        if current == &path {
            return Ok(());
        }
    }
    let app_for_cb = app.clone();
    let target = path.clone();
    // Windows 规范化路径带 \\?\ 前缀，而 notify 事件路径可能不带，比较时统一剥离
    let comparable = |p: &std::path::Path| -> String {
        let s = p.to_string_lossy().replace('/', r"\");
        let s = s.strip_prefix(r"\\?\UNC\").map(|r| format!(r"\\{r}"))
            .or_else(|| s.strip_prefix(r"\\?\").map(|r| r.to_string()))
            .unwrap_or(s);
        s.to_lowercase()
    };
    let target_key = comparable(&target);
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(event) = res {
            if matches!(
                event.kind,
                notify::EventKind::Modify(_) | notify::EventKind::Create(_)
            ) && event.paths.iter().any(|p| comparable(p) == target_key)
            {
                let _ = app_for_cb.emit(
                    "file-changed-externally",
                    serde_json::json!({ "path": target.to_string_lossy() }),
                );
            }
        }
    })
    .map_err(|e| format!("watch: {e}"))?;
    let parent = path
        .parent()
        .ok_or_else(|| "无法监视根目录".to_string())?
        .to_path_buf();
    watcher
        .watch(&parent, RecursiveMode::NonRecursive)
        .map_err(|e| format!("watch start: {e}"))?;
    *guard = Some((watcher, path));
    Ok(())
}

pub fn unwatch_file() {
    if let Ok(mut guard) = WATCHER.lock() {
        *guard = None;
    }
}
