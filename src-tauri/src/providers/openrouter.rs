use crate::brain::commands::ActionBatch;
use crate::providers::credentials::load_secret;
use crate::providers::{
    build_system_instructions, desktop_tool_parameters_schema, http_client_no_redirects,
    parse_action_batch_value,
};
use crate::types::{ConnectionTestResult, ExecutionMode, ProviderId, UiaElementSummary};
use serde_json::{Value, json};

pub async fn test_connection() -> ConnectionTestResult {
    let Some(key) = load_secret(ProviderId::Openrouter) else {
        return ConnectionTestResult {
            ok: false,
            message: "No OpenRouter API key saved in Windows Credential Manager.".into(),
        };
    };
    let client = match http_client_no_redirects() {
        Ok(c) => c,
        Err(e) => return ConnectionTestResult { ok: false, message: e },
    };

    match client
        .get("https://openrouter.ai/api/v1/auth/key")
        .bearer_auth(&key)
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => ConnectionTestResult {
            ok: true,
            message: "OpenRouter API key verified and ready.".into(),
        },
        Ok(resp) => ConnectionTestResult {
            ok: false,
            message: format!("OpenRouter returned HTTP {}", resp.status().as_u16()),
        },
        Err(e) => ConnectionTestResult {
            ok: false,
            message: format!("Network error reaching OpenRouter: {e}"),
        },
    }
}

/// Executes a vision + `desktop` tool turn against OpenRouter `/api/v1/chat/completions`.
pub async fn run_turn(
    model: &str,
    prompt: &str,
    jpeg_base64: &str,
    mode: ExecutionMode,
    uia_elements: &[UiaElementSummary],
) -> Result<(Option<ActionBatch>, Option<String>), String> {
    let key = load_secret(ProviderId::Openrouter)
        .ok_or_else(|| "OpenRouter API key not configured".to_string())?;
    let client = http_client_no_redirects()?;

    let mut body = json!({
        "model": model,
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
                "description": "Control or annotate the Windows desktop with 1..8 validated steps.",
                "parameters": desktop_tool_parameters_schema()
            }
        }]
    });
    if model == "google/gemini-4-neon" || model == "google/gemini-3.5-flash" {
        body["reasoning"] = json!({ "effort": "low" });
    }

    let resp = client
        .post("https://openrouter.ai/api/v1/chat/completions")
        .bearer_auth(&key)
        .header("HTTP-Referer", "https://github.com/alifconstantine/ConstDive")
        .header("X-Title", "ConstDive")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("OpenRouter request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("OpenRouter HTTP {}", resp.status().as_u16()));
    }

    let val: Value = resp
        .json()
        .await
        .map_err(|e| format!("OpenRouter JSON parse: {e}"))?;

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
