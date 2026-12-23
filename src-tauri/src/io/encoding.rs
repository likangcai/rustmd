use std::path::Path;

use serde::Serialize;

use crate::io::path::normalize_path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextFile {
    pub content: String,
    pub encoding: String,
    pub eol: String,
    pub has_bom: bool,
}

pub fn detect_eol(s: &str) -> &'static str {
    if s.contains("\r\n") {
        "CRLF"
    } else {
        "LF"
    }
}

pub fn read_text_file(path: &str) -> Result<TextFile, String> {
    let p = normalize_path(path)?;
    let bytes = std::fs::read(&p).map_err(|e| format!("读取文件失败: {e}"))?;
    let has_bom = bytes.starts_with(&[0xEF, 0xBB, 0xBF])
        || bytes.starts_with(&[0xFF, 0xFE])
        || bytes.starts_with(&[0xFE, 0xFF]);
    let mut det = chardetng::EncodingDetector::new();
    det.feed(&bytes, true);
    let enc = det.guess(None, true);
    let (content, _, _) = enc.decode(&bytes);
    let eol = detect_eol(&content).to_string();
    Ok(TextFile {
        content: content.into_owned(),
        encoding: enc.name().to_string(),
        eol,
        has_bom,
    })
}

pub fn encoding_from_name(name: &str) -> &'static encoding_rs::Encoding {
    encoding_rs::Encoding::for_label(name.trim().as_bytes()).unwrap_or(encoding_rs::UTF_8)
}

pub fn write_text_file(
    path: &str,
    content: &str,
    encoding: &str,
    eol: &str,
    has_bom: bool,
) -> Result<(), String> {
    let p = normalize_path(path)?;
    let enc = encoding_from_name(encoding);
    let normalized = if eol.eq_ignore_ascii_case("CRLF") {
        content.replace("\r\n", "\n").replace('\n', "\r\n")
    } else {
        content.replace("\r\n", "\n")
    };
    let (encoded, _, _) = enc.encode(&normalized);
    let mut bytes = encoded.into_owned();
    if has_bom {
        let bom = match enc {
            e if e == encoding_rs::UTF_8 => &[0xEF, 0xBB, 0xBF][..],
            e if e == encoding_rs::UTF_16LE => &[0xFF, 0xFE][..],
            e if e == encoding_rs::UTF_16BE => &[0xFE, 0xFF][..],
            _ => &[][..],
        };
        let mut out = Vec::with_capacity(bom.len() + bytes.len());
        out.extend_from_slice(bom);
        out.append(&mut bytes);
        bytes = out;
    }
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
    }
    std::fs::write(&p, bytes).map_err(|e| format!("写入文件失败: {e}"))?;
    Ok(())
}

pub fn ensure_utf8(path: &Path) -> Result<String, String> {
    let p = normalize_path(&path.to_string_lossy())?;
    let bytes = std::fs::read(&p).map_err(|e| e.to_string())?;
    let mut det = chardetng::EncodingDetector::new();
    det.feed(&bytes, true);
    let enc = det.guess(None, true);
    Ok(enc.decode(&bytes).0.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("中文.md");
        write_text_file(
            &path.to_string_lossy(),
            "# 标题\r\n正文\r\n",
            "UTF-8",
            "CRLF",
            true,
        )
        .unwrap();
        let read = read_text_file(&path.to_string_lossy()).unwrap();
        assert_eq!(read.content, "# 标题\r\n正文\r\n");
        assert_eq!(read.eol, "CRLF");
        assert!(read.has_bom);
    }

    #[test]
    fn gbk_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gbk.md");
        write_text_file(&path.to_string_lossy(), "# 中文标题\n内容", "GBK", "LF", false).unwrap();
        let read = read_text_file(&path.to_string_lossy()).unwrap();
        assert_eq!(read.content, "# 中文标题\n内容");
        assert_eq!(read.encoding.to_ascii_lowercase(), "gbk");
    }
}
