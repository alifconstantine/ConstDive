use crate::providers::credentials::load_secret;
use crate::providers::{
    LiveClientInput, LiveProviderEvent, build_system_instructions, desktop_tool_parameters_schema,
    http_client_no_redirects, parse_action_batch_value,
};
use crate::types::{ConnectionTestResult, ExecutionMode, ProviderId, UiaElementSummary};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

const GEMINI_LIVE_WS: &str =
    "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";

pub async fn test_connection(model: &str) -> ConnectionTestResult {
    let Some(key) = load_secret(ProviderId::GeminiLive) else {
        return ConnectionTestResult {
            ok: false,
            message: "No Gemini API key saved in Windows Credential Manager.".into(),
        };
    };
    let client = match http_client_no_redirects() {
        Ok(c) => c,
        Err(e) => return ConnectionTestResult { ok: false, message: e },
    };

    // Verify the API key itself against the lightweight models list endpoint so valid keys
    // never fail with a false 404 on live-only WebSocket model slugs.
    let list_url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models?pageSize=1&key={key}"
    );
    match client.get(list_url).send().await {
        Ok(resp) if resp.status().is_success() => ConnectionTestResult {
            ok: true,
            message: format!("Gemini API key verified. Active Live model: {model}."),
        },
        Ok(resp) => ConnectionTestResult {
            ok: false,
            message: format!(
                "Gemini API rejected key (HTTP {}). Check your Google AI Studio key.",
                resp.status().as_u16()
            ),
        },
        Err(e) => ConnectionTestResult {
            ok: false,
            message: format!("Network error reaching Gemini API: {e}"),
        },
    }
}

/// Spawns a persistent Google Gemini Live (`BidiGenerateContent`) WebSocket session:
/// - 16 kHz PCM16 audio input + JPEG screen frames
/// - `NON_BLOCKING` `desktop` tool calls
/// - `contextWindowCompression.slidingWindow` + `sessionResumption` for long sessions
/// - Instant `BargeInInterrupt` emission when Gemini reports `serverContent.interrupted`
pub async fn spawn_live_session(
    model: String,
    mode: ExecutionMode,
    uia_elements: Vec<UiaElementSummary>,
) -> Result<(mpsc::Sender<LiveClientInput>, mpsc::Receiver<LiveProviderEvent>), String> {
    let key = load_secret(ProviderId::GeminiLive)
        .ok_or_else(|| "Gemini API key not configured".to_string())?;
    let ws_url = format!("{GEMINI_LIVE_WS}?key={key}");

    let (ws_stream, _) = tokio_tungstenite::connect_async(&ws_url)
        .await
        .map_err(|e| format!("Gemini Live WS connect failed: {e}"))?;

    let (mut write, mut read) = ws_stream.split();
    let sys_prompt = build_system_instructions(mode, &uia_elements);

    let setup_msg = json!({
        "setup": {
            "model": format!("models/{model}"),
            "generationConfig": {
                "responseModalities": ["AUDIO"],
                "speechConfig": {
                    "voiceConfig": {
                        "prebuiltVoiceConfig": { "voiceName": "Puck" }
                    }
                }
            },
            "systemInstruction": {
                "parts": [{ "text": sys_prompt }]
            },
            "inputAudioTranscription": {},
            "outputAudioTranscription": {},
            "realtimeInputConfig": {
                "automaticActivityDetection": { "silenceDurationMs": 260 }
            },
            "contextWindowCompression": {
                "slidingWindow": {}
            },
            "sessionResumption": {},
            "tools": [{
                "functionDeclarations": [{
                    "name": "desktop",
                    "description": "Control or annotate the Windows desktop with 1..8 validated steps.",
                    "behavior": "NON_BLOCKING",
                    "parametersJsonSchema": desktop_tool_parameters_schema()
                }]
            }]
        }
    });

    write
        .send(Message::Text(setup_msg.to_string().into()))
        .await
        .map_err(|e| format!("Gemini Live setup send failed: {e}"))?;

    let (in_tx, mut in_rx) = mpsc::channel::<LiveClientInput>(64);
    let (out_tx, out_rx) = mpsc::channel::<LiveProviderEvent>(64);

    // Outbound task
    tokio::spawn(async move {
        while let Some(msg) = in_rx.recv().await {
            let payload: Option<Value> = match msg {
                LiveClientInput::AudioPcm {
                    pcm_base64,
                    sample_rate,
                } => Some(json!({
                    "realtimeInput": {
                        "audio": {
                            "mimeType": format!("audio/pcm;rate={sample_rate}"),
                            "data": pcm_base64
                        }
                    }
                })),
                LiveClientInput::ScreenFrame { jpeg_base64 } => Some(json!({
                    "realtimeInput": {
                        "video": {
                            "mimeType": "image/jpeg",
                            "data": jpeg_base64
                        }
                    }
                })),
                LiveClientInput::TextPrompt(text) => Some(json!({
                    "clientContent": {
                        "turns": [{ "role": "user", "parts": [{ "text": text }] }],
                        "turnComplete": true
                    }
                })),
                LiveClientInput::ToolResult {
                    call_id,
                    result_text,
                } => Some(json!({
                    "toolResponse": {
                        "functionResponses": [{
                            "id": call_id.unwrap_or_else(|| "desktop".into()),
                            "name": "desktop",
                            "response": { "result": result_text }
                        }]
                    }
                })),
                LiveClientInput::Interrupt => None,
                LiveClientInput::Close => {
                    let _ = write.close().await;
                    break;
                }
            };

            if let Some(p) = payload {
                if write.send(Message::Text(p.to_string().into())).await.is_err() {
                    break;
                }
            }
        }
    });

    // Inbound task
    tokio::spawn(async move {
        while let Some(frame) = read.next().await {
            let text = match frame {
                Ok(Message::Text(t)) => t.to_string(),
                Ok(Message::Binary(b)) => String::from_utf8_lossy(&b).to_string(),
                Ok(Message::Close(_)) => break,
                Err(e) => {
                    let _ = out_tx.send(LiveProviderEvent::Error(e.to_string())).await;
                    break;
                }
                _ => continue,
            };

            let Ok(val) = serde_json::from_str::<Value>(&text) else {
                continue;
            };

            if let Some(sc) = val.get("serverContent") {
                if sc.get("interrupted").and_then(|v| v.as_bool()).unwrap_or(false) {
                    let _ = out_tx.send(LiveProviderEvent::BargeInInterrupt).await;
                }
                if let Some(transcript) = sc
                    .pointer("/inputTranscription/text")
                    .and_then(|v| v.as_str())
                {
                    let _ = out_tx
                        .send(LiveProviderEvent::Transcript(transcript.to_string()))
                        .await;
                }
                if let Some(out_text) = sc
                    .pointer("/outputTranscription/text")
                    .and_then(|v| v.as_str())
                {
                    let _ = out_tx
                        .send(LiveProviderEvent::TextAnswer(out_text.to_string()))
                        .await;
                }
                if let Some(parts) = sc.pointer("/modelTurn/parts").and_then(|v| v.as_array()) {
                    for part in parts {
                        if let Some(t) = part.get("text").and_then(|v| v.as_str()) {
                            let _ = out_tx
                                .send(LiveProviderEvent::TextAnswer(t.to_string()))
                                .await;
                        }
                        if let Some(inline) = part.get("inlineData") {
                            let mime = inline
                                .get("mimeType")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            if mime.starts_with("audio/pcm") {
                                if let Some(data) = inline.get("data").and_then(|v| v.as_str()) {
                                    let _ = out_tx
                                        .send(LiveProviderEvent::VoicePcm {
                                            pcm_base64: data.to_string(),
                                            sample_rate: 24_000,
                                        })
                                        .await;
                                }
                            }
                        }
                    }
                }
            }

            if let Some(calls) = val.pointer("/toolCall/functionCalls").and_then(|v| v.as_array()) {
                for call in calls {
                    let call_id = call.get("id").and_then(|v| v.as_str()).map(String::from);
                    if let Some(args) = call.get("args") {
                        if let Ok(batch) = parse_action_batch_value(args) {
                            let _ = out_tx
                                .send(LiveProviderEvent::ToolBatch { call_id, batch })
                                .await;
                        }
                    }
                }
            }
        }
        let _ = out_tx.send(LiveProviderEvent::Closed).await;
    });

    Ok((in_tx, out_rx))
}

