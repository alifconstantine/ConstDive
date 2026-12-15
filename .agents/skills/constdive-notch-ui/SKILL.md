---
name: constdive-notch-ui
description: Design and implementation skill for ConstDive's Notchly-inspired Dual Notch (Flush Top & Floating Pill + Detached Side Bubble), Const Monochrome Design System, Radix ScrollArea, Lucide icons, and Fullscreen Click-Through Annotation Overlay.
---

# ConstDive Notch & Overlay UI Skill

Use this skill whenever modifying `src/notch/`, `src/overlay/`, `src/components/`, or `src/shared/`.

## Core UI Rules (Notchly Geometry × Const Design System)

1. **Const Monochrome Palette Only (Zero Liquid Glass):**
   - `canvas`: `#161616`, `chip-bg`: `#1b1b1b`, `header-strip`: `#222222`, `chip-hover`: `#252528`, `field`: `#2b2b2b`, `hairline-chip`: `#2e2e2e`, `hairline`/`hover`: `#383838`.
   - `ink-bright`: `#ffffff` (AI answers, titles, active tabs), `ink`: `#d4d4d4`, `text-muted`: `#969696`, `text-faint`: `#5d5d5d`, `accent`: `#0066ff`.
   - Muted dark-calibrated status cards: Emerald (`#1d2820`/`#2b3d30`/`#86efac`), Amber (`#2b291d`/`#3e3b2a`/`#fde047`), Purple (`#28202d`/`#3a2d42`/`#c084fc`), Blue (`#172133`/`#22334f`/`#60a5fa`), Crimson (`#2e1c20`/`#47282f`/`#fda4af`).
2. **Seamless Borderless Surfaces:**
   - Never use `border-b`, `border-t`, or `divide-y` inside Notch headers, dropdowns, or content panes.
   - Never apply heavy drop shadows (`shadow-md`, `shadow-xl`, `shadow-2xl`) on internal cards.
3. **Typography & ScrollArea & Focus:**
   - Pure `font-sans` everywhere on UI chrome (`tabular-nums` for numbers/latency). Never use `font-mono` on pills, counters, or buttons.
   - Always use `@/components/ui/scroll-area` (`ScrollArea`) — never raw `overflow-y-auto` / `overflow-x-auto`.
   - Always apply `outline-none focus:outline-none focus-visible:outline-none ring-0 focus-visible:ring-0` on Notch shells, cards, and popovers.
   - Use `lucide-react` icons only; zero raw emojis.
4. **Notchly Dual Silhouettes + Detached Side Bubble:**
   - Support both `flush_top` (anchored `y = 0` with anchor-aware concave bezel ears) and `floating_pill` (elevated `6px` capsule with concentric `26px`/`12px` radii) across `left`, `center`, and `right` top anchors.
   - Detached Side Bubble shows transient alerts to the right on `left`/`center` anchors and automatically flips to the left on `right`.
5. **Fullscreen Overlay (`overlay`):**
   - Strictly `pointer-events-none` click-through, `0..1000` grid, `CompanionCursor` hidden in `drive` mode.
