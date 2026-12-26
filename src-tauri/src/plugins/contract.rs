//! 统一插件 sidecar 契约（v2）：plugin.json 声明 + JSON lines over stdin/stdout。
//! 兼容 v1：插件目录无 plugin.json 时回退到 `--input/--output-dir/...` CLI 约定。

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

use crate::plugins::manifest::PluginStatus;

pub const CONTRACT_VERSION: u32 = 2;

/// 插件目录中的 plugin.json。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginDescriptor {
    pub protocol_version: u32,
    pub entry: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub timeout_secs: Option<u64>,
    #[serde(default)]
    pub description: Option<String>,
}

/// 宿主 → 插件的单一 JSON 请求（写一行到 stdin）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginRequest {
    pub action: String,
    pub input: String,
    pub output_dir: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_dir: Option<String>,
    #[serde(default)]
    pub options: serde_json::Value,
}

/// 插件 → 宿主的 JSON 行消息（逐行写到 stdout）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PluginResponse {
    Progress {
        progress: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    Result {
        #[serde(skip_serializing_if = "Option::is_none")]
        output: Option<String>,
        #[serde(default)]
        files: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    Error { message: String },
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContractOutcome {
    pub output: Option<String>,
    pub files: Vec<String>,
    pub raw_stdout: String,
    pub progress: u8,
    pub used_json_protocol: bool,
}

impl ContractOutcome {
    /// 首个存在的输出路径：优先结构化 output，其次 files，最后 stdout 中的路径行。
    pub fn first_output(&self) -> Option<String> {
        let candidates = std::iter::once(self.output.as_deref())
            .chain(self.files.iter().map(|s| Some(s.as_str())))
            .chain(self.raw_stdout.lines().map(str::trim).map(Some));
        for p in candidates.flatten() {
            if !p.is_empty() && Path::new(p).exists() {
                return Some(p.to_string());
            }
        }
        None
    }
}

fn safe_entry_name(entry: &str) -> Result<&str, String> {
    // Windows 下 Path::join("C:/Windows/...") 会直接替换基目录，必须拒绝盘符与绝对路径
    if entry.is_empty()
        || entry.starts_with('/')
        || entry.starts_with('\\')
        || entry.contains("..")
        || entry.contains('\\')
        || entry.contains(':')
        || Path::new(entry).is_absolute()
    {
        return Err(format!("plugin.json 中非法的 entry: {entry}"));
    }
    // 允许子目录，但禁止绝对路径与路径穿越
    for seg in entry.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(format!("plugin.json 中非法的 entry: {entry}"));
        }
    }
    Ok(entry)
}

/// 读取并校验 plugin.json。
pub fn load_descriptor(dir: &Path) -> Result<Option<PluginDescriptor>, String> {
    let path = dir.join("plugin.json");
    if !path.exists() {
        return Ok(None);
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("读取 plugin.json 失败: {e}"))?;
    let desc: PluginDescriptor =
        serde_json::from_slice(&bytes).map_err(|e| format!("解析 plugin.json 失败: {e}"))?;
    if desc.protocol_version == 0 || desc.protocol_version > CONTRACT_VERSION {
        return Err(format!(
            "插件协议版本 v{} 不受支持（宿主支持 v1–v{}）",
            desc.protocol_version, CONTRACT_VERSION
        ));
    }
    safe_entry_name(&desc.entry)?;
    Ok(Some(desc))
}

