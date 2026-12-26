use base64::{engine::general_purpose::STANDARD, Engine};
use once_cell::sync::Lazy;
use regex::Regex;
use std::io::Write;
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

use crate::io::path::resolve_within_base;
use crate::md::parser::FrontmatterEntry;

static BLOCK_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?s)<div class="md-block"[^>]*>(.*?)</div>"#).unwrap()
});
static OPEN_TAG_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?s)^<([a-zA-Z0-9]+)\b([^>]*)>(.*)$").unwrap());
static LI_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<li\b[^>]*>(.*?)</li>").unwrap());
static P_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<p\b[^>]*>(.*?)</p>").unwrap());
static TR_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<tr\b[^>]*>(.*?)</tr>").unwrap());
static CELL_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<t[hd]\b[^>]*>(.*?)</t[hd]>").unwrap());
static TAG_STRIP_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"<[^>]+>").unwrap());
static ATTR_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r#"\b([a-zA-Z0-9_-]+)\s*=\s*"([^"]*)""#).unwrap());
static IMG_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r#"(?s)<img\b([^>]*)>"#).unwrap());
static HR_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"<hr\s*/?>").unwrap());
static ENTITY_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"&(#x[0-9a-fA-F]+|#[0-9]+|[a-zA-Z]+);").unwrap());

#[derive(Default)]
struct RelStore {
    items: Vec<(String, String, String)>, // id, type, target
}

impl RelStore {
    fn add_hyperlink(&mut self, url: &str) -> String {
        let id = format!("rId{}", self.items.len() + 1);
        self.items.push((
            id.clone(),
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink".into(),
            url.to_string(),
        ));
        id
    }

    fn add_image(&mut self, target: &str) -> String {
        let id = format!("rId{}", self.items.len() + 1);
        self.items.push((
            id.clone(),
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image".into(),
            target.to_string(),
        ));
        id
    }

    fn to_xml(&self) -> String {
        let mut s = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        );
        for (id, ty, target) in &self.items {
            let mode = if ty.ends_with("/hyperlink") {
                r#" TargetMode="External""#
            } else {
                ""
            };
            s.push_str(&format!(
                r#"<Relationship Id="{}" Type="{}" Target="{}"{} />"#,
                id,
                ty,
                xml_escape(target),
                mode
            ));
        }
        s.push_str("</Relationships>");
        s
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn decode_entities(s: &str) -> String {
    ENTITY_RE
        .replace_all(s, |caps: &regex::Captures| {
            let e = &caps[1];
            if let Some(hex) = e.strip_prefix("#x") {
                if let Ok(code) = u32::from_str_radix(hex, 16) {
                    return char::from_u32(code)
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| caps[0].to_string());
                }
            }
            if let Some(dec) = e.strip_prefix('#') {
                if let Ok(code) = dec.parse::<u32>() {
                    return char::from_u32(code)
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| caps[0].to_string());
                }
            }
            match e {
                "amp" => "&".into(),
                "lt" => "<".into(),
                "gt" => ">".into(),
                "quot" => "\"".into(),
                "apos" => "'".into(),
                "nbsp" => " ".into(),
                _ => caps[0].to_string(),
            }
        })
        .into_owned()
}

fn attr(attrs: &str, name: &str) -> Option<String> {
    ATTR_RE
        .captures_iter(attrs)
        .find(|c| &c[1] == name)
        .map(|c| decode_entities(&c[2]))
}

struct RunStyle {
    bold: bool,
    italic: bool,
    code: bool,
    hyperlink: Option<String>,
}

