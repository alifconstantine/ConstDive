pub mod audio;
pub mod brain;
pub mod execution;
pub mod perception;
pub mod providers;
pub mod types;
pub mod windows_shell;

use crate::brain::orchestrator::Orchestrator;
use crate::execution::input_guard::{GuardEvent, start_input_guard};
use crate::execution::release_guard::release_all_held;
use crate::perception::uia::inspect_window_summary;
use crate::providers::{codex, credentials, gemini_live, openai_realtime, openrouter};
use crate::types::{
    ConnectionTestResult, ExecutionMode, NotchAnchor, NotchStyle, NotchViewState, ProviderId,
    SessionSnapshot, SettingsPatch, WindowInspectResult,
};
use crate::windows_shell::focus_tracker::FocusTracker;
use crate::windows_shell::notch_window::{configure_notch_window, layout_notch_window};
use crate::windows_shell::overlay_window::configure_overlay_window;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

#[tauri::command]
fn get_session_snapshot(orch: State<'_, Orchestrator>) -> SessionSnapshot {
    orch.snapshot()
}

#[tauri::command]
fn resize_notch(
    app: AppHandle,
    orch: State<'_, Orchestrator>,
    width: f64,
    height: f64,
    focus: bool,
) -> Result<(), String> {
    let settings = orch.settings();
    if let Some(win) = app.get_webview_window("notch") {
        layout_notch_window(
            &win,
            width,
            height,
            settings.notch_style,
            settings.notch_anchor,
            focus,
        )?;
    }
    Ok(())
}

#[tauri::command]
fn set_view_state(app: AppHandle, orch: State<'_, Orchestrator>, view_state: NotchViewState) {
    orch.set_view_state(&app, view_state);
}

#[tauri::command]
fn set_notch_style(
    app: AppHandle,
    orch: State<'_, Orchestrator>,
    style: NotchStyle,
    anchor: Option<NotchAnchor>,
) -> SessionSnapshot {
    orch.set_notch_style(&app, style, anchor)
}

#[tauri::command]
fn set_execution_mode(
    app: AppHandle,
    orch: State<'_, Orchestrator>,
    mode: ExecutionMode,
) -> SessionSnapshot {
    orch.set_execution_mode(&app, mode)
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    orch: State<'_, Orchestrator>,
    patch: SettingsPatch,
) -> SessionSnapshot {
    orch.update_settings(&app, patch)
}

#[tauri::command]
fn save_provider_key(
    app: AppHandle,
    orch: State<'_, Orchestrator>,
    provider: ProviderId,
    secret: String,
) -> Result<SessionSnapshot, String> {
    credentials::save_secret(provider, &secret)?;
    let snap = orch.snapshot();
    orch.emit_snapshot(&app);
    Ok(snap)
}

#[tauri::command]
fn clear_provider_key(
    app: AppHandle,
    orch: State<'_, Orchestrator>,
    provider: ProviderId,
) -> Result<SessionSnapshot, String> {
    credentials::delete_secret(provider)?;
    let snap = orch.snapshot();
    orch.emit_snapshot(&app);
    Ok(snap)
}

#[tauri::command]
async fn test_provider_connection(
    orch: State<'_, Orchestrator>,
    provider: ProviderId,
) -> Result<ConnectionTestResult, String> {
    let settings = orch.settings();
    let model = settings
        .models
        .get(&provider)
        .cloned()
        .unwrap_or_else(|| provider.default_model().into());

    let res = match provider {
        ProviderId::GeminiLive => gemini_live::test_connection(&model).await,
        ProviderId::OpenaiRealtime => openai_realtime::test_connection(&model).await,
        ProviderId::Openrouter => openrouter::test_connection().await,
        ProviderId::ChatgptCodex => codex::start_oauth_login().await,
    };
    Ok(res)
}

#[tauri::command]
async fn start_codex_login() -> Result<ConnectionTestResult, String> {
    Ok(codex::start_oauth_login().await)
}

#[tauri::command]
async fn submit_command(
    app: AppHandle,
    orch: State<'_, Orchestrator>,
    text: String,
) -> Result<(), String> {
    let o = orch.inner().clone();
    tokio::spawn(async move {
        o.submit_command(app, text).await;
    });
    Ok(())
}

#[tauri::command]
async fn toggle_voice(
    app: AppHandle,
    orch: State<'_, Orchestrator>,
    active: Option<bool>,
) -> Result<SessionSnapshot, String> {
    Ok(orch.toggle_voice(app, active).await)
}

#[tauri::command]
fn push_audio_chunk(
    app: AppHandle,
    orch: State<'_, Orchestrator>,
    pcm_base64: String,
    sample_rate: u32,
    rms: f32,
) {
    orch.push_audio_chunk(&app, pcm_base64, sample_rate, rms);
}

#[tauri::command]
fn resolve_confirmation(
    app: AppHandle,
    orch: State<'_, Orchestrator>,
    id: String,
    approved: bool,
) {
    orch.resolve_confirmation(&app, &id, approved);
}

#[tauri::command]
fn stop_session(app: AppHandle, orch: State<'_, Orchestrator>, reason: String) {
    orch.stop_session(&app, &reason);
}

#[tauri::command]
fn restore_previous_focus(orch: State<'_, Orchestrator>) {
    orch.focus.restore_previous();
}

