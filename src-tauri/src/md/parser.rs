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

fn sanitize_html(raw: &str) -> String {
    ammonia::Builder::new()
        .add_tags(["input", "del", "ins", "sup", "sub", "mark", "u", "video", "audio", "svg", "circle", "text", "caption"])
        .add_tag_attributes("input", ["type", "checked", "disabled"])
        .add_tag_attributes("code", ["class"])
        .add_tag_attributes("pre", ["class"])
        .add_tag_attributes("span", ["class"])
        .add_tag_attributes("th", ["align"])
        .add_tag_attributes("td", ["align"])
        .add_tag_attributes("a", ["id", "target"])
        // 插入菜单 HTML 布局 / 音视频 / SVG 模板所需属性（见 docs/SECURITY.md）
        .add_generic_attributes(["id", "data-source-line", "data-end-line", "style", "align", "width", "height", "controls"])
        .add_tag_attributes("svg", ["viewbox", "viewBox"])
        .add_tag_attributes("circle", ["cx", "cy", "r", "fill", "stroke", "stroke-width", "stroke-dasharray", "stroke-dashoffset", "stroke-linecap"])
        .add_tag_attributes("text", ["x", "y", "text-anchor", "font-size"])
        .add_tag_attributes("video", ["src", "controls"])
        .add_tag_attributes("audio", ["src", "controls"])
        .link_rel(Some("noopener noreferrer"))
        .clean(raw)
        .to_string()
}

pub fn parse_markdown(src: &str) -> ParsedDoc {
    let (frontmatter, body, body_start) = extract_frontmatter(src);
    let line_index = LineIndex::new(src);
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
        Parser::new_ext(body, options).into_offset_iter().collect();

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
                heading_byte = body_start + range.start;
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
        let abs_start = body_start + start_byte;
        let abs_end = body_start + end_byte;
        let start_line = line_index.line_of(abs_start);
        let end_line = line_index.line_of(abs_end.saturating_sub(1).max(abs_start));
        let html_id = format!("blk-{idx}");

        let mut render_events: Vec<Event<'_>> = Vec::with_capacity(block_events.len());
        for (event, range) in block_events {
            let abs = body_start + range.start;
            let event = match event {
                Event::Start(Tag::Heading {
                    level,
                    id,
                    classes,
                    attrs,
                }) => {
                    let anchor = headings
                        .iter()
                        .find(|h| h.byte == abs)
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
            source_line: line_index.line_of(h.byte),
            anchor_id: h.anchor_id.clone(),
        })
        .collect();
    let word_count = count_words(body);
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
}
