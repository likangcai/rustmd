use crate::platform::print::build_print_document;

/// Produce a print-ready document that forces light theme and hides all chrome.
/// The frontend loads this into an iframe via `srcdoc` and calls `window.print()`
/// (WebView2 on Windows, WKWebView on macOS, WebKitGTK on Linux).
pub fn build_pdf_print_html(title: &str, preview_html: &str, extra_css: &str) -> String {
    let body = crate::export::html::strip_editor_attrs(preview_html);
    build_print_document(title, &body, extra_css)
}
