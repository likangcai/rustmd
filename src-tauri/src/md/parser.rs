use std::collections::HashMap;
use std::ops::Range;

use pulldown_cmark::{html, CowStr, Event, Options, Parser, Tag, TagEnd};
use serde::{Deserialize, Serialize};

use crate::md::anchor::BlockAnchor;
use crate::md::line_index::LineIndex;
use crate::md::toc::{slugify, TocItem};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedDoc {
    pub html: String,
    pub anchors: Vec<BlockAnchor>,
    pub toc: Vec<TocItem>,
    pub frontmatter: Vec<FrontmatterEntry>,
    pub word_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrontmatterEntry {
    pub key: String,
    pub value: String,
}

struct HeadingInfo {
    byte: usize,
    level: u8,
    text: String,
    anchor_id: String,
}

fn extract_frontmatter(src: &str) -> (Vec<FrontmatterEntry>, &str, usize) {
    if !src.starts_with("---") {
        return (Vec::new(), src, 0);
    }
    let first_line_end = match src.find('\n') {
        Some(i) => i,
        None => return (Vec::new(), src, 0),
    };
    let first_line = src[..first_line_end].trim_end_matches('\r');
    if first_line != "---" {
        return (Vec::new(), src, 0);
    }
    let mut search = first_line_end + 1;
    while search < src.len() {
        let line_end = src[search..]
            .find('\n')
            .map(|i| search + i)
            .unwrap_or(src.len());
        let line = src[search..line_end].trim_end_matches('\r');
        if line == "---" || line == "..." {
            let body = &src[line_end..];
            let body_start = line_end;
            let mut entries = Vec::new();
            for l in src[first_line_end + 1..search].lines() {
                if let Some((k, v)) = l.split_once(':') {
                    let key = k.trim().to_string();
                    if !key.is_empty() {
                        entries.push(FrontmatterEntry {
                            key,
                            value: v.trim().trim_matches('"').trim_matches('\'').to_string(),
                        });
                    }
                }
            }
            return (entries, body, body_start);
        }
        search = if line_end < src.len() { line_end + 1 } else { break };
    }
    (Vec::new(), src, 0)
}

/// 多行 $$ 公式块保护：块内的裸 = / - 行会触发 CommonMark setext 标题解析，
/// 把公式段落腰斩成「标题 + 残留文本」。此处把 $$ 块替换为占位段落
/// （占位行按原块字节数空格填充、总行数不变，源码行/字节映射不受影响），
/// HTML 渲染完成后由 restore_math_blocks 还原为公式 span。
fn protect_math_blocks(src: &str) -> (String, Vec<(String, String)>) {
    // 使用 split('\n') 而非 lines()，保留 CRLF 的 '\r'，保证逐行字节内容与行数不变
    let lines: Vec<&str> = src.split('\n').collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut math_blocks: Vec<(String, String)> = Vec::new();
    // 围栏代码块（``` / ~~~）内的 $$ 行不是公式，必须跳过
    let mut fence: Option<String> = None;
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim_start();
        if let Some(f) = &fence {
            out.push(lines[i].to_string());
            if trimmed.starts_with(f.as_str()) {
                fence = None;
            }
            i += 1;
            continue;
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fence = Some(trimmed[..3].to_string());
            out.push(lines[i].to_string());
            i += 1;
            continue;
        }
        if lines[i].trim() == "$$" {
            if let Some(close) = (i + 1..lines.len()).find(|&j| lines[j].trim() == "$$") {
                let latex = lines[i + 1..close].join("\n");
                let ph = format!("MATHBLOCKPLACEHOLDER{}", math_blocks.len());
                math_blocks.push((ph.clone(), latex));
                // 占位行填充至原块各行字节总宽，保证后续内容的字节偏移不变
                let orig_len: usize = lines[i..=close].iter().map(|l| l.len()).sum();
                let mut padded = ph.clone();
                let target = orig_len;
                if padded.len() < target {
                    padded.push_str(&" ".repeat(target - padded.len()));
                }
                out.push(padded);
                for _ in i + 1..=close {
                    out.push(String::new());
                }
                i = close + 1;
                continue;
            }
        }
        out.push(lines[i].to_string());
        i += 1;
    }
    (out.join("\n"), math_blocks)
}

