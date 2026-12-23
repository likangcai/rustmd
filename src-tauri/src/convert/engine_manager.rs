use std::time::Duration;
use tauri::AppHandle;

use crate::plugins::contract::{self, PluginRequest};
use crate::plugins::runtime;

const CONVERT_TIMEOUT: Duration = Duration::from_secs(180);

pub fn convert_one(app: &AppHandle, input: &str, output_dir: &str) -> Result<String, String> {
    let (_, dir) = runtime::active_plugin(app, "convert_md")
        .ok_or_else(|| "PLUGIN_REQUIRED:convert_md:未安装文件转换插件".to_string())?;

    let request = PluginRequest {
        action: "convert_to_md".to_string(),
        input: input.to_string(),
        output_dir: output_dir.to_string(),
        format: None,
        font_dir: None,
        options: serde_json::json!({}),
    };
    let legacy_args = vec![
        "--input".to_string(),
        input.to_string(),
        "--output-dir".to_string(),
        output_dir.to_string(),
    ];
    let legacy_entries = ["convert_md.exe", "convert-md.exe", "convert_md", "convert-md", "run.bat", "run.sh"];
    let outcome = contract::run_plugin(
        app,
        "convert_md",
        &dir,
        &request,
        &legacy_args,
        &legacy_entries,
        CONVERT_TIMEOUT,
        "convert-progress",
    )?;

    if let Some(output) = outcome.first_output() {
        return Ok(output);
    }
    let expected = std::path::Path::new(input)
        .file_stem()
        .map(|s| format!("{}.md", s.to_string_lossy()))
        .unwrap_or_else(|| "output.md".to_string());
    let output = std::path::Path::new(output_dir).join(expected);
    if output.exists() {
        Ok(output.to_string_lossy().to_string())
    } else {
        Err("转换完成但未找到输出 Markdown 文件".into())
    }
}
