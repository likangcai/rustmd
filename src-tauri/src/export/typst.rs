use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::AppHandle;

use crate::plugins::contract::{self, PluginRequest};
use crate::plugins::manifest::TypstExportFormat;
use crate::plugins::runtime;

/// Typst 导出超时（秒）；插件以独立 sidecar 运行并在完成后释放，不常驻主进程。
const TYPST_TIMEOUT: Duration = Duration::from_secs(180);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TypstExportResult {
    pub output: String,
    pub format: String,
    pub experimental: bool,
    pub is_archive: bool,
    pub warning: Option<String>,
}

fn output_candidates(input: &str, output_dir: &str, fmt: TypstExportFormat) -> Vec<PathBuf> {
    let stem = Path::new(input)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "document".to_string());
    let dir = Path::new(output_dir);
    let ext = fmt.as_str();
    // 多页 SVG/PNG 按 Typst 规则打包 ZIP
    let mut candidates = Vec::new();
    if matches!(fmt, TypstExportFormat::Svg | TypstExportFormat::Png) {
        candidates.push(dir.join(format!("{stem}.zip")));
    }
    candidates.push(dir.join(format!("{stem}.{ext}")));
    candidates.push(dir.join(format!("{stem}-1.{ext}")));
    candidates
}

/// 调用 typst_export 插件执行多格式导出。
/// - pdf/svg/png 稳定开放；html 为实验性，须显式确认 `allow_experimental`。
/// - 与 cjk_fonts 联动：若已安装则传入 --font-dir 解决中文 PDF 方块。
/// - 输出可能是单文件，也可能是多页打包的 ZIP。
pub fn export_typst(
    app: &AppHandle,
    input: &str,
    output_dir: &str,
    format: &str,
    allow_experimental: bool,
) -> Result<TypstExportResult, String> {
    let fmt = TypstExportFormat::from_str_loose(format)
        .ok_or_else(|| format!("不支持的 Typst 输出格式: {format}"))?;
    if fmt.is_experimental() && !allow_experimental {
        return Err("EXPERIMENTAL_CONFIRM:Typst HTML 为实验性语义化输出（需 --features html），不推荐常规使用；主包自包含 HTML 更稳定。如确需导出请在高级选项中确认。".into());
    }

    let (_, dir) = runtime::active_plugin(app, "typst_export")
        .ok_or_else(|| "PLUGIN_REQUIRED:typst_export:Typst 多格式导出需要安装 typst_export 插件".to_string())?;

    let out_dir = crate::io::path::normalize_path(output_dir)?;
    std::fs::create_dir_all(&out_dir).map_err(|e| format!("创建输出目录失败: {e}"))?;
    let out_dir_str = out_dir.to_string_lossy().to_string();

    // 与 cjk_fonts 联动（Linux 中文 PDF 关键）
    let font_dir = runtime::active_plugin(app, "cjk_fonts")
        .map(|(_, p)| p.to_string_lossy().to_string());

    let request = PluginRequest {
        action: "export_typst".to_string(),
        input: input.to_string(),
        output_dir: out_dir_str.clone(),
        format: Some(fmt.as_str().to_string()),
        font_dir: font_dir.clone(),
        options: serde_json::json!({ "experimental": fmt.is_experimental() }),
    };
    let mut legacy_args = vec![
        "--input".to_string(),
        input.to_string(),
        "--output-dir".to_string(),
        out_dir_str.clone(),
        "--format".to_string(),
        fmt.as_str().to_string(),
    ];
    if let Some(fd) = &font_dir {
        legacy_args.push("--font-dir".to_string());
        legacy_args.push(fd.clone());
    }
    let legacy_entries = ["typst_export.exe", "typst-export.exe", "typst_export", "typst-export", "run.bat", "run.sh"];
    let outcome = contract::run_plugin(
        app,
        "typst_export",
        &dir,
        &request,
        &legacy_args,
        &legacy_entries,
        TYPST_TIMEOUT,
        "export-progress",
    )?;

    let output = outcome
        .first_output()
        .map(PathBuf::from)
        .or_else(|| {
            output_candidates(input, &out_dir_str, fmt)
                .into_iter()
                .find(|p| p.exists())
        })
        .ok_or_else(|| "Typst 导出完成但未找到输出文件（期望 .zip 或对应格式文件）".to_string())?;

    let is_archive = output
        .extension()
        .map(|e| e.eq_ignore_ascii_case("zip"))
        .unwrap_or(false);
    let warning = if fmt.is_experimental() {
        Some("实验性 Typst HTML 为语义化输出，非像素级还原；常规用途请使用主包自包含 HTML。".into())
    } else if is_archive {
        Some("多页结果已按 Typst 规则打包为 ZIP，解压后查看各页。".into())
    } else {
        None
    };

    Ok(TypstExportResult {
        output: output.to_string_lossy().to_string(),
        format: fmt.as_str().to_string(),
        experimental: fmt.is_experimental(),
        is_archive,
        warning,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_parsing() {
        assert_eq!(TypstExportFormat::from_str_loose("PDF"), Some(TypstExportFormat::Pdf));
        assert_eq!(TypstExportFormat::from_str_loose("svg"), Some(TypstExportFormat::Svg));
        assert_eq!(TypstExportFormat::from_str_loose("png"), Some(TypstExportFormat::Png));
        assert_eq!(
            TypstExportFormat::from_str_loose("html"),
            Some(TypstExportFormat::HtmlExperimental)
        );
        assert!(TypstExportFormat::HtmlExperimental.is_experimental());
        assert!(!TypstExportFormat::Pdf.is_experimental());
        assert_eq!(TypstExportFormat::from_str_loose("docx"), None);
    }

    #[test]
    fn output_candidates_include_zip_for_multipage() {
        let c = output_candidates("C:/tmp/a.md", "C:/tmp/out", TypstExportFormat::Svg);
        assert!(c[0].to_string_lossy().ends_with("a.zip"));
        assert!(c.iter().any(|p| p.to_string_lossy().ends_with("a.svg")));
    }
}
