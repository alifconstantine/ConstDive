use crate::perception::monitors::primary_monitor_info;
use tauri::WebviewWindow;

/// Configures the Fullscreen Annotation & Companion Cursor overlay window:
/// - 100% click-through (WS_EX_LAYERED | WS_EX_TRANSPARENT)
/// - Never steals focus (WS_EX_NOACTIVATE)
/// - Hidden from taskbar & Alt+Tab (WS_EX_TOOLWINDOW)
/// - Hidden from screen capture & AI screenshots (WDA_EXCLUDEFROMCAPTURE)
pub fn configure_overlay_window(win: &WebviewWindow) -> Result<isize, String> {
    let _ = win.set_ignore_cursor_events(true);

    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GetWindowLongPtrW, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW,
            SetWindowDisplayAffinity, SetWindowLongPtrW, SetWindowPos, WDA_EXCLUDEFROMCAPTURE,
            WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
        };
        let mon = primary_monitor_info();
        let hwnd = win.hwnd().map_err(|e| format!("overlay hwnd: {e}"))?.0 as isize;
        unsafe {
            let ex = GetWindowLongPtrW(hwnd as _, GWL_EXSTYLE);
            let next = ex
                | (WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOPMOST) as isize;
            SetWindowLongPtrW(hwnd as _, GWL_EXSTYLE, next);

            let ok = SetWindowDisplayAffinity(hwnd as _, WDA_EXCLUDEFROMCAPTURE);
            if ok == 0 {
                tracing::warn!(
                    "SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE) failed for overlay"
                );
            }

            SetWindowPos(
                hwnd as _,
                HWND_TOPMOST,
                mon.x,
                mon.y,
                mon.width,
                mon.height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        Ok(hwnd)
    }
    #[cfg(not(windows))]
    {
        Ok(0)
    }
}
