# DESIGN.md — ConstDive Liquid Glass & Dynamic Notch Specification

ConstDive brings an Apple-grade **Liquid Glass** desktop interface to Windows: a fluid, top-anchored **Dynamic Notch** paired with a zero-interference **Fullscreen Annotation Overlay**.

---

## 1. Visual Philosophy

- **Materiality (Liquid Glass UI):** Authentic WebGL2 optical refraction (`bilalgursen/liquid-glass`) on interactive controls — buttons, mode switchers, action buttons, slide-to-confirm guardrails, selects, switches, and inputs — resting inside crisp, dark obsidian / translucent atmospheric notch shells.
- **Zero-Interference Ergonomics:** The Notch lives in peripheral vision at the top of the screen, never blocks active work, never steals window focus passively, and never appears in AI screen captures (`WDA_EXCLUDEFROMCAPTURE`).
- **Clear Glass vs Tinted Glass:**
  - Controls inside the dark translucent Notch chassis sit over subtle radial ambient gradients (sky/cyan for Listening, indigo/violet for Thinking, emerald for Background active, amber/orange for Drive Full Access, crimson for Safety Alert) so `material="clear"` and `material="tinted"` glass controls refract lively color rather than flat grey.
  - High-contrast action buttons (`Stop`, `Approve`, `Drive`) use `material="tinted"` with semantic `bg-*` colors (`bg-sky-500`, `bg-emerald-500`, `bg-amber-500`, `bg-rose-500`).

---

## 2. Dual Notch Styles (User-Toggleable)

Users can switch instantaneously between two top-screen form factors from the Notch Settings drawer (or quick style toggle):

### Style A — `flush_top` (Flush Top Notch)
- Anchored strictly at `y = monitor.workArea.top` (physical top edge `y = monitor.top`), horizontally centered.
- Flat top edge flush with the monitor bezel (`rounded-t-none rounded-b-[26px]`).
- Smooth concave SVG outer shoulders ("Dynamic Island ears") seamlessly curving into the top bezel.
- Ideal for laptop displays and full-bleed minimalist setups.

### Style B — `floating_pill` (Floating Pill)
- Anchored `10px` below the top screen edge (`y = monitor.top + 10`), horizontally centered (and optionally snappable to top-left or top-right corner like OpenAI Skydive).
- Fully rounded pill capsule (`rounded-[28px]`) with crisp `1px` specular rim border and soft atmospheric drop shadow.
- Ideal for multi-monitor desktop setups and Skydive-familiar ergonomics.

---

## 3. Notch State Machine (6 Fluid Morphing States)

All transitions use spring-damped CSS/motion sizing and synchronize outer window bounds smoothly to Rust (`resize_notch` IPC):

| State | Approx Size (W × H) | Trigger | Visual Composition |
|---|---|---|---|
| **1. `docked`** | `176 × 34 px` (Flush) / `184 × 38 px` (Pill) | Idle / standby | Compact obsidian capsule with live status LED, `ConstDive` micro-mark, active mode dot (`BG` green / `DRV` amber), and subtle hover reveal. |
| **2. `listening`** | `320 × 52 px` | Voice active / `Ctrl+D` voice | Live mic-reactive 7-bar audio waveform (40 ms attack / 180 ms release), streaming partial transcript ticker, quick `Text` icon button, and `Stop` icon button. |
| **3. `command`** | `540 × 116 px` | `Ctrl+Space` or click Notch | Focused `GlassInput` command bar + inline `GlassButtonGroup` (Mic, Send, Settings) + **Execution Mode `GlassTabs`** (`Dry-run` \| `Background` \| `Drive`) + active Provider badge & Notch style quick toggle. |
| **4. `working`** | `400 × 54 px` | Agent executing actions | Shimmer status indicator, current step label (e.g. `Clicking "Export"...`), elapsed clock, `Background`/`Drive` mode pill, and tinted crimson `Stop` button (`Esc×2`). |
| **5. `confirm`** | `460 × 156 px` | `SafetyGate` pause (risky action or Drive escalation) | Amber/crimson ambient glow, clear 2-line action title & reason, circular countdown ring (**pauses on hover**, fail-closed on timeout), `Cancel (Esc)` `GlassButton` + **`GlassSlideToConfirm`** (for destructive actions) or solid `Approve (Enter)` `GlassButton`. |
| **6. `drawer`** | `540 × up to 540 px` | Answer view / History / Settings | Scrollable (`min-h-0 overflow-y-auto`) panel below the main header bar with `GlassTabs`: **Providers** (Gemini Live, OpenAI Realtime, OpenRouter, ChatGPT Codex OAuth), **Modes & Safety** (Background/Drive default, Guardrails, Input tolerance), **Notch & Shortcuts** (Flush Top vs Floating Pill, Snap position, Hotkeys, Telemetry). |