/// 把占位段落还原为前端 KaTeX 可增强的公式 span（内容 HTML 转义）。
fn restore_math_blocks(html: &str, blocks: &[(String, String)]) -> String {
    let mut out = html.to_string();
    for (ph, latex) in blocks {
        let escaped = latex
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let span = format!("<span class=\"math math-display\">{escaped}</span>");
        let paragraph = format!("<p>{ph}</p>");
        if out.contains(&paragraph) {
            out = out.replace(&paragraph, &span);
        } else if out.contains(ph.as_str()) {
            out = out.replace(ph.as_str(), &span);
        }
    }
    out
}

fn sanitize_html(raw: &str) -> String {
    ammonia::Builder::new()
        .add_tags(["input", "del", "ins", "sup", "sub", "mark", "u", "video", "audio", "svg", "circle", "text", "caption", "rect", "line", "path", "g", "ellipse", "polyline", "polygon", "tspan", "defs"])
        .add_tag_attributes("input", ["type", "checked", "disabled"])
        .add_tag_attributes("code", ["class"])
        .add_tag_attributes("pre", ["class"])
        .add_tag_attributes("span", ["class"])
        .add_tag_attributes("th", ["align"])
        .add_tag_attributes("td", ["align"])
        .add_tag_attributes("a", ["id", "target"])
        // 插入菜单 HTML 布局 / 音视频 / SVG 模板所需属性（见 docs/SECURITY.md）
        .add_generic_attributes(["id", "data-source-line", "data-end-line", "style", "align", "width", "height", "controls"])
        .add_tag_attributes("svg", ["viewbox", "viewBox", "xmlns", "preserveaspectratio", "fill", "stroke", "stroke-width"])
        .add_tag_attributes("circle", ["cx", "cy", "r", "fill", "stroke", "stroke-width", "stroke-dasharray", "stroke-dashoffset", "stroke-linecap"])
        .add_tag_attributes("text", ["x", "y", "text-anchor", "font-size", "fill", "font-weight", "font-family", "dominant-baseline"])
        // 内联 SVG 图形元素（示例文档「引用式图形」实际用到的 rect/line 等）
        .add_tag_attributes("rect", ["x", "y", "width", "height", "rx", "ry", "fill", "stroke", "stroke-width", "opacity"])
        .add_tag_attributes("line", ["x1", "y1", "x2", "y2", "stroke", "stroke-width", "stroke-dasharray", "opacity"])
        .add_tag_attributes("path", ["d", "fill", "stroke", "stroke-width", "opacity"])
        .add_tag_attributes("g", ["transform", "fill", "stroke", "stroke-width", "opacity"])
        .add_tag_attributes("ellipse", ["cx", "cy", "rx", "ry", "fill", "stroke", "stroke-width"])
        .add_tag_attributes("polyline", ["points", "fill", "stroke", "stroke-width"])
        .add_tag_attributes("polygon", ["points", "fill", "stroke", "stroke-width"])
        .add_tag_attributes("tspan", ["x", "y", "fill", "font-size"])
        .add_tag_attributes("video", ["src", "controls"])
        .add_tag_attributes("audio", ["src", "controls"])
        .link_rel(Some("noopener noreferrer"))
        .clean(raw)
        .to_string()
}

