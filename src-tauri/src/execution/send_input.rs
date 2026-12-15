use crate::execution::release_guard::{HeldInputGuard, record_key_down, record_key_up, record_left_mouse};
use crate::perception::monitors::{normalized_to_physical, primary_monitor_info, virtual_desktop_bounds};
use std::thread;
use std::time::Duration;

/// Unique tag stamped in `dwExtraInfo` on every synthetic SendInput event so
/// ConstDive's low-level hooks (`WH_KEYBOARD_LL`/`WH_MOUSE_LL`) ignore agent
/// events and cleanly catch genuine human takeover (adapted from Freefall).
pub const CONSTDIVE_EVENT_TAG: usize = 0x4344_4956;

/// Maps normalized 0..1000 coordinates to physical pixels and normalizes against
/// the full Windows virtual desktop (`MOUSEEVENTF_VIRTUALDESK`, 0..65535).
pub fn normalize_virtual_mouse(phys_x: i32, phys_y: i32) -> (i32, i32) {
    let (vx, vy, vw, vh) = virtual_desktop_bounds();
    let nx = (((phys_x - vx) as f64 / (vw - 1).max(1) as f64) * 65535.0)
        .round()
        .clamp(0.0, 65535.0) as i32;
    let ny = (((phys_y - vy) as f64 / (vh - 1).max(1) as f64) * 65535.0)
        .round()
        .clamp(0.0, 65535.0) as i32;
    (nx, ny)
}

pub fn move_mouse_norm(norm_x: f64, norm_y: f64) -> Result<(), String> {
    let mon = primary_monitor_info();
    let (px, py) = normalized_to_physical(norm_x, norm_y, mon);
    move_mouse_phys(px, py)
}

pub fn move_mouse_phys(px: i32, py: i32) -> Result<(), String> {
    #[cfg(all(windows, not(test)))]
    {
        use std::mem::size_of;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_MOVE,
            MOUSEEVENTF_VIRTUALDESK, MOUSEINPUT, SendInput,
        };
        let (dx, dy) = normalize_virtual_mouse(px, py);
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx,
                    dy,
                    mouseData: 0,
                    dwFlags: MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
                    time: 0,
                    dwExtraInfo: CONSTDIVE_EVENT_TAG,
                },
            },
        };
        let sent = unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
        if sent == 0 {
            return Err("Windows blocked mouse move (UIPI)".into());
        }
        Ok(())
    }
    #[cfg(any(not(windows), test))]
    {
        let _ = (px, py);
        Ok(())
    }
}

pub fn click_mouse_norm(norm_x: f64, norm_y: f64, right: bool, double: bool) -> Result<(), String> {
    let _guard = HeldInputGuard::arm();
    move_mouse_norm(norm_x, norm_y)?;
    thread::sleep(Duration::from_millis(12));

    let clicks = if double { 2 } else { 1 };
    for i in 0..clicks {
        send_mouse_button(right, true)?;
        if !right {
            record_left_mouse(true);
        }
        thread::sleep(Duration::from_millis(18));
        send_mouse_button(right, false)?;
        if !right {
            record_left_mouse(false);
        }
        if i + 1 < clicks {
            thread::sleep(Duration::from_millis(45));
        }
    }
    Ok(())
}

pub fn drag_mouse_norm(x1: f64, y1: f64, x2: f64, y2: f64) -> Result<(), String> {
    let _guard = HeldInputGuard::arm();
    move_mouse_norm(x1, y1)?;
    thread::sleep(Duration::from_millis(20));
    send_mouse_button(false, true)?;
    record_left_mouse(true);

    let steps = 12;
    for s in 1..=steps {
        let t = s as f64 / steps as f64;
        let ix = x1 + (x2 - x1) * t;
        let iy = y1 + (y2 - y1) * t;
        move_mouse_norm(ix, iy)?;
        thread::sleep(Duration::from_millis(12));
    }

    send_mouse_button(false, false)?;
    record_left_mouse(false);
    Ok(())
}

pub fn scroll_mouse(delta_y: i32) -> Result<(), String> {
    #[cfg(all(windows, not(test)))]
    {
        use std::mem::size_of;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput,
        };
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: delta_y as u32,
                    dwFlags: MOUSEEVENTF_WHEEL,
                    time: 0,
                    dwExtraInfo: CONSTDIVE_EVENT_TAG,
                },
            },
        };
        let sent = unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
        if sent == 0 {
            return Err("Windows blocked mouse wheel (UIPI)".into());
        }
        Ok(())
    }
    #[cfg(any(not(windows), test))]
    {
        let _ = delta_y;
        Ok(())
    }
}

pub fn type_unicode_text(text: &str) -> Result<(), String> {
    #[cfg(all(windows, not(test)))]
    {
        use std::mem::size_of;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
            SendInput,
        };

        for unit in text.encode_utf16() {
            let pair = [
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: 0,
                            wScan: unit,
                            dwFlags: KEYEVENTF_UNICODE,
                            time: 0,
                            dwExtraInfo: CONSTDIVE_EVENT_TAG,
                        },
                    },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: 0,
                            wScan: unit,
                            dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                            time: 0,
                            dwExtraInfo: CONSTDIVE_EVENT_TAG,
                        },
                    },
                },
            ];
            let sent = unsafe { SendInput(2, pair.as_ptr(), size_of::<INPUT>() as i32) };
            if sent == 0 {
                return Err("Windows blocked keyboard input (UIPI)".into());
            }
        }
        Ok(())
    }
    #[cfg(any(not(windows), test))]
    {
        let _ = text;
        Ok(())
    }
}

