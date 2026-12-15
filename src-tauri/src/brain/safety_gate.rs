use crate::brain::commands::DesktopAction;
use crate::types::ExecutionMode;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

/// Layered SafetyGate adapted from Freefall (`safety/gate.py`) & Agent-Desktop (`blocked_combo.rs`):
/// 1. Hard-deny destructive shell/filesystem commands & critical OS shortcuts (including supersets).
/// 2. Always-confirm mutating/risky actions (drag, paste Ctrl+V, destructive verbs, external sends).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SafetyVerdict {
    Allow,
    Confirm {
        title: String,
        detail: String,
        reason: String,
        destructive: bool,
        action_summary: String,
    },
    Deny {
        reason: String,
    },
}

static HARD_DENY_PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"(?i)\brm\s+-[a-z]*r[a-z]*f",
        r"(?i)\bdel\s+/[a-z]*s",
        r"(?i)\brd\s+/s\s+/q",
        r"(?i)\bremove-item\b.*-recurse.*-force",
        r"(?i)\bformat\s+[a-z]:",
        r"(?i)\bdiskpart\b",
        r"(?i)\bshutdown\s+/[sr]",
        r"(?i)curl\s+.*\|\s*(sh|bash|iex)",
        r"(?i)\breg\s+delete\b",
    ]
    .into_iter()
    .map(|p| Regex::new(p).expect("valid hard-deny regex"))
    .collect()
});

static CONFIRM_TEXT_PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"(?i)\b(delete|remove|erase|wipe|drop table|truncate)\b",
        r"(?i)\b(pay|purchase|checkout|transfer|wire money)\b",
        r"(?i)\b(send email|publish|post publicly|submit order)\b",
        r"(?i)\b(hapus permanen|kirim pesan|bayar)\b",
    ]
    .into_iter()
    .map(|p| Regex::new(p).expect("valid confirm regex"))
    .collect()
});

fn canonical_chord_set(chord: &str) -> HashSet<String> {
    chord
        .split('+')
        .map(|s| {
            let t = s.trim().to_ascii_lowercase();
            match t.as_str() {
                "control" => "ctrl".into(),
                "option" => "alt".into(),
                "meta" | "super" | "cmd" => "win".into(),
                "return" => "enter".into(),
                "escape" => "esc".into(),
                "del" => "delete".into(),
                other => other.to_string(),
            }
        })
        .filter(|s| !s.is_empty())
        .collect()
}

/// Checks blocked system combos AND any modifier superset (adapted from agent-desktop `blocked_combo.rs`).
pub fn is_blocked_os_chord(chord: &str) -> bool {
    let keys = canonical_chord_set(chord);
    let blocked: &[&[&str]] = &[
        &["alt", "f4"],
        &["win", "l"],
        &["win", "d"],
        &["alt", "tab"],
        &["win", "r"],
        &["win", "x"],
        &["ctrl", "shift", "esc"],
        &["ctrl", "alt", "delete"],
    ];
    blocked
        .iter()
        .any(|combo| combo.iter().all(|k| keys.contains(*k)))
}

