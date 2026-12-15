/// Initializes Per-Monitor V2 DPI awareness once at process startup so
/// UIA BoundingRectangle, ElementFromPoint, GetWindowRect, and SendInput
/// all share consistent physical pixel coordinates (adapted from agent-desktop).
pub fn init_per_monitor_v2_dpi() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
        };
        unsafe {
            // ERROR_ACCESS_DENIED simply means the host/manifest already set DPI awareness.
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
    }
}
