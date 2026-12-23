//! rustmd 插件：typst_export —— Markdown → Typst 源文件，若系统存在 Typst CLI
//! 则进一步编译为 PDF / SVG / PNG（多页 PNG 按宿主约定打包为 ZIP）。
//!
//! 契约 v2：stdin 读入单行 JSON 请求（action/format/fontDir），stdout 输出 JSON 行。

use serde::Deserialize;
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PluginRequest {
    action: String,
    input: String,
    output_dir: String,
    #[serde(default)]
    format: Option<String>,
    #[serde(default)]
    font_dir: Option<String>,
}

fn emit_progress(pct: u8, message: &str) {
    println!(
        "{}",
        serde_json::json!({ "kind": "progress", "progress": pct, "message": message })
    );
}

fn emit_result(output: &str, message: &str) {
    println!(
        "{}",
        serde_json::json!({ "kind": "result", "output": output, "files": [], "message": message })
    );
}

fn emit_error(message: &str) {
    println!("{}", serde_json::json!({ "kind": "error", "message": message }));
}

fn main() {
    let stdin = std::io::stdin();
    let mut line = String::new();
    if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
        emit_error("未收到请求（stdin 为空）");
        return;
    }
    let req: PluginRequest = match serde_json::from_str(line.trim()) {
        Ok(r) => r,
        Err(e) => {
            emit_error(&format!("请求 JSON 解析失败: {e}"));
            return;
        }
    };
    if req.action != "export_typst" {
        emit_error(&format!("不支持的能力: {}", req.action));
        return;
    }

    let input = PathBuf::from(&req.input);
    let source = match std::fs::read_to_string(&input) {
        Ok(s) => s,
        Err(e) => {
            emit_error(&format!("读取输入失败: {e}"));
            std::process::exit(1);
        }
    };

    let out_dir = PathBuf::from(&req.output_dir);
    let _ = std::fs::create_dir_all(&out_dir);
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".into());
    let typ_path = out_dir.join(format!("{stem}.typ"));

    emit_progress(20, "Markdown → Typst 转换");
    let typ_src = markdown_to_typst(&strip_frontmatter(&source), input.parent());
    if let Err(e) = std::fs::write(&typ_path, typ_src) {
        emit_error(&format!("写入 .typ 失败: {e}"));
        std::process::exit(1);
    }

    let format = req.format.unwrap_or_else(|| "pdf".into()).to_lowercase();
    if format == "html" {
        // 实验性 HTML 输出：宿主已确认，输出 .typ（浏览器可读的语义化中间产物）
        emit_result(
            &typ_path.to_string_lossy(),
            "已生成 Typst 源文件（实验性 HTML 输出以 .typ 形式提供）",
        );
        return;
    }

    // 查找 Typst CLI
    let typst = find_typst_cli();
    let Some(typst) = typst else {
        emit_result(
            &typ_path.to_string_lossy(),
            "未检测到 Typst CLI，已生成 .typ 源文件；安装 Typst 后可编译为 PDF/SVG/PNG",
        );
        return;
    };

    emit_progress(50, &format!("Typst 编译 → {format}"));
    let ext = format.as_str();
    let compiled = out_dir.join(format!("{stem}.{ext}"));
    let mut cmd = Command::new(&typst);
    cmd.arg("compile")
        .arg("--format")
        .arg(&format)
        .arg(&typ_path)
        .arg(&compiled)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(font_dir) = &req.font_dir {
        cmd.arg("--font-path").arg(font_dir);
    }
    match cmd.output() {
        Ok(out) if out.status.success() => {}
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            emit_result(
                &typ_path.to_string_lossy(),
                &format!("Typst 编译失败，已返回 .typ 源文件：{}", stderr.trim()),
            );
            return;
        }
        Err(e) => {
            emit_result(
                &typ_path.to_string_lossy(),
                &format!("无法启动 Typst CLI（{e}），已返回 .typ 源文件"),
            );
            return;
        }
    }

    // PNG 多页：typst 会输出 stem-1.png / stem-2.png …，按宿主约定打包 ZIP
    if format == "png" {
        let mut pages: Vec<PathBuf> = Vec::new();
        for n in 1..=999 {
            let p = out_dir.join(format!("{stem}-{n}.png"));
            if p.exists() {
                pages.push(p);
            } else {
                break;
            }
        }
        if !compiled.exists() {
            // 某些版本直接输出 stem.png
            if out_dir.join(format!("{stem}.png")).exists() {
                pages.insert(0, out_dir.join(format!("{stem}.png")));
            }
        }
        if pages.len() > 1 {
            emit_progress(90, "打包多页 PNG 为 ZIP");
            let zip_path = out_dir.join(format!("{stem}.zip"));
            match pack_pages(&pages, &zip_path) {
                Ok(_) => {
                    for p in &pages {
                        let _ = std::fs::remove_file(p);
                    }
                    emit_result(&zip_path.to_string_lossy(), "多页 PNG 已打包为 ZIP");
                    return;
                }
                Err(e) => {
                    emit_error(&format!("打包 ZIP 失败: {e}"));
                    std::process::exit(1);
                }
            }
        }
    }

    if compiled.exists() {
        emit_progress(100, "导出完成");
        emit_result(&compiled.to_string_lossy(), &format!("Typst {format} 导出完成"));
    } else {
        emit_error(&format!("Typst 编译完成但未找到输出文件 {stem}.{ext}"));
        std::process::exit(1);
    }
}

