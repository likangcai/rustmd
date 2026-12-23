//! 平台窗口外观：Windows 11 下通过 DWM 强制启用圆角窗口。
//! Windows 10 不支持 DWM 圆角（API 调用失败被忽略），保持系统默认直角。
//! 同时在小屏设备上收缩窗口，避免状态栏被任务栏遮挡。

use tauri::{LogicalSize, WebviewWindow};

/// 窗口默认尺寸超出屏幕可用区域（如 820px 高度配 768px 屏幕）时自动收缩，
/// 预留任务栏与窗口阴影空间，保证状态栏始终可见。
pub fn fit_window_to_screen(window: &WebviewWindow) {
    // 启动早期 current_monitor 可能为 None，回退主显示器
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else { return };
    let Ok(size) = window.outer_size() else { return };
    let scale = window.scale_factor().unwrap_or(1.0);
    // 物理像素预算：任务栏 + 窗口阴影/边框余量
    let max_h = monitor.size().height.saturating_sub(96);
    let max_w = monitor.size().width.saturating_sub(32);
    if size.height <= max_h && size.width <= max_w {
        return;
    }
    let logical_w = (size.width.min(max_w) as f64 / scale).floor().max(480.0);
    let logical_h = (size.height.min(max_h) as f64 / scale).floor().max(400.0);
    let _ = window.set_size(LogicalSize::new(logical_w, logical_h));
    let _ = window.center();
}

#[cfg(windows)]
pub fn apply_rounded_corners(window: &tauri::WebviewWindow) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWM_WINDOW_CORNER_PREFERENCE,
        DWMWCP_ROUND,
    };
    let hwnd = match window.hwnd() {
        Ok(h) => h,
        Err(_) => return,
    };
    // tauri 的 HWND 与 windows-0.62 同源；跨版本时按指针重建
    let hwnd = HWND(hwnd.0);
    let preference = DWM_WINDOW_CORNER_PREFERENCE(DWMWCP_ROUND.0);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &preference as *const DWM_WINDOW_CORNER_PREFERENCE as *const core::ffi::c_void,
            core::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
    }
}

#[cfg(not(windows))]
pub fn apply_rounded_corners(_window: &tauri::WebviewWindow) {
    // macOS / Linux 使用系统默认窗口样式
}
