pub const PRINT_CSS: &str = r#"
:root { color-scheme: light !important; }
html, body { background: #ffffff !important; color: #1f2329 !important; }
.md-block, .md-preview, .md-preview * {
  background: transparent !important;
  color: #1f2329 !important;
  box-shadow: none !important;
}
.md-gutter, .toolbar, .statusbar, .sidebar, .tabs, .no-print { display: none !important; }
@page { size: A4; margin: 18mm 16mm; }
"#;

/// Wrap preview HTML in a print-ready document forcing light colors and no chrome.
pub fn build_print_document(title: &str, body_html: &str, extra_css: &str) -> String {
    format!(
        r#"<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><title>{}</title>
<style>
body {{ font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", "Microsoft YaHei", sans-serif;
  font-size: 11pt; line-height: 1.7; margin: 0; }}
img {{ max-width: 100%; }}
table {{ border-collapse: collapse; width: 100%; }}
th, td {{ border: 1px solid #d0d7de; padding: 6px 10px; }}
pre {{ background: #f6f8fa; padding: 10px; border-radius: 6px; white-space: pre-wrap; }}
code {{ font-family: Consolas, "Courier New", monospace; }}
blockquote {{ border-left: 3px solid #d0d7de; margin-left: 0; padding-left: 12px; color: #57606a; }}
{} {}
</style></head><body>{}</body></html>"#,
        html_escape(title),
        PRINT_CSS,
        extra_css,
        body_html
    )
}

pub fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
