# ARCHITECTURE.md — ConstDive System Architecture

## 1. High-Level Topology

ConstDive runs as a single, lightweight **Tauri v2** Windows desktop application with two coordinated WebView2 surfaces and an in-process **Rust Core Engine**:

1. **`notch` Window (`src/notch/`):** Top-screen Dynamic Notch (`flush_top` or `floating_pill`), excluded from screen capture (`WDA_EXCLUDEFROMCAPTURE`), non-activating (`WS_EX_NOACTIVATE`), dynamically resized to match its active state.
2. **`overlay` Window (`src/overlay/`):** Fullscreen click-through canvas (`WS_EX_TRANSPARENT | WS_EX_LAYERED | WDA_EXCLUDEFROMCAPTURE`) rendering Skydive-style visual annotations (`label`, `box`, `line`, `circle`) and the Background/Dry-run `CompanionCursor`.
3. **Rust Core (`src-tauri/src/`):** Owns all OS interaction, perception, safety, audio/session orchestration, and all 4 AI provider clients. The frontend never holds raw API keys or executes raw OS calls directly.

---

## 2. Core Rust Subsystems

### 2.1 `windows_shell/` — Native Windows Surface Control
- `dpi.rs`: Calls `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` at startup.
- `notch_window.rs`: Applies `WDA_EXCLUDEFROMCAPTURE`, `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`, positions Notch at top-center (or corner snap) for both `flush_top` (`y = 0`) and `floating_pill` (`y = 10`), and handles dynamic height/width morphing without focus theft.
- `overlay_window.rs`: Configures fullscreen click-through bounds synced to the target monitor's physical/logical geometry and applies `WDA_EXCLUDEFROMCAPTURE`.
- `focus_tracker.rs`: Tracks the last non-ConstDive foreground `HWND` (`GetForegroundWindow`) on a lightweight background timer so dismissing or acting cleanly restores focus (`SetForegroundWindow`) to the user's app.
- `hotkeys.rs`: Registers global shortcuts (`Ctrl+Space`, `Ctrl+D`, and dynamic `Esc` handling when active).

### 2.2 `perception/` — Windows UIA & Continuous Screen Stream
- `uia.rs`: Bounded `CUIAutomation8` (`IUIAutomation2`) tree walker with `SetAutoSetFocus(false)`, `SetConnectionTimeout(2000)`, `SetTransactionTimeout(20000)`, global `FIRST_TOUCH` mutex, `WM_NULL` hung-window probe, adaptive `CachePolicy` (Batch vs Skip), Chromium `Chrome_WidgetWin_1` wrapper skipping, and strict `IsPassword` redaction.
- `capture_wgc.rs`: `Windows.Graphics.Capture` (`SetIsBorderRequired(false)`, `SetIsCursorCaptureEnabled(false)`) with GDI `PrintWindow(PW_RENDERFULLCONTENT)` / `BitBlt` fallback (`capture_gdi.rs`).
- `frame_gate.rs`: `256×160` luma grid diff (`FrameGate`) producing `changedRect` `[x, y, w, h]` and storing bounded JPEG frames in `FrameRing` (max edge 1280/1440px).
- `monitors.rs`: Enumerates monitors (`EnumDisplayMonitors` + `GetDpiForMonitor`) and maps normalized `0..1000` coordinates to physical screen pixels.

### 2.3 `execution/` — 3-Mode Safe Execution & Input Guard
- `executor.rs`: Dispatches validated `DesktopAction` batches across 3 modes:
  - `DryRun`: Validates, emits overlay annotations & companion cursor animation, sends **zero** OS input.
  - `Background` (Default): UIA semantic actions (`InvokePattern`, `ValuePattern`, `EM_REPLACESEL`, `SelectionItem`, `TogglePattern`) on target controls without moving the cursor or stealing foreground focus.
  - `Drive` (Opt-in Full Access): Physical `SendInput` (`MOUSEINPUT` / `KEYBDINPUT`) tagged with `dwExtraInfo = CONSTDIVE_EVENT_TAG`, normalized via `MOUSEEVENTF_VIRTUALDESK`, guarded by `uipi.rs` (`TokenIntegrityLevel`) and Z-order occlusion checks.
