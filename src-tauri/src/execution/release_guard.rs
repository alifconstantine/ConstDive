use parking_lot::Mutex;
use std::collections::HashSet;
use std::sync::LazyLock;

/// Global registry of currently held synthetic virtual keys and mouse buttons.
/// Paired with RAII `HeldInputGuard` so cancel/abort/panic never leaves keys stuck down
/// (adapted from agent-desktop `release_state.rs` & freefall `HeldState`).
static HELD_KEYS: LazyLock<Mutex<HashSet<u16>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
static HELD_LEFT_MOUSE: LazyLock<Mutex<bool>> = LazyLock::new(|| Mutex::new(false));

pub fn record_key_down(vk: u16) {
    HELD_KEYS.lock().insert(vk);
}

pub fn record_key_up(vk: u16) {
    HELD_KEYS.lock().remove(&vk);
}

pub fn record_left_mouse(down: bool) {
    *HELD_LEFT_MOUSE.lock() = down;
}

/// Immediately releases every tracked synthetic key and mouse button.
pub fn release_all_held() {
    let keys: Vec<u16> = {
        let mut set = HELD_KEYS.lock();
        let list = set.iter().copied().collect();
        set.clear();
        list
    };
    let mouse_down = {
        let mut m = HELD_LEFT_MOUSE.lock();
        let was = *m;
        *m = false;
        was
    };

    #[cfg(all(windows, not(test)))]
    {
        for vk in keys {
            let _ = crate::execution::send_input::send_vk_up(vk);
        }
        if mouse_down {
            let _ = crate::execution::send_input::send_left_mouse_up();
        }
    }
    #[cfg(any(not(windows), test))]
    {
        let _ = (keys, mouse_down);
    }
}

/// RAII arm-before-commit guard that sweeps any still-held inputs on drop.
pub struct HeldInputGuard;

impl HeldInputGuard {
    pub fn arm() -> Self {
        Self
    }
}

impl Drop for HeldInputGuard {
    fn drop(&mut self) {
        release_all_held();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_clears_held_state_on_drop() {
        {
            let _guard = HeldInputGuard::arm();
            record_key_down(0x11);
            record_left_mouse(true);
            assert!(HELD_KEYS.lock().contains(&0x11));
            assert!(*HELD_LEFT_MOUSE.lock());
        }
        assert!(HELD_KEYS.lock().is_empty());
        assert!(!*HELD_LEFT_MOUSE.lock());
    }
}