/// 在 PATH 与常见安装位置查找 Typst CLI
fn find_typst_cli() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("TYPST_PATH") {
        let p = PathBuf::from(p);
        if p.exists() {
            return Some(p);
        }
    }
    let name = if cfg!(windows) { "typst.exe" } else { "typst" };
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(name);
            if candidate.exists() {
                return Some(candidate);
            }
        }
    }
    for dir in ["C:\\Program Files\\typst", "%USERPROFILE%\\.cargo\\bin"] {
        let candidate = PathBuf::from(dir.replace("%USERPROFILE%", ""));
        let candidate = if cfg!(windows) {
            std::env::var("USERPROFILE").map(|u| PathBuf::from(u).join(".cargo").join("bin")).unwrap_or(candidate)
        } else {
            candidate
        };
        let c = candidate.join(name);
        if c.exists() {
            return Some(c);
        }
    }
    None
}

fn pack_pages(pages: &[PathBuf], zip_path: &Path) -> Result<(), String> {
    let file = std::fs::File::create(zip_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (i, page) in pages.iter().enumerate() {
        let name = format!("page-{}.png", i + 1);
        zip.start_file(name, opts).map_err(|e| e.to_string())?;
        let bytes = std::fs::read(page).map_err(|e| e.to_string())?;
        zip.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Markdown → Typst 转换（基础语法覆盖）
// ---------------------------------------------------------------------------

/// 剥离 YAML frontmatter（--- ... ---），避免被当作水平线
fn strip_frontmatter(md: &str) -> &str {
    let mut lines = md.lines();
    if lines.next().map(|l| l.trim() == "---").unwrap_or(false) {
        let rest: Vec<&str> = lines.collect();
        for (i, l) in rest.iter().enumerate() {
            if l.trim() == "---" {
                return rest[i + 1..].join("\n").leak();
            }
        }
    }
    md
}

fn markdown_to_typst(md: &str, base_dir: Option<&Path>) -> String {
    let mut out = String::from("// 由 rustmd typst_export 插件生成\n#set text(lang: \"zh\")\n\n");
    let mut in_code = false;
    let mut list_mode = false;
    for line in md.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            if in_code {
                out.push_str("```\n\n");
                in_code = false;
            } else {
                out.push_str("```\n");
                in_code = true;
            }
            continue;
        }
        if in_code {
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if trimmed.is_empty() {
            if list_mode {
                list_mode = false;
                out.push('\n');
            }
            continue;
        }
        // 标题
        let level = trimmed.chars().take_while(|c| *c == '#').count();
        if level > 0 && level <= 6 && trimmed[level..].starts_with(' ') {
            let title = inline(&trimmed[level + 1..]);
            let eq = "=".repeat(level);
            out.push_str(&format!("{eq} {title}\n\n"));
            continue;
        }
        // 水平线
        if trimmed == "---" || trimmed == "***" {
            out.push_str("#line(length: 100%)\n\n");
            continue;
        }
        // 引用
        if let Some(rest) = trimmed.strip_prefix("> ") {
            out.push_str(&format!("#quote[{rest}]\n\n"));
            continue;
        }
        // 列表
        if let Some(rest) = trimmed.strip_prefix("- ") {
            if !list_mode {
                out.push_str("- ");
                list_mode = true;
            }
            out.push_str(&inline(rest));
            out.push('\n');
            continue;
        }
        if list_mode {
            out.push('\n');
            list_mode = false;
        }
        // 图片
        if trimmed.starts_with("![") {
            if let (Some(alt_end), Some(src_start), Some(src_end)) = (
                trimmed.find("]("),
                trimmed.find('(').map(|i| i + 1),
                trimmed.rfind(')'),
            ) {
                let alt = &trimmed[2..alt_end];
                let src = &trimmed[src_start..src_end];
                let resolved = match base_dir {
                    Some(dir) => dir.join(src).to_string_lossy().to_string(),
                    None => src.to_string(),
                };
                out.push_str(&format!("#image(\"{resolved}\", alt: \"{alt}\")\n\n"));
                continue;
            }
        }
        out.push_str(&inline(trimmed));
        out.push_str("\n\n");
    }
    out
}

fn inline(s: &str) -> String {
    let mut result = s.to_string();
    // 先处理图片，避免链接替换干扰
    result = replace_md_img(&result);
    result = replace_md_links(&result);
    // 粗体/斜体/行内代码映射到 Typst
    while let Some(start) = result.find("**") {
        if let Some(end_rel) = result[start + 2..].find("**") {
            let end = start + 2 + end_rel;
            let inner = result[start + 2..end].to_string();
            result.replace_range(start..end + 2, &format!("*{inner}*"));
        } else {
            break;
        }
    }
    result = result.replace('*', "_").replace('`', "");
    // 转义 Typst 特殊字符
    result.replace('#', "\\#").replace('$', "\\$").replace('@', "\\@")
}

fn replace_md_links(s: &str) -> String {
    let mut result = s.to_string();
    loop {
        let Some(open) = result.find('[') else { break };
        let Some(close) = result[open..].find("](") else { break };
        let close_abs = open + close;
        let Some(paren_end) = result[close_abs + 2..].find(')') else { break };
        let text = result[open + 1..close_abs].to_string();
        let url = result[close_abs + 2..close_abs + 2 + paren_end].to_string();
        let replacement = if url.starts_with('#') {
            text
        } else {
            format!("#link(\"{url}\")[{text}]")
        };
        result.replace_range(open..close_abs + 2 + paren_end + 1, &replacement);
    }
    result
}

fn replace_md_img(s: &str) -> String {
    let mut result = s.to_string();
    loop {
        let Some(open) = result.find("![") else { break };
        let Some(close) = result[open..].find("](") else { break };
        let close_abs = open + close;
        let Some(paren_end) = result[close_abs + 2..].find(')') else { break };
        result.replace_range(open..close_abs + 2 + paren_end + 1, "");
    }
    result
}
