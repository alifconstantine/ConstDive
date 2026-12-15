# ConstDive

**Windows Notch-based Open-Source Alternative to OpenAI Skydive.**

ConstDive is a lightweight **Tauri v2 (Rust + React 19 + Tailwind CSS v4 + Liquid Glass UI)** desktop copilot for Windows. It lives cleanly at the top of your screen as either a **Flush Top Notch** or a **Floating Pill**, sees your screen continuously via Windows Graphics Capture (`WGC`), inspects applications natively via Windows UI Automation (`CUIAutomation8`), listens to your voice or typed commands, annotates your screen in real time, and operates Windows apps with human-in-the-loop safety.

---

## Key Features

- **Dual Notch Styles (Instant Toggle):**
  - **Flush Top:** Anchored seamlessly to the top-center bezel (Dynamic Island / MacBook notch style).
  - **Floating Pill:** Elevated top-center pill floating below the screen edge (Skydive style).
  - Invisible to screen capture (`SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`), non-activating (`WS_EX_NOACTIVATE`), and paired with a 100% click-through fullscreen annotation overlay.
- **Liquid Glass Design System:** Built with authentic WebGL2 Liquid Glass UI components (`bilalgursen/liquid-glass`).
- **Windows-Native Computer Use (Inspired by `agent-desktop`, `freefall`, & `opensky`):**
  - **Default `Background` Mode:** Headless semantic actions via Windows UI Automation (`InvokePattern`, `ValuePattern`, `EM_REPLACESEL`, `SelectionItem`) with `SetAutoSetFocus(false)` — ConstDive works in background windows **without moving your mouse or stealing focus**.
  - **Quick Toggle to `Drive` Mode (Full Access):** Explicit opt-in physical input via `SendInput` with `dwExtraInfo` tagging, Per-Monitor V2 DPI, `MOUSEEVENTF_VIRTUALDESK`, UIPI integrity check, and Z-order occlusion guard.
  - **`Dry-run` Mode:** Simulates actions with visual annotations and zero OS input.
- **Human-in-the-Loop Safety:**
  - Global **`Esc` × 2** kill switch (stops AI, flushes audio, cancels queue, releases all held keys/buttons).
  - Real-time physical mouse/keyboard takeover detection (`WH_MOUSE_LL` / `WH_KEYBOARD_LL`) with gamepad filter (`VK_GAMEPAD_*`).
  - `SafetyGate` hard-deny patterns + hover-pausable confirmation card inside the Notch (fail-closed on timeout) + `IsPassword` redaction.
- **4 Focused AI Providers:**
  1. **Gemini Live API** (`BidiGenerateContent` WebSocket — 16 kHz PCM + continuous screen stream + session resumption)
  2. **OpenAI Realtime API** (`wss://api.openai.com/v1/realtime` — 24 kHz PCM + speculative prefetch + early tool execution)
  3. **OpenRouter** (Realtime & Chat Completions vision + tool calling)
  4. **ChatGPT Codex OAuth** (via local `codex app-server --stdio` JSON-RPC — use your ChatGPT subscription without separate API keys)
- **Tier-0 Local Fast-Path:** Instant (<350 ms, \$0) offline execution for exact commands (`scroll up/down`, `open`, `press`, `type`, `click`, `label`, and Indonesian/English shortcuts).

## Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl + Space` | Summon / dismiss ConstDive Notch |
| `Ctrl + D` | Toggle between Voice mode and Text mode |
| `Esc` × 2 (within 1s) | Universal Kill Switch — stop session & release all input |
| Move physical mouse (Drive mode) | Instant User Takeover pause |

## Development

### Prerequisites
- Windows 10 (2004 / Build 19041+) or Windows 11
- Node.js 22+ & `pnpm` (or `npm`)
- Rust toolchain (`rustc` + `cargo`, MSVC build tools)
- Microsoft Edge WebView2 Runtime (pre-installed on Windows 11)

### Commands
```powershell
pnpm install
pnpm tauri dev
```

### Verification & Audit
```powershell
pnpm run typecheck
pnpm run build
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
```

## Documentation
- [AGENTS.md](AGENTS.md) — Engineering rules, Windows invariants, and mandatory audit-before-push workflow.
- [DESIGN.md](DESIGN.md) — Liquid Glass & Dual Notch UI specification.
- [ARCHITECTURE.md](ARCHITECTURE.md) — Full Rust + Tauri v2 + React system architecture.
