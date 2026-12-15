# DESIGN.md — ConstDive Design System (Notchly Geometry × Const Monochrome Palette)

ConstDive combines the disciplined, low-fatigue monochrome visual system of **Const Design System** (`#161616` / `#222222` / `#2b2b2b` / `#ffffff`) with the tactile top-screen **Dynamic Island / Notch** architecture of **Notchly** (`Flush Top` concave bezel & `Floating Pill` capsule, 3 top anchors, detached Side Bubble, concentric corners, and compact top icon rail).

---

## 1. Color Palette (Const Studio Monochrome)

| Token | Hex | Role & Usage |
|---|---|---|
| `canvas` | `#161616` | Primary Notch chassis surface & root panel fill. |
| `chip-bg` | `#1b1b1b` | Standalone pill chips, compact action controls, and recessed badges. |
| `header-strip` | `#222222` | Top icon tab rail track, card headers, and secondary elevated containers. |
| `chip-hover` | `#252528` | Hover fill for chips and compact controls. |
| `field` / `panel` | `#2b2b2b` | Command input box, grouped cards, active tab pill, and form controls. |
| `hairline-chip` | `#2e2e2e` | Crisp `1px` hairline border for standalone chips and utility controls. |
| `field-hover` / `hairline` | `#383838` | Structural `1px` outer Notch boundary, hover fill on controls, scrollbar thumb. |
| `ink-bright` | `#ffffff` | **Primary reading ink**: AI answers, headings, active tabs, and primary buttons. |
| `ink` | `#d4d4d4` | Secondary UI labels and unhovered toolbar icons. |
| `text-muted` | `#969696` | Metadata, timestamps, latency captions, and keyboard hints (`Ctrl+Space`). |
| `text-faint` | `#5d5d5d` | Input placeholders and inactive chevrons. |
| `accent` | `#0066ff` | Reserved high-priority signal: active voice stream, agent executing, primary submit button. |

### Muted Dark-Calibrated Semantic Cards (Const Studio Palette)
- **Background Mode (UIA Safe):** `bg-[#1d2820]` · `border-[#2b3d30]` · `text-[#86efac]`
- **Drive Mode (Full Access):** `bg-[#2b291d]` · `border-[#3e3b2a]` · `text-[#fde047]`
- **Dry-Run Mode (Simulation):** `bg-[#28202d]` · `border-[#3a2d42]` · `text-[#c084fc]`
- **Live Voice / Active Signal:** `bg-[#172133]` · `border-[#22334f]` · `text-[#60a5fa]`
- **Safety Alert / Destructive Confirm:** `bg-[#2e1c20]` · `border-[#47282f]` · `text-[#fda4af]`

---

## 2. Notchly Geometry, Silhouettes & Anchors

### Two Silhouettes (Instant Toggle)
1. **`flush_top` (MacBook Top-Bezel Notch):**
   - Anchored strictly at `y = monitor.top` (`0px`).
   - Rounded bottom corners (`26px` expanded / `16px` collapsed), flat top bezel, and smooth **concave outward flared top ears** (`14×14px` SVG shoulders matching `#161616`).
   - Corner-aware ears (adapted from Notchly):
     - `center`: both left & right concave ears.
     - `left`: flush to left monitor edge, right inward ear only.
     - `right`: flush to right monitor edge, left inward ear only.
2. **`floating_pill` (Capsule Dynamic Island):**
   - Elevated `6px` below the top monitor edge (`y = monitor.top + 6`).
   - Full capsule when collapsed (`rounded-full`, `height = 34px`), morphing to concentric `26px` rounded panel (`rounded-[26px]`) when expanded with `14px` outer padding and `12px` inner card corners (`R_inner = R_outer - margin`).

### Collapsed Glance + Detached Side Bubble (Notchly Pattern)
- **Collapsed (`docked`):** Ultra-clean `208 × 34 px` pill (grows gently `+8px` width on hover) showing status indicator dot, `ConstDive`, current execution mode chip (`Background` / `Drive` / `Dry-run`), and subtle `Ctrl+Space` hint.
- **Detached Side Bubble:** Transient alerts (e.g. `You took control`, `Esc×2 Stopped`, `Saved`, `Live Connected`) appear as a compact `32px`-tall `#161616` pill with `#383838` hairline next to the Notch — opening to the right on `left`/`center` anchors and **automatically flipping to the left** on `right` anchor so it never clips off-screen.

### Expanded Notch Architecture (`528 × 288 px` compact / `528 × 364 px` drawer)
Modeled directly after Notchly's expanded Dynamic Island top rail, rendered in Const's borderless monochrome style:
- **Top Rail (No bottom divider line!):**
  - **Left:** Compact `#222222` rounded-full pill track holding **4 Lucide icon tabs** (`Sparkles` Command/Live, `Shield` Modes & Safety, `KeyRound` Providers, `Layers` Notch & Telemetry) with active `#2b2b2b` / `#ffffff` highlight pill.
  - **Right:** Compact `28×28` icon action controls (`Mic` Voice Toggle, `PanelTop` Flush/Pill Shape Toggle, `ChevronUp` Collapse).
- **Content Area (`14px` outer margin, `12px` concentric inner cards, Radix `ScrollArea`):**
  - Seamless fill-based elevation (`#161616` → `#1b1b1b` → `#222222` → `#2b2b2b`) with **zero `border-b` / `border-t` divider lines** and **zero internal drop shadows**.

---

## 3. Strict Design Invariants (Do's & Don'ts)

1. **Zero Liquid Glass / Zero Heavy Shadows:** No WebGL glass shaders, no neon blurs, no `shadow-xl` / `shadow-2xl` on internal cards.
2. **Zero Horizontal Divider Lines:** Never place `border-b`, `border-t`, or `divide-y` inside the Notch header, tabs, or settings lists.
3. **Pure Sans-Serif UI (`Inter` / `Segoe UI`):** Never apply `font-mono` to UI pills, buttons, latency metrics, or labels — use `font-sans tabular-nums` instead.
4. **Crisp `#ffffff` Primary Reading Ink:** AI replies, titles, and active pills MUST use pure `#ffffff`.
5. **Mandatory Radix `ScrollArea`:** Never use raw `overflow-y-auto` / `overflow-x-auto`. Every scrollable region uses `@/components/ui/scroll-area`.
6. **Zero Default Focus Outlines on Containers:** Apply `outline-none focus:outline-none focus-visible:outline-none ring-0 focus-visible:ring-0` on Notch shells and cards.
7. **Lucide Vector Icons (`lucide-react`) Only:** Zero raw emojis anywhere in the interface.

---

## 4. Fullscreen Annotation Overlay (`overlay`)

Normalized `0..1000` grid, `100%` click-through (`WS_EX_TRANSPARENT`), excluded from capture (`WDA_EXCLUDEFROMCAPTURE`):
- **`label`:** `#0066ff` pointer arrow landing cleanly on `(x, y)` + `#161616` pill with `#383838` hairline and crisp `#ffffff` label (auto-flips below near top edge).
- **`box`:** `12px` rounded highlight frame (`2px solid #0066ff`, subtle `bg-[#0066ff]/10` wash) + floating `#161616` tag.
- **`line` & `circle`:** Crisp `#0066ff` / `#60a5fa` SVG vector stroke & inspect ring.
- **`CompanionCursor`:** Minimal teardrop cursor (emerald `#86efac` in Background mode, purple `#c084fc` in Dry-run mode) hidden automatically in Drive mode.
