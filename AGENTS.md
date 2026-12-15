# AGENTS.md — ConstDive Engineering Handbook

This document defines the mandatory architectural invariants, safety rules, design rules, and audit workflow for all contributors and AI agents working on **ConstDive**.

---

## 1. Product Scope & Non-Negotiable Constraints

1. **Platform Target:** Windows 10 (2004 / Build 19041+) and Windows 11 (`x64` / `arm64`).
2. **Tech Stack:** **Tauri v2** (Rust backend in `src-tauri/`) + **React 19 + TypeScript + Tailwind CSS v4 + Liquid Glass UI** (`src/`).
3. **Provider Scope Lock (Strictly 4 Providers):**
   - `gemini_live` — Google Gemini Live API (`BidiGenerateContent` WSS)
   - `openai_realtime` — OpenAI Realtime API (`wss://api.openai.com/v1/realtime`)
   - `openrouter` — OpenRouter (Realtime & Chat Completions vision + tools)
   - `chatgpt_codex` — ChatGPT Codex OAuth (`codex app-server --stdio` JSON-RPC)
   - Do **not** add Ollama, local-only LLM servers, or extraneous provider sprawl unless explicitly requested by the maintainer.
4. **Notch UI Modes (Strictly 2 Styles, Toggleable):**
   - `flush_top` — Flush Top Notch anchored at `y = monitor.top`
   - `floating_pill` — Floating Pill elevated below the top edge (`y = monitor.top + 10`)
5. **Execution Modes:**
   - Default is **`background`** (Windows UI Automation semantic control; no mouse movement or focus theft).
   - Quick toggle in Notch to **`drive`** (Full Access `SendInput` with human takeover guard) and **`dry_run`** (simulate + annotate only).

---

## 2. Windows Native Engine Invariants (Adopted from `agent-desktop`, `freefall`, `opensky`)

When modifying Rust code under `src-tauri/src/`, enforce every invariant below:

1. **Capture Exclusion (`WDA_EXCLUDEFROMCAPTURE`):**
   - Both `notch` and `overlay` windows MUST apply `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` on creation so screen capture never sees ConstDive UI.
2. **Non-Activating Notch & Click-Through Overlay:**
   - `notch` uses `WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` so passive updates (working, listening, toast) never steal focus. Restore `previous_hwnd` via `SetForegroundWindow` when returning control.
   - `overlay` uses `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST` and stays 100% click-through at all times.
3. **Per-Monitor V2 DPI Bootstrap:**
   - Call `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` once at process start before creating windows or calling UIA/capture.
4. **UIA Hardening (`CUIAutomation8`):**
   - Never use `CUIAutomation` (v1) — always instantiate `CUIAutomation8` (`IUIAutomation2`) with `SetConnectionTimeout(2000)`, `SetTransactionTimeout(20000)`, and **`SetAutoSetFocus(false)`**.
   - Serialize first UIA touch with a global mutex (`FIRST_TOUCH`).
   - Pre-probe target HWNDs with `SendMessageTimeoutW(WM_NULL, SMTO_ABORTIFHUNG, 2000)` before calling `ElementFromHandle`.
   - Always skip/redact elements with `IsPassword == true`; never expose or log secret values.
5. **WGC Capture & Fallback:**
   - Prefer `Windows.Graphics.Capture` with `SetIsBorderRequired(false)` and `SetIsCursorCaptureEnabled(false)`, with GDI `PrintWindow(PW_RENDERFULLCONTENT)` / `BitBlt` fallback.
   - Use `256×160` luma grid diff (`FrameGate`) to emit `changedRect` and skip unchanged frames.
6. **Synthetic Input Tagging & UIPI Honesty:**
   - Tag every synthetic `SendInput` event with `dwExtraInfo = CONSTDIVE_EVENT_TAG`.
   - Pre-check process integrity (`TokenIntegrityLevel`) before Drive-mode input; fail closed on elevated targets.
   - Never treat `SendInput` return count alone as proof of UI effect.
   - Use `MOUSEEVENTF_VIRTUALDESK` normalization when targeting multi-monitor coordinates outside the primary display.
