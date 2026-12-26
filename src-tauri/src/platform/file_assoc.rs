//! 文件关联：分类扩展名注册表 + 按选择批量注册/注销。
//! 参考 mdput 的文件关联对话框：分组复选 + 自定义后缀。

/// 固定关联（始终注册，不参与对话框选择）。
pub const FIXED_EXTENSIONS: &[(&str, &str, &str)] = &[(".pdf", "rustmd.pdf", "application/pdf")];

/// 可选关联分组（对话框中按组展示，默认全选）。
pub const ASSOC_GROUPS: &[(&str, &str)] = &[
    (
        "文本与 Markdown",
        ".md .markdown .mdown .mkd .txt .log .csv .tsv",
    ),
    (
        "数据与配置",
        ".json .jsonc .yaml .yml .toml .xml .ini .conf .config .cfg .env .properties",
    ),
    (
        "网页与脚本",
        ".html .htm .css .scss .js .mjs .cjs .jsx .ts .tsx .vue .svelte",
    ),
    (
        "编程语言",
        ".py .pyi .rs .go .c .h .cpp .hpp .java .sql .sh .ps1 .bat",
    ),
];

pub fn all_assoc_extensions() -> Vec<String> {
    ASSOC_GROUPS
        .iter()
        .flat_map(|(_, list)| list.split_whitespace().map(str::to_string))
        .collect()
}

