//! Protect the current composition and its candidate area. All geometry is
//! transient, in logical screen points (+Y down). No text enters this module.
use super::pursuit::Field;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Writing(pub [f64; 4]);

impl Writing {
    pub fn covers(self, p: [f64; 2], pad: f64) -> bool {
        let [l, t, r, b] = self.0;
        p[0] + pad > l && p[0] - pad < r && p[1] + pad > t && p[1] - pad < b
    }

    /// A fixed pair of boot coordinates, independent of the ball. A line
    /// can grow for several hundred points before the reader needs to step.
    /// The eyes track every new caret even when the boots remain planted.
    pub fn station(self, field: Field, caret: [f64; 2], previous: Option<[f64; 2]>) -> [f64; 2] {
        let [l, t, r, b] = self.0;
        let [x0, y0, x1, y1] = field.rect;
        let h = field.h;
        let foot = super::iso::FLOOR * h;
        let left = x0 + (0.62 * h).min(0.5 * (x1 - x0));
        let right = (x1 - 0.62 * h).max(left);
        let top = y0 + 1.012 * h - foot;
        let bottom = (y1 - 0.134 * h - foot).max(top);
        let inside = |[x, y]: [f64; 2]| x >= left && x <= right && y >= top && y <= bottom;
        if let Some([x, y]) = previous {
            let c = [x, y - foot];
            if inside(c)
                && !self.covers(c, 0.70 * h)
                && (x - caret[0]).abs() <= (4.4 * h).max(820.)
                && (c[1] - caret[1]).abs() <= (2.65 * h).max(218.)
            {
                return [x, y];
            }
        }
        let y = (caret[1] - 0.455 * h - 9.).clamp(top, bottom);
        let mut best = f64::INFINITY;
        let mut answer = [caret[0].clamp(left, right), y + foot];
        // Leave extra room for the start/stop deadband and the sleeping hood.
        // Fall back to the smallest clean margin on a crowded display.
        for (gap, penalty) in [(0.86 * h, 0.), (0.71 * h, 0.30 * h)] {
            for c in [
                [l - gap, y],
                [r + gap, y],
                [(caret[0] - 0.48 * h).clamp(left, right), t - gap],
                [(caret[0] + 0.48 * h).clamp(left, right), t - gap],
                [(caret[0] - 0.48 * h).clamp(left, right), b + gap],
                [(caret[0] + 0.48 * h).clamp(left, right), b + gap],
            ] {
                if !inside(c) {
                    continue;
                }
                let dx = c[0] - caret[0];
                let dy = c[1] - caret[1];
                let score = dx.hypot(dy * 1.72) + (0.40 * h - dx.abs()).max(0.) + penalty;
                if score < best {
                    best = score;
                    answer = [c[0], c[1] + foot];
                }
            }
        }
        answer
    }

    /// Keep a full start radius between the desired stance and the text
    /// margin so an early braking step still leaves the entire line clear.
    pub fn berth(self, field: Field, p: [f64; 2]) -> [f64; 2] {
        let [l, t, r, b] = self.0;
        let [x0, y0, x1, y1] = field.rect;
        let h = field.h;
        if x1 <= l
            || x0 >= r
            || y1 <= t
            || y0 >= b
            || !self.covers([p[0], p[1] - h * 0.50], h * 1.03)
        {
            return p;
        }
        let x = p[0].clamp(x0 + 0.52 * h, x1 - 0.52 * h);
        let y = p[1].clamp(y0 + 1.11 * h, y1 - 0.08 * h);
        let mut answer = p;
        let mut best = f64::INFINITY;
        for q in [
            [l - 1.04 * h, y],
            [r + 1.04 * h, y],
            [x, t - 0.54 * h],
            [x, b + 1.54 * h],
        ] {
            let valid = q[0] >= x0 + 0.50 * h
                && q[0] <= x1 - 0.50 * h
                && q[1] >= y0 + 1.11 * h
                && q[1] <= y1 - 0.08 * h;
            let dist = (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2);
            if valid && dist < best {
                best = dist;
                answer = q;
            }
        }
        answer
    }
}
