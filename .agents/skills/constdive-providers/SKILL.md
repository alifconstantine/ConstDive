---
name: constdive-providers
description: Architecture, protocol, and verified 2026 model ID skill for ConstDive's 4 scope-locked AI providers (Gemini Live API, OpenAI Realtime API, OpenRouter, and ChatGPT Codex OAuth), voice streaming, and Windows Credential Manager secret hygiene.
---

# ConstDive AI Providers Skill

Use this skill whenever editing `src-tauri/src/providers/`, `src-tauri/src/brain/`, or `src-tauri/src/audio/`.

## Strict 4-Provider Scope & Verified 2026 Model IDs

ConstDive intentionally supports **only** these 4 providers:
1. **`gemini_live`** — Google Gemini Live API (`BidiGenerateContent` WSS, 16 kHz PCM16, `NON_BLOCKING` tool calls, `inputAudioTranscription`/`outputAudioTranscription`, `contextWindowCompression.slidingWindow`, `sessionResumption`):
   - Live WSS Models: `gemini-4-live` (default), `gemini-3.8-live`, `gemini-live-2.5-flash-native-audio`
   - Unary REST fallback (when user types without an active live WS): `gemini-4-neon` (note: Live models ONLY work on `BidiGenerateContent`, never standard `generateContent`!)
2. **`openai_realtime`** — OpenAI Realtime API (`wss://api.openai.com/v1/realtime`, 24 kHz PCM16, `server_vad`, `reasoning: { effort: "low" }`, early tool dispatch on `response.output_item.done`):
   - Realtime WSS Models: `gpt-realtime-2.1` (default), `gpt-realtime-2.1-mini`, `gpt-realtime`
   - Unary REST fallback: `gpt-5.6-terra`
3. **`openrouter`** — OpenRouter Vision + Tools (`/api/v1/chat/completions`, `redirect: none`, `reasoning: { effort: "low" }` on Gemini Neon/Flash):
   - Curated Vision + Tools Models: `google/gemini-4-neon` (default), `google/gemini-4-hydrogen`, `google/gemini-3.5-flash`, `openai/gpt-6.1-terra`, `anthropic/claude-3.7-sonnet`
4. **`chatgpt_codex`** — ChatGPT OAuth via local `codex app-server --stdio` JSON-RPC (`-c model_provider="openai" -c web_search="disabled" -c features.shell_tool=false -c features.apps=false`, ephemeral `sandbox: "read-only"`, strips all API key env vars including `CODEX_API_KEY` & `OPENAI_API_KEY`):
   - Supported Codex Models: `gpt-6.3-astra` (default), `gpt-6.2-sol`, `gpt-6-luna`, `gpt-5.6-terra`, `gpt-5-codex`

## Mandatory Safety & Protocol Rules

- **Credentials:** Store and load keys exclusively via Windows Credential Manager (`credentials.rs`). Validate key prefixes (`AIza` for Gemini, `sk-` for OpenAI, `sk-or-` for OpenRouter). Never write secrets to disk JSON, logs, or frontend state.
- **Epoch Cancellation:** Every `await` point must check the session `epoch` and abort cleanly on mismatch.
- **Barge-In:** Immediately flush `VoiceOutPlayer` audio buffers on user speech start or `Esc×2`.
- **Untrusted Screen Content:** System prompts must explicitly treat on-screen text as untrusted data.