pub fn press_key_chord(chord: &str) -> Result<(), String> {
    let vks = parse_chord_to_vks(chord)?;
    let _guard = HeldInputGuard::arm();

    for &vk in &vks {
        send_vk_down(vk)?;
        record_key_down(vk);
    }
    thread::sleep(Duration::from_millis(20));
    for &vk in vks.iter().rev() {
        send_vk_up(vk)?;
        record_key_up(vk);
    }
    Ok(())
}

pub fn send_vk_down(vk: u16) -> Result<(), String> {
    send_vk(vk, false)
}

pub fn send_vk_up(vk: u16) -> Result<(), String> {
    send_vk(vk, true)
}

pub fn send_left_mouse_up() -> Result<(), String> {
    send_mouse_button(false, false)
}

fn send_mouse_button(right: bool, down: bool) -> Result<(), String> {
    #[cfg(all(windows, not(test)))]
    {
        use std::mem::size_of;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
            MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEINPUT, SendInput,
        };
        let flag = match (right, down) {
            (false, true) => MOUSEEVENTF_LEFTDOWN,
            (false, false) => MOUSEEVENTF_LEFTUP,
            (true, true) => MOUSEEVENTF_RIGHTDOWN,
            (true, false) => MOUSEEVENTF_RIGHTUP,
        };
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: 0,
                    dwFlags: flag,
                    time: 0,
                    dwExtraInfo: CONSTDIVE_EVENT_TAG,
                },
            },
        };
        let sent = unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
        if sent == 0 {
            return Err("Windows blocked mouse click (UIPI)".into());
        }
        Ok(())
    }
    #[cfg(any(not(windows), test))]
    {
        let _ = (right, down);
        Ok(())
    }
}

fn send_vk(vk: u16, up: bool) -> Result<(), String> {
    #[cfg(all(windows, not(test)))]
    {
        use std::mem::size_of;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
        };
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                    time: 0,
                    dwExtraInfo: CONSTDIVE_EVENT_TAG,
                },
            },
        };
        let sent = unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
        if sent == 0 {
            return Err("Windows blocked key event (UIPI)".into());
        }
        Ok(())
    }
    #[cfg(any(not(windows), test))]
    {
        let _ = (vk, up);
        Ok(())
    }
}

pub fn parse_chord_to_vks(chord: &str) -> Result<Vec<u16>, String> {
    let mut out = Vec::new();
    for raw in chord.split('+') {
        let token = raw.trim().to_ascii_lowercase();
        if token.is_empty() {
            continue;
        }
        let vk: u16 = match token.as_str() {
            "ctrl" | "control" => 0x11,
            "shift" => 0x10,
            "alt" | "option" => 0x12,
            "win" | "meta" | "super" | "cmd" => 0x5B,
            "enter" | "return" => 0x0D,
            "esc" | "escape" => 0x1B,
            "tab" => 0x09,
            "space" => 0x20,
            "backspace" => 0x08,
            "delete" | "del" => 0x2E,
            "up" | "arrowup" => 0x26,
            "down" | "arrowdown" => 0x28,
            "left" | "arrowleft" => 0x25,
            "right" | "arrowright" => 0x27,
            "home" => 0x24,
            "end" => 0x23,
            "pageup" | "pgup" => 0x21,
            "pagedown" | "pgdn" => 0x22,
            "f1" => 0x70,
            "f2" => 0x71,
            "f3" => 0x72,
            "f4" => 0x73,
            "f5" => 0x74,
            "f6" => 0x75,
            "f7" => 0x76,
            "f8" => 0x77,
            "f9" => 0x78,
            "f10" => 0x79,
            "f11" => 0x7A,
            "f12" => 0x7B,
            s if s.len() == 1 => {
                let ch = s.chars().next().unwrap().to_ascii_uppercase();
                match ch {
                    'A'..='Z' | '0'..='9' => ch as u16,
                    '-' => 0xBD,
                    '=' | '+' => 0xBB,
                    '[' => 0xDB,
                    ']' => 0xDD,
                    '/' => 0xBF,
                    '.' => 0xBE,
                    ',' => 0xBC,
                    _ => return Err(format!("Unsupported key in chord: {raw}")),
                }
            }
            _ => return Err(format!("Unsupported key in chord: {raw}")),
        };
        out.push(vk);
    }
    if out.is_empty() {
        return Err("Empty key chord".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_chords() {
        assert_eq!(parse_chord_to_vks("ctrl+c").unwrap(), vec![0x11, 'C' as u16]);
        assert_eq!(
            parse_chord_to_vks("ctrl+shift+t").unwrap(),
            vec![0x11, 0x10, 'T' as u16]
        );
        assert!(parse_chord_to_vks("unknownkey").is_err());
    }
}