pub fn assess_action(action: &DesktopAction, mode: ExecutionMode) -> SafetyVerdict {
    // Dry-run never mutates OS state
    if mode == ExecutionMode::DryRun {
        return SafetyVerdict::Allow;
    }

    match action {
        // Pure visual annotations & communication are always safe
        DesktopAction::Label { .. }
        | DesktopAction::Box { .. }
        | DesktopAction::Line { .. }
        | DesktopAction::Circle { .. }
        | DesktopAction::Say { .. }
        | DesktopAction::Done { .. }
        | DesktopAction::Wait { .. }
        | DesktopAction::Move { .. }
        | DesktopAction::Scroll { .. } => SafetyVerdict::Allow,

        DesktopAction::Open { .. } => SafetyVerdict::Allow,

        DesktopAction::Press { chord } => {
            if is_blocked_os_chord(chord) {
                return SafetyVerdict::Deny {
                    reason: format!("Blocked critical Windows system shortcut: {chord}"),
                };
            }
            let set = canonical_chord_set(chord);
            if set.contains("ctrl") && set.contains("v") {
                return SafetyVerdict::Confirm {
                    title: "Paste clipboard contents?".into(),
                    detail: "ConstDive cannot verify unknown clipboard contents before pasting."
                        .into(),
                    reason: "Always-confirm rule: Paste (Ctrl+V)".into(),
                    destructive: false,
                    action_summary: "paste clipboard".into(),
                };
            }
            if set.contains("shift") && set.contains("delete") {
                return SafetyVerdict::Confirm {
                    title: "Permanently delete selection?".into(),
                    detail: "Shift+Delete bypasses the Windows Recycle Bin.".into(),
                    reason: "Destructive shortcut guardrail".into(),
                    destructive: true,
                    action_summary: "permanently delete".into(),
                };
            }
            SafetyVerdict::Allow
        }

        DesktopAction::Drag { x1, y1, x2, y2 } => SafetyVerdict::Confirm {
            title: "Allow mouse drag operation?".into(),
            detail: format!("Drag from ({x1:.0}, {y1:.0}) to ({x2:.0}, {y2:.0})."),
            reason: "Always-confirm rule: Drag gesture".into(),
            destructive: false,
            action_summary: "drag item".into(),
        },

        DesktopAction::Type { text, .. } => {
            for re in HARD_DENY_PATTERNS.iter() {
                if re.is_match(text) {
                    return SafetyVerdict::Deny {
                        reason: "Blocked destructive system/filesystem command in typed text."
                            .into(),
                    };
                }
            }
            for re in CONFIRM_TEXT_PATTERNS.iter() {
                if re.is_match(text) {
                    return SafetyVerdict::Confirm {
                        title: "Confirm sensitive text input?".into(),
                        detail: format!(
                            "Text contains a sensitive action phrase ({} chars).",
                            text.chars().count()
                        ),
                        reason: "Sensitive text guardrail".into(),
                        destructive: true,
                        action_summary: "type sensitive text".into(),
                    };
                }
            }
            SafetyVerdict::Allow
        }

        DesktopAction::Click { target, .. } => {
            if let Some(name) = target {
                let lower = name.to_ascii_lowercase();
                if lower.contains("delete")
                    || lower.contains("hapus")
                    || lower.contains("empty trash")
                    || lower.contains("send")
                    || lower.contains("kirim")
                    || lower.contains("pay")
                    || lower.contains("purchase")
                {
                    return SafetyVerdict::Confirm {
                        title: format!("Click \"{name}\"?"),
                        detail: "This control appears to trigger a destructive or external action."
                            .into(),
                        reason: "High-risk UI target guardrail".into(),
                        destructive: lower.contains("delete") || lower.contains("hapus"),
                        action_summary: format!("click {name}"),
                    };
                }
            }
            SafetyVerdict::Allow
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_dangerous_os_chords_and_supersets() {
        assert!(is_blocked_os_chord("alt+f4"));
        assert!(is_blocked_os_chord("alt+shift+tab"));
        assert!(is_blocked_os_chord("win+l"));
        assert!(is_blocked_os_chord("ctrl+shift+esc"));
        assert!(!is_blocked_os_chord("ctrl+c"));
    }

    #[test]
    fn denies_destructive_commands_and_confirms_paste() {
        let rm = DesktopAction::Type {
            text: "rm -rf /important".into(),
            target: None,
        };
        assert!(matches!(
            assess_action(&rm, ExecutionMode::Drive),
            SafetyVerdict::Deny { .. }
        ));

        let paste = DesktopAction::Press {
            chord: "ctrl+v".into(),
        };
        assert!(matches!(
            assess_action(&paste, ExecutionMode::Drive),
            SafetyVerdict::Confirm { .. }
        ));

        // DryRun always allows simulation
        assert_eq!(
            assess_action(&rm, ExecutionMode::DryRun),
            SafetyVerdict::Allow
        );
    }
}
