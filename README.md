# ConstDive

**Windows Notch-based Open-Source Alternative to OpenAI Skydive.**

ConstDive is a lightweight **Tauri v2 (Rust + React 19 + TypeScript + Tailwind CSS v4)** desktop copilot for Windows. It adopts **Notchly's Dynamic Island / Top-Bezel Notch architecture** (`Flush Top` & `Floating Pill`, 3 top anchors, detached Side Bubble, concentric top icon rail) styled strictly with the **Const Studio Monochrome Design System** (`#161616` canvas, `#222222` headers, `#2b2b2b` inputs/cards, `#ffffff` crisp reading ink, `#0066ff` reserved signal accent, zero divider lines, Lucide icons, and Radix ScrollArea).

---

## Key Features

- **Notchly-Inspired Dual Notch (Instant Toggle + 3 Top Anchors):**
  - **Flush Top:** Anchored flush at `y = 0` with corner-aware concave top bezel ears.
  - **Floating Pill:** Elevated capsule `6px` below the top edge with concentric rounded panel expansion.
  - **Detached Side Bubble:** Transient status & safety alerts appear beside the Notch (auto-flipping on `TopRight`).
  - Invisible to screen capture (`WDA_EXCLUDEFROMCAPTURE`), non-activating (`WS_EX_NOACTIVATE`), paired with a 100% click-through fullscreen annotation overlay.
- **Windows-Native Computer Use (`agent-desktop` + `freefall` + `opensky` patterns):**
  - **Default `Background` Mode:** Headless Windows UI Automation (`CUIAutomation8`, `SetAutoSetFocus(false)`, `InvokePattern` / `ValuePattern` / `SelectionItemPattern`) — works without stealing mouse or focus.
  - **Quick Toggle to `Drive` Mode (Full Access):** Physical `SendInput` tagged with `CONSTDIVE_EVENT_TAG`, Per-Monitor V2 DPI, `MOUSEEVENTF_VIRTUALDESK`, UIPI `TokenIntegrityLevel` check, and low-level `WH_MOUSE_LL`/`WH_KEYBOARD_LL` human takeover guard.
  - **`Dry-run` Mode:** Simulates actions with visual annotations and zero OS input.
- **4 Scope-Locked AI Providers (Verified 2026 Model IDs):**
  1. **Gemini Live API** (`gemini-4-live`, `gemini-3.8-live`, `gemini-live-2.5-flash-native-audio`; REST fallback `gemini-4-neon`)
  2. **OpenAI Realtime API** (`gpt-realtime-2.1`, `gpt-realtime-2.1-mini`, `gpt-realtime`; REST fallback `gpt-5.6-terra`)
  3. **OpenRouter** (`google/gemini-4-neon`, `google/gemini-4-hydrogen`, `google/gemini-3.5-flash`, `openai/gpt-6.1-terra`, `anthropic/claude-3.7-sonnet`)
  4. **ChatGPT Codex OAuth** (`gpt-6.3-astra`, `gpt-6.2-sol`, `gpt-6-luna`, `gpt-5.6-terra`, `gpt-5-codex` via local `codex app-server --stdio`)
- **Tier-0 Local Fast-Path:** Instant offline execution for bilingual EN/ID commands (`scroll down/up`, `open`, `press`, `type`, `label`, shortcuts).

## Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl + Space` | Summon / collapse ConstDive Notch |
| `Ctrl + D` | Toggle Voice / Text mode |
| `Esc` × 2 (within 1s) | Universal Kill Switch — stop session & release all input |
| Move physical mouse (Drive mode) | Instant User Takeover pause |

## Development & Audit

```powershell
pnpm install
pnpm tauri dev
```

```powershell
pnpm run typecheck
pnpm run build
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
```

## Documentation
- [AGENTS.md](AGENTS.md) — Engineering invariants, Const Design rules, and audit-before-push workflow.
- [DESIGN.md](DESIGN.md) — Const Monochrome Palette & Notchly Dual Notch UI specification.
- [ARCHITECTURE.md](ARCHITECTURE.md) — Full Rust + Tauri v2 + React system architecture.