fn runs_from_html(inner: &str, rels: &mut RelStore) -> String {
    let mut out = String::new();
    let mut style = RunStyle {
        bold: false,
        italic: false,
        code: false,
        hyperlink: None,
    };
    let mut pos = 0;
    let bytes = inner.as_bytes();
    while pos < bytes.len() {
        if bytes[pos] == b'<' {
            if let Some(end_rel) = inner[pos..].find(">") {
                let tag_str = &inner[pos + 1..pos + end_rel];
                let tag_name = tag_str
                    .trim_start_matches('/')
                    .split(|c: char| c.is_whitespace() || c == '/')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let closing = tag_str.starts_with('/');
                let self_closing = tag_str.trim_end().ends_with('/') || tag_name == "br";
                match tag_name.as_str() {
                    "strong" | "b" => style.bold = !closing,
                    "em" | "i" => style.italic = !closing,
                    "code" => style.code = !closing,
                    "a" => {
                        if closing {
                            style.hyperlink = None;
                        } else {
                            style.hyperlink = attr(tag_str, "href");
                        }
                    }
                    "br" => out.push_str("<w:br/>"),
                    _ => {}
                }
                pos += end_rel + 1;
                let _ = self_closing;
                continue;
            }
        }
        let next = inner[pos..]
            .find('<')
            .map(|i| pos + i)
            .unwrap_or(inner.len());
        let text = decode_entities(&inner[pos..next]);
        if !text.is_empty() {
            if let Some(href) = style.hyperlink.clone() {
                let rid = rels.add_hyperlink(&href);
                out.push_str(&format!(r#"<w:hyperlink r:id="{}"><w:r>"#, rid));
            } else {
                out.push_str("<w:r>");
            }
            let mut rpr = String::new();
            if style.bold {
                rpr.push_str("<w:b/>");
            }
            if style.italic {
                rpr.push_str("<w:i/>");
            }
            if style.code {
                rpr.push_str(r#"<w:rFonts w:ascii="Consolas" w:hAnsi="Consolas" w:eastAsia="Consolas"/>"#);
            }
            if !rpr.is_empty() {
                out.push_str("<w:rPr>");
                out.push_str(&rpr);
                out.push_str("</w:rPr>");
            }
            out.push_str(&format!(
                r#"<w:t xml:space="preserve">{}</w:t>"#,
                xml_escape(&text)
            ));
            out.push_str("</w:r>");
            if style.hyperlink.is_some() {
                out.push_str("</w:hyperlink>");
            }
        }
        pos = next;
    }
    out
}

fn paragraph(text_runs: &str, style: Option<&str>) -> String {
    let ppr = match style {
        Some(s) => format!(r#"<w:pPr><w:pStyle w:val="{}"/></w:pPr>"#, s),
        None => String::new(),
    };
    format!("<w:p>{}{}</w:p>", ppr, text_runs)
}

fn collect_text(html: &str) -> String {
    let plain = TAG_STRIP_RE.replace_all(html, "").into_owned();
    decode_entities(&plain)
}

fn img_data(
    attrs: &str,
    base_dir: Option<&str>,
    rels: &mut RelStore,
    media: &mut Vec<(String, Vec<u8>)>,
) -> Option<(String, u32, u32)> {
    let src = attr(attrs, "src")?;
    let width = attr(attrs, "width")
        .and_then(|v| v.trim_end_matches("px").parse::<u32>().ok())
        .unwrap_or(480);
    let height = attr(attrs, "height")
        .and_then(|v| v.trim_end_matches("px").parse::<u32>().ok())
        .unwrap_or(320);
    let bytes = if let Some(b64) = src.strip_prefix("data:") {
        let (_, data) = b64.split_once(',')?;
        STANDARD.decode(data).ok()?
    } else {
        // 只允许读取 base_dir 内的图片，防止 Markdown 借导出外带任意本地文件
        let clean = src.split(['?', '#']).next().unwrap_or(&src);
        let path = resolve_within_base(Path::new(base_dir?), clean)?;
        std::fs::read(path).ok()?
    };
    let ext = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "png"
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        "jpeg"
    } else if bytes.starts_with(b"GIF") {
        "gif"
    } else {
        "png"
    };
    let target = format!("media/image{}.{}", media.len() + 1, ext);
    let rid = rels.add_image(&target);
    media.push((target, bytes));
    Some((rid, width, height))
}

fn drawing_xml(rid: &str, width_px: u32, height_px: u32) -> String {
    // 1 px ≈ 9525 EMU at 96 DPI, cap width at ~5.9 inch to fit A4.
    let mut cx = (width_px * 9525).clamp(95250, 5_400_000);
    let mut cy = (height_px * 9525).max(95250);
    let ratio = cx as f64 / cy as f64;
    if cx > 5_400_000 {
        cx = 5_400_000;
        cy = (cx as f64 / ratio) as u32;
    }
    format!(
        r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0">
<wp:extent cx="{}" cy="{}"/><wp:docPr id="1" name="image"/>
<a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
<a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">
<pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">
<pic:nvPicPr><pic:cNvPr id="0" name="image"/><pic:cNvPicPr/></pic:nvPicPr>
<pic:blipFill><a:blip r:embed="{}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>
<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{}" cy="{}"/></a:xfrm>
<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>
</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#,
        cx, cy, rid, cx, cy
    )
}

fn heading_style(level: usize) -> &'static str {
    match level {
        1 => "Heading1",
        2 => "Heading2",
        3 => "Heading3",
        4 => "Heading4",
        5 => "Heading5",
        _ => "Heading6",
    }
}

pub fn export_docx_light(
    title: &str,
    preview_html: &str,
    frontmatter: &[FrontmatterEntry],
    output_path: &str,
    base_dir: Option<&str>,
) -> Result<String, String> {
    let path = crate::io::path::normalize_path(output_path)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut rels = RelStore::default();
    let mut media: Vec<(String, Vec<u8>)> = Vec::new();
    let mut body = String::new();

    if !frontmatter.is_empty() {
        let mut rows = String::new();
        for item in frontmatter {
            rows.push_str(&format!(
                "<w:tr><w:tc><w:p>{}</w:p></w:tc><w:tc><w:p>{}</w:p></w:tc></w:tr>",
                paragraph(&runs_from_html(&xml_escape(&item.key), &mut rels), None),
                paragraph(&runs_from_html(&xml_escape(&item.value), &mut rels), None)
            ));
        }
        body.push_str(&format!(
            "<w:tbl><w:tblPr><w:tblBorders><w:top w:val=\"single\" w:sz=\"4\"/><w:bottom w:val=\"single\" w:sz=\"4\"/><w:left w:val=\"single\" w:sz=\"4\"/><w:right w:val=\"single\" w:sz=\"4\"/></w:tblBorders></w:tblPr>{}</w:tbl>",
            rows
        ));
    }

    let mut block_text = String::new();
    for caps in BLOCK_RE.captures_iter(preview_html) {
        block_text.push_str(&caps[1]);
        block_text.push('\n');
    }
    if block_text.is_empty() {
        block_text = crate::export::html::strip_editor_attrs(preview_html);
    }

    for line in block_text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if HR_RE.is_match(line) {
            body.push_str(
                r#"<w:p><w:pPr><w:pBdr><w:bottom w:val="single" w:sz="6" w:space="1" w:color="auto"/></w:pBdr></w:pPr></w:p>"#,
            );
            continue;
        }
        if let Some(caps) = IMG_RE.captures(line) {
            if let Some((rid, w, h)) = img_data(&caps[1], base_dir, &mut rels, &mut media) {
                body.push_str(&format!("<w:p>{}</w:p>", drawing_xml(&rid, w, h)));
            }
            continue;
        }
        if let Some(caps) = OPEN_TAG_RE.captures(line) {
            let tag = caps[1].to_ascii_lowercase();
            let attrs = caps[2].to_string();
            let rest = &caps[3];
            let close = format!("</{tag}>");
            let inner = rest.strip_suffix(&close).unwrap_or(rest);
            match tag.as_str() {
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    let level = tag[1..].parse::<usize>().unwrap_or(1);
                    body.push_str(&paragraph(
                        &runs_from_html(inner, &mut rels),
                        Some(heading_style(level)),
                    ));
                }
                "p" => {
                    body.push_str(&paragraph(&runs_from_html(inner, &mut rels), None));
                }
                "ul" | "ol" => {
                    let ordered = tag == "ol";
                    let start = attr(&attrs, "start").and_then(|s| s.parse::<usize>().ok()).unwrap_or(1);
                    for (idx, li) in (start..).zip(LI_RE.captures_iter(inner)) {
                        let prefix = if ordered {
                            format!("{}. ", idx)
                        } else {
                            "• ".to_string()
                        };
                        let content = format!(
                            "<w:r><w:t xml:space=\"preserve\">{}</w:t></w:r>{}",
                            xml_escape(&prefix),
                            runs_from_html(&li[1], &mut rels)
                        );
                        body.push_str(&paragraph(&content, Some("ListParagraph")));
                    }
                }
                "blockquote" => {
                    for p in P_RE.captures_iter(inner) {
                        let content = format!(
                            "<w:r><w:t xml:space=\"preserve\">&gt; </w:t></w:r>{}",
                            runs_from_html(&p[1], &mut rels)
                        );
                        body.push_str(&paragraph(&content, Some("Quote")));
                    }
                }
                "pre" => {
                    let text = collect_text(inner);
                    for code_line in text.lines() {
                        let content = format!(
                            "<w:r><w:rPr><w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\" w:eastAsia=\"Consolas\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>",
                            xml_escape(code_line)
                        );
                        body.push_str(&paragraph(&content, Some("CodeBlock")));
                    }
                }
                "table" => {
                    let mut table_xml = String::from("<w:tbl>");
                    for tr in TR_RE.captures_iter(inner) {
                        table_xml.push_str("<w:tr>");
                        for cell in CELL_RE.captures_iter(&tr[1]) {
                            table_xml.push_str("<w:tc>");
                            table_xml.push_str(&paragraph(
                                &runs_from_html(&cell[1], &mut rels),
                                None,
                            ));
                            table_xml.push_str("</w:tc>");
                        }
                        table_xml.push_str("</w:tr>");
                    }
                    table_xml.push_str("</w:tbl>");
                    body.push_str(&table_xml);
                }
                _ => {
                    let runs = runs_from_html(line, &mut rels);
                    if !runs.is_empty() {
                        body.push_str(&paragraph(&runs, None));
                    }
                }
            }
        } else {
            let runs = runs_from_html(line, &mut rels);
            if !runs.is_empty() {
                body.push_str(&paragraph(&runs, None));
            }
        }
    }
    if body.is_empty() {
        body.push_str("<w:p/>");
    }

    let document_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"
 xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"
 xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"
 xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"
 xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">
<w:body>{}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440"/></w:sectPr></w:body></w:document>"#,
        body
    );
    let styles_xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="Microsoft YaHei"/><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>