#[tauri::command]
fn inspect_active_window(orch: State<'_, Orchestrator>) -> Result<WindowInspectResult, String> {
    let hwnd = orch.focus.previous_hwnd();
    inspect_window_summary(hwnd)
}

#[tauri::command]
fn clear_annotations(app: AppHandle, orch: State<'_, Orchestrator>) {
    orch.clear_annotations(&app);
}

fn setup_tray(app: &AppHandle, orch: Orchestrator) -> Result<(), Box<dyn std::error::Error>> {
    let show_i = MenuItem::with_id(app, "show", "Summon Notch (Ctrl+Space)", true, None::<&str>)?;
    let flush_i = MenuItem::with_id(app, "style_flush", "Notch: Flush Top", true, None::<&str>)?;
    let pill_i = MenuItem::with_id(app, "style_pill", "Notch: Floating Pill", true, None::<&str>)?;
    let bg_i = MenuItem::with_id(app, "mode_bg", "Mode: Background (UIA)", true, None::<&str>)?;
    let drive_i = MenuItem::with_id(app, "mode_drive", "Mode: Drive (Full Access)", true, None::<&str>)?;
    let stop_i = MenuItem::with_id(app, "stop", "Stop Session (Esc×2)", true, None::<&str>)?;
    let quit_i = MenuItem::with_id(app, "quit", "Quit ConstDive", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[&show_i, &flush_i, &pill_i, &bg_i, &drive_i, &stop_i, &quit_i],
    )?;

    let mut builder = TrayIconBuilder::new().menu(&menu).tooltip("ConstDive — Windows Skydive Copilot");
    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "show" => orch.toggle_summon(app),
            "style_flush" => {
                let _ = orch.set_notch_style(app, NotchStyle::FlushTop, None);
            }
            "style_pill" => {
                let _ = orch.set_notch_style(app, NotchStyle::FloatingPill, None);
            }
            "mode_bg" => {
                let _ = orch.set_execution_mode(app, ExecutionMode::Background);
            }
            "mode_drive" => {
                let _ = orch.set_execution_mode(app, ExecutionMode::Drive);
            }
            "stop" => orch.stop_session(app, "tray_stop"),
            "quit" => {
                release_all_held();
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;

    Ok(())
}

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "constdive=info".into()),
        )
        .init();

    let focus = FocusTracker::new();
    let orchestrator = Orchestrator::new(focus.clone());

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(orchestrator.clone())
        .setup(move |app| {
            let handle = app.handle().clone();

            let mut notch_hwnd = 0isize;
            let mut overlay_hwnd = 0isize;

            if let Some(notch) = app.get_webview_window("notch") {
                if let Ok(h) = configure_notch_window(&notch) {
                    notch_hwnd = h;
                }
                let s = orchestrator.settings();
                let _ = layout_notch_window(&notch, 252.0, 52.0, s.notch_style, s.notch_anchor, false);
            }
            if let Some(overlay) = app.get_webview_window("overlay") {
                if let Ok(h) = configure_overlay_window(&overlay) {
                    overlay_hwnd = h;
                }
            }

            focus.register_own_windows(notch_hwnd, overlay_hwnd);
            focus.spawn_polling();

            // Start low-level Win32 input guard (Esc×2 kill switch & Drive takeover)
            let orch_guard = orchestrator.clone();
            let app_guard = handle.clone();
            start_input_guard(move |ev| match ev {
                GuardEvent::DoubleEscapeKill => orch_guard.stop_session(&app_guard, "double_escape"),
                GuardEvent::UserMouseTakeover => {
                    orch_guard.stop_session(&app_guard, "user_mouse_takeover")
                }
                GuardEvent::UserKeyboardTakeover => {
                    orch_guard.stop_session(&app_guard, "user_keyboard_takeover")
                }
            });

            // System tray
            let _ = setup_tray(&handle, orchestrator.clone());

            // Register global shortcuts: Ctrl+Space (summon/dismiss), Ctrl+D (voice/text toggle)
            let summon = Shortcut::new(Some(Modifiers::CONTROL), Code::Space);
            let voice_toggle = Shortcut::new(Some(Modifiers::CONTROL), Code::KeyD);

            let orch_sc1 = orchestrator.clone();
            let _ = app
                .global_shortcut()
                .on_shortcut(summon, move |app, _sc, ev| {
                    if ev.state == ShortcutState::Pressed {
                        orch_sc1.toggle_summon(app);
                    }
                });

            let orch_sc2 = orchestrator.clone();
            let _ = app
                .global_shortcut()
                .on_shortcut(voice_toggle, move |app, _sc, ev| {
                    if ev.state == ShortcutState::Pressed {
                        let o = orch_sc2.clone();
                        let a = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let _ = o.toggle_voice(a, None).await;
                        });
                    }
                });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_session_snapshot,
            resize_notch,
            set_view_state,
            set_notch_style,
            set_execution_mode,
            update_settings,
            save_provider_key,
            clear_provider_key,
            test_provider_connection,
            start_codex_login,
            submit_command,
            toggle_voice,
            push_audio_chunk,
            resolve_confirmation,
            stop_session,
            restore_previous_focus,
            inspect_active_window,
            clear_annotations,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ConstDive");
}
