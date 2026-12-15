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
All four commands MUST exit with code `0` and zero unresolved errors.

## 2. Code & Security Audit (`git diff`)
- **Secrets Check:** Zero API keys, bearer tokens, passwords, or `.env` files staged.
- **Provider Scope Check:** Only `gemini_live`, `openai_realtime`, `openrouter`, and `chatgpt_codex` are implemented.
- **Win32 Invariants Check:**
  - `WDA_EXCLUDEFROMCAPTURE` intact on `notch` and `overlay`.
  - `SetAutoSetFocus(false)` intact on `CUIAutomation8`.
  - `IsPassword` redaction intact.
  - `CONSTDIVE_EVENT_TAG` tagged on all synthetic `SendInput` events.
  - `#[cfg(test)]` never emits real OS input.
- **Liquid Glass Check:**
  - Zero manual edits inside `src/components/liquid-glass/`.
  - No `<GlassButton>` inside `<GlassButtonGroup>`.
  - Proper row heights and `>= 8px` gaps between glass buttons.

## 3. Commit & Push
- Review `git status` and `git diff --stat`.
- Commit with a clear conventional commit message (`docs:`, `feat:`, `fix:`, `refactor:`, `chore:`).
- Push to `origin main` and verify clean working tree.
