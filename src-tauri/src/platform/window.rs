//! 平台窗口外观：Windows 11 下通过 DWM 强制启用圆角窗口。
//! Windows 10 不支持 DWM 圆角（API 调用失败被忽略），保持系统默认直角。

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
