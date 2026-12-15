use crate::audio::{EnergyVad, VadTransition};
use crate::brain::commands::{ActionBatch, validate_batch};
use crate::brain::local_fast::LocalFastPath;
use crate::brain::resolver::enrich_action_with_uia;
use crate::brain::safety_gate::{SafetyVerdict, assess_action};
use crate::execution::executor::execute_action;
use crate::execution::input_guard::{configure_guard, set_armed_for_drive};
use crate::execution::release_guard::release_all_held;
use crate::perception::capture::capture_primary_screen;
use crate::perception::frame_gate::FrameGate;
use crate::perception::uia::walk_window_elements;
use crate::providers::credentials::is_provider_configured;
use crate::providers::{LiveClientInput, LiveProviderEvent, codex, gemini_live, openai_realtime, openrouter};
use crate::types::{
    ActionHistoryItem, CompanionCursorState, ConfirmRequest, ConstDiveSettings, ExecutionMode,
    NotchAnchor, NotchStyle, NotchViewState, OverlayAnnotation, ProviderId, ProviderStatus,
    SessionSnapshot, SettingsPatch, SixClockMetrics, now_ms,
};
use crate::windows_shell::focus_tracker::FocusTracker;
use base64::Engine as _;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tauri::{AppHandle, Emitter};
use tokio::sync::{mpsc, oneshot};

struct OrchestratorInner {
    view_state: NotchViewState,
    voice_active: bool,
    live_connected: bool,
    mic_level: f32,
    partial_transcript: String,
    status_text: String,
    last_answer: Option<String>,
    active_step: Option<String>,
    step_elapsed_ms: u64,
    pending_confirm: Option<ConfirmRequest>,
    history: Vec<ActionHistoryItem>,
    metrics: SixClockMetrics,
    settings: ConstDiveSettings,
    annotations: Vec<OverlayAnnotation>,
    fast_path: LocalFastPath,
    frame_gate: FrameGate,
    vad: EnergyVad,
    live_tx: Option<mpsc::Sender<LiveClientInput>>,
    confirm_waiters: HashMap<String, oneshot::Sender<bool>>,
}

#[derive(Clone)]
pub struct Orchestrator {
    inner: Arc<Mutex<OrchestratorInner>>,
    epoch: Arc<AtomicU64>,
    pub focus: FocusTracker,
}

fn settings_file_path() -> Option<std::path::PathBuf> {
    #[cfg(not(test))]
    {
        let base = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .map(std::path::PathBuf::from)?;
        Some(base.join("ConstDive").join("settings.json"))
    }
    #[cfg(test)]
    {
        None
    }
}

fn load_persisted_settings() -> ConstDiveSettings {
    let mut defaults = ConstDiveSettings::default();
    let Some(path) = settings_file_path() else {
        return defaults;
    };
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(mut loaded) = serde_json::from_str::<ConstDiveSettings>(&raw) {
            // Ensure every provider has a model entry even after upgrades
            for p in ProviderId::ALL {
                loaded
                    .models
                    .entry(p)
                    .or_insert_with(|| p.default_model().to_string());
            }
            defaults = loaded;
        }
    }
    defaults
}