<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:pPr><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:sz w:val="44"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:pPr><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:b/><w:sz w:val="36"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="heading 3"/><w:basedOn w:val="Normal"/><w:pPr><w:outlineLvl w:val="2"/></w:pPr><w:rPr><w:b/><w:sz w:val="30"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading4"><w:name w:val="heading 4"/><w:basedOn w:val="Normal"/><w:rPr><w:b/><w:sz w:val="26"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading5"><w:name w:val="heading 5"/><w:basedOn w:val="Normal"/><w:rPr><w:b/><w:sz w:val="24"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Heading6"><w:name w:val="heading 6"/><w:basedOn w:val="Normal"/><w:rPr><w:b/><w:sz w:val="22"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/><w:basedOn w:val="Normal"/><w:pPr><w:ind w:left="720"/></w:pPr><w:rPr><w:color w:val="57606A"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="ListParagraph"><w:name w:val="List Paragraph"/><w:basedOn w:val="Normal"/><w:pPr><w:ind w:left="420"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="CodeBlock"><w:name w:val="Code Block"/><w:basedOn w:val="Normal"/><w:pPr><w:shd w:fill="F6F8FA"/></w:pPr><w:rPr><w:rFonts w:ascii="Consolas" w:hAnsi="Consolas" w:eastAsia="Consolas"/><w:sz w:val="20"/></w:rPr></w:style>
</w:styles>"#;
    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Default Extension="png" ContentType="image/png"/>