/// 统一执行插件：有 plugin.json 走 JSON 协议，否则回退 v1 CLI 约定。
#[allow(clippy::too_many_arguments)]
pub fn run_plugin(
    app: &AppHandle,
    plugin_id: &str,
    dir: &Path,
    request: &PluginRequest,
    legacy_args: &[String],
    legacy_entries: &[&str],
    default_timeout: Duration,
    progress_event: &str,
) -> Result<ContractOutcome, String> {
    let descriptor = load_descriptor(dir)?;
    match descriptor {
        Some(desc) => run_json_protocol(app, plugin_id, dir, &desc, request, default_timeout, progress_event),
        None => {
            let entry = legacy_entries
                .iter()
                .find(|e| dir.join(e).exists())
                .ok_or_else(|| format!("插件目录缺少可执行入口（{:?}）", legacy_entries))?;
            let stdout = crate::plugins::runtime::run_sidecar(dir, entry, legacy_args, default_timeout)?;
            let mut outcome = ContractOutcome {
                raw_stdout: stdout.clone(),
                ..Default::default()
            };
            outcome.output = stdout.lines().map(str::trim).find(|l| !l.is_empty() && Path::new(l).exists()).map(String::from);
            let _ = app.emit(progress_event, serde_json::json!({ "id": plugin_id, "progress": 100 }));
            Ok(outcome)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_json_protocol(
    app: &AppHandle,
    plugin_id: &str,
    dir: &Path,
    desc: &PluginDescriptor,
    request: &PluginRequest,
    default_timeout: Duration,
    progress_event: &str,
) -> Result<ContractOutcome, String> {
    if !desc.capabilities.is_empty()
        && !desc.capabilities.iter().any(|c| c == "*" || *c == request.action)
    {
        return Err(format!(
            "插件 {plugin_id} 不支持能力 {}（声明：{}）",
            request.action,
            desc.capabilities.join(", ")
        ));
    }
    let exe = dir.join(safe_entry_name(&desc.entry)?);
    let dir_canon = dunce::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let exe_canon = dunce::canonicalize(&exe)
        .map_err(|_| format!("plugin.json 指定的入口不存在: {}", exe.display()))?;
    if !exe_canon.starts_with(&dir_canon) {
        return Err("plugin.json 指定的入口越出插件目录".into());
    }
    let exe = exe_canon;
    let timeout = desc
        .timeout_secs
        .map(Duration::from_secs)
        .unwrap_or(default_timeout)
        .min(Duration::from_secs(900));

    let mut child = Command::new(&exe)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("启动插件失败: {e}"))?;

    // 写入单行 JSON 请求并关闭 stdin，让插件可以流式读取。
    let write_result: Result<(), String> = child
        .stdin
        .take()
        .ok_or_else(|| "无法写入插件 stdin".to_string())
        .and_then(|mut stdin| {
        let payload = serde_json::to_string(request).map_err(|e| e.to_string())?;
        writeln!(stdin, "{payload}").map_err(|e| format!("写入插件请求失败: {e}"))?;
        stdin.flush().map_err(|e| format!("刷新插件请求失败: {e}"))
    });
    if let Err(e) = write_result {
        let _ = child.kill();
        let _ = child.wait();
        return Err(e);
    }

    let stdout = match child.stdout.take() {
        Some(s) => s,
        None => {
            let _ = child.kill();
            let _ = child.wait();
            return Err("无法读取插件 stdout".into());
        }
    };
    let stderr = match child.stderr.take() {
        Some(s) => s,
        None => {
            let _ = child.kill();
            let _ = child.wait();
            return Err("无法读取插件 stderr".into());
        }
    };
    let state = Arc::new(Mutex::new(ContractOutcome {
        used_json_protocol: true,
        ..Default::default()
    }));
    let app_out = app.clone();
    let id_out = plugin_id.to_string();
    let event_out = progress_event.to_string();
    let state_out = Arc::clone(&state);
    let (out_tx, out_rx) = std::sync::mpsc::channel();
    let (err_tx, err_rx) = std::sync::mpsc::channel();
    let stdout_thread = std::thread::spawn(move || -> Result<(), String> {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            let line = line.map_err(|e| e.to_string())?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(msg) = serde_json::from_str::<PluginResponse>(trimmed) {
                match msg {
                    PluginResponse::Progress { progress, message } => {
                        let progress = progress.min(100);
                        {
                            let mut s = state_out.lock().unwrap();
                            s.progress = progress;
                            s.raw_stdout.push_str(trimmed);
                            s.raw_stdout.push('\n');
                        }
                        let mut payload = serde_json::json!({ "id": id_out, "progress": progress });
                        if let Some(m) = message {
                            payload["message"] = serde_json::Value::String(m);
                        }
                        let _ = app_out.emit("plugin-progress", &payload);
                        let _ = app_out.emit(&event_out, &payload);
                    }
                    PluginResponse::Result { output, files, message } => {
                        let mut s = state_out.lock().unwrap();
                        if output.is_some() {
                            s.output = output;
                        }
                        s.files.extend(files);
                        s.progress = 100;
                        if let Some(m) = message {
                            s.raw_stdout.push_str(&m);
                            s.raw_stdout.push('\n');
                        }
                    }
                    PluginResponse::Error { message } => {
                        let mut s = state_out.lock().unwrap();
                        s.raw_stdout = message.clone();
                        return Err(message);
                    }
                }
            } else {
                let mut s = state_out.lock().unwrap();
                s.raw_stdout.push_str(trimmed);
                s.raw_stdout.push('\n');
            }
        }
        let _ = out_tx.send(());
        Ok(())
    });
    let stderr_thread = std::thread::spawn(move || -> String {
        let mut s = String::new();
        let _ = BufReader::new(stderr).read_to_string(&mut s);
        let _ = err_tx.send(());
        s
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("插件 {plugin_id} 执行超时（{}s）", timeout.as_secs()));
                }
                std::thread::sleep(Duration::from_millis(40));
            }
            Err(e) => {
                let _ = child.kill();
                return Err(format!("插件状态查询失败: {e}"));
            }
        }
    };

    // 有界等待输出管道关闭：若插件派生了继承 stdout 的孙进程，避免主线程无限期挂起
    let reader_done = |rx: std::sync::mpsc::Receiver<()>| {
        matches!(
            rx.recv_timeout(Duration::from_secs(5)),
            Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
        )
    };
    let out_ok = reader_done(out_rx);
    let err_ok = reader_done(err_rx);
    if !out_ok || !err_ok {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!("插件 {plugin_id} 输出管道未及时关闭，可能派生了常驻子进程"));
    }
    let stdout_result = stdout_thread.join().unwrap_or(Ok(()));
    let stderr_text = stderr_thread.join().unwrap_or_default();
    if !status.success() {
        let s = state.lock().unwrap();
        let detail = if !s.raw_stdout.trim().is_empty() {
            s.raw_stdout.trim()
        } else {
            stderr_text.trim()
        };
        return Err(format!("插件 {plugin_id} 执行失败: {detail}"));
    }
    stdout_result?;
    let outcome = state.lock().unwrap().clone();
    let _ = app.emit(progress_event, serde_json::json!({ "id": plugin_id, "progress": 100 }));
    Ok(outcome)
}

