//! rustmd 插件：convert_md —— Word(.docx) / EPUB / HTML(.html .htm) → Markdown
//!
//! 契约 v2：stdin 读入单行 JSON 请求（action/input/outputDir），
//! stdout 输出 JSON 行消息（progress / result / error）。

use serde::Deserialize;
use std::io::{BufRead, Read};
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PluginRequest {
    action: String,
    input: String,
    output_dir: String,
    #[serde(default)]
    format: Option<String>,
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

/// roxmltree 0.20 的 attribute() 只匹配无命名空间属性；
/// OOXML 属性（w:val、r:id）带前缀，需按 local name 遍历匹配。
fn node_attr<'a>(node: roxmltree::Node<'a, 'a>, name: &'a str) -> Option<&'a str> {
    node.attributes().find(|a| a.name() == name).map(|a| a.value())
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
    if req.action != "convert_to_md" {
        emit_error(&format!("不支持的能力: {}", req.action));
        return;
    }

    let input = PathBuf::from(&req.input);
    if !input.exists() {
        emit_error(&format!("输入文件不存在: {}", req.input));
        return;
    }
    let ext = input
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let out_dir = PathBuf::from(&req.output_dir);
    let _ = std::fs::create_dir_all(&out_dir);
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".into());
    let output = out_dir.join(format!("{stem}.md"));

    let result = match ext.as_str() {
        "docx" => convert_docx(&input, &output),
        "epub" => convert_epub(&input, &output),
        "html" | "htm" | "xhtml" => {
            std::fs::read_to_string(&input)
                .map(|html| html_to_markdown(&html))
                .map_err(|e| e.to_string())
        }
        "md" | "markdown" => std::fs::read_to_string(&input).map_err(|e| e.to_string()),
        "txt" => std::fs::read_to_string(&input).map_err(|e| e.to_string()),
        other => Err(format!(
            "不支持的输入格式: .{other}（支持 docx / epub / html / htm / txt / md）"
        )),
    };

    match result {
        Ok(markdown) => {
            if let Err(e) = std::fs::write(&output, markdown) {
                emit_error(&format!("写入输出失败: {e}"));
                std::process::exit(1);
            }
            emit_progress(100, "转换完成");
            emit_result(
                &output.to_string_lossy(),
                &format!("{stem}.{ext} → Markdown 转换完成"),
            );
        }
        Err(e) => {
            emit_error(&e);
            std::process::exit(1);
        }
    }
}

// ---------------------------------------------------------------------------
// DOCX → Markdown
// ---------------------------------------------------------------------------

