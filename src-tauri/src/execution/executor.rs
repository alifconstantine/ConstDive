use crate::brain::commands::DesktopAction;
use crate::execution::input_guard::set_armed_for_drive;
use crate::execution::send_input::{
    click_mouse_norm, drag_mouse_norm, move_mouse_norm, press_key_chord, scroll_mouse,
    type_unicode_text,
};
use crate::execution::uipi::check_uipi_allowed;
use crate::perception::uia::{
    uia_background_click_at, uia_background_click_by_name, uia_background_set_text,
};
use crate::types::{CompanionCursorState, ExecutionMode, OverlayAnnotation, now_ms};
#[cfg(all(windows, not(test)))]
use std::process::Command;
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ExecutionOutcome {
    pub summary: String,
    pub annotation: Option<OverlayAnnotation>,
    pub cursor: Option<CompanionCursorState>,
    pub answer_text: Option<String>,
}

/// Allowlisted Windows applications and URI schemes (never executes arbitrary shell commands).
pub fn resolve_allowed_app(name: &str) -> Option<(&'static str, bool)> {
    let key = name.trim().to_ascii_lowercase();
    match key.as_str() {
        "notepad" | "notes" => Some(("notepad.exe", false)),
        "calculator" | "calc" | "kalkulator" => Some(("calc.exe", false)),
        "explorer" | "files" | "file explorer" => Some(("explorer.exe", false)),
        "paint" | "mspaint" => Some(("mspaint.exe", false)),
        "settings" | "windows settings" | "pengaturan" => Some(("ms-settings:", true)),
        "browser" | "edge" => Some(("https://www.google.com", true)),
        "chrome" => Some(("chrome", false)),
        "code" | "vscode" | "vs code" => Some(("code", false)),
        "spotify" => Some(("spotify:", true)),
        "slack" => Some(("slack:", true)),
        "camera" | "kamera" => Some(("microsoft.windows.camera:", true)),
        "calendar" | "kalender" => Some(("outlookcal:", true)),
        "terminal" | "wt" => Some(("wt.exe", false)),
        _ => None,
    }
}