fn normalize_ext(raw: &str) -> String {
    let t = raw.trim().to_lowercase();
    if t.starts_with('.') {
        t
    } else {
        format!(".{t}")
    }
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssocGroupState {
    pub name: String,
    pub extensions: Vec<AssocExtState>,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssocExtState {
    pub ext: String,
    pub associated: bool,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssocState {
    pub groups: Vec<AssocGroupState>,
    pub selected: Vec<String>,
    pub custom: Vec<String>,
    pub platform_supported: bool,
}

#[cfg(windows)]
fn is_associated(ext: &str) -> bool {
    use winreg::enums::*;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(classes) = hkcu.open_subkey("Software\\Classes") {
        if let Ok(key) = classes.open_subkey(ext) {
            if let Ok(val) = key.get_value::<String, _>("") {
                return val.starts_with("rustmd.");
            }
        }
    }
    false
}

#[cfg(windows)]
fn register_ext(classes: &winreg::RegKey, ext: &str) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("获取可执行文件路径失败: {e}"))?;
    let exe_path = dunce::canonicalize(&exe).unwrap_or(exe);
    let exe_str = exe_path.to_string_lossy().to_string();
    let command = format!("\"{}\" \"%1\"", exe_str);
    let prog_id = if ext == ".pdf" { "rustmd.pdf" } else { "rustmd.plaintext" };
    let mime = if ext == ".pdf" { "application/pdf" } else { "text/plain" };

    let (key, _) = classes
        .create_subkey(ext)
        .map_err(|e| format!("创建扩展名 {ext} 失败: {e}"))?;
    key.set_value("", &prog_id).map_err(|e| e.to_string())?;
    key.set_value("Content Type", &mime).ok();

    let (prog, _) = classes
        .create_subkey(prog_id)
        .map_err(|e| e.to_string())?;
    prog.set_value("", &"rustmd Document").map_err(|e| e.to_string())?;
    let (def_icon, _) = prog.create_subkey("DefaultIcon").map_err(|e| e.to_string())?;
    def_icon.set_value("", &format!("\"{}\",0", exe_str)).ok();
    let (shell_open, _) = prog
        .create_subkey("shell\\open\\command")
        .map_err(|e| e.to_string())?;
    shell_open
        .set_value("", &command)
        .map_err(|e| format!("写入打开命令失败: {e}"))?;
    Ok(())
}

#[cfg(windows)]
fn unregister_ext(classes: &winreg::RegKey, ext: &str) {
    // 仅当扩展名当前指向我们的 ProgID 时才清理，避免破坏用户其他软件的关联
    if let Ok(key) = classes.open_subkey(ext) {
        let ours = key
            .get_value::<String, _>("")
            .map(|v| v.starts_with("rustmd."))
            .unwrap_or(false);
        if !ours {
            return;
        }
    } else {
        return;
    }
    // 只删除扩展名键，不删除 ProgID：.pdf 固定关联 rustmd.pdf，且其他已选扩展名
    // 可能仍共用 rustmd.plaintext。此前无条件删除 ProgID 会破坏 PDF 与已选关联。
    let _ = classes.delete_subkey_all(ext);
}

#[cfg(windows)]
pub fn query_assoc_state(selected: &[String], custom: &[String]) -> AssocState {
    let groups = ASSOC_GROUPS
        .iter()
        .map(|(name, list)| AssocGroupState {
            name: (*name).to_string(),
            extensions: list
                .split_whitespace()
                .map(|ext| AssocExtState { ext: ext.to_string(), associated: is_associated(ext) })
                .collect(),
        })
        .collect();
    AssocState {
        groups,
        selected: selected.to_vec(),
        custom: custom.to_vec(),
        platform_supported: true,
    }
}

#[cfg(not(windows))]
pub fn query_assoc_state(selected: &[String], custom: &[String]) -> AssocState {
    AssocState {
        groups: ASSOC_GROUPS
            .iter()
            .map(|(name, list)| AssocGroupState {
                name: (*name).to_string(),
                extensions: list
                    .split_whitespace()
                    .map(|ext| AssocExtState { ext: ext.to_string(), associated: false })
                    .collect(),
            })
            .collect(),
        selected: selected.to_vec(),
        custom: custom.to_vec(),
        platform_supported: false,
    }
}

/// 应用文件关联：selected + custom 全部注册；已知扩展中未选中且指向我们的注销。
#[allow(unused_variables)]
pub fn apply_assoc(selected: &[String], custom: &[String]) -> Result<String, String> {
    let norm_selected: Vec<String> = selected.iter().map(|s| normalize_ext(s)).collect();
    let custom_norm: Vec<String> = custom.iter().map(|s| normalize_ext(s)).collect();

    #[cfg(windows)]
    {
        use winreg::enums::*;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let classes = hkcu
            .open_subkey_with_flags("Software\\Classes", KEY_WRITE)
            .map_err(|e| format!("打开注册表失败: {e}"))?;

        // 固定关联（PDF 查看器）
        for (ext, _, _) in FIXED_EXTENSIONS {
            register_ext(&classes, ext)?;
        }

        let mut registered = 0usize;
        for ext in all_assoc_extensions() {
            if norm_selected.contains(&ext) {
                register_ext(&classes, &ext)?;
                registered += 1;
            } else {
                unregister_ext(&classes, &ext);
            }
        }
        for ext in &custom_norm {
            if ext == ".pdf" {
                continue;
            }
            register_ext(&classes, ext)?;
            registered += 1;
        }
        Ok(format!("文件关联已更新：当前共注册 {} 种扩展名（.pdf 始终可用）", registered))
    }

    #[cfg(target_os = "linux")]
    {
        use std::env;
        use std::fs;
        let exe = env::current_exe().map_err(|e| e.to_string())?;
        let mut mimes = vec!["text/markdown", "application/pdf"];
        for ext in norm_selected.iter().chain(custom_norm.iter()) {
            let guess = match ext.as_str() {
                ".json" | ".jsonc" | ".map" => "application/json",
                ".yaml" | ".yml" => "application/x-yaml",
                ".toml" => "application/toml",
                ".xml" | ".svg" => "application/xml",
                ".html" | ".htm" => "text/html",
                ".css" | ".scss" => "text/css",
                ".js" | ".mjs" | ".cjs" | ".jsx" => "text/javascript",
                ".ts" | ".tsx" => "text/typescript",
                ".py" | ".pyi" => "text/x-python",
                ".rs" => "text/rust",
                ".go" => "text/x-go",
                ".c" | ".h" => "text/x-c",
                ".cpp" | ".hpp" => "text/x-c++",
                ".java" => "text/x-java",
                ".sql" => "application/sql",
                ".sh" => "application/x-shellscript",
                ".ps1" => "text/x-powershell",
                _ => "text/plain",
            };
            mimes.push(guess);
        }
        let desktop = format!(
            "[Desktop Entry]\nType=Application\nName=rustmd\nComment=Markdown workbench\nExec=\"{}\" %f\nIcon=rustmd\nTerminal=false\nCategories=Office;TextEditor;\nMimeType={};\n",
            exe.to_string_lossy(),
            mimes.join(";")
        );
        let home = env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let dir = std::path::PathBuf::from(home).join(".local/share/applications");
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        fs::write(dir.join("app.rustmd.workbench.desktop"), desktop).map_err(|e| e.to_string())?;
        let _ = std::process::Command::new("update-desktop-database").arg(&dir).status();
        return Ok(format!("已更新 .desktop 关联（{} 种类型）", mimes.len()));
    }

    #[cfg(target_os = "macos")]
    {
        let _ = (norm_selected, custom_norm);
        Ok("macOS 文件关联由安装包 Info.plist 声明；请重新安装以更新可打开的文件类型。".into())
    }
}