fn persist_settings(settings: &ConstDiveSettings) {
    let Some(path) = settings_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

impl Orchestrator {
    pub fn new(focus: FocusTracker) -> Self {
        let initial_settings = load_persisted_settings();
        configure_guard(
            initial_settings.pointer_tolerance,
            initial_settings.gamepad_filter,
        );
        Self {
            inner: Arc::new(Mutex::new(OrchestratorInner {
                view_state: NotchViewState::Docked,
                voice_active: false,
                live_connected: false,
                mic_level: 0.0,
                partial_transcript: String::new(),
                status_text: "Ready".into(),
                last_answer: None,
                active_step: None,
                step_elapsed_ms: 0,
                pending_confirm: None,
                history: Vec::new(),
                metrics: SixClockMetrics::default(),
                settings: initial_settings,
                annotations: Vec::new(),
                fast_path: LocalFastPath::new(),
                frame_gate: FrameGate::new(8),
                vad: EnergyVad::new(),
                live_tx: None,
                confirm_waiters: HashMap::new(),
            })),
            epoch: Arc::new(AtomicU64::new(1)),
            focus,
        }
    }

    pub fn current_epoch(&self) -> u64 {
        self.epoch.load(Ordering::SeqCst)
    }

    pub fn bump_epoch(&self) -> u64 {
        self.epoch.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn snapshot(&self) -> SessionSnapshot {
        let g = self.inner.lock();
        let providers = ProviderId::ALL
            .into_iter()
            .map(|id| ProviderStatus {
                id,
                label: id.label().into(),
                configured: is_provider_configured(id),
                model: g
                    .settings
                    .models
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| id.default_model().into()),
                default_model: id.default_model().into(),
                auth_kind: id.auth_kind().into(),
                key_prefix_hint: id.key_prefix_hint().into(),
                description: id.description().into(),
            })
            .collect();

        SessionSnapshot {
            view_state: g.view_state,
            epoch: self.current_epoch(),
            voice_active: g.voice_active,
            live_connected: g.live_connected,
            mic_level: g.mic_level,
            partial_transcript: g.partial_transcript.clone(),
            status_text: g.status_text.clone(),
            last_answer: g.last_answer.clone(),
            active_step: g.active_step.clone(),
            step_elapsed_ms: g.step_elapsed_ms,
            pending_confirm: g.pending_confirm.clone(),
            history: g.history.clone(),
            metrics: g.metrics.clone(),
            settings: g.settings.clone(),
            providers,
        }
    }

    pub fn settings(&self) -> ConstDiveSettings {
        self.inner.lock().settings.clone()
    }

    pub fn emit_snapshot(&self, app: &AppHandle) {
        let snap = self.snapshot();
        let _ = app.emit("constdive://snapshot", snap);
    }

    pub fn emit_toast(&self, app: &AppHandle, kind: &str, title: &str, description: Option<&str>) {
        let _ = app.emit(
            "constdive://toast",
            serde_json::json!({
                "kind": kind,
                "title": title,
                "description": description,
            }),
        );
    }

    pub fn set_view_state(&self, app: &AppHandle, view_state: NotchViewState) {
        {
            let mut g = self.inner.lock();
            g.view_state = view_state;
        }
        self.emit_snapshot(app);
    }

    pub fn toggle_summon(&self, app: &AppHandle) {
        let next = {
            let g = self.inner.lock();
            if g.view_state == NotchViewState::Docked {
                NotchViewState::Command
            } else {
                NotchViewState::Docked
            }
        };
        if next == NotchViewState::Docked {
            self.focus.restore_previous();
        }
        self.set_view_state(app, next);
    }

    pub fn set_notch_style(
        &self,
        app: &AppHandle,
        style: NotchStyle,
        anchor: Option<NotchAnchor>,
    ) -> SessionSnapshot {
        let settings_copy = {
            let mut g = self.inner.lock();
            g.settings.notch_style = style;
            if let Some(a) = anchor {
                g.settings.notch_anchor = a;
            }
            g.settings.clone()
        };
        persist_settings(&settings_copy);
        let snap = self.snapshot();
        let _ = app.emit("constdive://snapshot", &snap);
        snap
    }

    pub fn set_execution_mode(&self, app: &AppHandle, mode: ExecutionMode) -> SessionSnapshot {
        let settings_copy = {
            let mut g = self.inner.lock();
            g.settings.execution_mode = mode;
            g.status_text = match mode {
                ExecutionMode::DryRun => "Dry-run mode (simulation only)".into(),
                ExecutionMode::Background => "Background UIA mode (no focus steal)".into(),
                ExecutionMode::Drive => "Drive mode (Full Access — move mouse to pause)".into(),
            };
            g.settings.clone()
        };
        persist_settings(&settings_copy);
        let snap = self.snapshot();
        let _ = app.emit("constdive://snapshot", &snap);
        snap
    }

    pub fn update_settings(&self, app: &AppHandle, patch: SettingsPatch) -> SessionSnapshot {
        let settings_copy = {
            let mut g = self.inner.lock();
            if let Some(v) = patch.notch_style {
                g.settings.notch_style = v;
            }
            if let Some(v) = patch.notch_anchor {
                g.settings.notch_anchor = v;
            }
            if let Some(v) = patch.auto_hide_notch {
                g.settings.auto_hide_notch = v;
            }
            if let Some(v) = patch.execution_mode {
                g.settings.execution_mode = v;
            }
            if let Some(v) = patch.active_provider {
                g.settings.active_provider = v;
            }
            if let Some(v) = patch.models {
                g.settings.models = v;
            }
            if let Some(v) = patch.pointer_tolerance {
                g.settings.pointer_tolerance = v;
            }
            if let Some(v) = patch.companion_cursor {
                g.settings.companion_cursor = v;
            }
            if let Some(v) = patch.barge_in_enabled {
                g.settings.barge_in_enabled = v;
            }
            if let Some(v) = patch.gamepad_filter {
                g.settings.gamepad_filter = v;
            }
            if let Some(v) = patch.target_app_lock_title {
                g.settings.target_app_lock_title = v;
            }
            configure_guard(g.settings.pointer_tolerance, g.settings.gamepad_filter);
            g.settings.clone()
        };
        persist_settings(&settings_copy);
        let snap = self.snapshot();
        let _ = app.emit("constdive://snapshot", &snap);
        snap
    }

    pub fn clear_annotations(&self, app: &AppHandle) {
        self.inner.lock().annotations.clear();
        let _ = app.emit("constdive://annotations", Vec::<OverlayAnnotation>::new());
    }

    pub fn stop_session(&self, app: &AppHandle, reason: &str) {
        self.bump_epoch();
        set_armed_for_drive(false);
        release_all_held();

        let (live_tx, waiters) = {
            let mut g = self.inner.lock();
            g.voice_active = false;
            g.live_connected = false;
            g.active_step = None;
            g.pending_confirm = None;
            g.partial_transcript.clear();
            g.vad.reset();
            g.annotations.clear();
            g.view_state = NotchViewState::Docked;
            g.status_text = match reason {
                "double_escape" => "Stopped (Esc×2 Kill Switch)".into(),
                "user_mouse_takeover" => "Paused · You took control (mouse)".into(),
                "user_keyboard_takeover" => "Paused · You took control (keyboard)".into(),
                _ => "Stopped".into(),
            };
            let tx = g.live_tx.take();
            let w: Vec<_> = g.confirm_waiters.drain().map(|(_, s)| s).collect();
            (tx, w)
        };

        // Fail-closed: deny any pending confirmations
        for tx in waiters {
            let _ = tx.send(false);
        }
        if let Some(tx) = live_tx {
            let _ = tx.try_send(LiveClientInput::Close);
        }

        // Flush agent voice output and clear overlay
        let _ = app.emit(
            "constdive://voice-out",
            serde_json::json!({ "pcmBase64": "", "sampleRate": 24000, "flush": true }),
        );
        let _ = app.emit("constdive://annotations", Vec::<OverlayAnnotation>::new());
        let _ = app.emit(
            "constdive://cursor",
            CompanionCursorState {
                visible: false,
                x: 500.0,
                y: 500.0,
                clicking: false,
                label: None,
                mode: self.settings().execution_mode,
            },
        );

        if reason == "user_mouse_takeover" || reason == "user_keyboard_takeover" {
            self.emit_toast(
                app,
                "warning",
                "You took control",
                Some("ConstDive paused immediately."),
            );
        } else if reason == "double_escape" {
            self.emit_toast(
                app,
                "info",
                "Kill switch triggered",
                Some("Esc×2 stopped all actions and released inputs."),
            );
        }

        self.emit_snapshot(app);
    }

    pub fn resolve_confirmation(&self, app: &AppHandle, id: &str, approved: bool) {
        let sender = {
            let mut g = self.inner.lock();
            if g.pending_confirm.as_ref().map(|c| c.id.as_str()) == Some(id) {
                g.pending_confirm = None;
            }
            g.confirm_waiters.remove(id)
        };
        if let Some(tx) = sender {
            let _ = tx.send(approved);
        }
        self.emit_snapshot(app);
    }

    pub async fn toggle_voice(&self, app: AppHandle, explicit: Option<bool>) -> SessionSnapshot {
        let target_active = {
            let g = self.inner.lock();
            explicit.unwrap_or(!g.voice_active)
        };

        if !target_active {
            self.stop_session(&app, "voice_off");
            return self.snapshot();
        }

        let epoch = self.bump_epoch();
        let (provider, model, mode) = {
            let mut g = self.inner.lock();
            g.voice_active = true;
            g.view_state = NotchViewState::Listening;
            g.partial_transcript.clear();
            g.status_text = "Listening…".into();
            let p = g.settings.active_provider;
            let m = g
                .settings
                .models
                .get(&p)
                .cloned()
                .unwrap_or_else(|| p.default_model().into());
            (p, m, g.settings.execution_mode)
        };
        self.emit_snapshot(&app);

        // If Gemini Live or OpenAI Realtime is active and configured, open live bidirectional WS!
        if matches!(provider, ProviderId::GeminiLive | ProviderId::OpenaiRealtime)
            && is_provider_configured(provider)
        {
            let target_hwnd = self.focus.previous_hwnd();
            let uia = tokio::task::spawn_blocking(move || {
                walk_window_elements(target_hwnd)
                    .map(|(_, els)| els)
                    .unwrap_or_default()
            })
            .await
            .unwrap_or_default();

            let live_res = match provider {
                ProviderId::GeminiLive => gemini_live::spawn_live_session(model, mode, uia).await,
                ProviderId::OpenaiRealtime => {
                    openai_realtime::spawn_live_session(model, mode, uia).await
                }
                _ => unreachable!(),
            };

            match live_res {
                Ok((in_tx, mut out_rx)) => {
                    if self.current_epoch() != epoch {
                        let _ = in_tx.try_send(LiveClientInput::Close);
                        return self.snapshot();
                    }
                    {
                        let mut g = self.inner.lock();
                        g.live_tx = Some(in_tx.clone());
                        g.live_connected = true;
                        g.status_text = format!("Live connected ({})", provider.label());
                    }
                    self.emit_snapshot(&app);

                    // Spawn activity-paced screen frame streamer (1 fps, skips unchanged frames via FrameGate)
                    let orch_frames = self.clone();
                    let tx_frames = in_tx.clone();
                    tokio::spawn(async move {
                        let mut interval = tokio::time::interval(std::time::Duration::from_secs(1));
                        loop {
                            interval.tick().await;
                            if orch_frames.current_epoch() != epoch {
                                break;
                            }
                            let frame_opt = {
                                let mut g = orch_frames.inner.lock();
                                capture_primary_screen(&mut g.frame_gate).ok()
                            };
                            if let Some(frame) = frame_opt {
                                if frame.changed_rect.is_some() {
                                    let b64 = base64::engine::general_purpose::STANDARD
                                        .encode(&frame.jpeg_bytes);
                                    if tx_frames
                                        .send(LiveClientInput::ScreenFrame { jpeg_base64: b64 })
                                        .await
                                        .is_err()
                                    {
                                        break;
                                    }
                                }
                            }
                        }
                    });

                    // Spawn inbound Live event processor
                    let orch_ev = self.clone();
                    let app_ev = app.clone();
                    let tx_ev = in_tx;
                    tokio::spawn(async move {
                        while let Some(ev) = out_rx.recv().await {
                            if orch_ev.current_epoch() != epoch {
                                break;
                            }
                            match ev {
                                LiveProviderEvent::Transcript(t) => {
                                    orch_ev.inner.lock().partial_transcript = t;
                                    orch_ev.emit_snapshot(&app_ev);
                                }
                                LiveProviderEvent::VoicePcm {
                                    pcm_base64,
                                    sample_rate,
                                } => {
                                    let _ = app_ev.emit(
                                        "constdive://voice-out",
                                        serde_json::json!({
                                            "pcmBase64": pcm_base64,
                                            "sampleRate": sample_rate,
                                            "flush": false
                                        }),
                                    );
                                }
                                LiveProviderEvent::BargeInInterrupt => {
                                    if orch_ev.settings().barge_in_enabled {
                                        let _ = app_ev.emit(
                                            "constdive://voice-out",
                                            serde_json::json!({
                                                "pcmBase64": "",
                                                "sampleRate": 24000,
                                                "flush": true
                                            }),
                                        );
                                    }
                                }
                                LiveProviderEvent::TextAnswer(ans) => {
                                    orch_ev.inner.lock().last_answer = Some(ans);
                                    orch_ev.emit_snapshot(&app_ev);
                                }
                                LiveProviderEvent::ToolBatch { call_id, batch } => {
                                    let result_text = orch_ev
                                        .execute_batch_safely(&app_ev, batch, epoch, None)
                                        .await
                                        .unwrap_or_else(|e| format!("Error: {e}"));
                                    let _ = tx_ev
                                        .send(LiveClientInput::ToolResult {
                                            call_id,
                                            result_text,
                                        })
                                        .await;
                                }
                                LiveProviderEvent::Error(e) => {
                                    orch_ev.emit_toast(
                                        &app_ev,
                                        "error",
                                        "Live session error",
                                        Some(&e),
                                    );
                                }
                                LiveProviderEvent::Closed => break,
                            }
                        }
                        if orch_ev.current_epoch() == epoch {
                            orch_ev.inner.lock().live_connected = false;
                            orch_ev.emit_snapshot(&app_ev);
                        }
                    });
                }
                Err(err) => {
                    self.emit_toast(&app, "error", "Live voice connection failed", Some(&err));
                }
            }
        } else if !is_provider_configured(provider) {
            self.emit_toast(
                &app,
                "info",
                "Provider not configured yet",
                Some("Open Settings in the Notch to add your API key or sign in with Codex."),
            );
        }

        self.snapshot()
    }

    pub fn push_audio_chunk(&self, app: &AppHandle, pcm_base64: String, sample_rate: u32, rms: f32) {
        let (live_tx, barge_in, vad_transition) = {
            let mut g = self.inner.lock();
            g.mic_level = rms;
            let decoded = base64::engine::general_purpose::STANDARD
                .decode(&pcm_base64)
                .unwrap_or_default();
            let tr = g.vad.push_block(&decoded, rms);
            (g.live_tx.clone(), g.settings.barge_in_enabled, tr)
        };

        if barge_in && vad_transition == VadTransition::SpeechStarted {
            let _ = app.emit(
                "constdive://voice-out",
                serde_json::json!({ "pcmBase64": "", "sampleRate": 24000, "flush": true }),
            );
        }

        if let Some(tx) = live_tx {
            let _ = tx.try_send(LiveClientInput::AudioPcm {
                pcm_base64,
                sample_rate,
            });
        }
    }

    /// Main entry point when the user submits a typed command from the Notch.
    pub async fn submit_command(&self, app: AppHandle, text: String) {
        let trimmed = text.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let epoch = self.bump_epoch();
        let t_start = now_ms();

        // Restore focus to user's app before acting so Background/Drive targets the right window
        self.focus.restore_previous();

        // Tier-0: Offline Local Fast-Path (<350ms, 0 screenshots, $0)
        let fast_batch = {
            let mut g = self.inner.lock();
            g.fast_path.try_parse(&trimmed)
        };
        if let Some(batch) = fast_batch {
            let _ = self.execute_batch_safely(&app, batch, epoch, None).await;
            return;
        }

        // If an active Live WS session is already open, forward text turn directly!
        let live_tx = self.inner.lock().live_tx.clone();
        if let Some(tx) = live_tx {
            let _ = tx.send(LiveClientInput::TextPrompt(trimmed)).await;
            return;
        }

        // Otherwise run a single-turn capture + UIA + active provider call
        let (provider, model, mode) = {
            let mut g = self.inner.lock();
            g.view_state = NotchViewState::Working;
            g.active_step = Some(format!("Observing screen for \"{trimmed}\"…"));
            g.step_elapsed_ms = 0;
            let p = g.settings.active_provider;
            let m = g
                .settings
                .models
                .get(&p)
                .cloned()
                .unwrap_or_else(|| p.default_model().into());
            (p, m, g.settings.execution_mode)
        };
        self.emit_snapshot(&app);

        if !is_provider_configured(provider) {
            {
                let mut g = self.inner.lock();
                g.view_state = NotchViewState::Drawer;
                g.active_step = None;
                g.last_answer = Some(format!(
                    "{} is not configured yet. Add your credentials in Settings -> Providers (or try local commands like 'scroll down', 'open notepad', 'label 500 500 Hello').",
                    provider.label()
                ));
            }
            self.emit_snapshot(&app);
            return;
        }

        // 1. Capture screen + UIA tree in blocking worker
        let target_hwnd = self.focus.previous_hwnd();
        let orch_cap = self.clone();
        let cap_res = tokio::task::spawn_blocking(move || {
            let frame = {
                let mut g = orch_cap.inner.lock();
                capture_primary_screen(&mut g.frame_gate)
            }?;
            let uia = walk_window_elements(target_hwnd)
                .map(|(_, els)| els)
                .unwrap_or_default();
            Ok::<_, String>((frame, uia))
        })
        .await;

        if self.current_epoch() != epoch {
            return;
        }

        let (frame, uia_elements) = match cap_res {
            Ok(Ok(pair)) => pair,
            Ok(Err(e)) => {
                self.fail_command(&app, &format!("Screen capture failed: {e}"));
                return;
            }
            Err(e) => {
                self.fail_command(&app, &format!("Capture worker error: {e}"));
                return;
            }
        };

        let t_obs = now_ms();
        let jpeg_b64 = base64::engine::general_purpose::STANDARD.encode(&frame.jpeg_bytes);
        {
            let mut g = self.inner.lock();
            g.metrics.observation_ms = t_obs.saturating_sub(t_start);
            g.active_step = Some(format!("Thinking via {}…", provider.label()));
            g.step_elapsed_ms = t_obs.saturating_sub(t_start);
        }
        self.emit_snapshot(&app);

        // 2. Dispatch to one of the 4 scope-locked providers
        let t_inf_start = now_ms();
        let turn_res = match provider {
            ProviderId::GeminiLive => {
                gemini_live::run_turn(&model, &trimmed, &jpeg_b64, mode, &uia_elements).await
            }
            ProviderId::OpenaiRealtime => {
                openai_realtime::run_turn(&model, &trimmed, &jpeg_b64, mode, &uia_elements).await
            }
            ProviderId::Openrouter => {
                openrouter::run_turn(&model, &trimmed, &jpeg_b64, mode, &uia_elements).await
            }
            ProviderId::ChatgptCodex => {
                codex::run_turn(&model, &trimmed, &jpeg_b64, mode, &uia_elements).await
            }
        };

        if self.current_epoch() != epoch {
            return;
        }

        let t_inf_end = now_ms();
        self.inner.lock().metrics.inference_ms = t_inf_end.saturating_sub(t_inf_start);

        match turn_res {
            Ok((Some(batch), answer)) => {
                if let Some(ans) = answer {
                    self.inner.lock().last_answer = Some(ans);
                }
                let _ = self
                    .execute_batch_safely(&app, batch, epoch, Some(frame.timestamp_ms))
                    .await;
            }
            Ok((None, Some(ans))) => {
                {
                    let mut g = self.inner.lock();
                    g.last_answer = Some(ans);
                    g.active_step = None;
                    g.view_state = NotchViewState::Command;
                }
                self.emit_snapshot(&app);
            }
            Ok((None, None)) => {
                self.fail_command(&app, "Model returned neither actions nor text.");
            }
            Err(e) => {
                self.fail_command(&app, &e);
            }
        }
    }

    async fn execute_batch_safely(
        &self,
        app: &AppHandle,
        mut batch: ActionBatch,
        epoch: u64,
        source_frame_ts: Option<u64>,
    ) -> Result<String, String> {
        validate_batch(&batch)?;
        let (mode, companion_cursor) = {
            let g = self.inner.lock();
            (g.settings.execution_mode, g.settings.companion_cursor)
        };
        let target_hwnd = self.focus.previous_hwnd();
        let mut summaries = Vec::new();

        for mut step in batch.steps.drain(..) {
            if self.current_epoch() != epoch {
                return Err("Cancelled by user".into());
            }

            // Tier-1/2 Target Resolver: enrich semantic UIA targets before acting
            enrich_action_with_uia(&mut step, target_hwnd);

            // Stale-target guard for coordinate clicks
            if let (Some(src_ts), crate::brain::commands::DesktopAction::Click { x: Some(cx), y: Some(cy), .. }) =
                (source_frame_ts, &step)
            {
                let stale = self
                    .inner
                    .lock()
                    .frame_gate
                    .is_target_stale(src_ts, now_ms(), *cx, *cy, 30.0);
                if stale {
                    self.emit_toast(
                        app,
                        "warning",
                        "Skipped stale target",
                        Some("Screen changed under target before click."),
                    );
                    continue;
                }
            }

            // SafetyGate assessment
            match assess_action(&step, mode) {
                SafetyVerdict::Deny { reason } => {
                    self.record_history(&reason, mode, "denied", 0);
                    self.emit_toast(app, "error", "Action blocked by SafetyGate", Some(&reason));
                    return Err(reason);
                }
                SafetyVerdict::Confirm {
                    title,
                    detail,
                    reason,
                    destructive,
                    action_summary,
                } => {
                    let confirm_id = format!("cfm-{}", now_ms());
                    let (tx, rx) = oneshot::channel::<bool>();
                    {
                        let mut g = self.inner.lock();
                        g.view_state = NotchViewState::Confirm;
                        g.pending_confirm = Some(ConfirmRequest {
                            id: confirm_id.clone(),
                            title,
                            detail,
                            reason,
                            destructive,
                            timeout_sec: 15,
                            action_summary,
                        });
                        g.confirm_waiters.insert(confirm_id.clone(), tx);
                    }
                    self.emit_snapshot(app);

                    // Fail-closed: wait for user decision or timeout -> false
                    let approved =
                        tokio::time::timeout(std::time::Duration::from_secs(18), rx)
                            .await
                            .ok()
                            .and_then(|r| r.ok())
                            .unwrap_or(false);

                    if self.current_epoch() != epoch || !approved {
                        self.record_history("Action denied/timed out", mode, "denied", 0);
                        self.set_view_state(app, NotchViewState::Docked);
                        return Err("User denied or confirmation timed out (fail-closed)".into());
                    }
                }
                SafetyVerdict::Allow => {}
            }

            let t0 = now_ms();
            {
                let mut g = self.inner.lock();
                g.view_state = NotchViewState::Working;
                g.active_step = Some(format!("Running step ({mode:?})…"));
            }
            self.emit_snapshot(app);

            let exec_res = tokio::task::spawn_blocking(move || {
                execute_action(&step, mode, target_hwnd, companion_cursor)
            })
            .await
            .map_err(|e| format!("Executor task failed: {e}"))?;

            let elapsed = now_ms().saturating_sub(t0);
            match exec_res {
                Ok(outcome) => {
                    if let Some(ann) = outcome.annotation {
                        let anns = {
                            let mut g = self.inner.lock();
                            g.annotations.push(ann);
                            g.annotations.clone()
                        };
                        let _ = app.emit("constdive://annotations", anns);
                    }
                    if let Some(cur) = outcome.cursor {
                        let _ = app.emit("constdive://cursor", cur);
                    }
                    if let Some(ans) = outcome.answer_text {
                        self.inner.lock().last_answer = Some(ans);
                    }
                    self.inner.lock().metrics.dispatch_ms = elapsed;
                    self.record_history(&outcome.summary, mode, "ok", elapsed);
                    summaries.push(outcome.summary);
                }
                Err(err) => {
                    self.record_history(&err, mode, "error", elapsed);
                    self.fail_command(app, &err);
                    return Err(err);
                }
            }
        }

        // Settle cleanly back to Docked (or Listening if voice active)
        {
            let mut g = self.inner.lock();
            g.active_step = None;
            g.status_text = summaries
                .last()
                .cloned()
                .unwrap_or_else(|| "Done".into());
            g.view_state = if g.voice_active {
                NotchViewState::Listening
            } else if g.last_answer.is_some() {
                NotchViewState::Command
            } else {
                NotchViewState::Docked
            };
        }
        self.emit_snapshot(app);
        Ok(summaries.join("; "))
    }

    fn record_history(&self, summary: &str, mode: ExecutionMode, status: &str, elapsed_ms: u64) {
        let mut g = self.inner.lock();
        g.history.insert(
            0,
            ActionHistoryItem {
                id: format!("act-{}", now_ms()),
                summary: summary.to_string(),
                mode,
                status: status.to_string(),
                elapsed_ms,
                timestamp: now_ms(),
            },
        );
        g.history.truncate(30);
    }

    fn fail_command(&self, app: &AppHandle, message: &str) {
        {
            let mut g = self.inner.lock();
            g.active_step = None;
            g.status_text = message.to_string();
            g.last_answer = Some(message.to_string());
            g.view_state = NotchViewState::Command;
        }
        self.emit_toast(app, "error", "ConstDive", Some(message));
        self.emit_snapshot(app);
    }
}
