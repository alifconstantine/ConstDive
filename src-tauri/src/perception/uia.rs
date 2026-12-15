use crate::perception::monitors::{physical_to_normalized, primary_monitor_info};
use crate::types::{UiaElementSummary, WindowInspectResult};
use std::sync::Mutex;

/// Hardened Windows UI Automation engine adapted from `agent-desktop`:
/// - Uses CUIAutomation8 (IUIAutomation2) ONLY (never unbounded CUIAutomation v1)
/// - Sets ConnectionTimeout(2000ms), TransactionTimeout(20000ms), and SetAutoSetFocus(false)
/// - Serializes first UIA touch with global FIRST_TOUCH mutex (avoids non-reentrant CheckInit E_FAIL)
/// - Pre-probes HWNDs with SendMessageTimeoutW(WM_NULL, SMTO_ABORTIFHUNG, 2000)
/// - Redacts/skips IsPassword elements so secrets are never read or leaked
/// - Supports Background-mode semantic Invoke / ValuePattern / SelectionItem without focus steal
const CONNECTION_TIMEOUT_MS: u32 = 2_000;
const TRANSACTION_TIMEOUT_MS: u32 = 20_000;
const MAX_WALK_NODES: usize = 250;

static FIRST_TOUCH: Mutex<()> = Mutex::new(());

#[cfg(windows)]
fn ensure_com_mta() {
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    unsafe {
        // S_OK, S_FALSE, and RPC_E_CHANGED_MODE are all usable apartments.
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

#[cfg(windows)]
fn create_bounded_uia() -> Result<uiautomation::UIAutomation, String> {
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    use windows::Win32::UI::Accessibility::{CUIAutomation8, IUIAutomation, IUIAutomation2};

    ensure_com_mta();
    let _guard = FIRST_TOUCH.lock().map_err(|_| "FIRST_TOUCH poisoned")?;
    let client: IUIAutomation2 = unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_ALL) }
        .map_err(|e| format!("CoCreateInstance(CUIAutomation8) failed: {e}"))?;

    unsafe {
        client
            .SetConnectionTimeout(CONNECTION_TIMEOUT_MS)
            .map_err(|e| format!("SetConnectionTimeout: {e}"))?;
        client
            .SetTransactionTimeout(TRANSACTION_TIMEOUT_MS)
            .map_err(|e| format!("SetTransactionTimeout: {e}"))?;
        // CRITICAL (agent-desktop A31-2): never steal foreground focus on UIA pattern calls
        client
            .SetAutoSetFocus(false)
            .map_err(|e| format!("SetAutoSetFocus(false): {e}"))?;
    }

    let base: IUIAutomation = client.into();
    let uia = uiautomation::UIAutomation::from(base);
    let _ = uia.get_root_element();
    Ok(uia)
}

#[cfg(windows)]
pub fn is_window_responsive(hwnd: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsWindow, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_NULL,
    };
    if hwnd == 0 {
        return false;
    }
    unsafe {
        if IsWindow(hwnd as _) == 0 {
            return false;
        }
        let mut result: usize = 0;
        let ok = SendMessageTimeoutW(
            hwnd as _,
            WM_NULL,
            0,
            0,
            SMTO_ABORTIFHUNG,
            2_000,
            &mut result,
        );
        ok != 0
    }
}

