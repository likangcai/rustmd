use base64::{engine::general_purpose::STANDARD, Engine};
use once_cell::sync::Lazy;
use regex::Regex;
use std::path::Path;

use crate::io::path::resolve_within_base;

static BLOCK_ID_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r#"\s*id="blk-\d+""#).unwrap());
static DATA_ATTR_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r#"\s*data-(?:source-line|end-line|source-block)="[^"]*""#).unwrap());
static IMG_SRC_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r#"(<img\b[^>]*?\bsrc=")([^"]+)(")"#).unwrap());

pub const DEFAULT_EXPORT_CSS: &str = r#"
:root { color-scheme: light; }
body { max-width: 860px; margin: 32px auto; padding: 0 24px; font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei", sans-serif; font-size: 16px; line-height: 1.75; color: #24292f; }
h1, h2, h3, h4, h5, h6 { line-height: 1.3; margin: 1.4em 0 0.6em; font-weight: 650; }
h1 { font-size: 2em; border-bottom: 1px solid #d0d7de; padding-bottom: .3em; }
h2 { font-size: 1.5em; border-bottom: 1px solid #d0d7de; padding-bottom: .3em; }
h3 { font-size: 1.25em; }
p, ul, ol, blockquote, table, pre { margin: 0 0 1em; }
a { color: #0969da; text-decoration: none; }
a:hover { text-decoration: underline; }
code { font-family: ui-monospace, Consolas, "Courier New", monospace; background: #eff2f5; border-radius: 4px; padding: .15em .35em; font-size: .9em; }
pre { background: #f6f8fa; border: 1px solid #d0d7de; border-radius: 6px; padding: 14px 16px; overflow-x: auto; }
pre code { background: none; padding: 0; }
blockquote { border-left: 4px solid #d0d7de; margin-left: 0; padding: 0 16px; color: #57606a; }
table { border-collapse: collapse; display: block; overflow-x: auto; }
th, td { border: 1px solid #d0d7de; padding: 6px 13px; }
th { background: #f6f8fa; font-weight: 600; }
img { max-width: 100%; }
hr { border: 0; border-top: 1px solid #d0d7de; margin: 24px 0; }
.md-frontmatter { border: 1px solid #d0d7de; border-radius: 6px; padding: 10px 14px; margin-bottom: 24px; background: #f6f8fa; font-size: 13px; }
.md-frontmatter table { border: none; }
.md-frontmatter td { border: none; padding: 2px 8px 2px 0; }
"#;

fn mime_for_ext(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "avif" => "image/avif",
        _ => "application/octet-stream",
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let hex = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    };
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn resolve_images_to_data_uri(html: &str, base_dir: Option<&str>) -> String {
    let base = base_dir.map(Path::new);
    IMG_SRC_RE
        .replace_all(html, |caps: &regex::Captures| {
            let prefix = &caps[1];
            let src = &caps[2];
            let suffix = &caps[3];
            if src.starts_with("data:") || src.starts_with("http://") || src.starts_with("https://") {
                return format!("{prefix}{src}{suffix}");
            }
            let clean = src.split(['?', '#']).next().unwrap_or(src);
            let clean = percent_decode(clean);
            let candidate = match base.and_then(|b| resolve_within_base(Path::new(b), &clean)) {
                Some(p) => p,
                None => return format!("{prefix}{src}{suffix}"),
            };
            let ext = candidate
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "avif") {
                return format!("{prefix}{src}{suffix}");
            }
            match std::fs::read(&candidate) {
                Ok(bytes) => {
                    let b64 = STANDARD.encode(&bytes);
                    format!("{prefix}data:{};base64,{}{}", mime_for_ext(&ext), b64, suffix)
                }
                Err(_) => format!("{prefix}{src}{suffix}"),
            }
        })
        .into_owned()
}

pub fn strip_editor_attrs(html: &str) -> String {
    let s = BLOCK_ID_RE.replace_all(html, "");
    DATA_ATTR_RE.replace_all(&s, "").into_owned()
}

pub fn build_self_contained_html(
    title: &str,
    preview_html: &str,
    extra_css: &str,
    base_dir: Option<&str>,
) -> String {
    let body = strip_editor_attrs(preview_html);
    let body = resolve_images_to_data_uri(&body, base_dir);
    format!(
        r#"<!doctype html>
<html lang="zh-CN">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{}</title>
<style>
{} {}
</style>
</head>
<body>
<article class="md-preview">
{}
</article>
</body>
</html>"#,
        crate::platform::print::html_escape(title),
        DEFAULT_EXPORT_CSS,
        extra_css,
        body
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_attrs_and_resolves_image() {
        let dir = tempfile::tempdir().unwrap();
        let img = dir.path().join("a.png");
        std::fs::write(&img, [1, 2, 3, 4]).unwrap();
        let html = r#"<div class="md-block" id="blk-0" data-source-line="1"><img src="a.png"><script>bad()</script></div>"#;
        let out = build_self_contained_html("T", html, "", Some(dir.path().to_str().unwrap()));
        assert!(!out.contains("data-source-line"));
        assert!(!out.contains("id=\"blk-0\""));
        assert!(out.contains("data:image/png;base64,"));
    }

    #[test]
    fn rejects_image_path_traversal_and_non_image_files() {
        let dir = tempfile::tempdir().unwrap();
        let name = format!("rustmd-export-secret-{}.txt", std::process::id());
        let secret = dir.path().parent().unwrap().join(&name);
        std::fs::write(&secret, b"TOP-SECRET").unwrap();
        let html = format!(
            r#"<img src="../{name}"><img src="C:/Windows/win.ini"><img src="a.png">"#
        );
        let out = resolve_images_to_data_uri(&html, Some(dir.path().to_str().unwrap()));
        assert!(!out.contains("data:application/octet-stream"), "越界文件不得内联: {out}");
        assert!(out.contains(&format!("src=\"../{name}\"")));
        let _ = std::fs::remove_file(&secret);
    }
}
