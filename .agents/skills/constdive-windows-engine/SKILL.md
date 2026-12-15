---
name: constdive-windows-engine
description: Windows-native computer-use engineering guide for ConstDive (Tauri v2 Rust backend). Covers CUIAutomation8 (SetAutoSetFocus=false, adaptive caching), Windows.Graphics.Capture (no yellow border), WDA_EXCLUDEFROMCAPTURE, SendInput dwExtraInfo tagging, UIPI integrity gates, low-level hooks, and RAII input release guards.
---

# ConstDive Windows Native Engine Skill

Use this skill whenever editing Rust code in `src-tauri/src/windows_shell/`, `src-tauri/src/perception/`, or `src-tauri/src/execution/`.

## Mandatory Win32 Rules

1. **Per-Monitor V2 DPI:** Initialize `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` before any window or UIA call.
2. **Invisible to Capture:** Always apply `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` (`0x11`) to both `notch` and `overlay` windows.
3. **Never Steal Focus Passively:**
   - Apply `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST` to `notch`.
   - Apply `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST` to `overlay`.
   - Track `previous_hwnd` via `GetForegroundWindow()` while Notch is unfocused and restore it on dismiss/execution.
4. **CUIAutomation8 Only:**
   - Instantiate `CUIAutomation8` (`IUIAutomation2`), NEVER `CUIAutomation` v1.
   - Set `SetConnectionTimeout(2000)`, `SetTransactionTimeout(20000)`, and **`SetAutoSetFocus(false)`**.
   - Guard first UIA touch with a process-global mutex.
   - Probe target `HWND` with `SendMessageTimeoutW(hwnd, WM_NULL, 0, 0, SMTO_ABORTIFHUNG, 2000, ...)` before `ElementFromHandle`.
   - Redact/skip every element where `IsPassword == true`.
5. **Screen Capture:**
   - Prefer WGC (`Windows.Graphics.Capture`) with `SetIsBorderRequired(false)` and `SetIsCursorCaptureEnabled(false)`.
   - Fall back to `PrintWindow(PW_RENDERFULLCONTENT)` or `BitBlt(SRCCOPY)` on unsupported/non-DWM targets.
   - Gate frames via `256×160` luma grid diff (`FrameGate`) returning `changedRect`.
6. **Safe Input & Takeover:**
   - Default to `Background` mode (UIA `InvokePattern`, `ValuePattern`, `EM_REPLACESEL`, `SelectionItem`).
   - In `Drive` mode, pre-check UIPI via `TokenIntegrityLevel`; tag every `SendInput` with `dwExtraInfo = CONSTDIVE_EVENT_TAG`; normalize multi-monitor coordinates with `MOUSEEVENTF_VIRTUALDESK`.
   - In `WH_KEYBOARD_LL` / `WH_MOUSE_LL`, ignore `dwExtraInfo == CONSTDIVE_EVENT_TAG` and skip gamepad VK codes `0xC3..0xDA`.
   - Protect held keys/drags with RAII `Drop` release guards.
   - Never invoke real `SendInput` under `#[cfg(test)]`; route tests to a fake sink.
