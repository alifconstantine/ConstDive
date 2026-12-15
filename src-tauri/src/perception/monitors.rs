#[derive(Debug, Clone, Copy)]
pub struct MonitorInfo {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub scale_factor: f64,
    pub is_primary: bool,
}

impl Default for MonitorInfo {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale_factor: 1.0,
            is_primary: true,
        }
    }
}

/// Returns physical pixel geometry and effective DPI scale of the primary monitor.
pub fn primary_monitor_info() -> MonitorInfo {
    #[cfg(windows)]
    {
        use std::mem::size_of;
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
        };
        use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

        unsafe {
            let hmon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
            if !hmon.is_null() {
                let mut info: MONITORINFO = std::mem::zeroed();
                info.cbSize = size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(hmon, &mut info) != 0 {
                    let mut dpi_x: u32 = 96;
                    let mut dpi_y: u32 = 96;
                    let scale = if GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y)
                        == 0
                        && dpi_x > 0
                    {
                        dpi_x as f64 / 96.0
                    } else {
                        1.0
                    };
                    return MonitorInfo {
                        x: info.rcMonitor.left,
                        y: info.rcMonitor.top,
                        width: (info.rcMonitor.right - info.rcMonitor.left).max(1),
                        height: (info.rcMonitor.bottom - info.rcMonitor.top).max(1),
                        scale_factor: scale,
                        is_primary: true,
                    };
                }
            }
        }
    }
    MonitorInfo::default()
}

/// Converts normalized 0..1000 coordinates to physical pixels on the target monitor.
pub fn normalized_to_physical(norm_x: f64, norm_y: f64, mon: MonitorInfo) -> (i32, i32) {
    let clamped_x = norm_x.clamp(0.0, 1000.0);
    let clamped_y = norm_y.clamp(0.0, 1000.0);
    let px = mon.x + ((clamped_x / 1000.0) * (mon.width - 1) as f64).round() as i32;
    let py = mon.y + ((clamped_y / 1000.0) * (mon.height - 1) as f64).round() as i32;
    (px, py)
}

/// Converts physical pixel coordinates back into normalized 0..1000 coordinates.
pub fn physical_to_normalized(px: i32, py: i32, mon: MonitorInfo) -> (f64, f64) {
    let nx = ((px - mon.x) as f64 / mon.width.max(1) as f64 * 1000.0).clamp(0.0, 1000.0);
    let ny = ((py - mon.y) as f64 / mon.height.max(1) as f64 * 1000.0).clamp(0.0, 1000.0);
    (nx, ny)
}

/// Returns virtual desktop bounds across all connected monitors (for MOUSEEVENTF_VIRTUALDESK).
pub fn virtual_desktop_bounds() -> (i32, i32, i32, i32) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
            SM_YVIRTUALSCREEN,
        };
        unsafe {
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let w = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1);
            let h = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1);
            return (x, y, w, h);
        }
    }
    #[cfg(not(windows))]
    {
        (0, 0, 1920, 1080)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_normalized_to_physical_and_back() {
        let mon = MonitorInfo {
            x: 0,
            y: 0,
            width: 2560,
            height: 1440,
            scale_factor: 1.5,
            is_primary: true,
        };
        let (px, py) = normalized_to_physical(500.0, 250.0, mon);
        assert_eq!(px, 1280);
        assert_eq!(py, 360);
        let (nx, ny) = physical_to_normalized(px, py, mon);
        assert!((nx - 500.0).abs() < 1.0);
        assert!((ny - 250.0).abs() < 1.0);
    }
}
