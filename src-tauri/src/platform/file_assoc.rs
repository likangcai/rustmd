#[cfg(windows)]
pub fn register() -> Result<String, String> {
    use std::env;
    use winreg::enums::*;
    use winreg::RegKey;

    let exe = env::current_exe().map_err(|e| format!("获取可执行文件路径失败: {e}"))?;
    let exe_path = dunce::canonicalize(&exe).unwrap_or(exe);
    let exe_str = exe_path.to_string_lossy().to_string();
    let command = format!("\"{}\" \"%1\"", exe_str);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let classes = hkcu
        .open_subkey_with_flags("Software\\Classes", KEY_WRITE)
        .map_err(|e| format!("打开注册表失败: {e}"))?;

    let entries = [
        (".md", "rustmd.markdown", "text/markdown"),
        (".markdown", "rustmd.markdown", "text/markdown"),
        (".mdown", "rustmd.markdown", "text/markdown"),
        (".mkd", "rustmd.markdown", "text/markdown"),
        (".txt", "rustmd.plaintext", "text/plain"),
        (".pdf", "rustmd.pdf", "application/pdf"),
    ];
    for (ext, prog_id, mime) in entries {
        let (key, _) = classes
            .create_subkey(ext)
            .map_err(|e| format!("创建扩展名 {ext} 失败: {e}"))?;
        key.set_value("", &prog_id)
            .map_err(|e| format!("写入 ProgID 失败: {e}"))?;
        key.set_value("Content Type", &mime).ok();

        let (prog, _) = classes
            .create_subkey(prog_id)
            .map_err(|e| format!("创建 ProgID 失败: {e}"))?;
        prog.set_value("", &"rustmd Document")
            .map_err(|e| e.to_string())?;
        let (def_icon, _) = prog.create_subkey("DefaultIcon").map_err(|e| e.to_string())?;
        def_icon.set_value("", &format!("\"{}\",0", exe_str)).ok();
        let (shell_open, _) = prog
            .create_subkey("shell\\open\\command")
            .map_err(|e| e.to_string())?;
        shell_open
            .set_value("", &command)
            .map_err(|e| format!("写入打开命令失败: {e}"))?;
    }
    Ok("已成功绑定 .md / .markdown / .txt / .pdf 文件关联".into())
}

#[cfg(target_os = "macos")]
pub fn register() -> Result<String, String> {
    Ok("macOS 文件关联由安装包 Info.plist 声明；若未生效，请重新安装或执行 LaunchServices 注册。".into())
}

#[cfg(target_os = "linux")]
pub fn register() -> Result<String, String> {
    use std::env;
    use std::fs;
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let desktop = format!(
        "[Desktop Entry]\nType=Application\nName=rustmd\nComment=Markdown workbench\nExec=\"{}\" %f\nIcon=rustmd\nTerminal=false\nCategories=Office;TextEditor;\nMimeType=text/markdown;text/plain;application/pdf;\n",
        exe.to_string_lossy()
    );
    let home = env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let dir = std::path::PathBuf::from(home).join(".local/share/applications");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(dir.join("app.rustmd.workbench.desktop"), desktop).map_err(|e| e.to_string())?;
    let _ = std::process::Command::new("update-desktop-database").arg(&dir).status();
    let _ = std::process::Command::new("xdg-mime")
        .args(["default", "app.rustmd.workbench.desktop", "text/markdown"])
        .status();
    Ok("已写入 .desktop 并尝试更新默认打开方式".into())
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub fn register() -> Result<String, String> {
    Err("当前平台不支持自动绑定".into())
}