/// Executes a single validated `DesktopAction` in `DryRun`, `Background` (UIA default),
/// or `Drive` (Full Access `SendInput`) mode.
pub fn execute_action(
    action: &DesktopAction,
    mode: ExecutionMode,
    target_hwnd: isize,
    companion_cursor_enabled: bool,
) -> Result<ExecutionOutcome, String> {
    let ts = now_ms();
    match action {
        DesktopAction::Label { x, y, text } => Ok(ExecutionOutcome {
            summary: format!("Label \"{text}\" at ({x:.0}, {y:.0})"),
            annotation: Some(OverlayAnnotation::Label {
                id: format!("lbl-{ts}"),
                x: *x,
                y: *y,
                text: text.clone(),
                ttl_ms: 7000,
                created_at: ts,
            }),
            cursor: None,
            answer_text: None,
        }),
        DesktopAction::Box { x, y, w, h, text } => Ok(ExecutionOutcome {
            summary: format!("Highlight box ({x:.0}, {y:.0})"),
            annotation: Some(OverlayAnnotation::Box {
                id: format!("box-{ts}"),
                x: *x,
                y: *y,
                w: *w,
                h: *h,
                text: text.clone(),
                ttl_ms: 7000,
                created_at: ts,
            }),
            cursor: None,
            answer_text: None,
        }),
        DesktopAction::Line {
            x1,
            y1,
            x2,
            y2,
            text,
        } => Ok(ExecutionOutcome {
            summary: "Draw guide line".into(),
            annotation: Some(OverlayAnnotation::Line {
                id: format!("line-{ts}"),
                x1: *x1,
                y1: *y1,
                x2: *x2,
                y2: *y2,
                text: text.clone(),
                ttl_ms: 7000,
                created_at: ts,
            }),
            cursor: None,
            answer_text: None,
        }),
        DesktopAction::Circle { x, y, r, text } => Ok(ExecutionOutcome {
            summary: format!("Inspect circle ({x:.0}, {y:.0})"),
            annotation: Some(OverlayAnnotation::Circle {
                id: format!("cir-{ts}"),
                x: *x,
                y: *y,
                r: *r,
                text: text.clone(),
                ttl_ms: 6000,
                created_at: ts,
            }),
            cursor: None,
            answer_text: None,
        }),
        DesktopAction::Say { text } => Ok(ExecutionOutcome {
            summary: format!("Say: {text}"),
            annotation: None,
            cursor: None,
            answer_text: Some(text.clone()),
        }),
        DesktopAction::Done { summary } => Ok(ExecutionOutcome {
            summary: summary.clone().unwrap_or_else(|| "Task completed".into()),
            annotation: None,
            cursor: None,
            answer_text: summary.clone(),
        }),
        DesktopAction::Wait { ms } => {
            let capped = (*ms).min(5000);
            thread::sleep(Duration::from_millis(capped));
            Ok(ExecutionOutcome {
                summary: format!("Waited {capped}ms"),
                annotation: None,
                cursor: None,
                answer_text: None,
            })
        }
        DesktopAction::Open { app } => {
            if mode == ExecutionMode::DryRun {
                return Ok(ExecutionOutcome {
                    summary: format!("[Dry-run] Would open {app}"),
                    annotation: None,
                    cursor: None,
                    answer_text: None,
                });
            }
            let (target, is_uri) = resolve_allowed_app(app)
                .ok_or_else(|| format!("App '{app}' is not in ConstDive's safe allowlist"))?;
            #[cfg(all(windows, not(test)))]
            {
                if is_uri {
                    Command::new("cmd")
                        .args(["/C", "start", "", target])
                        .spawn()
                        .map_err(|e| format!("Failed to launch URI {target}: {e}"))?;
                } else {
                    Command::new(target)
                        .spawn()
                        .map_err(|e| format!("Failed to launch {target}: {e}"))?;
                }
            }
            #[cfg(any(not(windows), test))]
            {
                let _ = (target, is_uri);
            }
            Ok(ExecutionOutcome {
                summary: format!("Opened {app}"),
                annotation: None,
                cursor: None,
                answer_text: None,
            })
        }
        DesktopAction::Click {
            x,
            y,
            target,
            right,
            double,
        } => {
            let mut cx = x.unwrap_or(500.0);
            let mut cy = y.unwrap_or(500.0);

            match mode {
                ExecutionMode::DryRun => Ok(ExecutionOutcome {
                    summary: format!(
                        "[Dry-run] Click {}",
                        target.as_deref().unwrap_or("coordinates")
                    ),
                    annotation: None,
                    cursor: companion_cursor_enabled.then_some(CompanionCursorState {
                        visible: true,
                        x: cx,
                        y: cy,
                        clicking: true,
                        label: target.clone().or_else(|| Some("Dry-run click".into())),
                        mode,
                    }),
                    answer_text: None,
                }),
                ExecutionMode::Background => {
                    if let Some(name) = target {
                        if let Some([nx, ny]) = uia_background_click_by_name(target_hwnd, name)? {
                            cx = nx;
                            cy = ny;
                            return Ok(ExecutionOutcome {
                                summary: format!("Background UIA clicked \"{name}\""),
                                annotation: None,
                                cursor: companion_cursor_enabled.then_some(CompanionCursorState {
                                    visible: true,
                                    x: cx,
                                    y: cy,
                                    clicking: true,
                                    label: Some(name.clone()),
                                    mode,
                                }),
                                answer_text: None,
                            });
                        }
                    }
                    if let (Some(px), Some(py)) = (*x, *y) {
                        if uia_background_click_at(target_hwnd, px, py)? {
                            return Ok(ExecutionOutcome {
                                summary: format!("Background UIA clicked ({px:.0}, {py:.0})"),
                                annotation: None,
                                cursor: companion_cursor_enabled.then_some(CompanionCursorState {
                                    visible: true,
                                    x: px,
                                    y: py,
                                    clicking: true,
                                    label: Some("Background click".into()),
                                    mode,
                                }),
                                answer_text: None,
                            });
                        }
                    }
                    Err("Control does not support headless UIA Invoke — switch Notch toggle to Drive mode for physical click.".into())
                }
                ExecutionMode::Drive => {
                    check_uipi_allowed(target_hwnd)?;
                    set_armed_for_drive(true);
                    let res = click_mouse_norm(cx, cy, *right, *double);
                    set_armed_for_drive(false);
                    res?;
                    Ok(ExecutionOutcome {
                        summary: format!(
                            "Drive {}clicked ({cx:.0}, {cy:.0})",
                            if *right {
                                "right-"
                            } else if *double {
                                "double-"
                            } else {
                                ""
                            }
                        ),
                        annotation: None,
                        cursor: None, // Hidden in Drive mode
                        answer_text: None,
                    })
                }
            }
        }
        DesktopAction::Move { x, y } => {
            if mode == ExecutionMode::Drive {
                check_uipi_allowed(target_hwnd)?;
                set_armed_for_drive(true);
                let res = move_mouse_norm(*x, *y);
                set_armed_for_drive(false);
                res?;
            }
            Ok(ExecutionOutcome {
                summary: format!("Move to ({x:.0}, {y:.0})"),
                annotation: None,
                cursor: (mode != ExecutionMode::Drive && companion_cursor_enabled).then_some(
                    CompanionCursorState {
                        visible: true,
                        x: *x,
                        y: *y,
                        clicking: false,
                        label: None,
                        mode,
                    },
                ),
                answer_text: None,
            })
        }
        DesktopAction::Drag { x1, y1, x2, y2 } => {
            if mode != ExecutionMode::Drive {
                return Err("Drag requires Drive mode (Full Access).".into());
            }
            check_uipi_allowed(target_hwnd)?;
            set_armed_for_drive(true);
            let res = drag_mouse_norm(*x1, *y1, *x2, *y2);
            set_armed_for_drive(false);
            res?;
            Ok(ExecutionOutcome {
                summary: format!("Dragged ({x1:.0},{y1:.0}) -> ({x2:.0},{y2:.0})"),
                annotation: None,
                cursor: None,
                answer_text: None,
            })
        }
        DesktopAction::Scroll { delta_y, x, y } => {
            if mode == ExecutionMode::DryRun {
                return Ok(ExecutionOutcome {
                    summary: format!("[Dry-run] Scroll {delta_y}"),
                    annotation: None,
                    cursor: None,
                    answer_text: None,
                });
            }
            if let (Some(px), Some(py)) = (*x, *y) {
                if mode == ExecutionMode::Drive {
                    let _ = move_mouse_norm(px, py);
                }
            }
            check_uipi_allowed(target_hwnd)?;
            set_armed_for_drive(mode == ExecutionMode::Drive);
            let res = scroll_mouse(*delta_y);
            set_armed_for_drive(false);
            res?;
            Ok(ExecutionOutcome {
                summary: format!(
                    "Scrolled {}",
                    if *delta_y < 0 { "down" } else { "up" }
                ),
                annotation: None,
                cursor: None,
                answer_text: None,
            })
        }
        DesktopAction::Type { text, target } => match mode {
            ExecutionMode::DryRun => Ok(ExecutionOutcome {
                summary: format!("[Dry-run] Type {} chars", text.chars().count()),
                annotation: None,
                cursor: None,
                answer_text: None,
            }),
            ExecutionMode::Background => {
                if uia_background_set_text(target_hwnd, target.as_deref(), text)? {
                    Ok(ExecutionOutcome {
                        summary: format!("Background UIA wrote {} chars", text.chars().count()),
                        annotation: None,
                        cursor: None,
                        answer_text: None,
                    })
                } else {
                    Err("Focused element has no UIA ValuePattern — toggle Drive mode to type physically.".into())
                }
            }
            ExecutionMode::Drive => {
                check_uipi_allowed(target_hwnd)?;
                set_armed_for_drive(true);
                let res = type_unicode_text(text);
                set_armed_for_drive(false);
                res?;
                Ok(ExecutionOutcome {
                    summary: format!("Typed {} chars", text.chars().count()),
                    annotation: None,
                    cursor: None,
                    answer_text: None,
                })
            }
        },
        DesktopAction::Press { chord } => {
            if mode == ExecutionMode::DryRun {
                return Ok(ExecutionOutcome {
                    summary: format!("[Dry-run] Press {chord}"),
                    annotation: None,
                    cursor: None,
                    answer_text: None,
                });
            }
            check_uipi_allowed(target_hwnd)?;
            set_armed_for_drive(mode == ExecutionMode::Drive);
            let res = press_key_chord(chord);
            set_armed_for_drive(false);
            res?;
            Ok(ExecutionOutcome {
                summary: format!("Pressed {chord}"),
                annotation: None,
                cursor: None,
                answer_text: None,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_permits_safe_apps_and_rejects_arbitrary_shells() {
        assert!(resolve_allowed_app("notepad").is_some());
        assert!(resolve_allowed_app("settings").is_some());
        assert!(resolve_allowed_app("kalkulator").is_some());
        assert!(resolve_allowed_app("powershell -enc evil").is_none());
        assert!(resolve_allowed_app("cmd.exe /c del").is_none());
    }
}
