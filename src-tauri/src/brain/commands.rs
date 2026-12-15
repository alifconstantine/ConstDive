use serde::{Deserialize, Serialize};

pub const MAX_BATCH_STEPS: usize = 8;
pub const MAX_TEXT_CHARS: usize = 5_000;
pub const MAX_SCROLL_DELTA: i32 = 3_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum DesktopAction {
    Click {
        x: Option<f64>,
        y: Option<f64>,
        target: Option<String>,
        #[serde(default)]
        right: bool,
        #[serde(default)]
        double: bool,
    },
    Move {
        x: f64,
        y: f64,
    },
    Drag {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
    },
    Scroll {
        delta_y: i32,
        x: Option<f64>,
        y: Option<f64>,
    },
    Type {
        text: String,
        target: Option<String>,
    },
    Press {
        chord: String,
    },
    Open {
        app: String,
    },
    Wait {
        ms: u64,
    },
    Label {
        x: f64,
        y: f64,
        text: String,
    },
    Box {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        text: Option<String>,
    },
    Line {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        text: Option<String>,
    },
    Circle {
        x: f64,
        y: f64,
        r: f64,
        text: Option<String>,
    },
    Say {
        text: String,
    },
    Done {
        summary: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionBatch {
    pub steps: Vec<DesktopAction>,
}

fn valid_coord(v: f64) -> bool {
    v.is_finite() && (0.0..=1000.0).contains(&v)
}

/// Validates every step in the batch BEFORE step 1 executes (fail-closed contract from Opensky).
pub fn validate_batch(batch: &ActionBatch) -> Result<(), String> {
    if batch.steps.is_empty() {
        return Err("Action batch is empty".into());
    }
    if batch.steps.len() > MAX_BATCH_STEPS {
        return Err(format!(
            "Action batch exceeds maximum of {MAX_BATCH_STEPS} steps"
        ));
    }

    for (i, step) in batch.steps.iter().enumerate() {
        match step {
            DesktopAction::Click { x, y, target, .. } => {
                if target.is_none() && (x.is_none() || y.is_none()) {
                    return Err(format!(
                        "Step {i}: click requires either target or (x, y) coordinates"
                    ));
                }
                if let Some(vx) = x {
                    if !valid_coord(*vx) {
                        return Err(format!("Step {i}: click x out of 0..1000 range"));
                    }
                }
                if let Some(vy) = y {
                    if !valid_coord(*vy) {
                        return Err(format!("Step {i}: click y out of 0..1000 range"));
                    }
                }
            }
            DesktopAction::Move { x, y } => {
                if !valid_coord(*x) || !valid_coord(*y) {
                    return Err(format!("Step {i}: move coordinates out of 0..1000 range"));
                }
            }
            DesktopAction::Drag { x1, y1, x2, y2 } => {
                if !valid_coord(*x1) || !valid_coord(*y1) || !valid_coord(*x2) || !valid_coord(*y2)
                {
                    return Err(format!("Step {i}: drag coordinates out of 0..1000 range"));
                }
            }
            DesktopAction::Scroll { delta_y, x, y } => {
                if delta_y.abs() > MAX_SCROLL_DELTA || *delta_y == 0 {
                    return Err(format!(
                        "Step {i}: scroll delta_y must be non-zero within ±{MAX_SCROLL_DELTA}"
                    ));
                }
                if let (Some(vx), Some(vy)) = (x, y) {
                    if !valid_coord(*vx) || !valid_coord(*vy) {
                        return Err(format!("Step {i}: scroll position out of 0..1000 range"));
                    }
                }
            }
            DesktopAction::Type { text, .. } => {
                if text.is_empty() || text.chars().count() > MAX_TEXT_CHARS {
                    return Err(format!(
                        "Step {i}: type text length must be 1..={MAX_TEXT_CHARS}"
                    ));
                }
            }
            DesktopAction::Press { chord } => {
                if chord.trim().is_empty() || chord.len() > 64 {
                    return Err(format!("Step {i}: invalid key chord"));
                }
            }
            DesktopAction::Open { app } => {
                if app.trim().is_empty() || app.len() > 80 {
                    return Err(format!("Step {i}: invalid app name"));
                }
            }
            DesktopAction::Wait { ms } => {
                if *ms > 10_000 {
                    return Err(format!("Step {i}: wait exceeds 10s limit"));
                }
            }
            DesktopAction::Label { x, y, text } => {
                if !valid_coord(*x) || !valid_coord(*y) || text.trim().is_empty() {
                    return Err(format!("Step {i}: invalid label"));
                }
            }
            DesktopAction::Box { x, y, w, h, .. } => {
                if !valid_coord(*x)
                    || !valid_coord(*y)
                    || *w <= 0.0
                    || *h <= 0.0
                    || *x + *w > 1000.5
                    || *y + *h > 1000.5
                {
                    return Err(format!("Step {i}: box overflows 0..1000 bounds"));
                }
            }
            DesktopAction::Line { x1, y1, x2, y2, .. } => {
                if !valid_coord(*x1) || !valid_coord(*y1) || !valid_coord(*x2) || !valid_coord(*y2)
                {
                    return Err(format!("Step {i}: line coordinates out of 0..1000 range"));
                }
            }
            DesktopAction::Circle { x, y, r, .. } => {
                if !valid_coord(*x) || !valid_coord(*y) || *r <= 0.0 || *r > 500.0 {
                    return Err(format!("Step {i}: invalid circle"));
                }
            }
            DesktopAction::Say { text } => {
                if text.trim().is_empty() {
                    return Err(format!("Step {i}: say text is empty"));
                }
            }
            DesktopAction::Done { .. } => {}
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_overflow_box_and_oversized_batch() {
        let bad_box = ActionBatch {
            steps: vec![DesktopAction::Box {
                x: 900.0,
                y: 100.0,
                w: 200.0,
                h: 50.0,
                text: None,
            }],
        };
        assert!(validate_batch(&bad_box).is_err());

        let too_many = ActionBatch {
            steps: (0..9).map(|_| DesktopAction::Wait { ms: 10 }).collect(),
        };
        assert!(validate_batch(&too_many).is_err());
    }
}
