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
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

pub async fn test_connection(model: &str) -> ConnectionTestResult {
    let Some(key) = load_secret(ProviderId::OpenaiRealtime) else {
        return ConnectionTestResult {
            ok: false,
            message: "No OpenAI API key saved in Windows Credential Manager.".into(),
        };
    };
    let client = match http_client_no_redirects() {
        Ok(c) => c,
        Err(e) => return ConnectionTestResult { ok: false, message: e },
    };

    // Verify the API key against /v1/models so realtime-only aliases don't cause false 404s.
    match client
        .get("https://api.openai.com/v1/models")
        .bearer_auth(&key)
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => ConnectionTestResult {
            ok: true,
            message: format!("OpenAI API key verified. Active Realtime model: {model}."),
        },
        Ok(resp) => ConnectionTestResult {
            ok: false,
            message: format!(
                "OpenAI API rejected key (HTTP {}). Check your OpenAI API key.",
                resp.status().as_u16()
            ),
        },
        Err(e) => ConnectionTestResult {
            ok: false,
            message: format!("Network error reaching OpenAI API: {e}"),
        },
    }
}

/// Spawns an OpenAI Realtime WebSocket session (`wss://api.openai.com/v1/realtime`):
/// - 24 kHz PCM16 audio + `server_vad`
/// - Early tool execution on `response.output_item.done` (adapted from Opensky `realtime.js`)
/// - Instant barge-in interruption on `input_audio_buffer.speech_started`
pub async fn spawn_live_session(
    model: String,
    mode: ExecutionMode,
    uia_elements: Vec<UiaElementSummary>,
) -> Result<(mpsc::Sender<LiveClientInput>, mpsc::Receiver<LiveProviderEvent>), String> {
    let key = load_secret(ProviderId::OpenaiRealtime)
        .ok_or_else(|| "OpenAI API key not configured".to_string())?;
    let ws_url = format!("wss://api.openai.com/v1/realtime?model={model}");

    let mut req = ws_url
        .into_client_request()
        .map_err(|e| format!("Realtime request build: {e}"))?;
    req.headers_mut().insert(
        "Authorization",
        format!("Bearer {key}")
            .parse()
            .map_err(|_| "Invalid OpenAI key header")?,
    );
    req.headers_mut().insert(
        "OpenAI-Beta",
        "realtime=v1".parse().map_err(|_| "Invalid beta header")?,
    );

    let (ws_stream, _) = tokio_tungstenite::connect_async(req)
        .await
        .map_err(|e| format!("OpenAI Realtime WS connect failed: {e}"))?;

    let (mut write, mut read) = ws_stream.split();
    let sys_prompt = build_system_instructions(mode, &uia_elements);

    let mut session_obj = json!({
        "type": "realtime",
        "instructions": sys_prompt,
        "voice": "marin",
        "input_audio_format": "pcm16",
        "output_audio_format": "pcm16",
        "turn_detection": {
            "type": "server_vad",
            "silence_duration_ms": 270,
            "prefix_padding_ms": 300,
            "interrupt_response": true
        },
        "tools": [{
            "type": "function",
            "name": "desktop",
            "description": "Control or annotate the Windows desktop with 1..8 validated steps.",
            "parameters": desktop_tool_parameters_schema()
        }]
    });
    if model == "gpt-realtime-2.1" || model == "gpt-realtime-2.1-mini" {
        session_obj["reasoning"] = json!({ "effort": "low" });
    }
    let session_update = json!({
        "type": "session.update",
        "session": session_obj
    });

    write
        .send(Message::Text(session_update.to_string().into()))
        .await
        .map_err(|e| format!("OpenAI Realtime session.update failed: {e}"))?;

    let (in_tx, mut in_rx) = mpsc::channel::<LiveClientInput>(64);
    let (out_tx, out_rx) = mpsc::channel::<LiveProviderEvent>(64);

    tokio::spawn(async move {
        while let Some(msg) = in_rx.recv().await {
            let payload: Option<Value> = match msg {
                LiveClientInput::AudioPcm { pcm_base64, .. } => Some(json!({
                    "type": "input_audio_buffer.append",
                    "audio": pcm_base64
                })),
                LiveClientInput::ScreenFrame { jpeg_base64 } => Some(json!({
                    "type": "conversation.item.create",
                    "item": {
                        "type": "message",
                        "role": "user",
                        "content": [{
                            "type": "input_image",
                            "image_url": format!("data:image/jpeg;base64,{jpeg_base64}")
                        }]
                    }
                })),
                LiveClientInput::TextPrompt(text) => {
                    let item = json!({
                        "type": "conversation.item.create",
                        "item": {
                            "type": "message",
                            "role": "user",
                            "content": [{ "type": "input_text", "text": text }]
                        }
                    });
                    if write.send(Message::Text(item.to_string().into())).await.is_err() {
                        break;
                    }
                    Some(json!({ "type": "response.create" }))
                }
                LiveClientInput::ToolResult {
                    call_id,
                    result_text,
                } => {
                    let item = json!({
                        "type": "conversation.item.create",
                        "item": {
                            "type": "function_call_output",
                            "call_id": call_id.unwrap_or_else(|| "desktop".into()),
                            "output": result_text
                        }
                    });
                    if write.send(Message::Text(item.to_string().into())).await.is_err() {
                        break;
                    }
                    Some(json!({ "type": "response.create" }))
                }
                LiveClientInput::Interrupt => Some(json!({ "type": "response.cancel" })),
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

    tokio::spawn(async move {
        while let Some(frame) = read.next().await {
            let text = match frame {
                Ok(Message::Text(t)) => t.to_string(),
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
            let ev_type = val.get("type").and_then(|v| v.as_str()).unwrap_or("");

            match ev_type {
                "input_audio_buffer.speech_started" => {
                    let _ = out_tx.send(LiveProviderEvent::BargeInInterrupt).await;
                }
                "conversation.item.input_audio_transcription.completed" => {
                    if let Some(t) = val.get("transcript").and_then(|v| v.as_str()) {
                        let _ = out_tx.send(LiveProviderEvent::Transcript(t.to_string())).await;
                    }
                }
                "response.audio.delta" => {
                    if let Some(delta) = val.get("delta").and_then(|v| v.as_str()) {
                        let _ = out_tx
                            .send(LiveProviderEvent::VoicePcm {
                                pcm_base64: delta.to_string(),
                                sample_rate: 24_000,
                            })
                            .await;
                    }
                }
                "response.audio_transcript.done" | "response.text.done" => {
                    if let Some(t) = val
                        .get("transcript")
                        .or_else(|| val.get("text"))
                        .and_then(|v| v.as_str())
                    {
                        let _ = out_tx.send(LiveProviderEvent::TextAnswer(t.to_string())).await;
                    }
                }
                "response.output_item.done" => {
                    if let Some(item) = val.get("item") {
                        if item.get("type").and_then(|v| v.as_str()) == Some("function_call")
                            && item.get("name").and_then(|v| v.as_str()) == Some("desktop")
                        {
                            let call_id =
                                item.get("call_id").and_then(|v| v.as_str()).map(String::from);
                            if let Some(arg_str) = item.get("arguments").and_then(|v| v.as_str()) {
                                if let Ok(arg_val) = serde_json::from_str::<Value>(arg_str) {
                                    if let Ok(batch) = parse_action_batch_value(&arg_val) {
                                        let _ = out_tx
                                            .send(LiveProviderEvent::ToolBatch { call_id, batch })
                                            .await;
                                    }
                                }
                            }
                        }
                    }
                }
                "error" => {
                    let msg = val
                        .pointer("/error/message")
                        .and_then(|v| v.as_str())
                        .unwrap_or("OpenAI Realtime error");
                    let _ = out_tx.send(LiveProviderEvent::Error(msg.to_string())).await;
                }
                _ => {}
            }
        }
        let _ = out_tx.send(LiveProviderEvent::Closed).await;
    });

    Ok((in_tx, out_rx))
}

/// Single-turn REST vision + tool call fallback for typed commands.
pub async fn run_turn(
    model: &str,
    prompt: &str,
    jpeg_base64: &str,
    mode: ExecutionMode,
    uia_elements: &[UiaElementSummary],
) -> Result<(Option<crate::brain::commands::ActionBatch>, Option<String>), String> {
    let key = load_secret(ProviderId::OpenaiRealtime)
        .ok_or_else(|| "OpenAI API key not configured".to_string())?;
    let client = http_client_no_redirects()?;
    let chat_model = if model.contains("realtime") {
        "gpt-5.6-terra"
    } else {
        model
    };

    let body = json!({
        "model": chat_model,
        "messages": [
            { "role": "system", "content": build_system_instructions(mode, uia_elements) },
            {
                "role": "user",
                "content": [
                    { "type": "text", "text": prompt },
                    {
                        "type": "image_url",
                        "image_url": { "url": format!("data:image/jpeg;base64,{jpeg_base64}") }
                    }
                ]
            }
        ],
        "tools": [{
            "type": "function",
            "function": {
                "name": "desktop",
                "description": "Control or annotate the Windows desktop.",
                "parameters": desktop_tool_parameters_schema()
            }
        }]
    });

    let resp = client
        .post("https://api.openai.com/v1/chat/completions")
        .bearer_auth(&key)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("OpenAI request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("OpenAI HTTP {}", resp.status().as_u16()));
    }

    let val: Value = resp
        .json()
        .await
        .map_err(|e| format!("OpenAI JSON parse: {e}"))?;

    let mut batch = None;
    let answer = val
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .map(String::from);

    if let Some(arg_str) = val
        .pointer("/choices/0/message/tool_calls/0/function/arguments")
        .and_then(|v| v.as_str())
    {
        if let Ok(arg_val) = serde_json::from_str::<Value>(arg_str) {
            if let Ok(b) = parse_action_batch_value(&arg_val) {
                batch = Some(b);
            }
        }
    }

    Ok((batch, answer))
}
