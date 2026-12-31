//! A tiny, reversible idle displacement in logical pixels. The cursor itself
//! is never moved. Input cancels this entirely on its first presented frame.
use super::ease;

/// Signed squeeze and damped rebound, measured from actual limb contact.
pub(super) fn impact(age: f64, amount: f64) -> f64 {
    if !(-0.05..0.23).contains(&age) {
        return 0.;
    }
    if age < 0. {
        return amount * ease((age + 0.05) / 0.05);
    }
    amount * (-13. * age).exp() * (age * 39.).cos() * (1. - ease((age - 0.155) / 0.075))
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Tug {
    pub offset: [f64; 2],
    pub squash: f64,
    pub grip: f64,
    pub step: f64,
}

fn pulse(t: f64, start: f64, crest: f64, end: f64) -> f64 {
    ease((t - start) / (crest - start)) * (1. - ease((t - crest) / (end - crest)))
}

pub fn radius(points: f64) -> f64 {
    (3.15 + 0.063 * points).clamp(5.6, 20.5)
}

pub fn diameter(points: f64) -> f64 {
    radius(points) * 2.
}

/// Integrate no-slip rolling in the ground frame. The spin axis is the
/// cross product of the up vector and the displacement. The body and the
/// light are independent, so a moving seam never drags the highlight.
pub struct Spin {
    old: Option<[f64; 2]>,
    q: [f64; 4],
}
impl Default for Spin {
    fn default() -> Self {
        Self {
            old: None,
            q: [0., 0., 0., 1.],
        }
    }
}
impl Spin {
    pub fn follow(&mut self, pos: [f64; 2], radius: f64) -> [f32; 4] {
        let p = self.old.replace(pos).unwrap_or(pos);
        let dx = pos[0] - p[0];
        let dz = (pos[1] - p[1]) / super::iso::SIN;
        let length = dx.hypot(dz);
        if length > 1e-8 {
            let (s, c) = (0.5 * length / radius).sin_cos();
            let a = dz * s / length;
            let b = -dx * s / length;
            let [x, y, z, w] = self.q;
            let q = [
                c * x + a * w - b * y,
                c * y + b * x - a * z,
                c * z + b * w + a * y,
                c * w - a * x - b * z,
            ];
            let k = q.iter().map(|n| n * n).sum::<f64>().sqrt().recip();
            self.q = q.map(|v| v * k);
        }
        self.q.map(|v| v as f32)
    }
}

pub fn tug(t: f64, side: i8, h: f64, ball_radius: f64) -> Tug {
    // First hook, elastic return, second attempt and a little overshoot.
    let first = pulse(t, 0.276, 0.416, 0.504);
    let next = pulse(t, 0.672, 0.759, 0.843);
    let rebound = pulse(t, 0.47, 0.519, 0.602) + pulse(t, 0.82, 0.87, 0.932);
    let pull = first + 0.86 * next;
    let contact = pulse(t, 0.233, 0.277, 0.336) + pulse(t, 0.638, 0.68, 0.72);
    let radius = (ball_radius * 0.58).min(h * 0.048).min(6.96);
    let reach = |start, grasp, release, end| {
        ease((t - start) / (grasp - start)) * (1. - ease((t - release) / (end - release)))
    };
    Tug {
        offset: [
            -side as f64 * radius * (0.82 * pull - 0.38 * rebound),
            -radius * (0.55 * pull + 0.28 * rebound - 0.15 * contact),
        ],
        squash: 0.155 * contact - 0.071 * pull + 0.064 * rebound,
        grip: reach(0.126, 0.252, 0.432, 0.555) + reach(0.556, 0.661, 0.779, 0.904),
        step: reach(0.06, 0.245, 0.437, 0.599).max(reach(0.483, 0.657, 0.78, 0.985)),
    }
}

/// A symmetric 2x2 stretch, a waist/cleft field and a volume adjustment.
/// Coordinates are screen aligned, so a resize handle never spins with
/// the painted star. An unknown or private system cursor stays spherical.
fn contour(kind: u8) -> [f64; 4] {
    match kind {
        1 => [-0.39, 0., 0.63, -0.035], // text
        2 => [0.038, 0., -0.86, 0.095], // link
        3 => [0.46, 0., 0.08, 0.056],   // horizontal resize
        4 => [-0.46, 0., 0.08, 0.056],
        5 => [0., 0.445, 0., 0.048], // NW-SE
        6 => [0., -0.445, 0., 0.048],
        7 => [0.08, 0., 0., 0.18],      // open hand
        8 => [0.19, 0., 0., -0.11],     // closed hand
        9 => [0., 0., 0., -0.33],       // precise crosshair
        10 => [0.39, 0., 0.63, -0.035], // vertical writing
        _ => [0.; 4],
    }
}

#[derive(Default)]
pub(super) struct Liquid {
    source: [f64; 4],
    target: [f64; 4],
    start: Option<f64>,
}
impl Liquid {
    pub fn shape(&mut self, kind: u8, t: f64) {
        let target = contour(kind);
        if self.target != target && t.is_finite() {
            self.source = self.at(t);
            self.target = target;
            self.start = Some(t);
        }
    }
    fn at(&self, t: f64) -> [f64; 4] {
        let Some(begin) = self.start else {
            return self.target;
        };
        let time = (t - begin).clamp(0., 0.36);
        if time >= 0.36 {
            return self.target;
        }
        // Closed-form response of a damped spring with zero initial speed.
        let (s, c) = (time * 23.).sin_cos();
        let k = (-18. * time).exp() * (c + 18. / 23. * s);
        std::array::from_fn(|i| self.target[i] + (self.source[i] - self.target[i]) * k)
    }
    pub fn sample(&mut self, t: f64) -> [f32; 4] {
        if self.start.is_some_and(|begin| t - begin >= 0.36) {
            self.start = None;
        }
        self.at(t).map(|v| v as f32)
    }
    pub fn active(&self) -> bool {
        self.start.is_some()
    }
}