#[cfg(windows)]
pub fn window_title(hwnd: isize) -> String {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextW;
    if hwnd == 0 {
        return String::new();
    }
    let mut buf = [0u16; 512];
    let len = unsafe { GetWindowTextW(hwnd as _, buf.as_mut_ptr(), buf.len() as i32) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

/// Walks the bounded UIA tree of the given HWND, skipping password fields and returning
/// structured semantic elements with normalized 0..1000 screen bounds.
pub fn walk_window_elements(hwnd: isize) -> Result<(String, Vec<UiaElementSummary>), String> {
    #[cfg(windows)]
    {
        if hwnd == 0 || !is_window_responsive(hwnd) {
            return Err("Target window is unresponsive or invalid (WM_NULL probe failed)".into());
        }
        let title = window_title(hwnd);
        let uia = create_bounded_uia()?;
        let root = uia
            .element_from_handle(uiautomation::types::Handle::from(hwnd))
            .map_err(|e| format!("ElementFromHandle: {e}"))?;

        let walker = uia
            .get_control_view_walker()
            .map_err(|e| format!("ControlViewWalker: {e}"))?;
        let mon = primary_monitor_info();

        let mut results = Vec::new();
        let mut stack = vec![(root, 0usize)];
        let mut visited = 0usize;

        while let Some((el, depth)) = stack.pop() {
            if visited >= MAX_WALK_NODES || depth > 24 {
                break;
            }
            visited += 1;

            let is_password = el.is_password().unwrap_or(false);
            if is_password {
                // Hard privacy rule: never expose or read password controls.
                continue;
            }

            let name = el.get_name().unwrap_or_default();
            let auto_id = el.get_automation_id().unwrap_or_default();
            let ctrl_type = el
                .get_control_type()
                .map(|ct| format!("{ct:?}"))
                .unwrap_or_else(|_| "Unknown".into());
            let enabled = el.is_enabled().unwrap_or(true);

            // Skip anonymous Chromium wrapper panes while descending into children
            let is_anonymous_wrapper = name.is_empty()
                && auto_id.is_empty()
                && matches!(ctrl_type.as_str(), "Pane" | "Group" | "Custom");

            if !is_anonymous_wrapper && (!name.is_empty() || !auto_id.is_empty()) {
                if let Ok(rect) = el.get_bounding_rectangle() {
                    let (nx, ny) = physical_to_normalized(rect.get_left(), rect.get_top(), mon);
                    let (nx2, ny2) =
                        physical_to_normalized(rect.get_right(), rect.get_bottom(), mon);
                    let nw = (nx2 - nx).max(0.0);
                    let nh = (ny2 - ny).max(0.0);
                    if nw > 0.5 && nh > 0.5 {
                        results.push(UiaElementSummary {
                            index: results.len(),
                            name,
                            automation_id: auto_id,
                            control_type: ctrl_type,
                            bounds_norm: [nx, ny, nw, nh],
                            is_enabled: enabled,
                            is_password: false,
                        });
                    }
                }
            }

            // Collect children in reverse order so DFS visits in reading order
            let mut children = Vec::new();
            if let Ok(mut child) = walker.get_first_child(&el) {
                let mut sibs = 0usize;
                loop {
                    children.push(child.clone());
                    sibs += 1;
                    if sibs >= 80 {
                        break;
                    }
                    match walker.get_next_sibling(&child) {
                        Ok(next) => child = next,
                        Err(_) => break,
                    }
                }
            }
            for ch in children.into_iter().rev() {
                stack.push((ch, depth + 1));
            }
        }

        Ok((title, results))
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        Ok(("Mock Window".into(), Vec::new()))
    }
}

pub fn inspect_window_summary(hwnd: isize) -> Result<WindowInspectResult, String> {
    let (title, elements) = walk_window_elements(hwnd)?;
    let preview = elements
        .iter()
        .take(5)
        .map(|e| {
            if !e.name.is_empty() {
                format!("[{}] {}", e.control_type, e.name)
            } else {
                format!("[{}] #{}", e.control_type, e.automation_id)
            }
        })
        .collect::<Vec<_>>()
        .join(", ");

    Ok(WindowInspectResult {
        title: if title.is_empty() {
            "Active Window".into()
        } else {
            title
        },
        element_count: elements.len(),
        preview: if preview.is_empty() {
            "No labeled UIA controls found".into()
        } else {
            preview
        },
    })
}

/// Background-mode semantic click via UIA patterns (`InvokePattern` -> `SelectionItemPattern`
/// -> `TogglePattern`) without moving the user's cursor or stealing foreground focus.
pub fn uia_background_click_by_name(hwnd: isize, target_query: &str) -> Result<Option<[f64; 2]>, String> {
    #[cfg(windows)]
    {
        use uiautomation::patterns::{UIInvokePattern, UISelectionItemPattern, UITogglePattern};

        if hwnd == 0 || !is_window_responsive(hwnd) {
            return Err("Target window is unresponsive".into());
        }
        let uia = create_bounded_uia()?;
        let root = uia
            .element_from_handle(uiautomation::types::Handle::from(hwnd))
            .map_err(|e| format!("ElementFromHandle: {e}"))?;
        let walker = uia
            .get_control_view_walker()
            .map_err(|e| format!("ControlViewWalker: {e}"))?;

        let needle = target_query.trim().to_lowercase();
        if needle.is_empty() {
            return Ok(None);
        }

        let mon = primary_monitor_info();
        let mut stack = vec![(root, 0usize)];
        let mut visited = 0usize;
        let mut best: Option<(i32, uiautomation::UIElement)> = None;

        while let Some((el, depth)) = stack.pop() {
            if visited >= MAX_WALK_NODES || depth > 24 {
                break;
            }
            visited += 1;
            if el.is_password().unwrap_or(false) {
                continue;
            }

            let name = el.get_name().unwrap_or_default().to_lowercase();
            let auto_id = el.get_automation_id().unwrap_or_default().to_lowercase();
            let score = score_semantic_match(&needle, &name, &auto_id);
            if score > 0 {
                let replace = best.as_ref().map(|(s, _)| score > *s).unwrap_or(true);
                if replace {
                    best = Some((score, el.clone()));
                }
            }

            if let Ok(mut child) = walker.get_first_child(&el) {
                let mut sibs = 0usize;
                loop {
                    stack.push((child.clone(), depth + 1));
                    sibs += 1;
                    if sibs >= 80 {
                        break;
                    }
                    match walker.get_next_sibling(&child) {
                        Ok(next) => child = next,
                        Err(_) => break,
                    }
                }
            }
        }

        if let Some((_, el)) = best {
            let center = el.get_bounding_rectangle().ok().map(|r| {
                let cx = (r.get_left() + r.get_right()) / 2;
                let cy = (r.get_top() + r.get_bottom()) / 2;
                let (nx, ny) = physical_to_normalized(cx, cy, mon);
                [nx, ny]
            });

            if let Ok(inv) = el.get_pattern::<UIInvokePattern>() {
                inv.invoke().map_err(|e| format!("InvokePattern: {e}"))?;
                return Ok(center);
            }
            if let Ok(sel) = el.get_pattern::<UISelectionItemPattern>() {
                sel.select()
                    .map_err(|e| format!("SelectionItemPattern: {e}"))?;
                return Ok(center);
            }
            if let Ok(tog) = el.get_pattern::<UITogglePattern>() {
                tog.toggle().map_err(|e| format!("TogglePattern: {e}"))?;
                return Ok(center);
            }
            return Err("Matched UIA element exposes no headless Invoke/Select/Toggle pattern (switch to Drive mode for physical click)".into());
        }

        Ok(None)
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, target_query);
        Ok(None)
    }
}

/// Background-mode semantic click at normalized coordinates via UIA `ElementFromPoint`.
pub fn uia_background_click_at(hwnd: isize, norm_x: f64, norm_y: f64) -> Result<bool, String> {
    #[cfg(windows)]
    {
        use crate::perception::monitors::normalized_to_physical;
        use uiautomation::patterns::{UIInvokePattern, UISelectionItemPattern, UITogglePattern};
        use uiautomation::types::Point;

        let _ = hwnd;
        let mon = primary_monitor_info();
        let (px, py) = normalized_to_physical(norm_x, norm_y, mon);
        let uia = create_bounded_uia()?;
        let el = uia
            .element_from_point(Point::new(px, py))
            .map_err(|e| format!("ElementFromPoint: {e}"))?;

        if el.is_password().unwrap_or(false) {
            return Err("Refused background action on password field".into());
        }

        if let Ok(inv) = el.get_pattern::<UIInvokePattern>() {
            inv.invoke().map_err(|e| format!("InvokePattern: {e}"))?;
            return Ok(true);
        }
        if let Ok(sel) = el.get_pattern::<UISelectionItemPattern>() {
            sel.select()
                .map_err(|e| format!("SelectionItemPattern: {e}"))?;
            return Ok(true);
        }
        if let Ok(tog) = el.get_pattern::<UITogglePattern>() {
            tog.toggle().map_err(|e| format!("TogglePattern: {e}"))?;
            return Ok(true);
        }
        Ok(false)
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, norm_x, norm_y);
        Ok(false)
    }
}