/// Single-turn REST vision + tool call fallback when user submits a typed command without an open live WS.
pub async fn run_turn(
    model: &str,
    prompt: &str,
    jpeg_base64: &str,
    mode: ExecutionMode,
    uia_elements: &[UiaElementSummary],
) -> Result<(Option<crate::brain::commands::ActionBatch>, Option<String>), String> {
    let key = load_secret(ProviderId::GeminiLive)
        .ok_or_else(|| "Gemini API key not configured".to_string())?;
    let client = http_client_no_redirects()?;
    // Live models only run on BidiGenerateContent WSS; route unary typed REST turns to gemini-4-neon
    let rest_model = if model.contains("live") || model.contains("native-audio") {
        "gemini-4-neon"
    } else {
        model
    };
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{rest_model}:generateContent?key={key}"
    );

    let body = json!({
        "systemInstruction": {
            "parts": [{ "text": build_system_instructions(mode, uia_elements) }]
        },
        "contents": [{
            "role": "user",
            "parts": [
                { "text": prompt },
                { "inlineData": { "mimeType": "image/jpeg", "data": jpeg_base64 } }
            ]
        }],
        "tools": [{
            "functionDeclarations": [{
                "name": "desktop",
                "description": "Control or annotate the Windows desktop.",
                "parameters": desktop_tool_parameters_schema()
            }]
        }]
    });

    let resp = client
        .post(url)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Gemini request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Gemini HTTP {}", resp.status().as_u16()));
    }

    let val: Value = resp
        .json()
        .await
        .map_err(|e| format!("Gemini JSON parse: {e}"))?;

    let mut batch = None;
    let mut answer = None;

    if let Some(parts) = val
        .pointer("/candidates/0/content/parts")
        .and_then(|v| v.as_array())
    {
        for p in parts {
            if let Some(fc) = p.get("functionCall") {
                if let Some(args) = fc.get("args") {
                    if let Ok(b) = parse_action_batch_value(args) {
                        batch = Some(b);
                    }
                }
            }
            if let Some(t) = p.get("text").and_then(|v| v.as_str()) {
                answer = Some(t.to_string());
            }
        }
    }

    Ok((batch, answer))
}
