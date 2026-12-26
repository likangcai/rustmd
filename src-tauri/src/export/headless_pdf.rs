// 无头浏览器直接产出 PDF 文件：不经打印对话框，所见即所得地得到 PDF。
// Windows 上 Tauri 必装 WebView2（Edge），天然可用；macOS/Linux 优先 Chrome 系。

use std::process::Command;
use std::time::{Duration, Instant};

/// 候选浏览器可执行文件（按优先级）。
fn candidate_browsers() -> Vec<String> {
    let mut out = vec![];
    if cfg!(target_os = "windows") {
        for base in ["C:/Program Files (x86)", "C:/Program Files"] {
            out.push(format!("{base}/Microsoft/Edge/Application/msedge.exe"));
            out.push(format!("{base}/Google/Chrome/Application/chrome.exe"));
        }
    } else if cfg!(target_os = "macos") {
        out.push("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome".into());
        out.push("/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge".into());
    } else {
        out.push("google-chrome".into());
        out.push("chromium".into());
        out.push("msedge".into());
    }
    out
}

/// 用无头浏览器把 HTML 直接打印为 PDF 文件。
/// 临时 HTML 与输出 PDF 同目录，确保浏览器能读取相邻的本地资源。
pub fn print_to_pdf(html: &str, output_path: &str) -> Result<(), String> {
    let tmp_html = format!("{}.print.html", output_path.trim_end_matches(".pdf"));
    std::fs::write(&tmp_html, html).map_err(|e| format!("写出临时 HTML 失败: {e}"))?;
    let url = format!("file:///{}", tmp_html.replace('\\', "/").trim_start_matches('/'));

    // 每次导出独立的 user-data-dir：避免并发导出互相抢占，也避免与正在运行的
    // Edge/Chrome 实例交接导致不工作或挂起；函数返回时清理临时 profile
    let profile_dir = std::env::temp_dir().join(format!("rustmd-headless-{}", uuid::Uuid::new_v4()));
    let profile = profile_dir.to_string_lossy().into_owned();

    let mut last_err = String::from("未尝试任何浏览器");
    for browser in candidate_browsers() {
        let spawned = Command::new(&browser)
            .args([
                "--headless",
                "--disable-gpu",
                "--no-first-run",
                "--no-default-browser-check",
                &format!("--user-data-dir={profile}"),
                &format!("--print-to-pdf={output_path}"),
                &url,
            ])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();

        let mut timed_out = false;
        match spawned {
            Ok(mut child) => {
                // 最多等 30 秒：超时强杀，避免浏览器进程不退出导致调用方挂起
                let deadline = Instant::now() + Duration::from_secs(30);
                let finished = loop {
                    match child.try_wait() {
                        Ok(Some(_)) => break true,
                        Ok(None) => {
                            if Instant::now() >= deadline {
                                let _ = child.kill();
                                let _ = child.wait();
                                timed_out = true;
                                break false;
                            }
                            std::thread::sleep(Duration::from_millis(100));
                        }
                        Err(e) => {
                            last_err = format!("{browser}: {e}");
                            break false;
                        }
                    }
                };
                if finished && std::path::Path::new(output_path).exists() {
                    let _ = std::fs::remove_file(&tmp_html);
                    let _ = std::fs::remove_dir_all(&profile_dir);
                    return Ok(());
                }
                if timed_out {
                    last_err = format!("{browser}: 无头进程超时（30s）被终止");
                } else if !last_err.contains(':') {
                    last_err = format!("{browser}: 未产出 PDF");
                }
            }
            Err(e) => last_err = format!("{browser}: {e}"),
        }
    }
    let _ = std::fs::remove_file(&tmp_html);
    let _ = std::fs::remove_dir_all(&profile_dir);
    Err(format!("未找到可用的 Edge/Chrome：{last_err}"))
}