fn convert_docx(input: &Path, output: &Path) -> Result<String, String> {
    let file = std::fs::File::open(input).map_err(|e| format!("打开 docx 失败: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("读取 docx 结构失败: {e}"))?;
    emit_progress(10, "解析 OOXML 结构");

    let mut document_xml = String::new();
    match zip.by_name("word/document.xml") {
        Ok(mut f) => f
            .read_to_string(&mut document_xml)
            .map_err(|e| format!("读取 document.xml 失败: {e}"))?,
        Err(_) => return Err("docx 缺少 word/document.xml（可能不是 Word 文档）".into()),
    };

    // 超链接关系表 rId → URL
    let mut rels = String::new();
    if let Ok(mut f) = zip.by_name("word/_rels/document.xml.rels") {
        let _ = f.read_to_string(&mut rels);
    }
    let rel_map = parse_rels(&rels);

    let doc = roxmltree::Document::parse(&document_xml)
        .map_err(|e| format!("解析 document.xml 失败: {e}"))?;
    emit_progress(40, "转换内容");

    let body = doc
        .root_element()
        .children()
        .find(|n| n.has_tag_name("body"))
        .ok_or("document.xml 缺少 body")?;

    let mut md = String::new();
    for node in body.children() {
        if node.has_tag_name("p") {
            let para = paragraph_to_md(&node, &rel_map);
            let text = para.trim().to_string();
            if text.is_empty() {
                continue;
            }
            let style = node
                .descendants()
                .find(|n| n.has_tag_name("pStyle"))
                .and_then(|n| node_attr(n, "val"))
                .unwrap_or("")
                .to_lowercase();
            md.push_str(&style_prefix(&style, &num_pr_level(&node)));
            md.push_str(&para);
            md.push_str("\n\n");
        } else if node.has_tag_name("tbl") {
            md.push_str(&table_to_md(&node));
            md.push('\n');
        }
    }
    emit_progress(90, "生成 Markdown");
    let _ = output;
    Ok(md)
}

/// 标题/列表样式 → Markdown 前缀
fn style_prefix(style: &str, list_level: &Option<(bool, usize)>) -> String {
    if let Some((ordered, level)) = list_level {
        let indent = "  ".repeat(level.saturating_sub(1));
        return if *ordered {
            format!("{indent}1. ")
        } else {
            format!("{indent}- ")
        };
    }
    match style {
        s if s.contains("heading1") || s == "1" || s == "title" => "# ".into(),
        s if s.contains("heading2") || s == "2" => "## ".into(),
        s if s.contains("heading3") || s == "3" => "### ".into(),
        s if s.contains("heading4") || s == "4" => "#### ".into(),
        s if s.contains("heading5") || s == "5" => "##### ".into(),
        s if s.contains("heading6") || s == "6" => "###### ".into(),
        _ => String::new(),
    }
}

/// 检测段落是否为列表项，返回 (是否有序, 嵌套层级)
fn num_pr_level(p: &roxmltree::Node) -> Option<(bool, usize)> {
    let num_pr = p.descendants().find(|n| n.has_tag_name("numPr"))?;
    let ilvl = num_pr
        .children()
        .find(|n| n.has_tag_name("ilvl"))
        .and_then(|n| node_attr(n, "val"))
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);
    // numId 是否引用多级编号无法可靠判断时默认无序；有序列表占多数场景按 1. 输出
    Some((false, ilvl + 1))
}

fn parse_rels(xml: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    if let Ok(doc) = roxmltree::Document::parse(xml) {
        for rel in doc
            .root_element()
            .descendants()
            .filter(|n| n.has_tag_name("Relationship"))
        {
            if let (Some(id), Some(target)) = (rel.attribute("Id"), rel.attribute("Target")) {
                map.insert(id.to_string(), target.to_string());
            }
        }
    }
    map
}

/// 段落 → Markdown（保留粗体/斜体/行内代码/超链接）
fn paragraph_to_md(p: &roxmltree::Node, rels: &std::collections::HashMap<String, String>) -> String {
    let mut out = String::new();
    collect_runs(*p, rels, &mut out);
    out
}

fn collect_runs(p: roxmltree::Node, rels: &std::collections::HashMap<String, String>, out: &mut String) {
    for child in p.children() {
        if child.has_tag_name("p") {
            // 表格单元格内的段落：递归收集
            collect_runs(child, rels, out);
        } else if child.has_tag_name("hyperlink") {
            let r_id = node_attr(child, "id").unwrap_or("");
            let url = rels.get(r_id).cloned().unwrap_or_default();
            let mut text = String::new();
            collect_runs(child, rels, &mut text);
            if !text.trim().is_empty() {
                if url.is_empty() || url.starts_with('#') {
                    out.push_str(&text);
                } else {
                    out.push_str(&format!("[{text}]({url})"));
                }
            }
        } else if child.has_tag_name("r") {
            let text: String = child
                .descendants()
                .filter(|n| n.has_tag_name("t"))
                .map(|n| n.text().unwrap_or(""))
                .collect();
            if text.is_empty() {
                // 换行符
                if child.descendants().any(|n| n.has_tag_name("br")) {
                    out.push_str("  \n");
                }
                continue;
            }
            let run_props = child.children().find(|n| n.has_tag_name("rPr"));
            let bold = run_props
                .map(|rp| rp.children().any(|n| n.has_tag_name("b")))
                .unwrap_or(false);
            let italic = run_props
                .map(|rp| rp.children().any(|n| n.has_tag_name("i")))
                .unwrap_or(false);
            let mono = run_props
                .map(|rp| {
                    rp.children()
                        .find(|n| n.has_tag_name("rStyle"))
                        .and_then(|n| node_attr(n, "val"))
                        .map(|v| v.to_lowercase().contains("code"))
                        .unwrap_or(false)
                })
                .unwrap_or(false);
            let escaped = text.replace('*', "\\*").replace('_', "\\_");
            if mono {
                out.push_str(&format!("`{}`", escaped.replace('\\', "")));
            } else if bold && italic {
                out.push_str(&format!("***{escaped}***"));
            } else if bold {
                out.push_str(&format!("**{escaped}**"));
            } else if italic {
                out.push_str(&format!("*{escaped}*"));
            } else {
                out.push_str(&escaped);
            }
        }
    }
}

/// 表格 → Markdown
fn table_to_md(tbl: &roxmltree::Node) -> String {
    let mut rows: Vec<Vec<String>> = Vec::new();
    for tr in tbl.children().filter(|n| n.has_tag_name("tr")) {
        let mut row = Vec::new();
        for tc in tr.children().filter(|n| n.has_tag_name("tc")) {
            let mut cell = String::new();
            collect_runs(tc, &std::collections::HashMap::new(), &mut cell);
            row.push(cell.replace('\n', " ").replace('|', "\\|").trim().to_string());
        }
        if !row.is_empty() {
            rows.push(row);
        }
    }
    if rows.is_empty() {
        return String::new();
    }
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let pad = |r: &Vec<String>| -> Vec<String> {
        let mut c = r.clone();
        c.resize(cols, String::new());
        c
    };
    let mut out = String::from("\n| ");
    out.push_str(&pad(&rows[0]).join(" | "));
    out.push_str(" |\n");
    out.push_str(&format!("{}|\n", "|---".repeat(cols)));
    for r in rows.iter().skip(1) {
        out.push_str("| ");
        out.push_str(&pad(r).join(" | "));
        out.push_str(" |\n");
    }
    out
}

// ---------------------------------------------------------------------------
// EPUB → Markdown
// ---------------------------------------------------------------------------

fn convert_epub(input: &Path, output: &Path) -> Result<String, String> {
    let file = std::fs::File::open(input).map_err(|e| format!("打开 epub 失败: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("读取 epub 结构失败: {e}"))?;
    emit_progress(10, "解析 EPUB 结构");

    let mut container = String::new();
    match zip.by_name("META-INF/container.xml") {
        Ok(mut f) => f
            .read_to_string(&mut container)
            .map_err(|e| format!("读取 container.xml 失败: {e}"))?,
        Err(_) => return Err("epub 缺少 container.xml".into()),
    };
    let cdoc = roxmltree::Document::parse(&container).map_err(|e| e.to_string())?;
    let opf_path = cdoc
        .root_element()
        .descendants()
        .find(|n| n.has_tag_name("rootfile"))
        .and_then(|n| n.attribute("full-path"))
        .ok_or("container.xml 缺少 rootfile")?
        .to_string();

    let mut opf = String::new();
    match zip.by_name(&opf_path) {
        Ok(mut f) => f.read_to_string(&mut opf).map_err(|e| e.to_string())?,
        Err(_) => return Err(format!("epub 缺少 {opf_path}")),
    };
    let odoc = roxmltree::Document::parse(&opf).map_err(|e| e.to_string())?;
    let opf_dir = Path::new(&opf_path)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    // manifest id → href
    let mut manifest = std::collections::HashMap::new();
    for item in odoc
        .root_element()
        .descendants()
        .filter(|n| n.has_tag_name("item"))
    {
        if let (Some(id), Some(href)) = (item.attribute("id"), item.attribute("href")) {
            manifest.insert(id.to_string(), href.to_string());
        }
    }
    // spine 顺序
    let spine: Vec<String> = odoc
        .root_element()
        .descendants()
        .find(|n| n.has_tag_name("spine"))
        .map(|s| {
            s.children()
                .filter(|n| n.has_tag_name("itemref"))
                .filter_map(|r| r.attribute("idref"))
                .filter_map(|id| manifest.get(id).cloned())
                .collect()
        })
        .unwrap_or_default();

    let total = spine.len().max(1);
    let mut md = String::new();
    for (i, href) in spine.iter().enumerate() {
        let full = if opf_dir.is_empty() {
            href.clone()
        } else {
            format!("{opf_dir}/{href}")
        };
        if let Ok(mut content) = zip.by_name(&full) {
            let mut html = String::new();
            let _ = content.read_to_string(&mut html);
            md.push_str(&html_to_markdown(&html));
            md.push_str("\n\n---\n\n");
        }
        emit_progress(10 + (90 * (i + 1) / total) as u8, &format!("转换 {}/{total}", i + 1));
    }
    let _ = output;
    Ok(md)
}

// ---------------------------------------------------------------------------
// HTML → Markdown（基于标签的轻量转换）
// ---------------------------------------------------------------------------

fn html_to_markdown(html: &str) -> String {
    let mut s = html.to_string();
    // 去掉 script/style/head 内容
    for tag in ["script", "style", "head"] {
        s = strip_block(&s, tag);
    }
    let mut out = String::new();
    convert_block(&s, 0, &mut out);
    // 压缩多余空行
    let mut cleaned = String::new();
    let mut blank = 0;
    for line in out.lines() {
        if line.trim().is_empty() {
            blank += 1;
            if blank <= 2 {
                cleaned.push('\n');
            }
        } else {
            blank = 0;
            cleaned.push_str(line);
            cleaned.push('\n');
        }
    }
    cleaned
}

fn strip_block(s: &str, tag: &str) -> String {
    let open_lower = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut result = String::new();
    let lower = s.to_lowercase();
    let mut pos = 0;
    while let Some(start) = lower[pos..].find(&open_lower) {
        let abs_start = pos + start;
        result.push_str(&s[pos..abs_start]);
        match lower[abs_start..].find(&close) {
            Some(end_rel) => pos = abs_start + end_rel + close.len(),
            None => {
                pos = abs_start;
                break;
            }
        }
    }
    result.push_str(&s[pos..]);
    result
}

/// 逐块扫描 HTML：识别常见块级标签，其余按段落文本收集。
fn convert_block(html: &str, depth: usize, out: &mut String) {
    if depth > 6 {
        out.push_str(&inline_to_md(html));
        return;
    }
    let pos = 0;
    let bytes = html;
    let lower = html.to_lowercase();
    let tags = [
        ("h1", "# "), ("h2", "## "), ("h3", "### "), ("h4", "#### "), ("h5", "##### "), ("h6", "###### "),
        ("p", ""), ("blockquote", "> "), ("li", "- "), ("pre", "PRE"), ("table", "TABLE"), ("td", ""), ("th", ""),
    ];
    // 找最早出现的可识别标签
    let mut best: Option<(usize, usize, &'static str, &'static str)> = None; // (open_start, close_end, tag, prefix)
    for (tag, prefix) in &tags {
        let open = format!("<{tag}");
        if let Some(s_rel) = lower[pos..].find(&open) {
            let s = pos + s_rel;
            let close = format!("</{tag}>");
            if let Some(e_rel) = lower[s..].find(&close) {
                let e = s + e_rel + close.len();
                if best.map(|(bs, _, _, _)| s < bs).unwrap_or(true) {
                    best = Some((s, e, tag, prefix));
                }
            }
        }
    }
    if let Some((s, e, tag, prefix)) = best {
        // 标签前的普通文本
        if s > pos {
            let text = inline_to_md(&bytes[pos..s]);
            if !text.trim().is_empty() {
                out.push_str(&text);
                out.push_str("\n\n");
            }
        }
        let inner_start = lower[s..].find('>').map(|g| s + g + 1).unwrap_or(s);
        let inner = &bytes[inner_start..e - format!("</{tag}>").len()];
        if tag == "pre" {
            let code = strip_all_tags(inner);
            out.push_str("\n```\n");
            out.push_str(code.trim_end());
            out.push_str("\n```\n\n");
        } else if tag == "table" {
            out.push_str(&html_table_to_md(inner));
            out.push('\n');
        } else if tag == "blockquote" {
            let mut inner_md = String::new();
            convert_block(inner, depth + 1, &mut inner_md);
            for line in inner_md.lines() {
                out.push_str("> ");
                out.push_str(line);
                out.push('\n');
            }
            out.push('\n');
        } else if tag == "td" || tag == "th" {
            out.push_str(&inline_to_md(inner).replace('\n', " "));
        } else if tag.starts_with('h') {
            let text = inline_to_md(inner);
            out.push_str(&format!("\n{}{}\n\n", prefix, text.trim()));
        } else if tag == "li" {
            let text = inline_to_md(inner);
            out.push_str(&format!("- {}\n", text.trim()));
        } else {
            let text = inline_to_md(inner);
            if !text.trim().is_empty() {
                out.push_str(&format!("\n{}\n\n", text.trim()));
            }
        }
        convert_block(&bytes[e..], depth, out);
    } else {
        let text = inline_to_md(&bytes[pos..]);
        if !text.trim().is_empty() {
            out.push_str(&text.trim());
            out.push('\n');
        }
    }
}

fn strip_all_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    decode_entities(&out)
}

/// HTML 表格 → Markdown 表格（首行作表头）
fn html_table_to_md(table_inner: &str) -> String {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let lower = table_inner.to_lowercase();
    let mut pos = 0;
    while let Some(start) = lower[pos..].find("<tr") {
        let abs = pos + start;
        let Some(end_rel) = lower[abs..].find("</tr>") else { break };
        let row_inner = &table_inner[abs..abs + end_rel];
        let mut cells: Vec<String> = Vec::new();
        let row_lower = row_inner.to_lowercase();
        let mut cpos = 0;
        while let Some(cs) = row_lower[cpos..].find("<t") {
            let cabs = cpos + cs;
            let Some(cend_rel) = row_lower[cabs..].find("</t") else { break };
            let close_rel = row_lower[cabs + cend_rel..].find('>').map(|g| g + 1).unwrap_or(0);
            if close_rel == 0 {
                break;
            }
            let cell_inner_start = row_lower[cabs..].find('>').map(|g| cabs + g + 1).unwrap_or(cabs);
            let cell_inner = &row_inner[cell_inner_start..cabs + cend_rel];
            cells.push(inline_to_md(cell_inner).replace('\n', " ").replace('|', "\\|").trim().to_string());
            cpos = cabs + cend_rel + close_rel;
        }
        if !cells.is_empty() {
            rows.push(cells);
        }
        pos = abs + end_rel + 5;
    }
    if rows.is_empty() {
        return String::new();
    }
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let pad = |r: &Vec<String>| -> Vec<String> {
        let mut c = r.clone();
        c.resize(cols, String::new());
        c
    };
    let mut out = String::from("\n| ");
    out.push_str(&pad(&rows[0]).join(" | "));
    out.push_str(" |\n");
    out.push_str(&format!("{}|\n", "|---".repeat(cols)));
    for r in rows.iter().skip(1) {
        out.push_str("| ");
        out.push_str(&pad(r).join(" | "));
        out.push_str(" |\n");
    }
    out.push('\n');
    out
}

/// 解析 HTML 属性值（`=` 之后）：支持引号内 `\"` 转义。
fn parse_attr_value(rest: &str) -> Option<String> {
    let rest = rest.strip_prefix('\\').unwrap_or(rest);
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let chars: Vec<char> = rest.chars().collect();
    let mut close = 1;
    while close < chars.len() {
        if chars[close] == '\\' && close + 1 < chars.len() && chars[close + 1] == quote {
            close += 2; // 跳过转义引号
            continue;
        }
        if chars[close] == quote {
            break; // 结束引号
        }
        close += 1;
    }
    if close > chars.len() {
        return None;
    }
    Some(
        chars[1..close.min(chars.len())]
            .iter()
            .collect::<String>()
            .replace("\\\"", "\""),
    )
}

fn inline_to_md(html: &str) -> String {
    let mut s = html.to_string();
    // 超链接
    let link_re_text: Vec<(String, String)> = extract_links(&s);
    for (matched, replacement) in &link_re_text {
        s = s.replace(matched, replacement);
    }
    // 图片
    s = replace_img_tags(&s);
    // 粗体/斜体/行内代码
    s = wrap_tag(&s, "strong", "**");
    s = wrap_tag(&s, "b", "**");
    s = wrap_tag(&s, "em", "*");
    s = wrap_tag(&s, "i", "*");
    s = wrap_tag(&s, "code", "`");
    s = wrap_tag(&s, "mark", "==");
    // br / hr
    s = s.replace("<br>", "  \n").replace("<br/>", "  \n").replace("<br />", "  \n");
    s = s.replace("<hr>", "\n---\n").replace("<hr/>", "\n---\n");
    strip_all_tags(&s)
}

fn extract_links(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let lower = s.to_lowercase();
    let mut pos = 0;
    while let Some(start) = lower[pos..].find("<a ") {
        let abs = pos + start;
        if let Some(end_rel) = lower[abs..].find("</a>") {
            let end = abs + end_rel + 4;
            let tag = &s[abs..end];
            let href = tag
                .to_lowercase()
                .find("href=")
                .and_then(|i| parse_attr_value(&tag[i + 5..]))
                .unwrap_or_default();
            let text = strip_all_tags(&tag[tag.find('>').map(|i| i + 1).unwrap_or(0)..tag.rfind("</a>").unwrap_or(tag.len())]);
            out.push((tag.to_string(), format!("[{text}]({href})")));
            pos = end;
        } else {
            break;
        }
    }
    out
}

fn replace_img_tags(s: &str) -> String {
    let mut result = s.to_string();
    let lower = s.to_lowercase();
    let mut pos = 0;
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    while let Some(start) = lower[pos..].find("<img") {
        let abs = pos + start;
        let end_rel = lower[abs..].find('>').map(|g| g + 1).unwrap_or(0);
        if end_rel == 0 {
            break;
        }
        let end = abs + end_rel;
        let tag = &s[abs..end];
        let attr = |name: &str| -> String {
            let low = tag.to_lowercase();
            low.find(&format!("{name}="))
                .and_then(|i| parse_attr_value(&tag[i + name.len() + 1..]))
                .unwrap_or_default()
        };
        let src = attr("src");
        let alt = attr("alt");
        edits.push((abs, end, format!("![{alt}]({src})")));
        pos = end;
    }
    for (from, to, replacement) in edits.iter().rev() {
        result.replace_range(from..to, replacement);
    }
    result
}

fn wrap_tag(s: &str, tag: &str, marker: &str) -> String {
    let mut result = s.to_string();
    let open = format!("<{tag}");
    loop {
        let lower = result.to_lowercase();
        let Some(start) = lower.find(&open) else { break };
        let Some(gt) = lower[start..].find('>') else { break };
        let inner_start = start + gt + 1;
        let close = format!("</{tag}>");
        let Some(end_rel) = lower[inner_start..].find(&close) else { break };
        let inner_end = inner_start + end_rel;
        let inner = &result[inner_start..inner_end];
        let replacement = format!("{marker}{}{marker}", inner);
        result.replace_range(start..inner_end + close.len(), &replacement);
    }
    result
}

fn decode_entities(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}
