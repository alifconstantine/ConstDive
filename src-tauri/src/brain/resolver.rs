use crate::brain::commands::DesktopAction;
use crate::perception::uia::{score_semantic_match, walk_window_elements};

/// 3-Tier Target Resolver (adapted from Freefall `live/resolve.py`):
/// Tier 1: Local Windows UIA fuzzy match (~ms, $0)
/// Tier 2: Semantic center-point enrichment when model provides `@"Button"` without coords
/// Tier 3: Falls back to Vision 0..1000 coordinates if UIA does not expose the element
pub fn enrich_action_with_uia(action: &mut DesktopAction, target_hwnd: isize) {
    let DesktopAction::Click {
        x,
        y,
        target: Some(query),
        ..
    } = action
    else {
        return;
    };

    if x.is_some() && y.is_some() {
        return;
    }

    if let Ok((_, elements)) = walk_window_elements(target_hwnd) {
        let needle = query
            .trim()
            .trim_start_matches('@')
            .trim_matches('"')
            .to_lowercase();
        let best = elements
            .iter()
            .filter(|e| e.is_enabled && !e.is_password)
            .map(|e| {
                let s = score_semantic_match(
                    &needle,
                    &e.name.to_lowercase(),
                    &e.automation_id.to_lowercase(),
                );
                (s, e)
            })
            .filter(|(s, _)| *s >= 55)
            .max_by_key(|(s, _)| *s);

        if let Some((_, el)) = best {
            let [bx, by, bw, bh] = el.bounds_norm;
            *x = Some((bx + bw / 2.0).clamp(0.0, 1000.0));
            *y = Some((by + bh / 2.0).clamp(0.0, 1000.0));
        }
    }
}
