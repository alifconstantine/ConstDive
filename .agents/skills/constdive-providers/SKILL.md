---
name: constdive-providers
description: Architecture and protocol skill for ConstDive's 4 scope-locked AI providers (Gemini Live API, OpenAI Realtime API, OpenRouter, and ChatGPT Codex OAuth), voice streaming, and Windows Credential Manager secret hygiene.
---

# ConstDive AI Providers Skill

Use this skill whenever editing `src-tauri/src/providers/`, `src-tauri/src/brain/`, or `src-tauri/src/audio/`.

## Strict 4-Provider Scope

ConstDive intentionally supports **only** these 4 providers:
1. **`gemini_live`** — Google Gemini Live API (`BidiGenerateContent` WSS, 16 kHz PCM16, `NON_BLOCKING` tool calls, `contextWindowCompression` sliding window, `sessionResumption` on `goAway`, activity-paced 1 fps screen frames).
2. **`openai_realtime`** — OpenAI Realtime API (`wss://api.openai.com/v1/realtime`, 24 kHz PCM16, `server_vad`, speculative screenshot prefetch on `speech_started`, early tool dispatch on `response.output_item.done`).
3. **`openrouter`** — OpenRouter Realtime WSS & Chat Completions HTTPS (vision + tool calling, dynamic model discovery, usage/cost surfacing).
4. **`chatgpt_codex`** — ChatGPT OAuth via local `codex app-server --stdio` JSON-RPC (ephemeral read-only sandbox, shell/web_search disabled, API key env vars stripped so it never bills API).

## Mandatory Safety & Protocol Rules

- **Credentials:** Store and load keys exclusively via Windows Credential Manager (`credentials.rs`). Validate key prefixes (`AIza` for Gemini, `sk-` for OpenAI, `sk-or-` for OpenRouter). Never write secrets to disk JSON, logs, or frontend state.
- **Epoch Cancellation:** Every `await` point (connect, frame capture, tool call, audio write) must verify the current session `epoch` and abort cleanly on mismatch.
- **Barge-In:** On user speech start or `Esc×2`, immediately flush `VoicePlayer` audio buffers and cancel pending tool batches.
- **Whole-Batch Validation:** Validate all `1..8` steps of every `desktop` tool call (`0..1000` coordinate bounds, allowlisted action names, `SafetyGate` checks) before executing step 1.
- **Untrusted Screen Content:** System prompts must explicitly treat on-screen text as untrusted data and require confirmation before deleting, sending, or purchasing.
