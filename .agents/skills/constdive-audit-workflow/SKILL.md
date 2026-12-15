---
name: constdive-audit-workflow
description: Mandatory audit, verification, commit, and push checklist to run after every meaningful change in ConstDive.
---

# ConstDive Audit → Commit → Push Workflow

Run this full audit checklist before every `git commit` and `git push`:

## 1. Automated Build & Test Gates
```powershell
pnpm run typecheck
pnpm run build
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
```
All four commands MUST exit with code `0` with zero errors and zero warnings.

## 2. Code, Design & Security Audit (`git diff`)
- **Secrets Check:** Zero API keys, bearer tokens, passwords, or `.env` files staged.
- **Provider Scope & Models Check:** Only `gemini_live`, `openai_realtime`, `openrouter`, and `chatgpt_codex` with verified 2026 model IDs.
- **Win32 Invariants Check:**
  - `WDA_EXCLUDEFROMCAPTURE` intact on `notch` and `overlay`.
  - `SetAutoSetFocus(false)` intact on `CUIAutomation8`.
  - `IsPassword` redaction intact.
  - `CONSTDIVE_EVENT_TAG` tagged on all synthetic `SendInput` events.
  - `#[cfg(test)]` never emits real OS input.
- **Const Design System & Notchly Check:**
  - Zero Liquid Glass remnants (`src/components/liquid-glass/` removed).
  - Exact Const palette (`#161616`, `#222222`, `#2b2b2b`, `#383838`, `#ffffff`, `#0066ff`).
  - Zero `border-b` / `border-t` / `divide-y` inside Notch panels/headers.
  - Zero raw `overflow-y-auto` / `overflow-x-auto` (use `ScrollArea`).
  - Zero `font-mono` on UI chrome (use `font-sans tabular-nums`).
  - Zero raw emojis; Lucide icons only.

## 3. Commit & Push
- Review `git status` and `git diff --stat`.
- Commit with a clear conventional commit message (`docs:`, `feat:`, `fix:`, `refactor:`, `chore:`).
- Push to `origin main` and verify clean working tree.