pub fn parse_markdown(src: &str) -> ParsedDoc {
    let (frontmatter, body, body_start) = extract_frontmatter(src);
    // frontmatter 之后正文起始行（1-based 偏移 = 前面 '\n' 的个数）
    let body_start_line = src[..body_start].bytes().filter(|&b| b == b'\n').count();
    // 多行 $$ 块保护：块内的裸 = / - 行会触发 CommonMark setext 标题解析，
    // 把公式段落腰斩成「标题 + 残留文本」（示例文档《矩阵表示》实际写法）。
    // 占位替换保持行数不变，因此基于替换后 body 的行索引加 body_start_line
    // 即可精确映射回原始源码行号（不受 CRLF 与占位长度影响）。
    let (body, math_blocks) = protect_math_blocks(body);
    let line_index = LineIndex::new(&body);
    let mut options = Options::ENABLE_GFM
        | Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_SMART_PUNCTUATION
        | Options::ENABLE_MATH
        | Options::ENABLE_HEADING_ATTRIBUTES
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    options.remove(Options::ENABLE_YAML_STYLE_METADATA_BLOCKS);
    options.remove(Options::ENABLE_PLUSES_DELIMITED_METADATA_BLOCKS);

    let events: Vec<(Event<'_>, Range<usize>)> =
        Parser::new_ext(&body, options).into_offset_iter().collect();

    // Pre-pass: gather headings with deduplicated anchor ids.
    let mut headings: Vec<HeadingInfo> = Vec::new();
    let mut used_ids: HashMap<String, usize> = HashMap::new();
    let mut in_heading = false;
    let mut heading_level: u8 = 1;
    let mut heading_byte = 0;
    let mut heading_text = String::new();
    let mut heading_explicit_id: Option<String> = None;
    for (event, range) in &events {
        match event {
            Event::Start(Tag::Heading { level, id, .. }) => {
                in_heading = true;
                heading_level = *level as u8;
                heading_byte = range.start;
                heading_text.clear();
                heading_explicit_id = id.as_ref().map(|s| s.to_string());
            }
            Event::End(TagEnd::Heading(_)) => {
                if in_heading {
                    let base = heading_explicit_id
                        .take()
                        .unwrap_or_else(|| slugify(&heading_text));
                    let count = used_ids.entry(base.clone()).or_insert(0);
                    *count += 1;
                    let anchor_id = if *count == 1 {
                        base
                    } else {
                        format!("{base}-{count}")
                    };
                    headings.push(HeadingInfo {
                        byte: heading_byte,
                        level: heading_level,
                        text: heading_text.trim().to_string(),
                        anchor_id,
                    });
                }
                in_heading = false;
            }
            Event::Text(t) | Event::Code(t) if in_heading => {
                heading_text.push_str(t);
            }
            _ => {}
        }
    }

    // Group events into top-level blocks using their source ranges.
    type BlockEvents<'a> = (usize, usize, Vec<(Event<'a>, Range<usize>)>);
    let mut blocks: Vec<BlockEvents<'_>> = Vec::new();
    let mut i = 0;
    while i < events.len() {
        let start_byte = events[i].1.start;
        let mut depth = 0usize;
        let mut block_events = Vec::new();
        let mut end_byte = start_byte;
        loop {
            if i >= events.len() {
                break;
            }
            let (ev, range) = events[i].clone();
            block_events.push((ev.clone(), range.clone()));
            end_byte = range.end;
            match ev {
                Event::Start(_) => depth += 1,
                Event::End(_) => depth = depth.saturating_sub(1),
                _ => {}
            }
            i += 1;
            if depth == 0 {
                break;
            }
        }
        blocks.push((start_byte, end_byte, block_events));
    }

    let mut html_out = String::with_capacity(body.len() * 2);
    let mut anchors = Vec::with_capacity(blocks.len());

    for (idx, (start_byte, end_byte, block_events)) in blocks.into_iter().enumerate() {
        let start_line = line_index.line_of(start_byte) + body_start_line;
        let end_line = line_index.line_of(end_byte.saturating_sub(1).max(start_byte)) + body_start_line;
        let html_id = format!("blk-{idx}");

        let mut render_events: Vec<Event<'_>> = Vec::with_capacity(block_events.len());
        for (event, range) in block_events {
            let event = match event {
                Event::Start(Tag::Heading {
                    level,
                    id,
                    classes,
                    attrs,
                }) => {
                    let anchor = headings
                        .iter()
                        .find(|h| h.byte == range.start)
                        .map(|h| h.anchor_id.clone());
                    let new_id = anchor.or(id.map(|s| s.to_string())).map(CowStr::from);
                    Event::Start(Tag::Heading {
                        level,
                        id: new_id,
                        classes,
                        attrs,
                    })
                }
                other => other,
            };
            render_events.push(event);
        }

        let mut raw = String::new();
        html::push_html(&mut raw, render_events.into_iter());
        let clean = sanitize_html(&raw);
        let clean = restore_math_blocks(&clean, &math_blocks);
        if clean.trim().is_empty() {
            continue;
        }
        html_out.push_str(&format!(
            "<div class=\"md-block\" id=\"{}\" data-source-line=\"{}\" data-end-line=\"{}\">{}</div>\n",
            html_id, start_line, end_line, clean
        ));
        anchors.push(BlockAnchor {
            start_line,
            end_line,
            html_id,
        });
    }

    let toc: Vec<TocItem> = headings
        .iter()
        .map(|h| TocItem {
            level: h.level,
            text: h.text.clone(),
            source_line: line_index.line_of(h.byte) + body_start_line,
            anchor_id: h.anchor_id.clone(),
        })
        .collect();
    let word_count = count_words(&body);
    ParsedDoc {
        html: html_out,
        anchors,
        toc,
        frontmatter,
        word_count,
    }
}

