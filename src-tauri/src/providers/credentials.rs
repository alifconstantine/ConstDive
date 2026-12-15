use crate::types::ProviderId;

#[cfg(all(windows, not(test)))]
fn cred_target(provider: ProviderId) -> String {
    format!("ConstDive/{}", provider.as_str())
}

fn env_var_name(provider: ProviderId) -> Option<&'static str> {
    match provider {
        ProviderId::GeminiLive => Some("GEMINI_API_KEY"),
        ProviderId::OpenaiRealtime => Some("OPENAI_API_KEY"),
        ProviderId::Openrouter => Some("OPENROUTER_API_KEY"),
        ProviderId::ChatgptCodex => None,
    }
}

pub fn normalize_secret(raw: &str) -> String {
    raw.trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim()
        .to_string()
}

/// Validates key prefixes so users cannot accidentally paste the wrong provider's key.
pub fn validate_key_prefix(provider: ProviderId, secret: &str) -> Result<String, String> {
    let key = normalize_secret(secret);
    if key.is_empty() {
        return Err("API key cannot be empty. Paste your key first.".into());
    }
    if key.chars().any(|c| c.is_whitespace()) {
        return Err("API key must not contain spaces or line breaks.".into());
    }
    match provider {
        ProviderId::GeminiLive => {
            if key.starts_with("sk-") {
                return Err(
                    "That looks like an OpenAI/OpenRouter key ('sk-'). Enter a Google Gemini key."
                        .into(),
                );
            }
            if !(key.starts_with("AIza") || key.starts_with("AQ.")) {
                return Err(
                    "Gemini API keys usually start with 'AIza' (Google AI Studio) or 'AQ.'.".into(),
                );
            }
        }
        ProviderId::OpenaiRealtime => {
            if key.starts_with("sk-or-") {
                return Err("That is an OpenRouter key ('sk-or-'). Switch to OpenRouter tab.".into());
            }
            if key.starts_with("AIza") || key.starts_with("AQ.") {
                return Err("That is a Gemini key. Switch to Gemini Live tab.".into());
            }
            if !key.starts_with("sk-") {
                return Err("OpenAI API keys start with 'sk-'.".into());
            }
        }
        ProviderId::Openrouter => {
            if key.starts_with("AIza") || key.starts_with("AQ.") {
                return Err("That is a Gemini key. Switch to Gemini Live tab.".into());
            }
            if !key.starts_with("sk-or-") {
                return Err("OpenRouter API keys start with 'sk-or-'.".into());
            }
        }
        ProviderId::ChatgptCodex => {}
    }
    Ok(key)
}

/// Stores a provider API key securely in Windows Credential Manager (never plain-text on disk).
pub fn save_secret(provider: ProviderId, secret: &str) -> Result<(), String> {
    let key = validate_key_prefix(provider, secret)?;
    #[cfg(all(windows, not(test)))]
    {
        use windows_sys::Win32::Foundation::GetLastError;
        use windows_sys::Win32::Security::Credentials::{
            CRED_PERSIST_ENTERPRISE, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW,
            CredWriteW,
        };
        let target_w: Vec<u16> = cred_target(provider)
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let user_w: Vec<u16> = "constdive".encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = key.as_bytes();

        let mut cred = CREDENTIALW {
            Flags: 0,
            Type: CRED_TYPE_GENERIC,
            TargetName: target_w.as_ptr() as *mut u16,
            Comment: std::ptr::null_mut(),
            LastWritten: unsafe { std::mem::zeroed() },
            CredentialBlobSize: bytes.len() as u32,
            CredentialBlob: bytes.as_ptr() as *mut u8,
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: std::ptr::null_mut(),
            TargetAlias: std::ptr::null_mut(),
            UserName: user_w.as_ptr() as *mut u16,
        };
        let mut ok = unsafe { CredWriteW(&cred, 0) };
        if ok == 0 {
            // Fallback to Enterprise persist scope if LocalMachine is restricted by policy
            cred.Persist = CRED_PERSIST_ENTERPRISE;
            ok = unsafe { CredWriteW(&cred, 0) };
        }
        if ok == 0 {
            let err_code = unsafe { GetLastError() };
            return Err(format!(
                "Windows Credential Manager rejected CredWriteW (Win32 error {err_code})."
            ));
        }
        // Verify read-back immediately so UI never shows false success
        if load_secret(provider).as_deref() != Some(key.as_str()) {
            return Err("Credential write succeeded but read-back verification failed.".into());
        }
        Ok(())
    }
    #[cfg(any(not(windows), test))]
    {
        let _ = (provider, key);
        Ok(())
    }
}

/// Reads a provider API key from environment variable (if set) or Windows Credential Manager.
pub fn load_secret(provider: ProviderId) -> Option<String> {
    if let Some(env_name) = env_var_name(provider) {
        if let Ok(val) = std::env::var(env_name) {
            if !val.trim().is_empty() {
                return Some(val.trim().to_string());
            }
        }
    }

    #[cfg(all(windows, not(test)))]
    {
        use windows_sys::Win32::Security::Credentials::{
            CRED_TYPE_GENERIC, CREDENTIALW, CredFree, CredReadW,
        };
        let target_w: Vec<u16> = cred_target(provider)
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut ptr: *mut CREDENTIALW = std::ptr::null_mut();
        let ok = unsafe { CredReadW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) };
        if ok == 0 || ptr.is_null() {
            return None;
        }
        let secret = unsafe {
            let cred = &*ptr;
            if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
                None
            } else {
                let slice =
                    std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize);
                String::from_utf8(slice.to_vec()).ok()
            }
        };
        unsafe { CredFree(ptr as *const _) };
        secret.filter(|s| !s.trim().is_empty())
    }
    #[cfg(any(not(windows), test))]
    {
        let _ = provider;
        None
    }
}

pub fn delete_secret(provider: ProviderId) -> Result<(), String> {
    #[cfg(all(windows, not(test)))]
    {
        use windows_sys::Win32::Security::Credentials::{CRED_TYPE_GENERIC, CredDeleteW};
        let target_w: Vec<u16> = cred_target(provider)
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let _ = CredDeleteW(target_w.as_ptr(), CRED_TYPE_GENERIC, 0);
        }
    }
    #[cfg(any(not(windows), test))]
    {
        let _ = provider;
    }
    Ok(())
}

pub fn is_provider_configured(provider: ProviderId) -> bool {
    match provider {
        ProviderId::ChatgptCodex => crate::providers::codex::is_codex_cli_available(),
        _ => load_secret(provider).is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_key_prefixes_and_strips_quotes() {
        assert_eq!(
            validate_key_prefix(ProviderId::GeminiLive, "  \"AIzaSyTest123\"  ").unwrap(),
            "AIzaSyTest123"
        );
        assert!(validate_key_prefix(ProviderId::GeminiLive, "AQ.VertexKey123").is_ok());
        assert!(validate_key_prefix(ProviderId::GeminiLive, "sk-wrong").is_err());

        assert!(validate_key_prefix(ProviderId::OpenaiRealtime, "sk-proj-123").is_ok());
        assert!(validate_key_prefix(ProviderId::OpenaiRealtime, "sk-or-v1-123").is_err());

        assert!(validate_key_prefix(ProviderId::Openrouter, "sk-or-v1-123").is_ok());
        assert!(validate_key_prefix(ProviderId::Openrouter, "sk-123").is_err());
    }
}
