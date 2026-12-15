use crate::perception::monitors::primary_monitor_info;
use crate::types::{NotchAnchor, NotchStyle};
use tauri::WebviewWindow;

/// Configures the ConstDive Notch window with native Windows flags:
/// - WDA_EXCLUDEFROMCAPTURE: invisible to WGC / screenshots / AI vision
/// - WS_EX_TOOLWINDOW: hidden from taskbar & Alt+Tab
/// - WS_EX_NOACTIVATE: never steals focus on passive updates
/// - WS_EX_TOPMOST: stays above application windows
pub fn configure_notch_window(win: &WebviewWindow) -> Result<isize, String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GetWindowLongPtrW, SetWindowDisplayAffinity, SetWindowLongPtrW,
            WDA_EXCLUDEFROMCAPTURE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        };
        let hwnd = win.hwnd().map_err(|e| format!("notch hwnd: {e}"))?.0 as isize;
        unsafe {
            let ex = GetWindowLongPtrW(hwnd as _, GWL_EXSTYLE);
            let next = ex | (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST) as isize;
            SetWindowLongPtrW(hwnd as _, GWL_EXSTYLE, next);

            let ok = SetWindowDisplayAffinity(hwnd as _, WDA_EXCLUDEFROMCAPTURE);
            if ok == 0 {
                tracing::warn!("SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE) failed for notch");
            }
        }
        Ok(hwnd)
    }
    #[cfg(not(windows))]
    {
        let _ = win;
        Ok(0)
    }
}

/// Positions and resizes the Notch window for either `FlushTop` or `FloatingPill`.
/// When `focus == false`, uses SWP_NOACTIVATE so the active user window keeps keyboard focus.
pub fn layout_notch_window(
    win: &WebviewWindow,
    logical_w: f64,
    logical_h: f64,
    style: NotchStyle,
    anchor: NotchAnchor,
    focus: bool,
) -> Result<(), String> {
    let mon = primary_monitor_info();
    let scale = mon.scale_factor.max(1.0);
    let phys_w = (logical_w * scale).round() as i32;
    let phys_h = (logical_h * scale).round() as i32;
    // Match Notchly geometry: FlushTop sits flush on screen edges (side_margin = 0, top = 0),
    // FloatingPill floats with 6pt top breathing room & 10pt corner margin.
    let side_margin = match style {
        NotchStyle::FlushTop => 0,
        NotchStyle::FloatingPill => (10.0 * scale).round() as i32,
    };

    let x = match anchor {
        NotchAnchor::Left => mon.x + side_margin,
        NotchAnchor::Center => mon.x + (mon.width - phys_w) / 2,
        NotchAnchor::Right => mon.x + mon.width - phys_w - side_margin,
    };

    let y = match style {
        NotchStyle::FlushTop => mon.y,
        NotchStyle::FloatingPill => mon.y + (6.0 * scale).round() as i32,
    };

    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GetWindowLongPtrW, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW,
            SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, WS_EX_NOACTIVATE,
        };
        let hwnd = win.hwnd().map_err(|e| format!("notch hwnd: {e}"))?.0 as isize;
        unsafe {
            let ex = GetWindowLongPtrW(hwnd as _, GWL_EXSTYLE);
            let desired = if focus {
                ex & !(WS_EX_NOACTIVATE as isize)
            } else {
                ex | (WS_EX_NOACTIVATE as isize)
            };
            if desired != ex {
                SetWindowLongPtrW(hwnd as _, GWL_EXSTYLE, desired);
            }

            let flags = if focus {
                SWP_SHOWWINDOW
            } else {
                SWP_NOACTIVATE | SWP_SHOWWINDOW
            };
            SetWindowPos(hwnd as _, HWND_TOPMOST, x, y, phys_w, phys_h, flags);
            if focus {
                let _ = SetForegroundWindow(hwnd as _);
            }
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = (win, x, y, phys_w, phys_h, focus);
        Ok(())
    }
}
