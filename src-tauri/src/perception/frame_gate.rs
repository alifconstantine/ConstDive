use std::collections::VecDeque;

/// Dense 256x160 luma grid diff gate (adapted from Freefall's FrameGate).
/// Emits a normalized 0..1000 changed bounding box [x, y, w, h] so idle screens
/// skip redundant uploads and stale-target checks know whether pixels moved.
pub const GRID_W: usize = 256;
pub const GRID_H: usize = 160;
const LUMA_DIFF_THRESHOLD: u8 = 12;

#[derive(Debug, Clone)]
pub struct CapturedFrame {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub jpeg_bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// Changed region in normalized 0..1000 coordinates [x, y, w, h], or None if unchanged.
    pub changed_rect: Option<[f64; 4]>,
}

pub struct FrameGate {
    prev_luma: Option<Vec<u8>>,
    seq: u64,
    ring: VecDeque<CapturedFrame>,
    ring_cap: usize,
}

impl FrameGate {
    pub fn new(ring_cap: usize) -> Self {
        Self {
            prev_luma: None,
            seq: 0,
            ring: VecDeque::with_capacity(ring_cap),
            ring_cap: ring_cap.max(2),
        }
    }

    /// Downsamples RGB bytes into a 256x160 luma grid and computes the changed
    /// bounding box in normalized 0..1000 coordinates.
    pub fn evaluate_rgb(
        &mut self,
        rgb: &[u8],
        width: u32,
        height: u32,
    ) -> (u64, Option<[f64; 4]>) {
        self.seq += 1;
        let w = width.max(1) as usize;
        let h = height.max(1) as usize;
        let mut grid = vec![0u8; GRID_W * GRID_H];

        for gy in 0..GRID_H {
            let sy = (gy * h) / GRID_H;
            for gx in 0..GRID_W {
                let sx = (gx * w) / GRID_W;
                let idx = (sy * w + sx) * 3;
                if idx + 2 < rgb.len() {
                    let r = rgb[idx] as u32;
                    let g = rgb[idx + 1] as u32;
                    let b = rgb[idx + 2] as u32;
                    // Rec.601 luma
                    grid[gy * GRID_W + gx] = ((77 * r + 150 * g + 29 * b) >> 8) as u8;
                }
            }
        }

        let changed = match &self.prev_luma {
            None => Some([0.0, 0.0, 1000.0, 1000.0]),
            Some(prev) => {
                let mut min_x = GRID_W;
                let mut min_y = GRID_H;
                let mut max_x = 0usize;
                let mut max_y = 0usize;
                let mut any = false;

                for gy in 0..GRID_H {
                    for gx in 0..GRID_W {
                        let i = gy * GRID_W + gx;
                        if grid[i].abs_diff(prev[i]) >= LUMA_DIFF_THRESHOLD {
                            any = true;
                            min_x = min_x.min(gx);
                            min_y = min_y.min(gy);
                            max_x = max_x.max(gx);
                            max_y = max_y.max(gy);
                        }
                    }
                }

                if any {
                    let x = (min_x as f64 / GRID_W as f64) * 1000.0;
                    let y = (min_y as f64 / GRID_H as f64) * 1000.0;
                    let rw = ((max_x - min_x + 1) as f64 / GRID_W as f64) * 1000.0;
                    let rh = ((max_y - min_y + 1) as f64 / GRID_H as f64) * 1000.0;
                    Some([x, y, rw, rh])
                } else {
                    None
                }
            }
        };

        self.prev_luma = Some(grid);
        (self.seq, changed)
    }

    pub fn push_frame(&mut self, frame: CapturedFrame) {
        if self.ring.len() >= self.ring_cap {
            self.ring.pop_front();
        }
        self.ring.push_back(frame);
    }

    pub fn latest(&self) -> Option<&CapturedFrame> {
        self.ring.back()
    }

    /// Stale-Target Guard (adapted from Freefall FrameHistory.isStale):
    /// Returns true if the source frame is older than 1500 ms AND a newer frame
    /// reports pixel changes intersecting within `radius_norm` of `(norm_x, norm_y)`.
    pub fn is_target_stale(
        &self,
        source_timestamp_ms: u64,
        now_ms: u64,
        norm_x: f64,
        norm_y: f64,
        radius_norm: f64,
    ) -> bool {
        if now_ms.saturating_sub(source_timestamp_ms) <= 1500 {
            return false;
        }
        for frame in self.ring.iter().rev() {
            if frame.timestamp_ms <= source_timestamp_ms {
                break;
            }
            if let Some([rx, ry, rw, rh]) = frame.changed_rect {
                let intersects_x = norm_x + radius_norm >= rx && norm_x - radius_norm <= rx + rw;
                let intersects_y = norm_y + radius_norm >= ry && norm_y - radius_norm <= ry + rh;
                if intersects_x && intersects_y {
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_unchanged_and_changed_regions() {
        let mut gate = FrameGate::new(6);
        let black = vec![0u8; 64 * 64 * 3];
        let (s1, r1) = gate.evaluate_rgb(&black, 64, 64);
        assert_eq!(s1, 1);
        assert!(r1.is_some());

        let (s2, r2) = gate.evaluate_rgb(&black, 64, 64);
        assert_eq!(s2, 2);
        assert!(r2.is_none());

        let mut patched = black.clone();
        // Light up bottom-right quadrant
        for y in 40..56 {
            for x in 40..56 {
                let idx = (y * 64 + x) * 3;
                patched[idx] = 250;
                patched[idx + 1] = 250;
                patched[idx + 2] = 250;
            }
        }
        let (_, r3) = gate.evaluate_rgb(&patched, 64, 64);
        let rect = r3.expect("should detect change");
        assert!(rect[0] > 500.0 && rect[1] > 500.0);
    }

    #[test]
    fn flags_stale_target_when_region_mutated_after_1500ms() {
        let mut gate = FrameGate::new(4);
        gate.push_frame(CapturedFrame {
            seq: 1,
            timestamp_ms: 1000,
            jpeg_bytes: vec![],
            width: 1280,
            height: 720,
            changed_rect: Some([0.0, 0.0, 1000.0, 1000.0]),
        });
        gate.push_frame(CapturedFrame {
            seq: 2,
            timestamp_ms: 2800,
            jpeg_bytes: vec![],
            width: 1280,
            height: 720,
            changed_rect: Some([480.0, 480.0, 60.0, 60.0]),
        });
        assert!(gate.is_target_stale(1000, 3000, 500.0, 500.0, 30.0));
        assert!(!gate.is_target_stale(1000, 3000, 100.0, 100.0, 30.0));
        assert!(!gate.is_target_stale(1000, 2000, 500.0, 500.0, 30.0));
    }
}