<Default Extension="jpeg" ContentType="image/jpeg"/>
<Default Extension="gif" ContentType="image/gif"/>
<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
<Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/>
</Types>"#;
    let _ = title;
    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#;
    let doc_rels = rels.to_xml();

    let file = std::fs::File::create(&path).map_err(|e| format!("创建 docx 失败: {e}"))?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in [
        ("[Content_Types].xml", content_types),
        ("_rels/.rels", root_rels),
        ("word/document.xml", document_xml.as_str()),
        ("word/_rels/document.xml.rels", doc_rels.as_str()),
        ("word/styles.xml", styles_xml),
    ] {
        zip.start_file(name, opts).map_err(|e| e.to_string())?;
        zip.write_all(content.as_bytes()).map_err(|e| e.to_string())?;
    }
    for (name, bytes) in &media {
        zip.start_file(format!("word/{}", name), opts)
            .map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

/// Flatten HTML to plain text (useful for previews/tests).
pub fn html_to_plain_text(html: &str) -> String {
    collect_text(html).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_valid_docx_zip() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("sample.docx");
        let html = r#"<div class="md-block" data-source-line="1"><h1 id="t">Hello 中文</h1></div>
<div class="md-block" data-source-line="3"><p>这是<strong>加粗</strong>与<a href="https://example.com">链接</a>。</p></div>
<div class="md-block" data-source-line="5"><ul><li>项目一</li><li>项目二</li></ul></div>"#;
        let result = export_docx_light("sample", html, &[], out.to_str().unwrap(), None).unwrap();
        let file = std::fs::File::open(result).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        let mut doc = String::new();
        use std::io::Read;
        archive
            .by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut doc)
            .unwrap();
        assert!(doc.contains("Hello 中文"));
        assert!(doc.contains("<w:b/>"));
        assert!(doc.contains("项目一"));
        assert!(doc.contains("hyperlink"));
    }
}