- `input_guard.rs`: Installs low-level `WH_KEYBOARD_LL` and `WH_MOUSE_LL` hooks on a dedicated Win32 message-loop thread:
  - Ignores synthetic events bearing `CONSTDIVE_EVENT_TAG`.
  - Ignores gamepad virtual keys (`0xC3..0xDA`).
  - Detects `Esc×2` within 1000 ms (Universal Kill Switch).
  - Detects physical keyboard typing and debounced mouse movement (`sensitive` / `standard` / `controller` tolerances) to trigger instant User Takeover.
- `release_guard.rs`: Arm-before-commit RAII `Drop` guard that tracks held keys/mouse buttons and releases them on cancel, error, or shutdown.

### 2.4 `brain/` — Fast-Path, Grounding, Safety & Orchestration
- `orchestrator.rs`: Central state machine (`Docked`, `Listening`, `Command`, `Working`, `Confirm`, `Drawer`), monotonic `epoch` cancellation counter checked at every `await`, and Six-Clock latency telemetry (`obs`, `net`, `inf`, `disp`, `app`, `fb`).
- `local_fast.rs`: Tier-0 offline parser handling instant exact commands (`scroll up/down`, `"a little more"` 15s memory, `open <app|url>`, `press <chord>`, `type <text>`, `click`, `label`, bilingual EN/ID shortcuts) without screenshots or AI calls.
- `resolver.rs`: 3-Tier Target Resolver (`UIA Fuzzy Match` → `Structured Choice` → `Vision 0..1000 fallback`).
- `safety_gate.rs`: Layered safety policy:
  1. Hard-deny regexes (`rm -rf`, `del /s`, `format`, `diskpart`, `Remove-Item -Recurse -Force`, etc.), blocked key combos (`Alt+F4`, `Win+L`, `Ctrl+Shift+Esc`), and protected OS processes.
  2. Always-confirm actions (`drag`, `Ctrl+V` paste, destructive verbs, external sends, Drive-mode escalation when in Background mode).
  3. Stale-target guard (rejects clicks if source frame >1500 ms old and `changedRect` intersects target).
  4. Emits `ConfirmRequest` to Notch; timeout fails closed (`Denied`).

### 2.5 `providers/` — 4 Focused AI Providers + Credential Hygiene
- `credentials.rs`: Stores and retrieves API keys exclusively via **Windows Credential Manager** (`CredWriteW` / `CredReadW` / `CredDeleteW`) under target prefix `ConstDive/`. Validates key prefixes before saving.
- `gemini_live.rs`: Google `BidiGenerateContent` WSS (16 kHz PCM16 audio, activity-paced 1 fps JPEG frames, `NON_BLOCKING` `desktop` tool calls, `contextWindowCompression` sliding window, `sessionResumption` reconnect on `goAway`, barge-in audio flush).
- `openai_realtime.rs`: `wss://api.openai.com/v1/realtime` (24 kHz PCM16 audio, `server_vad`, speculative screenshot prefetch on `speech_started`, early tool dispatch on `response.output_item.done`, image history pruning).
- `openrouter.rs`: OpenRouter Realtime WSS & HTTPS `/api/v1/chat/completions` multi-turn vision + tool calling with live model catalog discovery and cost tracking.
- `codex.rs`: ChatGPT subscription integration spawning local `codex app-server --stdio` JSON-RPC with read-only sandbox, shell/web_search disabled, stripped API key env vars (never bills API), and dynamic `desktop` tool.

---

## 3. Unified Desktop Tool Contract (`0..1000` Normalized Grid)

All 4 providers share one strict JSON tool schema (`desktop`) accepting `1..8` validated steps per batch:
- **Pointer & Keyboard:** `click`, `double_click`, `right_click`, `move`, `drag`, `scroll`, `type`, `press`, `wait`
- **Semantic UIA Target:** Any pointer/text action may specify `target: "@\"Button Name\""` to resolve via Windows UI Automation first.
- **App & System:** `open` (allowlisted app/URI), `inspect` (zoom region)
- **Visual Annotations (Zero OS Input):** `label`, `box`, `line`, `circle`
- **Voice/Text Output:** `say`, `done`
