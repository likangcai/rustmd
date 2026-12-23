//! rustmd 插件：shell_integration —— 在 Windows 资源管理器右键菜单中
//! 添加 / 移除「用 rustmd 打开」。
//!
//! 契约 v2：stdin JSON `options.action` 取值 add | remove | status。

use serde::Deserialize;
use std::io::BufRead;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
struct PluginRequest {
    action: String,
    #[serde(default)]
    input: String,
    #[serde(default)]
    output_dir: String,
    #[serde(default)]
    options: serde_json::Value,
}

fn emit_progress(pct: u8, message: &str) {
    println!(
        "{}",
        serde_json::json!({ "kind": "progress", "progress": pct, "message": message })
    );
}

fn emit_result(output: Option<&str>, message: &str) {
    println!(
        "{}",
        serde_json::json!({ "kind": "result", "output": output, "files": [], "message": message })
    );
}

fn emit_error(message: &str) {
    println!("{}", serde_json::json!({ "kind": "error", "message": message }));
}

const MENU_KEY: &str = "*\\shell\\用 rustmd 打开";
const MENU_KEY_DIR: &str = "Directory\\shell\\用 rustmd 打开";

fn rustmd_exe() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    // 插件 exe 位于 plugins/<id>/<version>/，主程序在上层目录树中
    let dir = exe.parent()?.parent()?.parent()?;
    let main = dir.join("rustmd.exe");
    if main.exists() {
        Some(main.to_string_lossy().to_string())
    } else {
        // 兜底：直接向上查找
        let dir = dir.parent()?;
        let main = dir.join("rustmd.exe");
        if main.exists() {
            Some(main.to_string_lossy().to_string())
        } else {
            None
        }
    }
}

#[cfg(windows)]
fn set_menu(key_path: &str, command: &str) -> Result<(), String> {
    use winreg::enums::*;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let classes = hkcu
        .open_subkey_with_flags("Software\\Classes", KEY_WRITE)
        .map_err(|e| format!("打开注册表失败: {e}"))?;
    let (key, _) = classes
        .create_subkey(key_path)
        .map_err(|e| format!("创建菜单键失败: {e}"))?;
    key.set_value("MUIVerb", &"用 rustmd 打开")
        .map_err(|e| e.to_string())?;
    key.set_value("Icon", &"rustmd.exe,0").ok();
    let (cmd, _) = key
        .create_subkey("command")
        .map_err(|e| e.to_string())?;
    cmd.set_value("", &command).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(windows)]
fn remove_menu(key_path: &str) -> Result<(), String> {
    use winreg::enums::*;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let classes = hkcu
        .open_subkey_with_flags("Software\\Classes", KEY_WRITE)
        .map_err(|e| format!("打开注册表失败: {e}"))?;
    let _ = classes.delete_subkey_all(key_path);
    Ok(())
}

#[cfg(not(windows))]
fn not_supported() -> Result<(), String> {
    Err("当前平台不支持 Shell 集成（仅 Windows）".into())
}

fn main() {
    let stdin = std::io::stdin();
    let mut line = String::new();
    if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
        emit_error("未收到请求（stdin 为空）");
        return;
    }
    let req: PluginRequest = match serde_json::from_str(line.trim()) {
        Ok(r) => r,
        Err(e) => {
            emit_error(&format!("请求 JSON 解析失败: {e}"));
            return;
        }
    };
    if req.action != "shell_integration" {
        emit_error(&format!("不支持的能力: {}", req.action));
        return;
    }
    let sub_action = req
        .options
        .get("subAction")
        .and_then(|v| v.as_str())
        .unwrap_or("status")
        .to_string();

    emit_progress(30, "处理 Shell 集成请求");

    #[cfg(windows)]
    {
        let exe = match req.options.get("exePath").and_then(|v| v.as_str()) {
            Some(p) if !p.is_empty() => p.to_string(),
            _ => rustmd_exe().unwrap_or_default(),
        };
        let command = format!("\"{exe}\" \"%1\"");
        let result = match sub_action.as_str() {
            "add" => {
                if exe.is_empty() {
                    emit_error("未找到 rustmd 主程序路径");
                    std::process::exit(1);
                }
                match set_menu(MENU_KEY, &command).and_then(|_| set_menu(MENU_KEY_DIR, &command)) {
                    Ok(_) => Ok("已在资源管理器右键菜单添加「用 rustmd 打开」".into()),
                    Err(e) => Err(e),
                }
            },
            "remove" => match remove_menu(MENU_KEY).and_then(|_| remove_menu(MENU_KEY_DIR)) {
                Ok(_) => Ok("已移除右键菜单集成".into()),
                Err(e) => Err(e),
            },
            "status" => {
                use winreg::enums::*;
                use winreg::RegKey;
                let hkcu = RegKey::predef(HKEY_CURRENT_USER);
                let exists = classes_has(&hkcu, MENU_KEY);
                Ok(if exists {
                    format!("右键菜单集成已启用（命令：{command}）")
                } else {
                    "右键菜单集成未启用".into()
                })
            }
            other => Err(format!("未知子操作: {other}（支持 add/remove/status）")),
        };
        match result {
            Ok(msg) => {
                emit_progress(100, "完成");
                emit_result(None, &msg);
            }
            Err(e) => {
                emit_error(&e);
                std::process::exit(1);
            }
        }
    }

    #[cfg(not(windows))]
    {
        match not_supported() {
            Ok(_) => {}
            Err(e) => {
                emit_error(&e);
                std::process::exit(1);
            }
        }
    }
}

#[cfg(windows)]
fn classes_has(hkcu: &winreg::RegKey, key_path: &str) -> bool {
    hkcu.open_subkey(format!("Software\\Classes\\{key_path}")).is_ok()
}
