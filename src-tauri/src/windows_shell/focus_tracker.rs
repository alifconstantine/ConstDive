use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

/// Tracks the last non-ConstDive foreground HWND so dismissing the Notch or
/// running commands restores user focus cleanly (adapted from opensky).
#[derive(Clone)]
pub struct FocusTracker {
    previous_hwnd: Arc<AtomicIsize>,
    notch_hwnd: Arc<AtomicIsize>,
    overlay_hwnd: Arc<AtomicIsize>,
}

impl FocusTracker {
    pub fn new() -> Self {
        Self {
            previous_hwnd: Arc::new(AtomicIsize::new(0)),
            notch_hwnd: Arc::new(AtomicIsize::new(0)),
            overlay_hwnd: Arc::new(AtomicIsize::new(0)),
        }
    }

    pub fn register_own_windows(&self, notch: isize, overlay: isize) {
        self.notch_hwnd.store(notch, Ordering::SeqCst);
        self.overlay_hwnd.store(overlay, Ordering::SeqCst);
    }

    pub fn previous_hwnd(&self) -> isize {
        self.previous_hwnd.load(Ordering::SeqCst)
    }

    pub fn spawn_polling(&self) {
        #[cfg(windows)]
        {
            let prev = Arc::clone(&self.previous_hwnd);
            let notch = Arc::clone(&self.notch_hwnd);
            let overlay = Arc::clone(&self.overlay_hwnd);
            thread::Builder::new()
                .name("constdive-focus-tracker".into())
                .spawn(move || {
                    use windows_sys::Win32::UI::WindowsAndMessaging::{
                        GetForegroundWindow, IsWindow,
                    };
                    loop {
                        unsafe {
                            let fg = GetForegroundWindow() as isize;
                            let n = notch.load(Ordering::Relaxed);
                            let o = overlay.load(Ordering::Relaxed);
                            if fg != 0 && fg != n && fg != o && IsWindow(fg as _) != 0 {
                                prev.store(fg, Ordering::Relaxed);
                            }
                        }
                        thread::sleep(Duration::from_millis(200));
                    }
                })
                .ok();
        }
    }

    pub fn restore_previous(&self) {
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindow, SetForegroundWindow};
            let target = self.previous_hwnd.load(Ordering::SeqCst);
            if target != 0 {
                unsafe {
                    if IsWindow(target as _) != 0 {
                        let _ = SetForegroundWindow(target as _);
                    }
                }
            }
        }
    }
}
