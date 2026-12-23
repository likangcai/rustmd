pub mod commands;
pub mod convert;
pub mod export;
pub mod io;
pub mod md;
pub mod platform;
pub mod plugins;
pub mod state;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(path) = crate::io::path::extract_target_path(&args) {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.eval(format!(
                        "window.dispatchEvent(new CustomEvent('open-path',{{detail:{}}}))",
                        serde_json::to_string(&path).unwrap()
                    ));
                    let _ = win.set_focus();
                }
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            let state = state::AppState::new();
            state.init(app.handle())?;
            let args: Vec<String> = std::env::args().collect();
            if let Some(path) = io::path::extract_target_path(&args) {
                *state.initial_path.lock().unwrap() = Some(path);
            }
            // Windows 11 下启用 DWM 圆角窗口（Win10 无此 API，忽略失败）
            if let Some(win) = app.get_webview_window("main") {
                platform::window::apply_rounded_corners(&win);
                platform::window::fit_window_to_screen(&win);
                // 拖动到其他显示器或 DPI 变化时重新适配屏幕
                let win_for_events = win.clone();
                win.on_window_event(move |event| {
                    // 窗口移动（含跨显示器/DPI 变化）时重新适配屏幕
                    if matches!(event, tauri::WindowEvent::Moved(_)) {
                        platform::window::fit_window_to_screen(&win_for_events);
                    }
                });
            }
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::read_text_file,
            commands::write_text_file,
            commands::parse_markdown,
            commands::list_dir,
            commands::get_recent_files,
            commands::add_recent,
            commands::remove_recent,
            commands::clear_recent,
            commands::get_config,
            commands::update_config,
            commands::register_file_assoc,
            commands::query_file_assoc,
            commands::apply_file_assoc,
            commands::export_html,
            commands::export_pdf_webview,
            commands::export_docx_light,
            commands::export_typst,
            commands::invoke_plugin,
            commands::open_output_dir,
            commands::list_plugins,
            commands::install_plugin,
            commands::uninstall_plugin,
            commands::update_plugin,
            commands::import_plugin_package,
            commands::check_plugin_updates,
            commands::convert_to_md,
            commands::get_convert_jobs,
            commands::cancel_convert,
            commands::retry_convert,
            commands::check_update,
            commands::open_external,
            commands::watch_file,
            commands::unwatch_file,
            commands::get_plugin_dir,
            commands::read_file_base64,
            commands::path_exists,
            commands::path_info,
            commands::get_initial_path,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, _event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = _event {
                for url in urls {
                    if let Ok(path) = url.to_file_path() {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.eval(format!(
                                "window.dispatchEvent(new CustomEvent('open-path',{{detail:{}}}))",
                                serde_json::to_string(&path.to_string_lossy()).unwrap()
                            ));
                        }
                    }
                }
            }
            #[cfg(not(target_os = "macos"))]
            let _ = app;
        });
}
