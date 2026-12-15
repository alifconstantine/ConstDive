use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotchStyle {
    FlushTop,
    FloatingPill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotchAnchor {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionMode {
    DryRun,
    Background,
    Drive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderId {
    GeminiLive,
    OpenaiRealtime,
    Openrouter,
    ChatgptCodex,
}

impl ProviderId {
    pub const ALL: [ProviderId; 4] = [
        ProviderId::GeminiLive,
        ProviderId::OpenaiRealtime,
        ProviderId::Openrouter,
        ProviderId::ChatgptCodex,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            ProviderId::GeminiLive => "gemini_live",
            ProviderId::OpenaiRealtime => "openai_realtime",
            ProviderId::Openrouter => "openrouter",
            ProviderId::ChatgptCodex => "chatgpt_codex",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            ProviderId::GeminiLive => "Gemini Live API",
            ProviderId::OpenaiRealtime => "OpenAI Realtime API",
            ProviderId::Openrouter => "OpenRouter",
            ProviderId::ChatgptCodex => "ChatGPT Codex OAuth",
        }
    }

    pub fn default_model(&self) -> &'static str {
        match self {
            ProviderId::GeminiLive => "gemini-2.5-flash-native-audio-preview-09-2025",
            ProviderId::OpenaiRealtime => "gpt-4o-realtime-preview",
            ProviderId::Openrouter => "google/gemini-2.5-flash",
            ProviderId::ChatgptCodex => "gpt-5-codex",
        }
    }

    pub fn auth_kind(&self) -> &'static str {
        match self {
            ProviderId::ChatgptCodex => "oauth_codex",
            _ => "api_key",
        }
    }

    pub fn key_prefix_hint(&self) -> &'static str {
        match self {
            ProviderId::GeminiLive => "AIza",
            ProviderId::OpenaiRealtime => "sk-",
            ProviderId::Openrouter => "sk-or-",
            ProviderId::ChatgptCodex => "OAuth",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            ProviderId::GeminiLive => {
                "Google BidiGenerateContent real-time voice + continuous screen streaming with session resumption."
            }
            ProviderId::OpenaiRealtime => {
                "OpenAI Realtime WebSocket (24 kHz PCM) with speculative screen prefetch & early tool dispatch."
            }
            ProviderId::Openrouter => {
                "Multi-model vision + desktop tool calling through OpenRouter."
            }
            ProviderId::ChatgptCodex => {
                "Use your ChatGPT Plus/Pro subscription via local codex app-server --stdio (no API billing)."
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotchViewState {
    Docked,
    Listening,
    Command,
    Working,
    Confirm,
    Drawer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PointerTolerance {
    Sensitive,
    Standard,
    Controller,
}

impl PointerTolerance {
    pub fn action_px(&self) -> f64 {
        match self {
            PointerTolerance::Sensitive => 5.0,
            PointerTolerance::Standard => 10.0,
            PointerTolerance::Controller => 16.0,
        }
    }

    pub fn idle_px(&self) -> f64 {
        match self {
            PointerTolerance::Sensitive => 6.0,
            PointerTolerance::Standard => 10.0,
            PointerTolerance::Controller => 20.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OverlayAnnotation {
    Label {
        id: String,
        x: f64,
        y: f64,
        text: String,
        #[serde(rename = "ttlMs")]
        ttl_ms: u64,
        #[serde(rename = "createdAt")]
        created_at: u64,
    },
    Box {
        id: String,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        text: Option<String>,
        #[serde(rename = "ttlMs")]
        ttl_ms: u64,
        #[serde(rename = "createdAt")]
        created_at: u64,
    },
    Line {
        id: String,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        text: Option<String>,
        #[serde(rename = "ttlMs")]
        ttl_ms: u64,
        #[serde(rename = "createdAt")]
        created_at: u64,
    },
    Circle {
        id: String,
        x: f64,
        y: f64,
        r: f64,
        text: Option<String>,
        #[serde(rename = "ttlMs")]
        ttl_ms: u64,
        #[serde(rename = "createdAt")]
        created_at: u64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanionCursorState {
    pub visible: bool,
    pub x: f64,
    pub y: f64,
    pub clicking: bool,
    pub label: Option<String>,
    pub mode: ExecutionMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmRequest {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub reason: String,
    pub destructive: bool,
    pub timeout_sec: u64,
    pub action_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionHistoryItem {
    pub id: String,
    pub summary: String,
    pub mode: ExecutionMode,
    pub status: String,
    pub elapsed_ms: u64,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SixClockMetrics {
    pub observation_ms: u64,
    pub transport_ms: u64,
    pub inference_ms: u64,
    pub dispatch_ms: u64,
    pub app_response_ms: u64,
    pub feedback_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderStatus {
    pub id: ProviderId,
    pub label: String,
    pub configured: bool,
    pub model: String,
    pub default_model: String,
    pub auth_kind: String,
    pub key_prefix_hint: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConstDiveSettings {
    pub notch_style: NotchStyle,
    pub notch_anchor: NotchAnchor,
    pub auto_hide_notch: bool,
    pub execution_mode: ExecutionMode,
    pub active_provider: ProviderId,
    pub models: HashMap<ProviderId, String>,
    pub pointer_tolerance: PointerTolerance,
    pub companion_cursor: bool,
    pub barge_in_enabled: bool,
    pub gamepad_filter: bool,
    pub target_app_lock_title: Option<String>,
}

impl Default for ConstDiveSettings {
    fn default() -> Self {
        let mut models = HashMap::new();
        for p in ProviderId::ALL {
            models.insert(p, p.default_model().to_string());
        }
        Self {
            notch_style: NotchStyle::FlushTop,
            notch_anchor: NotchAnchor::Center,
            auto_hide_notch: false,
            execution_mode: ExecutionMode::Background,
            active_provider: ProviderId::GeminiLive,
            models,
            pointer_tolerance: PointerTolerance::Standard,
            companion_cursor: true,
            barge_in_enabled: true,
            gamepad_filter: true,
            target_app_lock_title: None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    pub notch_style: Option<NotchStyle>,
    pub notch_anchor: Option<NotchAnchor>,
    pub auto_hide_notch: Option<bool>,
    pub execution_mode: Option<ExecutionMode>,
    pub active_provider: Option<ProviderId>,
    pub models: Option<HashMap<ProviderId, String>>,
    pub pointer_tolerance: Option<PointerTolerance>,
    pub companion_cursor: Option<bool>,
    pub barge_in_enabled: Option<bool>,
    pub gamepad_filter: Option<bool>,
    pub target_app_lock_title: Option<Option<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSnapshot {
    pub view_state: NotchViewState,
    pub epoch: u64,
    pub voice_active: bool,
    pub live_connected: bool,
    pub mic_level: f32,
    pub partial_transcript: String,
    pub status_text: String,
    pub last_answer: Option<String>,
    pub active_step: Option<String>,
    pub step_elapsed_ms: u64,
    pub pending_confirm: Option<ConfirmRequest>,
    pub history: Vec<ActionHistoryItem>,
    pub metrics: SixClockMetrics,
    pub settings: ConstDiveSettings,
    pub providers: Vec<ProviderStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowInspectResult {
    pub title: String,
    pub element_count: usize,
    pub preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionTestResult {
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiaElementSummary {
    pub index: usize,
    pub name: String,
    pub automation_id: String,
    pub control_type: String,
    pub bounds_norm: [f64; 4], // [x, y, w, h] in 0..1000
    pub is_enabled: bool,
    pub is_password: bool,
}

pub fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