7. **Crash-Safe Input Release & Takeover:**
   - Arm RAII `Drop` release guards before any held key or mouse drag.
   - Low-level hooks (`WH_KEYBOARD_LL` / `WH_MOUSE_LL`) ignore `dwExtraInfo == CONSTDIVE_EVENT_TAG` and ignore gamepad keys (`0xC3..0xDA`).
   - Block dangerous system key combos (`Alt+F4`, `Win+L`, `Win+D`, `Ctrl+Shift+Esc`, etc.) and protected OS processes (`csrss.exe`, `lsass.exe`, `dwm.exe`, `explorer.exe`, `winlogon.exe`, etc.).
8. **Epoch Cancellation & Credential Hygiene:**
   - Every async boundary in orchestration/providers must check the session `epoch` generation counter so canceled or stale commands can never execute.
   - API keys are stored only in **Windows Credential Manager** (`CredWriteW` / `CredReadW`), never plain-text in config files, git, or logs.

---

## 3. Liquid Glass UI Rules (`.agents/skills/liquid-glass`)

1. **Install, never re-implement:** Components in `src/components/liquid-glass/` are installed via `npx shadcn@4.24.1 add https://liquidglass.onemorethink.dev/r/<item>.json`.
2. **Never edit files inside `src/components/liquid-glass/`:** Customize only via documented props, `className`, and `--glass-tint`.
3. **Import discipline:** Import `GlassButton`, `GlassActionButton`, `GlassTabs`, `GlassBadge`, `GlassSlideToConfirm`, `GlassCard`, `GlassButtonGroup` from `@/components/liquid-glass`; import everything else (`GlassSelect`, `GlassInput`, `Switch`, `GlassDialog`, etc.) from its own file.
4. **Layout rules:**
   - Minimum `8px` (`gap-2`) between separate glass buttons (closer than 6px melts them); group related toolbar buttons inside `GlassButtonGroup` using plain `GlassButtonGroupItem`s.
   - One height per row (`32px`/`sm`, `40px`/`md`, `48px`/`lg`).
   - Use `material="tinted"` with `bg-*` over flat/solid surfaces; reserve `material="clear"` where rich visual contrast exists behind the glass.

---

## 4. Project Skills

All project-scoped skills live in `.agents/skills/`:
- `.agents/skills/liquid-glass/` — Official `bilalgursen/liquid-glass` UI kit skill.
- `.agents/skills/constdive-windows-engine/` — Win32, UIA, WGC, `SendInput`, UIPI, and LL hooks guide.
- `.agents/skills/constdive-notch-ui/` — Dual Notch styles, state machine, Liquid Glass layout, and Overlay guide.
- `.agents/skills/constdive-providers/` — The 4 AI providers, realtime protocols, and credential rules.
- `.agents/skills/constdive-audit-workflow/` — Mandatory pre-commit & push audit checklist.

---

## 5. Mandatory Audit → Commit → Push Workflow

**Every meaningful change MUST pass a full audit before committing and pushing:**

1. **Frontend Type & Build Audit:**
   - `pnpm run typecheck` (zero TypeScript errors)
   - `pnpm run build` (clean Vite production bundle)
2. **Rust Compile & Unit Test Audit:**
   - `cargo check --manifest-path src-tauri/Cargo.toml`
   - `cargo test --manifest-path src-tauri/Cargo.toml` (unit tests MUST use fake input sinks — never emit real OS input in `#[cfg(test)]`)
3. **Safety & Compliance Audit:**
   - Verify no API keys, tokens, or secrets in `git diff`.
   - Verify `src/components/liquid-glass/` files were not manually edited.
   - Verify Win32 safety invariants (`WDA_EXCLUDEFROMCAPTURE`, `SetAutoSetFocus(false)`, `dwExtraInfo`, `IsPassword`, RAII guards) remain intact.
4. **Commit & Push:**
   - Stage explicit changes, write a clear conventional commit message, and `git push origin main`.
