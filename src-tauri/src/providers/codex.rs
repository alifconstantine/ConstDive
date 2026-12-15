use crate::brain::commands::ActionBatch;
use crate::providers::{build_system_instructions, parse_action_batch_value};
use crate::types::{ConnectionTestResult, ExecutionMode, UiaElementSummary};
use serde_json::{Value, json};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

/// ChatGPT Codex OAuth adapter (adapted from Opensky `app/codex.js`):
/// - Spawns local `codex app-server --stdio` JSON-RPC
/// - Strips OPENAI_API_KEY / OPENROUTER_API_KEY so it strictly uses ChatGPT subscription OAuth
/// - Runs ephemeral threads in `sandbox: "read-only"` with shell/web_search disabled
fn resolve_codex_binary() -> String {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        for rel in [
            r".local\bin\codex.exe",
            r".codex\packages\standalone\current\bin\codex.exe",
        ] {
            let p = std::path::Path::new(&profile).join(rel);
            if p.exists() {
                return p.to_string_lossy().to_string();
            }
        }
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        let p = std::path::Path::new(&appdata).join(r"npm\codex.cmd");
        if p.exists() {
            return p.to_string_lossy().to_string();
        }
        let exe = std::path::Path::new(&appdata).join(r"npm\codex.exe");
        if exe.exists() {
            return exe.to_string_lossy().to_string();
        }
    }
    "codex".to_string()
}

pub fn is_codex_cli_available() -> bool {
    let bin = resolve_codex_binary();
    std::process::Command::new(bin)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn spawn_codex_server() -> Result<tokio::process::Child, String> {
    let bin = resolve_codex_binary();
    let mut cmd = Command::new(bin);
    cmd.args([
        "app-server",
        "--stdio",
        "-c",
        "model_provider=\"openai\"",
        "-c",
        "web_search=\"disabled\"",
        "-c",
        "features.shell_tool=false",
        "-c",
        "features.apps=false",
    ])
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    // Strip all API keys so Codex strictly uses ChatGPT OAuth subscription, never API billing
    .env_remove("OPENAI_API_KEY")
    .env_remove("CODEX_API_KEY")
    .env_remove("OPENROUTER_API_KEY")
    .env_remove("GEMINI_API_KEY");

    cmd.spawn()
        .map_err(|e| format!("Could not launch `codex app-server --stdio` (install Codex CLI first): {e}"))
}

pub async fn start_oauth_login() -> ConnectionTestResult {
    if !is_codex_cli_available() {
        return ConnectionTestResult {
            ok: false,
            message: "Codex CLI not found in PATH. Install `@openai/codex` and retry.".into(),
        };
    }

    let mut child = match spawn_codex_server() {
        Ok(c) => c,
        Err(e) => return ConnectionTestResult { ok: false, message: e },
    };

    let Some(mut stdin) = child.stdin.take() else {
        return ConnectionTestResult {
            ok: false,
            message: "Failed to open Codex stdio pipe".into(),
        };
    };
    let Some(stdout) = child.stdout.take() else {
        return ConnectionTestResult {
            ok: false,
            message: "Failed to read Codex stdout".into(),
        };
    };

    let init_req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": { "clientInfo": { "name": "ConstDive", "version": "0.1.0" } }
    });
    let login_req = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "account/login/start",
        "params": { "type": "chatgpt" }
    });

    let _ = stdin
        .write_all(format!("{init_req}\n{login_req}\n").as_bytes())
        .await;
    let _ = stdin.flush().await;

    let mut reader = BufReader::new(stdout).lines();
    let mut message = "ChatGPT Codex OAuth login initiated.".to_string();
    let mut ok = true;

    let timeout = tokio::time::timeout(std::time::Duration::from_secs(6), async {
        while let Ok(Some(line)) = reader.next_line().await {
            if let Ok(val) = serde_json::from_str::<Value>(&line) {
                if val.get("id").and_then(|v| v.as_i64()) == Some(2) {
                    if let Some(err) = val.pointer("/error/message").and_then(|v| v.as_str()) {
                        ok = false;
                        message = err.to_string();
                    } else if let Some(url) = val.pointer("/result/authUrl").and_then(|v| v.as_str()) {
                        if url.starts_with("https://auth.openai.com") {
                            #[cfg(all(windows, not(test)))]
                            {
                                let _ = std::process::Command::new("cmd")
                                    .args(["/C", "start", "", url])
                                    .spawn();
                            }
                            message = "Opened OpenAI ChatGPT sign-in in your browser.".into();
                        }
                    } else {
                        message = "ChatGPT Codex account is signed in and ready.".into();
                    }
                    break;
                }
            }
        }
    })
    .await;

    let _ = child.kill().await;
    if timeout.is_err() {
        return ConnectionTestResult {
            ok: true,
            message: "Codex CLI detected; if not signed in, run `codex login` once.".into(),
        };
    }

    ConnectionTestResult { ok, message }
}

