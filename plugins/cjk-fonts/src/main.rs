// cjk_fonts 插件：Noto CJK 字体子集 sidecar。
// 宿主在调用 typst_export 时直接把本插件安装目录作为 --font-dir 传入；
// 本可执行文件负责校验字体完整并向用户报告可用字体清单。
// 错误写 stderr，结果写 stdout，单次调用即退出。
use std::path::{Path, PathBuf};

/// 声明随包分发的字体文件（相对插件根目录 fonts/）。
const EXPECTED_FONTS: &[&str] = &[
    "fonts/NotoSansCJKsc-Regular.otf",
    "fonts/NotoSansCJKsc-Bold.otf",
    "fonts/NotoSerifCJKsc-Regular.otf",
];

/// 从可执行文件位置推断插件根目录（字体随包分发在 <插件目录>/fonts/ 下）。
fn plugin_root() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(|p| p.to_path_buf())
}

fn collect_fonts() -> Result<Vec<String>, String> {
    let root = plugin_root().ok_or("无法定位插件目录")?;
    let mut found = Vec::new();
    for rel in EXPECTED_FONTS {
        let path = root.join(rel);
        let meta = fs_meta(&path)?;
        found.push(format!("{} ({} MB)", rel, meta / (1024 * 1024)));
    }
    Ok(found)
}

fn fs_meta(p: &Path) -> Result<u64, String> {
    std::fs::metadata(p)
        .map(|m| m.len())
        .map_err(|e| format!("缺少字体文件 {}: {e}", p.display()))
}

fn main() {
    let list_only = std::env::args().any(|a| a == "--list");
    match collect_fonts() {
        Ok(fonts) => {
            if list_only {
                for f in &fonts {
                    println!("{f}");
                }
            } else {
                println!("cjk_fonts v{}：{} 个字体文件校验通过", env!("CARGO_PKG_VERSION"), fonts.len());
                for f in &fonts {
                    println!("  {f}");
                }
            }
        }
        Err(e) => {
            eprintln!("cjk_fonts 字体校验失败：{e}");
            std::process::exit(1);
        }
    }
}