---

## 4. Liquid Glass Component Mapping (Strict Verb Discipline)

Following `.agents/skills/liquid-glass/SKILL.md`:

| UI Need in ConstDive | Liquid Glass Component | Import Path |
|---|---|---|
| Quick action buttons (Send, Stop, Mic, Settings, Cancel, Approve) | `GlassButton` | `@/components/liquid-glass` |
| Mode switcher (`Dry-run` / `Background` / `Drive`), Settings tabs, Notch style toggle (`Flush Top` / `Floating Pill`) | `GlassTabs` | `@/components/liquid-glass` |
| Notch toolbar cluster (Mic, Voice/Text, Target Lock, Settings) | `GlassButtonGroup` + `GlassButtonGroupItem` | `@/components/liquid-glass` |
| Destructive / Full-Access confirmation slider | `GlassSlideToConfirm` | `@/components/liquid-glass` |
| Provider connection / Test button with async status | `GlassActionButton` | `@/components/liquid-glass` |
| Single-word status tag (`Live`, `Drive`, `Safe`) | `GlassBadge` | `@/components/liquid-glass` |
| Prompt text input & API key fields | `GlassInput` | `@/components/liquid-glass/glass-input` |
| Provider & Model picker | `GlassSelect` | `@/components/liquid-glass/glass-select` |
| Boolean preferences (Auto-hide, Companion cursor, Gamepad filter, Barge-in) | `Switch` | `@/components/liquid-glass/controls/Switch` |
| Transient notifications (Saved, Takeover paused, Kill switch) | `GlassToaster` / `toast()` | `@/components/liquid-glass/glass-toast` |

**Row & Spacing Rules:**
- Every horizontal row uses one height (`sm` = 32px, `md` = 40px, `lg` = 48px).
- Separate glass buttons keep at least `gap-2` (`8px`).
- Never place `<GlassButton>` inside `<GlassButtonGroup>`.
- Never edit files inside `src/components/liquid-glass/`.

---

## 5. Fullscreen Annotation & Companion Overlay (`overlay`)

Normalized `0..1000` coordinate grid mapped to active monitor viewport (`left: x/10 + 'vw'`, `top: y/10 + 'vh'`):

1. **`label`:** Sharp cyan/blue pointer arrow whose tip lands precisely on `(x, y)` + frosted dark pill tag that auto-flips below when near the top edge and clamps inside 8px viewport margins.
2. **`box`:** Rounded highlight rectangle (`border-radius: 12px`, `2.5px solid #38bdf8`, soft outer halo, translucent cyan wash) with floating semantic tag.
3. **`line`:** Crisp SVG stroke connecting `(x1, y1)` to `(x2, y2)` with optional midpoint badge.
4. **`circle`:** Pulsing inspection ring (`inspect` / `find` zoom target).
5. **`CompanionCursor` (Background & Dry-run modes only):** Sleek teardrop cursor following a quadratic Bezier arc to the target before triggering a radial click ripple. Automatically hidden in `Drive` mode so it never conflicts with the real Windows cursor.
6. **Auto-Expiry:** All annotations auto-clear after their `ttlMs` (default `7000 ms`) or immediately on `Esc×2` / user takeover.
