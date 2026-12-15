use crate::brain::commands::{ActionBatch, DesktopAction};
use crate::execution::executor::resolve_allowed_app;
use crate::types::now_ms;

/// Tier-0 Offline Local Fast-Path (adapted from Opensky `commands.js` & `shortcuts.js`).
/// Resolves exact Indonesian & English desktop commands locally in <10ms with
/// ZERO screenshots and $0 API cost, including 15-second scroll follow-up memory.
pub struct LocalFastPath {
    last_scroll_delta: Option<(i32, u64)>,
}

impl LocalFastPath {
    pub fn new() -> Self {
        Self {
            last_scroll_delta: None,
        }
    }

    pub fn try_parse(&mut self, raw: &str) -> Option<ActionBatch> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let lower = trimmed.to_ascii_lowercase();
        let now = now_ms();

        // Contextual 15-second scroll follow-up ("a little more", "more", "lagi", "sedikit lagi")
        if matches!(
            lower.as_str(),
            "a little more" | "more" | "again" | "lagi" | "sedikit lagi"
        ) {
            if let Some((delta, ts)) = self.last_scroll_delta {
                if now.saturating_sub(ts) <= 15_000 {
                    self.last_scroll_delta = Some((delta, now));
                    return Some(ActionBatch {
                        steps: vec![DesktopAction::Scroll {
                            delta_y: delta,
                            x: None,
                            y: None,
                        }],
                    });
                }
            }
        }

        // Scroll commands (EN + ID)
        if matches!(
            lower.as_str(),
            "scroll down" | "gulir ke bawah" | "scroll bawah" | "kebawah"
        ) {
            self.last_scroll_delta = Some((-480, now));
            return Some(ActionBatch {
                steps: vec![DesktopAction::Scroll {
                    delta_y: -480,
                    x: None,
                    y: None,
                }],
            });
        }
        if matches!(
            lower.as_str(),
            "scroll up" | "gulir ke atas" | "scroll atas" | "keatas"
        ) {
            self.last_scroll_delta = Some((480, now));
            return Some(ActionBatch {
                steps: vec![DesktopAction::Scroll {
                    delta_y: 480,
                    x: None,
                    y: None,
                }],
            });
        }

        // Open allowlisted Windows apps (EN + ID)
        if let Some(rest) = lower
            .strip_prefix("open ")
            .or_else(|| lower.strip_prefix("buka "))
        {
            let candidate = rest.trim();
            if resolve_allowed_app(candidate).is_some() {
                return Some(ActionBatch {
                    steps: vec![DesktopAction::Open {
                        app: candidate.to_string(),
                    }],
                });
            }
        }

        // Exact type prefix ("type hello world" / "ketik halo dunia")
        if let Some(rest) = trimmed
            .strip_prefix("type ")
            .or_else(|| trimmed.strip_prefix("Type "))
            .or_else(|| trimmed.strip_prefix("ketik "))
            .or_else(|| trimmed.strip_prefix("Ketik "))
        {
            if !rest.is_empty() {
                return Some(ActionBatch {
                    steps: vec![DesktopAction::Type {
                        text: rest.to_string(),
                        target: None,
                    }],
                });
            }
        }

        // Exact press shortcut ("press ctrl+t")
        if let Some(rest) = lower
            .strip_prefix("press ")
            .or_else(|| lower.strip_prefix("tekan "))
        {
            let chord = rest.trim();
            if !chord.is_empty() {
                return Some(ActionBatch {
                    steps: vec![DesktopAction::Press {
                        chord: chord.to_string(),
                    }],
                });
            }
        }

        // Quick local annotation test ("label 500 500 Check here")
        if let Some(rest) = trimmed
            .strip_prefix("label ")
            .or_else(|| trimmed.strip_prefix("Label "))
        {
            let mut parts = rest.splitn(3, ' ');
            if let (Some(xs), Some(ys), Some(text)) = (parts.next(), parts.next(), parts.next()) {
                if let (Ok(x), Ok(y)) = (xs.parse::<f64>(), ys.parse::<f64>()) {
                    return Some(ActionBatch {
                        steps: vec![DesktopAction::Label {
                            x,
                            y,
                            text: text.trim().to_string(),
                        }],
                    });
                }
            }
        }

        // Common browser & editing shortcuts (EN + ID)
        let mapped_chord = match lower.as_str() {
            "new tab" | "tab baru" => Some("ctrl+t"),
            "close tab" | "tutup tab" => Some("ctrl+w"),
            "reopen tab" | "buka ulang tab" => Some("ctrl+shift+t"),
            "refresh" | "reload" | "muat ulang" => Some("ctrl+r"),
            "go back" | "kembali" => Some("alt+left"),
            "go forward" | "maju" => Some("alt+right"),
            "copy" | "salin" => Some("ctrl+c"),
            "undo" | "urungkan" => Some("ctrl+z"),
            "redo" => Some("ctrl+y"),
            "select all" | "pilih semua" => Some("ctrl+a"),
            "find" | "cari" => Some("ctrl+f"),
            "zoom in" | "perbesar" => Some("ctrl+="),
            "zoom out" | "perkecil" => Some("ctrl+-"),
            "save" | "simpan" => Some("ctrl+s"),
            _ => None,
        };

        if let Some(chord) = mapped_chord {
            return Some(ActionBatch {
                steps: vec![DesktopAction::Press {
                    chord: chord.to_string(),
                }],
            });
        }

        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_bilingual_commands_and_followup() {
        let mut fp = LocalFastPath::new();
        let b1 = fp.try_parse("scroll down").expect("scroll down");
        assert!(matches!(b1.steps[0], DesktopAction::Scroll { delta_y: -480, .. }));

        let b2 = fp.try_parse("sedikit lagi").expect("followup scroll");
        assert!(matches!(b2.steps[0], DesktopAction::Scroll { delta_y: -480, .. }));

        let b3 = fp.try_parse("buka kalkulator").expect("open calc");
        assert!(matches!(b3.steps[0], DesktopAction::Open { .. }));

        let b4 = fp.try_parse("tab baru").expect("new tab");
        assert!(matches!(b4.steps[0], DesktopAction::Press { ref chord } if chord == "ctrl+t"));

        assert!(fp.try_parse("summarize the spreadsheet on my screen").is_none());
    }
}