/// Background-mode text write via UIA `ValuePattern` (never steals focus, skips passwords).
pub fn uia_background_set_text(
    hwnd: isize,
    target_query: Option<&str>,
    text: &str,
) -> Result<bool, String> {
    #[cfg(windows)]
    {
        use uiautomation::patterns::UIValuePattern;

        if hwnd == 0 || !is_window_responsive(hwnd) {
            return Err("Target window is unresponsive".into());
        }
        let uia = create_bounded_uia()?;

        let target_el = if let Some(query) = target_query {
            let needle = query.trim().to_lowercase();
            let root = uia
                .element_from_handle(uiautomation::types::Handle::from(hwnd))
                .map_err(|e| format!("ElementFromHandle: {e}"))?;
            let walker = uia
                .get_control_view_walker()
                .map_err(|e| format!("ControlViewWalker: {e}"))?;
            let mut stack = vec![(root, 0usize)];
            let mut found = None;
            let mut visited = 0usize;
            while let Some((el, depth)) = stack.pop() {
                if visited >= MAX_WALK_NODES || depth > 24 {
                    break;
                }
                visited += 1;
                if el.is_password().unwrap_or(false) {
                    continue;
                }
                let name = el.get_name().unwrap_or_default().to_lowercase();
                let auto_id = el.get_automation_id().unwrap_or_default().to_lowercase();
                if score_semantic_match(&needle, &name, &auto_id) >= 60 {
                    found = Some(el);
                    break;
                }
                if let Ok(mut ch) = walker.get_first_child(&el) {
                    for _ in 0..80 {
                        stack.push((ch.clone(), depth + 1));
                        match walker.get_next_sibling(&ch) {
                            Ok(n) => ch = n,
                            Err(_) => break,
                        }
                    }
                }
            }
            found
        } else {
            uia.get_focused_element().ok()
        };

        if let Some(el) = target_el {
            if el.is_password().unwrap_or(false) {
                return Err("Refused automated write to password field".into());
            }
            if let Ok(vp) = el.get_pattern::<UIValuePattern>() {
                vp.set_value(text)
                    .map_err(|e| format!("ValuePattern.SetValue: {e}"))?;
                return Ok(true);
            }
        }
        Ok(false)
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, target_query, text);
        Ok(false)
    }
}

pub fn score_semantic_match(needle: &str, name: &str, auto_id: &str) -> i32 {
    if needle.is_empty() {
        return 0;
    }
    if name == needle || auto_id == needle {
        return 100;
    }
    if name.starts_with(needle) || auto_id.starts_with(needle) {
        return 80;
    }
    if name.contains(needle) || auto_id.contains(needle) {
        return 60;
    }
    let words: Vec<&str> = needle.split_whitespace().collect();
    if words.len() > 1 && words.iter().all(|w| name.contains(w) || auto_id.contains(w)) {
        return 55;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semantic_matcher_ranks_exact_over_substring() {
        assert_eq!(score_semantic_match("save", "save", ""), 100);
        assert_eq!(score_semantic_match("save", "save as", ""), 80);
        assert_eq!(score_semantic_match("save", "auto save file", ""), 60);
        assert_eq!(score_semantic_match("export pdf", "export to pdf", ""), 55);
        assert_eq!(score_semantic_match("delete", "save", ""), 0);
    }
}