/// 通用插件调用（供前端通过 IPC 直接调用具备相应能力的插件，无需改宿主代码）。
pub fn invoke_plugin(
    app: &AppHandle,
    plugin_id: &str,
    action: String,
    input: String,
    output_dir: String,
    format: Option<String>,
    options: serde_json::Value,
) -> Result<ContractOutcome, String> {
    let state = app.state::<crate::state::AppState>();
    let dir = match state.installed_plugins.read().unwrap().items.get(plugin_id) {
        Some(PluginStatus::Installed { path, .. }) => std::path::PathBuf::from(path),
        _ => return Err(format!("PLUGIN_REQUIRED:{plugin_id}:插件 {plugin_id} 未安装")),
    };
    if !dir.exists() {
        return Err(format!("插件 {plugin_id} 目录不存在，请重新安装"));
    }
    let request = PluginRequest {
        action,
        input,
        output_dir,
        format,
        font_dir: None,
        options,
    };
    run_plugin(
        app,
        plugin_id,
        &dir,
        &request,
        &[],
        &[],
        Duration::from_secs(180),
        "plugin-progress",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_descriptor_and_rejects_bad_entry() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("plugin.json"),
            json!({ "protocolVersion": 2, "entry": "bin/run.sh", "capabilities": ["export_typst"] }).to_string(),
        ).unwrap();
        let d = load_descriptor(dir.path()).unwrap().unwrap();
        assert_eq!(d.protocol_version, 2);
        assert_eq!(d.entry, "bin/run.sh");
        assert!(d.capabilities.contains(&"export_typst".to_string()));

        std::fs::write(
            dir.path().join("plugin.json"),
            json!({ "protocolVersion": 2, "entry": "../escape.sh" }).to_string(),
        ).unwrap();
        assert!(load_descriptor(dir.path()).is_err());
        // Windows 盘符绝对路径会令 dir.join(entry) 替换基目录，必须拒绝
        assert!(safe_entry_name("C:/Windows/System32/cmd.exe").is_err());
        assert!(safe_entry_name("/usr/bin/sh").is_err());
    }

    #[test]
    fn rejects_future_protocol() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("plugin.json"),
            json!({ "protocolVersion": 99, "entry": "run.sh" }).to_string(),
        ).unwrap();
        assert!(load_descriptor(dir.path()).is_err());
    }

    #[test]
    fn parses_response_messages() {
        let p: PluginResponse = serde_json::from_str(r#"{"kind":"progress","progress":42,"message":"渲染中"}"#).unwrap();
        assert!(matches!(p, PluginResponse::Progress { progress: 42, .. }));
        let r: PluginResponse = serde_json::from_str(r#"{"kind":"result","output":"C:/out/a.pdf","files":[]}"#).unwrap();
        assert!(matches!(r, PluginResponse::Result { .. }));
    }

    #[test]
    fn outcome_prefers_existing_output() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.pdf");
        std::fs::write(&f, b"pdf").unwrap();
        let outcome = ContractOutcome {
            output: Some(f.to_string_lossy().to_string()),
            raw_stdout: "not a path".into(),
            ..Default::default()
        };
        assert_eq!(outcome.first_output(), Some(f.to_string_lossy().to_string()));
    }
}