pub async fn run_turn(
    model: &str,
    prompt: &str,
    jpeg_base64: &str,
    mode: ExecutionMode,
    uia_elements: &[UiaElementSummary],
) -> Result<(Option<ActionBatch>, Option<String>), String> {
    if !is_codex_cli_available() {
        return Err("Codex CLI is not installed. Install `@openai/codex` and sign in via ChatGPT OAuth.".into());
    }

    let mut child = spawn_codex_server()?;
    let mut stdin = child.stdin.take().ok_or("Codex stdin unavailable")?;
    let stdout = child.stdout.take().ok_or("Codex stdout unavailable")?;

    let sys_prompt = build_system_instructions(mode, uia_elements);
    let init = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": { "clientInfo": { "name": "ConstDive", "version": "0.1.0" } }
    });
    let thread_start = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "thread/start",
        "params": {
            "model": model,
            "ephemeral": true,
            "sandbox": "read-only",
            "instructions": format!("{sys_prompt}\nRespond with ONLY a JSON object matching {{\"steps\":[...]}} or a brief answer.")
        }
    });

    stdin
        .write_all(format!("{init}\n{thread_start}\n").as_bytes())
        .await
        .map_err(|e| format!("Codex write: {e}"))?;
    stdin.flush().await.ok();

    let mut reader = BufReader::new(stdout).lines();
    let mut thread_id: Option<String> = None;

    let _ = tokio::time::timeout(std::time::Duration::from_secs(8), async {
        while let Ok(Some(line)) = reader.next_line().await {
            if let Ok(val) = serde_json::from_str::<Value>(&line) {
                if val.get("id").and_then(|v| v.as_i64()) == Some(2) {
                    thread_id = val
                        .pointer("/result/thread/id")
                        .or_else(|| val.pointer("/result/id"))
                        .and_then(|v| v.as_str())
                        .map(String::from);
                    break;
                }
            }
        }
    })
    .await;

    let Some(tid) = thread_id else {
        let _ = child.kill().await;
        return Err("Codex app-server did not return a thread ID (sign in with ChatGPT Codex OAuth first)".into());
    };

    let turn_req = json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "turn/start",
        "params": {
            "threadId": tid,
            "input": [
                { "type": "text", "text": prompt },
                { "type": "image_url", "image_url": format!("data:image/jpeg;base64,{jpeg_base64}") }
            ]
        }
    });
    stdin
        .write_all(format!("{turn_req}\n").as_bytes())
        .await
        .map_err(|e| format!("Codex turn write: {e}"))?;
    stdin.flush().await.ok();

    let mut collected_text = String::new();
    let _ = tokio::time::timeout(std::time::Duration::from_secs(25), async {
        while let Ok(Some(line)) = reader.next_line().await {
            if let Ok(val) = serde_json::from_str::<Value>(&line) {
                if let Some(delta) = val.pointer("/params/delta").and_then(|v| v.as_str()) {
                    collected_text.push_str(delta);
                }
                if val.get("method").and_then(|v| v.as_str()) == Some("turn/completed") {
                    break;
                }
            }
        }
    })
    .await;

    let _ = child.kill().await;

    let trimmed = collected_text.trim();
    if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
        if let Ok(batch) = parse_action_batch_value(&val) {
            return Ok((Some(batch), None));
        }
    }

    Ok((
        None,
        if trimmed.is_empty() {
            Some("Codex turn finished with no output.".into())
        } else {
            Some(trimmed.to_string())
        },
    ))
}