fn count_words(s: &str) -> usize {
    let mut count = 0;
    let mut in_word = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            in_word = false;
        } else if ('\u{4E00}'..='\u{9FFF}').contains(&ch)
            || ('\u{3040}'..='\u{30FF}').contains(&ch)
            || ('\u{AC00}'..='\u{D7AF}').contains(&ch)
        {
            count += 1;
            in_word = false;
        } else if !in_word {
            count += 1;
            in_word = true;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headings_and_blocks() {
        let doc = parse_markdown("# 标题一\n\n段落文本\n\n## 标题二\n\n```rust\nfn main() {}\n```\n");
        assert_eq!(doc.toc.len(), 2);
        assert_eq!(doc.toc[0].level, 1);
        assert_eq!(doc.toc[0].source_line, 1);
        assert_eq!(doc.toc[1].source_line, 5);
        assert_eq!(doc.anchors.len(), 4);
        assert_eq!(doc.anchors[0].start_line, 1);
        assert!(doc.html.contains("data-source-line=\"1\""));
        assert!(doc.html.contains("id=\"标题一\""));
        assert!(doc.word_count > 0);
    }

    #[test]
    fn strips_xss() {
        let doc = parse_markdown("# Hi\n\n<script>alert(1)</script>\n\n[bad](javascript:alert(1))\n");
        assert!(!doc.html.contains("<script"));
        assert!(!doc.html.contains("javascript:"));
    }

    #[test]
    fn keeps_layout_template_html_and_strips_dangerous() {
        let doc = parse_markdown(
            "<div align=\"center\" style=\"color:#e74c3c\">居中</div>\n\n<video src=\"a.mp4\" controls></video>\n\n<svg viewBox=\"0 0 36 36\"><circle cx=\"18\" cy=\"18\" r=\"15\"></circle></svg>\n\n<mark>高亮</mark><u>下划线</u>\n\n<iframe src=\"https://evil\"></iframe>\n",
        );
        assert!(doc.html.contains(r#"align="center""#), "align 应保留");
        assert!(doc.html.contains("style"), "style 应保留");
        assert!(doc.html.contains("<video"), "video 应保留");
        assert!(doc.html.contains("viewbox") || doc.html.contains("viewBox"), "viewBox 应保留");
        assert!(doc.html.contains("<mark>"), "mark 应保留");
        assert!(doc.html.contains("<u>"), "u 应保留");
        assert!(!doc.html.contains("iframe"), "iframe 必须被剥离");
        assert!(!doc.html.contains("<script"), "script 必须被剥离");
    }

    #[test]
    fn frontmatter_and_dedup_headings() {
        let doc = parse_markdown("---\ntitle: 测试\ndate: 2026\n---\n\n# 相同\n\n# 相同\n");
        assert_eq!(doc.frontmatter.len(), 2);
        assert_eq!(doc.frontmatter[0].key, "title");
        assert_eq!(doc.frontmatter[0].value, "测试");
        assert_eq!(doc.toc.len(), 2);
        assert_eq!(doc.toc[0].source_line, 6);
        assert_ne!(doc.toc[0].anchor_id, doc.toc[1].anchor_id);
    }

    // 多行 $$ 块（示例文档《矩阵表示》实际写法）：应识别为 display 公式并保留换行/转义
    #[test]
    fn multiline_math_block_recognized() {
        let doc = parse_markdown(
            "矩阵表示：\n\n$$\n\\begin{pmatrix}\na & b \\\\\nc & d\n\\end{pmatrix}\n$$\n",
        );
        assert!(doc.html.contains("math math-display"), "多行 $$ 块应输出 display 公式: {}", doc.html);
        assert!(doc.html.contains(r"\begin{pmatrix}"));
        assert!(doc.html.contains(r"a &amp; b \\"));
        assert!(!doc.html.contains("$$"), "公式内容不应残留 $$ 定界符");
    }

    #[test]
    fn inline_svg_survives_sanitizer() {
        // 示例文档「引用式图形」：rect/line 等图形元素与 fill 颜色不应被净化器剥离
        let doc = parse_markdown(
            "<svg width=\"240\" height=\"80\" viewBox=\"0 0 240 80\">\n  <rect x=\"10\" y=\"20\" width=\"80\" height=\"40\" rx=\"6\" fill=\"#4f8cff\"/>\n  <text x=\"50\" y=\"45\" fill=\"#fff\" font-size=\"14\">输入</text>\n  <line x1=\"90\" y1=\"40\" x2=\"150\" y2=\"40\" stroke=\"#888\" stroke-width=\"2\"/>\n</svg>\n",
        );
        assert!(doc.html.contains("<rect"), "rect 不应被剥离: {}", doc.html);
        assert!(doc.html.contains("<line"), "line 不应被剥离: {}", doc.html);
        assert!(doc.html.contains("fill=\"#4f8cff\""), "fill 颜色应保留: {}", doc.html);
    }

    #[test]
    fn math_like_lines_in_code_fence_untouched() {
        // 代码围栏内出现的 $$ 行不是公式，占位保护不应破坏围栏内容
        let doc = parse_markdown("```\n$$\nx = 1\n$$\n```\n");
        assert!(doc.html.contains("$$"), "围栏内的 $$ 应原样保留: {}", doc.html);
        assert!(!doc.html.contains("math math-display"), "围栏内容不应被识别为公式: {}", doc.html);
    }

    #[test]
    fn multiline_math_with_equals_line() {
        // 示例文档《矩阵表示》实际写法：$$ 块内含裸 = 行（setext H1 下划线），
        // 曾导致公式段落被腰斩成「标题 + 残留文本」而渲染失败
        let doc = parse_markdown(
            "$$\n\\begin{pmatrix}\na & b \\\\\nc & d\n\\end{pmatrix}\n=\n\\begin{pmatrix}\nx \\\\\ny\n\\end{pmatrix}\n$$\n",
        );
        assert!(doc.html.contains("math math-display"), "含 = 行的多行 $$ 块应输出 display 公式: {}", doc.html);
        assert!(!doc.html.contains("$$"), "公式内容不应残留 $$ 定界符");
        // setext 标题不应吃掉公式内容
        assert!(!doc.html.contains("<h1>"), "公式块不应被解析为 setext 标题: {}", doc.html);
    }

    #[test]
    fn crlf_and_math_block_keep_exact_source_lines() {
        // 回归：CRLF 与 $$ 占位曾导致源码行号映射持续漂移，破坏编辑↔预览双向同步
        let crlf = "# 标题\r\n\r\n第一段\r\n\r\n## 目标\r\n";
        let doc = parse_markdown(crlf);
        assert_eq!(doc.toc.len(), 2);
        assert_eq!(doc.toc[1].source_line, 5);
        assert!(doc.html.contains("data-source-line=\"5\""), "CRLF 目标行应为 5: {}", doc.html);

        let with_math = "引言\n\n$$\na = 1\n$$\n\n## 目标\n";
        let doc = parse_markdown(with_math);
        assert_eq!(doc.toc.len(), 1);
        assert_eq!(doc.toc[0].source_line, 7);
        assert!(doc.html.contains("data-source-line=\"7\""), "公式块后标题应为第 7 行: {}", doc.html);
    }
}
