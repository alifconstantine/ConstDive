#[cfg(all(windows, not(test)))]
use crate::execution::release_guard::release_all_held;
#[cfg(all(windows, not(test)))]
use crate::execution::send_input::CONSTDIVE_EVENT_TAG;
#[cfg(all(windows, not(test)))]
use crate::types::now_ms;
use crate::types::PointerTolerance;
use parking_lot::Mutex;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Low-level Win32 Input Guard (`WH_KEYBOARD_LL` + `WH_MOUSE_LL`) combining:
/// - Freefall's `dwExtraInfo` synthetic event tag filtering & Esc×2 kill switch
/// - Opensky's pointer tolerance modes & Windows Xbox/Gamepad VK filter (`0xC3..0xDA`)
/// - Immediate crash-safe `release_all_held()` on takeover/interrupt
#[derive(Debug, Clone)]
pub enum GuardEvent {
    DoubleEscapeKill,
    UserMouseTakeover,
    UserKeyboardTakeover,
}

type GuardCallback = Box<dyn Fn(GuardEvent) + Send + Sync + 'static>;

static ARMED_FOR_DRIVE: AtomicBool = AtomicBool::new(false);
static GAMEPAD_FILTER: AtomicBool = AtomicBool::new(true);
#[cfg(all(windows, not(test)))]
static LAST_ESC_MS: AtomicU64 = AtomicU64::new(0);
#[cfg(all(windows, not(test)))]
static MOVE_WINDOW_MS: AtomicU64 = AtomicU64::new(0);
static MOVE_COUNT: AtomicU64 = AtomicU64::new(0);
static TOLERANCE: LazyLock<Mutex<PointerTolerance>> =
    LazyLock::new(|| Mutex::new(PointerTolerance::Standard));
static LAST_MOUSE_POS: LazyLock<Mutex<Option<(i32, i32)>>> = LazyLock::new(|| Mutex::new(None));
static CALLBACK: LazyLock<Mutex<Option<GuardCallback>>> = LazyLock::new(|| Mutex::new(None));

pub fn is_gamepad_vk(vk: u32) -> bool {
    (0xC3..=0xDA).contains(&vk)
}

pub fn set_armed_for_drive(armed: bool) {
    ARMED_FOR_DRIVE.store(armed, Ordering::SeqCst);
    if !armed {
        *LAST_MOUSE_POS.lock() = None;
        MOVE_COUNT.store(0, Ordering::SeqCst);
    }
}

pub fn configure_guard(tolerance: PointerTolerance, gamepad_filter: bool) {
    *TOLERANCE.lock() = tolerance;
    GAMEPAD_FILTER.store(gamepad_filter, Ordering::SeqCst);
}

pub fn start_input_guard<F>(on_event: F)
where
    F: Fn(GuardEvent) + Send + Sync + 'static,
{
    *CALLBACK.lock() = Some(Box::new(on_event));

    #[cfg(all(windows, not(test)))]
    {
        std::thread::Builder::new()
            .name("constdive-ll-input-guard".into())
            .spawn(|| unsafe {
                use windows_sys::Win32::UI::WindowsAndMessaging::{
                    GetMessageW, MSG, SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL,
                    WH_MOUSE_LL,
                };
                let kb = SetWindowsHookExW(
                    WH_KEYBOARD_LL,
                    Some(keyboard_proc),
                    std::ptr::null_mut(),
                    0,
                );
                let ms =
                    SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), std::ptr::null_mut(), 0);

                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}

                if !kb.is_null() {
                    UnhookWindowsHookEx(kb);
                }
                if !ms.is_null() {
                    UnhookWindowsHookEx(ms);
                }
            })
            .ok();
    }
}

#[cfg(all(windows, not(test)))]
fn emit_guard(ev: GuardEvent) {
    release_all_held();
    if let Some(cb) = CALLBACK.lock().as_ref() {
        cb(ev);
    }
}

#[cfg(all(windows, not(test)))]
unsafe extern "system" fn keyboard_proc(code: i32, wparam: usize, lparam: isize) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, KBDLLHOOKSTRUCT, WM_KEYDOWN, WM_SYSKEYDOWN,
    };

    if code >= 0 && (wparam as u32 == WM_KEYDOWN || wparam as u32 == WM_SYSKEYDOWN) {
        let kb = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        let is_own = kb.dwExtraInfo == CONSTDIVE_EVENT_TAG;
        if !is_own {
            let vk = kb.vkCode;
            // Universal Esc x2 kill switch (within 1000ms) active in EVERY mode
            if vk == 0x1B {
                let now = now_ms();
                let prev = LAST_ESC_MS.swap(now, Ordering::SeqCst);
                if prev > 0 && now.saturating_sub(prev) <= 1000 {
                    LAST_ESC_MS.store(0, Ordering::SeqCst);
                    emit_guard(GuardEvent::DoubleEscapeKill);
                }
            } else if ARMED_FOR_DRIVE.load(Ordering::Relaxed) {
                let skip_gamepad = GAMEPAD_FILTER.load(Ordering::Relaxed) && is_gamepad_vk(vk);
                if !skip_gamepad {
                    ARMED_FOR_DRIVE.store(false, Ordering::SeqCst);
                    emit_guard(GuardEvent::UserKeyboardTakeover);
                }
            }
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

#[cfg(all(windows, not(test)))]
unsafe extern "system" fn mouse_proc(code: i32, wparam: usize, lparam: isize) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, MSLLHOOKSTRUCT, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL,
        WM_RBUTTONDOWN,
    };

    if code >= 0 && ARMED_FOR_DRIVE.load(Ordering::Relaxed) {
        let ms = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
        let is_own = ms.dwExtraInfo == CONSTDIVE_EVENT_TAG;
        if !is_own {
            let msg = wparam as u32;
            if msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN || msg == WM_MOUSEWHEEL {
                ARMED_FOR_DRIVE.store(false, Ordering::SeqCst);
                emit_guard(GuardEvent::UserMouseTakeover);
            } else if msg == WM_MOUSEMOVE {
                let tol = *TOLERANCE.lock();
                let x = ms.pt.x;
                let y = ms.pt.y;
                let mut prev = LAST_MOUSE_POS.lock();
                if let Some((px, py)) = *prev {
                    let dist = (((x - px) as f64).powi(2) + ((y - py) as f64).powi(2)).sqrt();
                    if dist >= tol.action_px() {
                        let now = now_ms();
                        let win_start = MOVE_WINDOW_MS.load(Ordering::Relaxed);
                        if now.saturating_sub(win_start) > 250 {
                            MOVE_WINDOW_MS.store(now, Ordering::Relaxed);
                            MOVE_COUNT.store(1, Ordering::Relaxed);
                        } else {
                            let c = MOVE_COUNT.fetch_add(1, Ordering::SeqCst) + 1;
                            if c >= 3 {
                                ARMED_FOR_DRIVE.store(false, Ordering::SeqCst);
                                emit_guard(GuardEvent::UserMouseTakeover);
                            }
                        }
                        *prev = Some((x, y));
                    }
                } else {
                    *prev = Some((x, y));
                }
            }
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_windows_gamepad_vk_range() {
        assert!(is_gamepad_vk(0xC3)); // VK_GAMEPAD_A
        assert!(is_gamepad_vk(0xDA)); // VK_GAMEPAD_RIGHT_THUMBSTICK_LEFT
        assert!(!is_gamepad_vk(0x1B)); // ESC
        assert!(!is_gamepad_vk('A' as u32));
    }
}
