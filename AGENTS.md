# AGENTS.md — ConstDive Engineering Handbook

This document defines the mandatory architectural invariants, safety rules, **Const Design System** rules, **Notchly** notch geometry rules, verified AI model catalog, and audit workflow for all contributors and AI agents working on **ConstDive**.

---

## 1. Product Scope & Non-Negotiable Constraints

1. **Platform Target:** Windows 10 (2004 / Build 19041+) and Windows 11 (`x64` / `arm64`).
2. **Tech Stack:** **Tauri v2** (Rust backend in `src-tauri/`) + **React 19 + TypeScript + Tailwind CSS v4 + Lucide React + Radix ScrollArea** (`src/`).
3. **Provider Scope Lock (Strictly 4 Providers — Verified 2026 Model IDs):**
   - `gemini_live` — Google Gemini Live API (`BidiGenerateContent` WSS: `gemini-4-live`, `gemini-3.8-live`, `gemini-live-2.5-flash-native-audio`; REST fallback: `gemini-4-neon`).
   - `openai_realtime` — OpenAI Realtime API (`wss://api.openai.com/v1/realtime`: `gpt-realtime-2.1`, `gpt-realtime-2.1-mini`, `gpt-realtime`; REST fallback: `gpt-5.6-terra`).
   - `openrouter` — OpenRouter Vision + Tools (`/api/v1/chat/completions`: `google/gemini-4-neon`, `google/gemini-4-hydrogen`, `google/gemini-3.5-flash`, `openai/gpt-6.1-terra`, `anthropic/claude-3.7-sonnet`).
   - `chatgpt_codex` — ChatGPT Codex OAuth (`codex app-server --stdio` JSON-RPC: `gpt-6.3-astra`, `gpt-6.2-sol`, `gpt-6-luna`, `gpt-5.6-terra`, `gpt-5-codex`).
   - Do **not** add Ollama, local-only LLM servers, or extraneous provider sprawl unless explicitly requested by the maintainer.
4. **Notch UI Concept (Adapted from `Notchly` — Strictly 2 Silhouettes + 3 Top Anchors):**
   - `flush_top` — Flush Top MacBook Notch anchored at `y = monitor.top` with concave outward flared top ears (`TopCenter`: both ears; `TopLeft`: right ear only; `TopRight`: left ear only).
   - `floating_pill` — Floating Capsule Pill elevated `6px` below the top edge (`y = monitor.top + 6`) with concentric rounded geometry.
   - Detached **Side Bubble** for transient alerts (auto-flips to the left when anchored `TopRight`).
5. **Execution Modes:**
   - Default is **`background`** (Windows UI Automation semantic control; no mouse movement or focus theft).
   - Quick toggle in Notch to **`drive`** (Full Access `SendInput` with human takeover guard) and **`dry_run`** (simulate + annotate only).

---

## 2. Windows Native Engine Invariants (Adopted from `agent-desktop`, `freefall`, `opensky`)

When modifying Rust code under `src-tauri/src/`, enforce every invariant below:

1. **Capture Exclusion (`WDA_EXCLUDEFROMCAPTURE`):**
   - Both `notch` and `overlay` windows MUST apply `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` on creation so screen capture never sees ConstDive UI.
2. **Non-Activating Notch & Click-Through Overlay:**
   - `notch` uses `WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` so passive updates (working, listening, side bubble) never steal focus. Restore `previous_hwnd` via `SetForegroundWindow` when returning control.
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

## 3. Const Design System Rules (Adapted from `const/DESIGN.md`)

1. **Exact Studio Monochrome Palette (Zero Liquid Glass / Zero Neon Gradients):**
   - `canvas`: `#161616` | `header-strip`: `#222222` | `field`/`panel`: `#2b2b2b` | `field-hover`/`hairline`: `#383838` | `chip-bg`: `#1b1b1b` | `chip-hover`: `#252528` | `hairline-chip`: `#2e2e2e`
   - `ink-bright`: `#ffffff` (AI responses, headings, active pills/tabs) | `ink`: `#d4d4d4` (secondary labels/icons) | `text-muted`: `#969696` (metadata/hints) | `text-faint`: `#5d5d5d` (placeholders)
   - `accent`: `#0066ff` (reserved high-priority signal: live voice/executing state, primary action).
2. **Seamless Borderless Surfaces & Zero Divider Lines:**
   - Never add horizontal divider lines (`border-b`, `border-t`, `divide-y`) inside the Notch header, dropdowns, or content panes. Separate sections via fill elevation (`#161616` → `#1b1b1b` → `#222222` → `#2b2b2b` → `#383838`) and spacing.
   - Zero heavy drop shadows (`shadow-md`, `shadow-xl`, `shadow-2xl`) on internal cards.
3. **Pure Sans-Serif Typography (`font-sans` + `tabular-nums`):**
   - `font-mono` is strictly **prohibited** on UI buttons, pills, latency badges, counters, and navigation chrome (use `font-sans tabular-nums` for numbers). Reserve `font-mono` strictly for code snippets and paths.
   - Render AI response copy and active labels in pure `#ffffff`, never muted gray.
4. **Mandatory Radix `ScrollArea`:**
   - Raw `overflow-y-auto` / `overflow-x-auto` is strictly prohibited; use `@/components/ui/scroll-area` (`ScrollArea`) for all scrollable panes.
5. **Zero Default Browser Focus Outlines on Containers:**
   - Apply `outline-none focus:outline-none focus-visible:outline-none ring-0 focus-visible:ring-0` to Notch containers, cards, and popovers.
6. **Lucide Vector Icons Only (Zero Emojis):**
   - Use `lucide-react` icons exclusively; never use raw emojis as UI icons.

---

## 4. Project Skills

All project-scoped skills live in `.agents/skills/`:
- `.agents/skills/constdive-windows-engine/` — Win32, UIA, WGC, `SendInput`, UIPI, and LL hooks guide.
- `.agents/skills/constdive-notch-ui/` — Notchly Dual Notch geometry + Const Design System rules + Overlay guide.
- `.agents/skills/constdive-providers/` — The 4 AI providers, verified 2026 model IDs, realtime protocols, and credential rules.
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
3. **Safety & Design Compliance Audit:**
   - Verify no API keys, tokens, or secrets in `git diff`.
   - Verify Const Design System compliance (exact palette, zero `border-b`/`border-t`/`divide-y` inside Notch panels, zero `overflow-y-auto`, zero `font-mono` on UI chrome, zero emojis, zero Liquid Glass remnants).
   - Verify Win32 safety invariants (`WDA_EXCLUDEFROMCAPTURE`, `SetAutoSetFocus(false)`, `dwExtraInfo`, `IsPassword`, RAII guards) remain intact.
4. **Commit & Push:**
   - Stage explicit changes, write a clear conventional commit message, and `git push origin main`.
