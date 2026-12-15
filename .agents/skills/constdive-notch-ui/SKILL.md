---
name: constdive-notch-ui
description: Design and implementation skill for ConstDive's Dual-Style Windows Dynamic Notch (Flush Top & Floating Pill), Liquid Glass React UI, and Fullscreen Click-Through Annotation Overlay.
---

# ConstDive Notch & Overlay UI Skill

Use this skill whenever modifying `src/notch/`, `src/overlay/`, or `src/shared/`. Always combine with `.agents/skills/liquid-glass/SKILL.md`.

## Core UI Rules

1. **Dual Notch Styles:**
   - Every visual layout must support both `flush_top` (flat top bezel with concave outer ears, anchored at `y = 0`) and `floating_pill` (fully rounded capsule elevated `10px` below top edge).
   - Sync Notch dimensions to the Tauri host window via `resize_notch` whenever state changes (`docked`, `listening`, `command`, `working`, `confirm`, `drawer`).
2. **Liquid Glass Compliance:**
   - Use installed components from `src/components/liquid-glass/` verbatim — never edit them and never hand-roll duplicate glass shaders.
   - Keep `gap-2` (8px) minimum between separate `GlassButton`s; group related icon actions inside `GlassButtonGroup` using `GlassButtonGroupItem`.
   - Keep one row height (`sm` = 32px, `md` = 40px, `lg` = 48px) across controls in the same row.
   - Use `GlassSlideToConfirm` for high-risk confirmations or Drive Full-Access escalation when destructive.
   - Provide ambient color depth behind clear glass controls so WebGL2 refraction reads vividly.
3. **Focus Hygiene:**
   - Do not grab focus on hover or passive status updates.
   - Only focus `<input>` in `command` or `drawer` states; pressing `Esc` cancels/dismisses cleanly and returns focus to the user's app.
4. **Fullscreen Overlay (`overlay`):**
   - Strictly `pointer-events: none` and click-through.
   - All coordinates use the `0..1000` normalized screen grid (`vw`/`vh`).
   - `label` arrows land cleanly on `(x, y)` and flip below if too close to the top edge.
   - `CompanionCursor` animates only in `background` and `dry_run` modes — hide in `drive` mode.
