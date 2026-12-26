use std::path::{Component, Path, PathBuf};

/// Normalize any user/system supplied path and add the Windows long-path prefix
/// when appropriate. Avoids raw std::fs calls on unusual paths that can panic
/// or fail on Windows (UNC, trailing dots/spaces, >260 chars).
pub fn normalize_path(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim().trim_start_matches('"').trim_end_matches('"');
    if trimmed.is_empty() {
        return Err("路径为空".into());
    }
    // Accept file:// URIs coming from macOS RunEvent::Opened or drag-drop.
    let candidate = if let Some(rest) = trimmed.strip_prefix("file://") {
        let decoded = percent_decode(rest);
        #[cfg(windows)]
        {
            let decoded = decoded.trim_start_matches('/');
            // file:///C:/foo -> C:/foo
            if decoded.len() >= 2 && decoded.as_bytes()[1] == b':' {
                decoded.to_string()
            } else {
                format!("\\\\{decoded}")
            }
        }
        #[cfg(not(windows))]
        {
            format!("/{decoded}")
        }
    } else {
        trimmed.to_string()
    };
    let path = PathBuf::from(&candidate);
    let mut normalized = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(_) | Component::RootDir => normalized.push(comp.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            Component::Normal(c) => normalized.push(c),
        }
    }
    if normalized.as_os_str().is_empty() {
        return Err(format!("无效路径: {raw}"));
    }
    #[cfg(windows)]
    {
        let dunced = dunce::canonicalize(&normalized).unwrap_or_else(|_| normalized.clone());
        let s = dunced.to_string_lossy().to_string();
        if s.starts_with(r"\\?\") {
            return Ok(PathBuf::from(s));
        }
        let abs = if dunced.is_absolute() {
            dunced
        } else {
            std::env::current_dir()
                .map_err(|e| e.to_string())?
                .join(dunced)
        };
        let abs_str = abs.to_string_lossy().replace('/', r"\");
        // UNC 路径需转换为 \\?\UNC\server\share\...，而非直接在 \\server 前加 \\?\
        // \\?\ 扩展前缀仅超长路径（>260 字符）需要；普通路径返回原始形式，
        // 避免前缀泄漏到最近列表/文件对话框（归一化后显示为 //?/）
        let prefixed = if abs_str.starts_with(r"\\") && !abs_str.starts_with(r"\\?\") {
            format!(r"\\?\UNC\{}", abs_str.trim_start_matches(r"\\"))
        } else if abs_str.starts_with(r"\\?\") {
            abs_str.clone()
        } else {
            format!(r"\\?\{}", abs_str)
        };
        if abs_str.len() >= 260 || abs_str.starts_with(r"\\?\UNC\") || abs_str.starts_with(r"\\") {
            Ok(PathBuf::from(prefixed))
        } else {
            Ok(PathBuf::from(abs_str))
        }
    }
    #[cfg(not(windows))]
    {
        if normalized.is_absolute() {
            Ok(normalized)
        } else {
            Ok(std::env::current_dir()
                .map_err(|e| e.to_string())?
                .join(normalized))
        }
    }
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

pub fn extension_lower(path: &str) -> String {
    Path::new(path)
        .extension()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

pub fn extract_target_path(args: &[String]) -> Option<String> {
    const EXTS: [&str; 12] = [
        ".md", ".markdown", ".mdown", ".mkd", ".txt", ".pdf", ".doc", ".docx", ".html", ".htm", ".epub", ".csv",
    ];
    args.iter()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .find(|a| {
            let lower = a.to_ascii_lowercase();
            lower.starts_with("file://")
                || EXTS.iter().any(|ext| lower.ends_with(ext))
                || Path::new(a.as_str()).is_dir()
        })
        .cloned()
}

pub fn safe_join(base: &str, child: &str) -> Result<PathBuf, String> {
    let base_path = normalize_path(base)?;
    let child_path = Path::new(child);
    if child_path.is_absolute() {
        return Err("不允许绝对路径".into());
    }
    // 先解析 .. 再做包含校验：`base/../escape.md` 必须判为越界
    let joined_raw = base_path.join(child_path);
    let joined = normalize_path(&joined_raw.to_string_lossy())?;
    let strip = |p: &Path| p.to_string_lossy().replace(r"\\?\", "");
    if !strip(&joined).starts_with(&strip(&base_path)) {
        return Err("路径越界".into());
    }
    Ok(joined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_file_uri() {
        #[cfg(windows)]
        {
            let p = normalize_path("file:///C:/Users/测试/a%20b.md").unwrap();
            let s = p.to_string_lossy();
            assert!(s.contains("a b.md"));
            assert!(s.contains("测试"));
        }
    }

    #[test]
    fn rejects_traversal() {
        assert!(safe_join("C:/tmp/base", "../escape.md").is_err());
    }

    #[test]
    fn handles_unc_long_path_on_windows() {
        #[cfg(windows)]
        {
            let p = normalize_path(r"\\server\share\中文\a.md").unwrap();
            let s = p.to_string_lossy();
            assert!(s.starts_with(r"\\?\UNC\server\share\"), "UNC 应为 \\\\?\\UNC\\ 前缀: {s}");
        }
    }
}
