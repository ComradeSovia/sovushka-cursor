//! Runtime IK in the original Y-up skin space. Screen goals are in character
//! heights. Each correction is a rigid rotation around an existing joint.
use super::{ease, Clip, Pose, Sample, GAZE, HEAD, JOINTS, LASHES};
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Default, Debug)]
struct V(f64, f64, f64);
impl Add for V {
    type Output = Self;
    fn add(self, v: Self) -> Self {
        Self(self.0 + v.0, self.1 + v.1, self.2 + v.2)
    }
}
impl Sub for V {
    type Output = Self;
    fn sub(self, v: Self) -> Self {
        Self(self.0 - v.0, self.1 - v.1, self.2 - v.2)
    }
}
impl Mul<f64> for V {
    type Output = Self;
    fn mul(self, k: f64) -> Self {
        Self(self.0 * k, self.1 * k, self.2 * k)
    }
}
impl V {
    fn dot(self, v: Self) -> f64 {
        self.0 * v.0 + self.1 * v.1 + self.2 * v.2
    }
    fn cross(self, v: Self) -> Self {
        Self(
            self.1 * v.2 - self.2 * v.1,
            self.2 * v.0 - self.0 * v.2,
            self.0 * v.1 - self.1 * v.0,
        )
    }
    fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
    fn unit(self) -> Self {
        self * (1. / self.len().max(1e-10))
    }
    fn mix(self, b: Self, w: f64) -> Self {
        self + (b - self) * w
    }
    fn perpendicular(self, d: Self) -> Self {
        let v = self - d * self.dot(d);
        if v.dot(v) > 1e-10 {
            v.unit()
        } else {
            d.cross(if d.0.abs() < 0.8 {
                V(1., 0., 0.)
            } else {
                V(0., 1., 0.)
            })
            .unit()
        }
    }
}

const CENTRE: V = V(0., 0., 0.064);
const UP: V = V(0., 1., 0.);
const FORWARD: V = V(0., 0., 1.);

/// Locations from the bind mesh. Tips are fully weighted source vertices,
/// not joints extrapolated beyond the silhouette.
fn wing(sign: i8) -> (usize, [V; 4]) {
    if sign > 0 {
        (
            18,
            [
                V(0.076, -0.014, 0.039),
                V(0.157, -0.15, 0.019),
                V(0.215, -0.257, -0.021),
                V(0.2334829, -0.367306, -0.0683608),
            ],
        )
    } else {
        (
            8,
            [
                V(-0.066, -0.014, 0.071),
                V(-0.149, -0.15, 0.071),
                V(-0.207, -0.257, 0.051),
                V(-0.2357277, -0.3671972, 0.0041448),
            ],
        )
    }
}
impl Pose {
    fn col(&self, j: usize, c: usize) -> V {
        let i = 4 + 12 * j + c;
        V(
            self.motion[i] as f64,
            self.motion[i + 4] as f64,
            self.motion[i + 8] as f64,
        )
    }
    fn put(&mut self, j: usize, c: usize, v: V) {
        let i = 4 + 12 * j + c;
        self.motion[i] = v.0 as f32;
        self.motion[i + 4] = v.1 as f32;
        self.motion[i + 8] = v.2 as f32;
    }
    fn at(&self, j: usize, q: V) -> V {
        self.col(j, 0) * q.0 + self.col(j, 1) * q.1 + self.col(j, 2) * q.2 + self.col(j, 3)
    }
    fn camera(&self, p: V) -> V {
        let [c, s, a, b] = self.view.map(f64::from);
        let z = p.2 * c - p.0 * s;
        V(p.0 * c + p.2 * s, p.1 * a - z * b, p.1 * b + z * a)
    }
    fn world(&self, p: V) -> V {
        let [c, s, a, b] = self.view.map(f64::from);
        let z = p.2 * a - p.1 * b;
        V(p.0 * c - z * s, p.1 * a + p.2 * b, p.0 * s + z * c)
    }
    fn align(&mut self, j: usize, old: V, new: V, u: V, v: V) {
        let a = u.unit();
        let b = v.unit();
        let ax = a.cross(b);
        let den = 1. + a.dot(b);
        for col in 0..4 {
            let p = if col == 3 {
                self.col(j, col) - old
            } else {
                self.col(j, col)
            };
            let q = if den < 1e-7 {
                let n = FORWARD.perpendicular(a);
                n * (2. * p.dot(n)) - p
            } else {
                let t = ax.cross(p);
                p + t + ax.cross(t) * (1. / den)
            };
            self.put(j, col, if col == 3 { q + new } else { q });
        }
    }
    fn bank(&mut self, radians: f64) {
        if radians.abs() < 0.00001 {
            return;
        }
        let (s, c) = radians.sin_cos();
        let a = self.world(UP);
        let b = self.world(V(-s, c, 0.));
        for j in 0..JOINTS {
            self.align(j, CENTRE, CENTRE, a, b);
        }
    }
    /// Unproject the centre one radius above the floor, then touch the
    /// close hemisphere. The toe and wing land at different 3D points.
    /// A zero radius is a free screen handle in the animation inspector.
    fn aim(&self, root: V, screen: [f64; 2], reach: f64, radius: f64, normal: V) -> V {
        let path = if radius > 0. {
            let [c, s, cp, sp] = self.view.map(f64::from);
            let z = (screen[1] + (radius - 0.5) * cp) / sp.max(0.1);
            let yaw = |q: V| V(q.0 * c - q.2 * s, q.1, q.2 * c + q.0 * s);
            let delta = CENTRE + yaw(V(screen[0], radius - 0.5, z)) - root;
            let mut n = yaw(normal.unit());
            // Intersect the actual sphere with the limb's reach. Slide
            // along the surface instead of stopping in midair at large sizes.
            if (delta + n * radius).len() > reach {
                let d = delta.len();
                let axis = delta.unit() * -1.;
                let cap = ((d * d + radius * radius - reach * reach) / (2. * d * radius).max(1e-8))
                    .clamp(-1., 1.);
                n = axis * cap + n.perpendicular(axis) * (1. - cap * cap).sqrt();
            }
            delta + n * radius
        } else {
            let r = self.camera(root - CENTRE);
            let orthogonal = V(screen[0] - r.0, -screen[1] - r.1, 0.);
            let span = (reach * reach - orthogonal.dot(orthogonal)).max(0.).sqrt();
            self.world(orthogonal + FORWARD * (0.133 - r.2).clamp(-span, span))
        };
        root + path * (reach / path.len().max(reach))
    }
    /// Lower the hips while keeping both authored boot transforms. The
    /// scarf, hood and bag follow the chest, with a smaller nod at the neck.
    fn brace(&mut self, drop: f64, angle: f64) {
        if drop < 1e-6 && angle < 1e-6 {
            return;
        }
        let offset = UP * -drop;
        for sign in [-1, 1] {
            let (j, rest) = Self::leg(sign);
            let a = self.at(j, rest[0]);
            let b = self.at(j + 2, rest[1]);
            let c = self.at(j + 3, rest[2]);
            let hip = a + offset;
            let knee = hinge(
                hip,
                c,
                V(0.13 * sign as f64, 0., 1.),
                (b - a).len(),
                (c - b).len(),
            );
            self.align(j, a, hip, b - a, knee - hip);
            self.align(j + 1, a, hip, b - a, knee - hip);
            self.align(j + 2, b, knee, c - b, c - knee);
        }
        let waist = self.at(1, V(0.003, -0.195, 0.078));
        let (s, c) = angle.sin_cos();
        for j in 0..JOINTS {
            if !matches!(j, 11..=14 | 21..=24) {
                self.align(j, waist, waist + offset, UP, V(0., c, s));
            }
        }
        if angle > 1e-6 {
            let neck = self.at(HEAD, V(0.005, 0.054, 0.058));
            let (sn, cn) = (-0.65 * angle).sin_cos();
            for j in [4, 7, 16, 17, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35] {
                self.align(j, neck, neck, UP, V(0., cn, sn));
            }
        }
    }
    fn reach(&mut self, sign: i8, screen: [f64; 2], amount: f64, grip: bool, radius: f64) {
        if amount <= 0. {
            return;
        }
        let (j, rest) = wing(sign);
        let [a, b, c, d] = std::array::from_fn(|i| self.at(j + i.min(2), rest[i]));
        let (l, m, n) = ((b - a).len(), (c - b).len(), (d - c).len());
        let target = self.aim(
            a,
            screen,
            (l + m + n) * 0.998,
            radius,
            if grip {
                V(0.9 * sign as f64, 0.42, -0.1)
            } else {
                V(-0.355 * sign as f64, 0.83, -0.4)
            },
        );
        self.fold_to(
            sign,
            target,
            amount,
            self.world(V(sign as f64 * 0.93, 0.12, 1.)),
        );
    }
    fn fold_to(&mut self, sign: i8, target: V, amount: f64, pole: V) {
        if amount <= 0. {
            return;
        }
        let (j, rest) = wing(sign);
        let [a, b, c, d] = std::array::from_fn(|i| self.at(j + i.min(2), rest[i]));
        let (l, m, n) = ((b - a).len(), (c - b).len(), (d - c).len());
        let delta = target - a;
        let radius = (l + m + n) * 0.998;
        let end = d.mix(a + delta * (radius / delta.len().max(radius)), amount);
        let v = end - a;
        let range = v.len();
        if range < 1e-6 {
            return;
        }
        let min_fold = (range - l).abs().max((m - n).abs());
        let fold = (m + n - 0.24 * (l + m + n - range))
            .clamp(min_fold, (m + n).min(range + l).max(min_fold));
        let elbow = hinge(a, end, pole, l, fold);
        let wrist = hinge(elbow, end, pole, m, n);
        // Fade in the bend as well as the endpoint to preserve the original
        // silhouette before contact. Re-normalize each segment after mixing.
        let w = ease(amount * 1.35);
        let mid = a + (b.mix(elbow, w) - a).unit() * l;
        let tip = mid + ((c - b).mix(wrist - elbow, w)).unit() * m;
        let last = tip + ((d - c).mix(end - wrist, w)).unit() * n;
        self.align(j, a, a, b - a, mid - a);
        self.align(j + 1, b, mid, c - b, tip - mid);
        self.align(j + 2, c, tip, d - c, last - tip);
    }
    // The exact toe vertices are fully weighted to each boot, independent
    // of the camera. See check_geometry.py for a separate mesh projection.
    fn leg(sign: i8) -> (usize, [V; 4]) {
        let s = sign as f64;
        let x = 0.003 + 0.046 * s;
        let toe = if sign > 0 {
            V(0.041949663, -0.495544702, 0.157178730)
        } else {
            V(-0.034538943, -0.495743632, 0.157434687)
        };
        (
            if sign > 0 { 21 } else { 11 },
            [
                V(0.003 + 0.043 * s, -0.195, 0.078),
                V(x, -0.279, 0.074),
                V(x, -0.388, 0.062),
                toe,
            ],
        )
    }
    #[cfg(test)]
    pub(super) fn shell_gap(&self, s: Sample, sign: i8, boot: bool) -> f64 {
        let tip = if boot {
            let (j, rest) = Self::leg(sign);
            self.at(j + 3, rest[3])
        } else {
            let (j, rest) = wing(sign);
            self.at(j + 2, rest[3])
        };
        let [c, u, cp, sp] = self.view.map(f64::from);
        let q = tip - CENTRE;
        let x = c * q.0 + u * q.2;
        let z = c * q.2 - u * q.0;
        let depth = (s.target[1] + (s.radius - 0.5) * cp) / sp;
        V(x - s.target[0], q.1 + 0.5 - s.radius, z - depth).len() - s.radius
    }
    pub fn boot_tip(&self, sign: i8) -> [f64; 2] {
        let (j, rest) = Self::leg(sign);
        let p = self.camera(self.at(j + 3, rest[3]) - CENTRE);
        [p.0, -p.1]
    }
    fn kick(&mut self, sign: i8, screen: [f64; 2], amount: f64, radius: f64) {
        if amount <= 0. {
            return;
        }
        let (j, rest) = Self::leg(sign);
        let a = self.at(j, rest[0]);
        let b = self.at(j + 2, rest[1]);
        let c = self.at(j + 3, rest[2]);
        let d = self.at(j + 3, rest[3]);
        let (l, m, n) = ((b - a).len(), (c - b).len(), (d - c).len());
        // Solve ankle and knee on successive spheres. Preserve the authored
        // toe pitch as far as the two short leg segments permit.
        let aim = self.aim(
            a,
            screen,
            0.997 * (l + m + n),
            radius,
            V(-0.71 * sign as f64, 0.28, -0.64),
        );
        let end = d.mix(aim, amount);
        let r = (end - a).len();
        if r < 0.00001 {
            return;
        }
        let lower = (r - n).abs().max((l - m).abs());
        let upper = (r + n).min(l + m).max(lower);
        let length = (end + (c - d) - a).len().clamp(lower, upper);
        let ankle = hinge(a, end, c - d, length, n);
        let knee = hinge(a, ankle, V(sign as f64 * 0.19, 0., 1.), l, m);
        let w = ease(amount * 1.35);
        let mid = a + (b.mix(knee, w) - a).unit() * l;
        let heel = mid + (c - b).mix(ankle - knee, w).unit() * m;
        let point = heel + (d - c).mix(end - ankle, w).unit() * n;
        self.align(j, a, a, b - a, mid - a);
        self.align(j + 1, b, mid, b - a, mid - a);
        self.align(j + 2, b, mid, c - b, heel - mid);
        self.align(j + 3, c, heel, d - c, point - heel);
    }
    /// Project the actual striking feather for diagnostics and pose tests.
    pub fn wing_tip(&self, sign: i8) -> [f64; 2] {
        let (j, rest) = wing(sign);
        let p = self.camera(self.at(j + 2, rest[3]) - CENTRE);
        [p.0, -p.1]
    }
    fn perform(&mut self, s: Sample) {
        use crate::Act;
        let side = s.side;
        let sign = f64::from(side);
        let f = s.performance.phase();
        let hold = |a: f64, b: f64, c: f64, d: f64| {
            ease((f - a) / (b - a)) * (1. - ease((f - c) / (d - c)))
        };
        match s.performance.act {
            Act::Proud => {
                for k in [-1, 1] {
                    let flank = self.at(1, V(0.003 + 0.101 * k as f64, -0.166, 0.082));
                    self.fold_to(
                        k,
                        flank,
                        hold(0.07, 0.23, 0.78, 0.99),
                        V(k as f64, 0.1, 0.21),
                    );
                }
            }
            Act::Whew | Act::Grumble => {
                let hat = s.performance.act == Act::Whew;
                let bob = if hat {
                    0.016 * (f * 46.).sin()
                } else {
                    0.013 * (f * 35.).sin()
                };
                let (aim, weight) = if hat {
                    (
                        V(sign * 0.154, 0.242 + bob, 0.143),
                        hold(0.545, 0.68, 0.845, 0.98),
                    )
                } else {
                    (
                        V(0.005 + sign * (0.068 + bob), 0.168 + 0.5 * bob, 0.191),
                        hold(0.015, 0.215, 0.51, 0.69),
                    )
                };
                let target = self.at(HEAD, aim);
                self.fold_to(side, target, weight, V(sign * 0.83, -0.3, 1.));
            }
            Act::Stalk => {
                let grab = crate::personality::catch_weight(s.performance);
                for k in [-1, 1] {
                    self.reach(k, s.target, grab, true, s.radius);
                }
                if f < 0.67 {
                    self.look(s);
                }
            }
            Act::Letter => self.letter(s),
            _ => {}
        }
    }
    fn nest(&mut self, s: Sample) {
        let tilt = s.clip.recline(s.age);
        let slide = ease((tilt - 0.045) / 0.70);
        if slide < 0.0001 {
            return;
        }
        let side = s.performer() as f64;
        let bag = self.at(5, V(0.081, -0.151, 0.154));
        let pillow = CENTRE + V(0.282 * side, -0.441, 0.116);
        let start = 0.1 + 0.9 * slide;
        // Ease the original attached bag into the coat and transfer its
        // weight to the compressed leather mesh before the hood settles.
        let tucked = self.at(1, V(0.054, -0.15, 0.105));
        for i in 0..4 {
            let origin = if i == 3 { tucked } else { V::default() };
            self.put(5, i, self.col(5, i).mix(origin, 0.93 * slide));
        }
        let (sn, cs) = (-0.2 * side).sin_cos();
        self.motion[1] = (self.motion[1] as i32 | 512) as f32;
        self.put(35, 0, V(cs, 0., sn) * start);
        self.put(35, 1, UP * start);
        self.put(35, 2, V(-sn, 0., cs) * start);
        let parcel = bag.mix(pillow, slide) + UP * (0.44 * slide * (1. - slide));
        self.put(35, 3, parcel);
        let place = ease(slide / 0.22) * (1. - ease((slide - 0.64) / 0.36));
        self.fold_to(
            s.performer(),
            parcel + V(-0.1 * side, 0.02, 0.05),
            place,
            V(-side, -0.5, 0.8),
        );
        let neck = self.at(HEAD, V(0.005, 0.054, 0.058));
        let angle = 0.212 * side * ease((tilt - 0.41) / 0.59);
        let (sn, cs) = angle.sin_cos();
        for j in [4, 7, 16, 17, 26, 27, 28, 29, 30, 31, 32, 33, 34] {
            self.align(j, neck, neck, UP, V(-sn, cs, 0.));
        }
        if let Some(target) = s.cuddle {
            let z = (target[1] + (s.radius - 0.5) * crate::iso::COS) / crate::iso::SIN;
            let [c, u, _, _] = self.view.map(f64::from);
            let ball = CENTRE + V(target[0] * c - z * u, s.radius - 0.5, z * c + target[0] * u);
            let wrap = ease((tilt - 0.30) / 0.69);
            for k in [-1, 1] {
                let lower = k == s.performer();
                let aim = ball
                    + V(if lower { -side * 0.67 } else { side * 0.72 }, 0.47, 0.53).unit()
                        * s.radius;
                let pole = V(-side, if lower { -0.20 } else { 0.25 }, 0.28);
                self.fold_to(k, aim, wrap, pole);
            }
        }
    }
    fn letter(&mut self, s: Sample) {
        let f = s.performance.phase();
        let appear = ease((f - 0.085) / 0.105) * (1. - ease((f - 0.82) / 0.115));
        if appear <= 0.001 {
            return;
        }
        let sign = s.side as f64;
        let hold = ease((f - 0.11) / 0.135) * (1. - ease((f - 0.74) / 0.164));
        let wind = ease((f - 0.272) / 0.108) * (1. - ease((f - 0.608) / 0.154));
        let free = ease((f - 0.301) / 0.112) * (1. - ease((f - 0.441) / 0.108));
        let bob = (f * 31.).sin();
        let bag = self.at(5, V(0.092, -0.140, 0.193));
        let chest = self.at(2, V(0., -0.094, 0.307));
        let flutter = self.world(V(
            sign * (0.312 + 0.117 * free),
            0.076 + 0.114 * free + 0.04 * bob,
            0.282,
        ));
        let paper = bag.mix(chest, hold).mix(CENTRE + flutter, wind);
        // Read the seal, track the drifting envelope, then look at the
        // satchel as the letter goes back. Use its actual projected center.
        let screen = self.camera(paper - CENTRE);
        self.look(Sample {
            gaze: Some([screen.0, -screen.1]),
            ..s
        });
        let (sn, cs) = (sign * (0.15 + wind * (0.36 * bob - 0.31))).sin_cos();
        let (st, ct) = (0.23 * wind * (f * 24.).sin()).sin_cos();
        let right = self.world(V(cs, sn, 0.));
        let top = self.world(V(-sn * ct, cs * ct, st));
        let out = right.cross(top);
        let weight = (1. - free) * appear;
        for k in [-1, 1] {
            let grasp = paper + right * (k as f64 * 0.092) - top * 0.029 - out * 0.009;
            let reach = if k == s.side { 1. } else { 1. - wind };
            self.fold_to(
                k,
                grasp,
                weight * reach,
                self.world(V(k as f64, -0.46, 0.91)),
            );
        }
        // Joint 35 is free in the native renderers. They attach all six
        // expression patches to the head directly, even during a squeeze.
        self.motion[1] = (self.motion[1] as i32 | 256) as f32;
        for (c, v) in [right, top, out].into_iter().enumerate() {
            self.put(35, c, v * appear);
        }
        self.put(35, 3, paper);
    }
    // Close the sculpted upper lashes in the current head space. A stepped
    // facial expression must not inherit half of the previous blink.
    pub(super) fn eyelids(&mut self) {
        let mask = self.motion[1] as u32;
        for (i, (j, bits, shift)) in LASHES.into_iter().enumerate() {
            let closed = mask & bits != 0;
            let mut end = self.col(HEAD, 3);
            if closed {
                self.put(GAZE[i], 3, end);
                for (axis, amount) in shift.into_iter().enumerate() {
                    end = end + self.col(HEAD, axis) * amount as f64;
                }
            }
            self.put(j, 3, end);
        }
    }
    // The spine banks into a turn. The head leads it independently, with
    // all hats, tufts, lashes and mouth geometry following the same pivot.
    fn guide(&mut self, s: Sample) {
        if !s.guided
            || s.clip.rolling()
            || matches!(
                s.clip,
                Clip::Sleep | Clip::Stumble | Clip::Wake | Clip::Glance
            )
        {
            return;
        }
        let walking = s.clip.moving() || s.coasting;
        let [gx, gy] = s.gaze.unwrap_or(s.target);
        let attention = if matches!(
            s.clip,
            Clip::Preen | Clip::Stretch | Clip::Tilt | Clip::Peek
        ) {
            0.54
        } else if s.clip.striking() {
            0.36
        } else {
            1.
        };
        let angle = if s.pull > 0.001 {
            (s.lead * 0.58 - s.bank * 0.084).clamp(-0.49, 0.49)
        } else if walking {
            s.lead * 0.62
        } else if s.reading {
            let focus = gx.atan2((gy + 0.15).hypot(1.7));
            (focus * 0.80 - s.side as f64 * 0.41).clamp(-0.51, 0.51)
        } else {
            (gx * 0.86 - s.side as f64 * 0.21).clamp(-0.54, 0.54) * attention
        };
        let tilt = if walking {
            -0.07 + 0.095 * s.velocity[1].tanh()
        } else if s.reading {
            // Soften the vertical turn across a long line. The whole head
            // follows line changes, while the pupils resolve the exact point.
            (-0.28 + 0.63 * (gy + 0.14).atan2(gx.hypot(0.62))).clamp(-0.58, 0.29)
        } else {
            ((gy + 0.034).clamp(-0.74, 0.75) * 0.328
                - if matches!(s.clip, Clip::Tap | Clip::Kick | Clip::Hold | Clip::Tug) {
                    0.
                } else {
                    0.235
                })
                * attention
        };
        let (sy, cy) = angle.sin_cos();
        let (st, ct) = tilt.sin_cos();
        let neck = self.at(HEAD, V(0.005, 0.054, 0.058));
        let aim = V(sy * ct, -st, cy * ct);
        for j in [4, 7, 16, 17, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35] {
            self.align(j, neck, neck, FORWARD, aim);
        }
        if (walking || s.pull > 0.001) && s.bank.abs() > 0.0001 {
            let waist = self.at(2, V(0.003, -0.105, 0.061));
            let (sin, cos) = (s.bank * 0.158).sin_cos();
            let lean = V(sin, cos, 0.);
            for j in 2..JOINTS {
                if !matches!(j, 11..=14 | 21..=24) {
                    self.align(j, waist, waist, UP, lean);
                }
            }
        }
    }

    fn look(&mut self, s: Sample) {
        let mask = self.motion[1] as u32;
        if mask & 33 != 0
            || matches!(
                s.clip,
                Clip::Sleep | Clip::Roll | Clip::Curl | Clip::Rise | Clip::Glance | Clip::Wake
            )
        {
            return;
        }
        let (x, y) = if s.clip == Clip::Stumble {
            (-0.003 * s.performer() as f64 * (s.age * 16.).cos(), 0.003)
        } else {
            // Invert the projected head axes. A tilted head must not send
            // the pupils in the wrong screen direction. Dampen at the centre.
            let [gx, gy] = s.gaze.unwrap_or(s.target);
            let head = self.camera(self.at(HEAD, V(0.005, 0.17, 0.157)) - CENTRE);
            let dx = gx - head.0;
            let dy = -gy - head.1;
            let r = dx.hypot(dy).max(0.055);
            let a = self.camera(self.col(HEAD, 0));
            let b = self.camera(self.col(HEAD, 1));
            let x = (a.0 * dx + a.1 * dy) / a.0.hypot(a.1).max(0.30);
            let y = (b.0 * dx + b.1 * dy) / b.0.hypot(b.1).max(0.30);
            let scale = if s.reading { 1.13 } else { 1. };
            (0.0114 * scale * x / r, 0.0084 * scale * y / r)
        };
        let shift = self.col(HEAD, 0) * x + self.col(HEAD, 1) * y;
        for (i, j) in GAZE.into_iter().enumerate() {
            if mask & LASHES[i].1 != 0 {
                continue;
            }
            let goal = self.col(HEAD, 3) + shift;
            self.put(j, 3, self.col(j, 3).mix(goal, 0.84));
        }
    }
}

fn hinge(a: V, end: V, pole: V, l: f64, m: f64) -> V {
    let delta = end - a;
    let r = delta.len().max(1e-8);
    let direction = delta * (1. / r);
    let along = ((r * r + l * l - m * m) / (2. * r)).clamp(-l, l);
    let height = (l * l - along * along).max(0.).sqrt();
    a + direction * along + pole.perpendicular(direction) * height
}

/// Exact damped oscillator for a constant load over one presentation interval.
/// A stopped or suspended animation needs no background simulation.
#[derive(Default)]
struct Spring {
    x: f64,
    v: f64,
}
impl Spring {
    fn step(&mut self, dt: f64, target: f64, decay: f64, rate: f64) -> f64 {
        let error = self.x - target;
        let (sn, cs) = (dt * rate).sin_cos();
        let k = (-dt * decay).exp();
        self.x = target + k * (error * cs + (self.v + decay * error) * sn / rate);
        self.v = k
            * (self.v * cs - (decay * self.v + (rate * rate + decay * decay) * error) * sn / rate);
        self.x
    }
}
#[derive(Default)]
struct Cloth {
    last: Option<[f64; 4]>,
    hair: Spring,
    bag: Spring,
    tufts: Spring,
    ribbon: Spring,
    scarf: Spring,
}
#[derive(Default)]
pub(super) struct Solver {
    planted: [Option<[f64; 2]>; 2],
    reading_focus: Option<[f64; 2]>,
    neck_focus: Option<[f64; 2]>,
    material: Cloth,
    stance: Option<Clip>,
}
impl Solver {
    pub(super) fn costume(&mut self, p: &mut Pose, s: Sample, dt: f64) {
        let cloth = &mut self.material;
        if !s.secondary || s.clip.napping() || s.clip.rolling() || s.clip == Clip::Blink {
            *cloth = Cloth::default();
            return;
        }
        let yaw = f64::from(p.view[1]).atan2(f64::from(p.view[0]));
        let neck = p.at(HEAD, V(0.005, 0.26, 0.114));
        let state = [yaw, neck.0, neck.1, s.velocity[0]];
        if dt > 0.145 || cloth.last.is_none() {
            *cloth = Cloth {
                last: Some(state),
                ..Default::default()
            };
            return;
        }
        let [last, x, y, velocity] = cloth.last.replace(state).unwrap();
        let scale = dt.max(1. / 240.).recip();
        let turn = (crate::pursuit::turn(yaw - last) * scale * 0.095).clamp(-1., 1.);
        let lean = ((neck.0 - x) * scale * 0.9).clamp(-1., 1.);
        let bump = ((neck.1 - y) * scale).clamp(-1., 1.);
        let surge = ((s.velocity[0] - velocity) * scale * 0.037).clamp(-1., 1.);
        let speed = (s.velocity[0].hypot(s.velocity[1] / crate::iso::SIN) / 3.2)
            .min(1.)
            .max(s.pull);
        let lateral = (turn * 0.75 + s.bank * 0.42 + surge * 0.36).clamp(-1., 1.);
        let flick = cloth
            .tufts
            .step(dt, 0.22 * lean - 0.18 * bump + 0.12 * turn, 10., 27.);
        let hair = cloth
            .hair
            .step(dt, -0.021 * (lean + 0.57 * lateral), 12., 21.);
        let bag = cloth.bag.step(dt, 0.19 * lateral + 0.11 * bump, 7.8, 14.);
        let scarf = cloth.scarf.step(dt, 0.31 * lateral - 0.11 * lean, 8., 17.);
        let ribbon = cloth
            .ribbon
            .step(dt, 0.23 * speed - 0.10 * bump + 0.06 * lateral, 8.5, 23.);
        p.motion[3] = hair.clamp(-0.027, 0.027) as f32;
        let mut swing = |j, pivot, angle: f64, wind: f64| {
            let origin = p.at(j, pivot);
            let up = p.col(j, 1).unit();
            let aim = (up
                + p.col(j, 0) * angle.clamp(-0.42, 0.42)
                + p.col(j, 2) * wind.clamp(-0.36, 0.36))
            .unit();
            p.align(j, origin, origin, up, aim);
        };
        swing(5, V(0.057, -0.102, 0.125), bag, 0.26 * bag);
        swing(6, V(0.004, 0.016, -0.009), scarf, ribbon);
        swing(7, V(0.197, 0.291, 0.037), 0.7 * scarf, ribbon);
        for (i, k) in [(0, -1.), (10, 1.)] {
            swing(
                15 + i,
                V(0.007 + k * 0.012, 0.014, 0.134 - k * 0.004),
                scarf + 0.16 * k * ribbon,
                ribbon,
            );
            swing(
                16 + i,
                V(0.176 * k, 0.352, -0.034),
                -flick + 0.16 * k * scarf,
                -0.33 * ribbon,
            );
        }
    }
    fn feet(&mut self, p: &mut Pose, s: Sample) {
        let cycle = (s.age / s.clip.duration()).fract();
        let moving = s.secondary && matches!(s.clip, Clip::Run | Clip::Walk);
        if self.stance != Some(s.clip) && s.secondary {
            self.planted = [None; 2];
        }
        self.stance = Some(s.clip);
        for (i, sign) in [-1., 1.].into_iter().enumerate() {
            let step = (cycle + if i == 0 { 0.5 } else { 0. }).fract();
            let contact = match s.clip {
                // Preserve the straight-line sole roll. Clamp lateral skid on
                // curves only while weight is actually on this boot.
                Clip::Run | Clip::Walk if moving => {
                    ease(step / 0.085) * (1. - ease((step - 0.38) / 0.12))
                }
                Clip::Kick if sign as i8 != s.performer() => {
                    ease(cycle / 0.165) * (1. - ease((cycle - 0.64) / 0.31))
                }
                Clip::Land => ease(s.age / 0.11) * (1. - ease((cycle - 0.70) / 0.29)),
                Clip::Hop => 1. - ease((p.motion[0] as f64 + 0.005) / 0.035),
                _ => 0.,
            };
            if contact < 0.002 {
                self.planted[i] = None;
                continue;
            }
            let j = 11 + 10 * i;
            let x = 0.003 + 0.046 * sign;
            let a = p.at(j, V(x, -0.195, 0.078));
            let b = p.at(j + 2, V(x, -0.279, 0.074));
            let foot = p.at(j + 3, V(x, -0.388, 0.062));
            let toe = p.at(j + 3, V(x, -0.50, 0.123));
            let heel = p.at(j + 3, V(x, -0.50, 0.052));
            let surface = toe.1.min(heel.1);
            // Anchor both axes on the projected ground plane, then solve the
            // knee. Limit the correction to the short legs' reachable arc.
            let anchor_foot = if moving {
                let pitch = (-p.col(j + 3, 2).1).atan2(p.col(j + 3, 2).2);
                let arc = if s.clip == Clip::Run { 0.119 } else { 0.111 };
                V(foot.0, -0.5, foot.2 - arc * pitch)
            } else {
                foot
            };
            let projected = p.camera(anchor_foot - CENTRE);
            let gx = s.body_x + projected.0;
            let gy = s.body_y - projected.1;
            let anchor = self.planted[i].get_or_insert([gx, gy]);
            let (cp, sp) = (f64::from(p.view[2]), f64::from(p.view[3]));
            let dx = anchor[0] - gx;
            let dy = if s.guided && sp > 0.18 {
                anchor[1] - gy
            } else {
                0.
            };
            let delta = p.world(V(dx, -dy, dy * cp / sp.max(0.18)));
            let limit: f64 = if moving { 0.042 } else { 0.074 };
            let fraction = limit / delta.len().max(limit);
            *anchor = [gx + dx * fraction, gy + dy * fraction];
            let adjust = delta * fraction
                + UP * if moving {
                    0.
                } else {
                    (-0.5 - surface).clamp(-0.040, 0.040)
                };
            let l = (b - a).len();
            let m = (foot - b).len();
            let v = foot + adjust * contact - a;
            let end = if moving {
                let reach = ((l + m).powi(2) - v.1 * v.1).max(0.).sqrt();
                let k = reach / v.0.hypot(v.2).max(reach).max(1e-8);
                a + V(v.0 * k, v.1, v.2 * k)
            } else {
                a + v.unit() * v.len().clamp((l - m).abs() + 1e-5, l + m - 0.00001)
            };
            let pole = V(sign * 0.18, 0., 1.);
            let knee = hinge(a, end, pole, l, m);
            p.align(j, a, a, b - a, knee - a);
            p.align(j + 1, b, knee, b - a, knee - a);
            p.align(j + 2, b, knee, foot - b, end - knee);
            p.put(j + 3, 3, p.col(j + 3, 3) + (end - foot));
        }
    }
    pub(super) fn solve(&mut self, p: &mut Pose, s: Sample, dt: f64) {
        if s.actor == 0 {
            return;
        }
        if dt > 0.14 {
            self.planted = [None; 2];
        }
        if s.pillow && s.clip.napping() {
            self.planted = [None; 2];
            self.neck_focus = None;
            self.reading_focus = None;
            p.nest(s);
            return;
        }
        if s.performance.act != crate::Act::None {
            self.planted = [None; 2];
            self.reading_focus = None;
            self.neck_focus = None;
            p.perform(s);
            return;
        }
        // Eyes acquire a new word immediately. The heavier hood and neck
        // catch up a fraction later, especially at a line break.
        let mut neck = s;
        if s.reading && !s.clip.moving() && !s.clip.napping() {
            if let (Some(from), Some(to)) = (self.reading_focus, s.gaze) {
                let k = 1. - (-dt * 10.8).exp();
                neck.gaze = Some(std::array::from_fn(|i| from[i] + (to[i] - from[i]) * k));
            }
            self.reading_focus = neck.gaze;
        } else {
            self.reading_focus = None;
        }
        if s.secondary && !s.reading && !s.clip.striking() && !s.clip.napping() && !s.clip.rolling()
        {
            let target = s.gaze.unwrap_or(s.target);
            let from = self.neck_focus.filter(|_| dt < 0.14).unwrap_or(target);
            let follow = 1. - (-dt * 12.7).exp();
            neck.gaze = Some(std::array::from_fn(|i| {
                from[i] + (target[i] - from[i]) * follow
            }));
            self.neck_focus = neck.gaze;
        } else {
            self.neck_focus = None;
        }
        p.guide(neck);
        self.feet(p, s);
        if s.clip == Clip::Glide {
            let k = ease(s.age / 0.14);
            let bank = if s.guided {
                (s.heading as f64).sin()
            } else {
                s.performer() as f64
            };
            p.bank(-bank * k * (0.17 - 0.055 * s.velocity[1].tanh()));
        }
        let t = s.age / s.clip.duration();
        if s.clip == Clip::Kick {
            let k = ease((t - 0.085) / 0.16) * (1. - ease((t - 0.39) / 0.22));
            p.kick(s.performer(), s.target, k, s.radius);
        } else if s.clip == Clip::Tap {
            let k = ease((t + 0.025) / 0.23) * (1. - ease((t - 0.38) / 0.4));
            if s.radius > 0. {
                p.brace(0.85 * (0.064 - s.radius).max(0.) * k, 0.);
            }
            p.reach(s.performer(), s.target, k, false, s.radius);
        } else if s.clip == Clip::Tug {
            let contact = [
                s.target[0] + s.marble.offset[0],
                s.target[1] + s.marble.offset[1],
            ];
            p.reach(s.performer(), contact, s.marble.grip, false, s.radius);
        } else if s.clip == Clip::Hold || s.carry > 0. {
            let hold = s.clip == Clip::Hold;
            let grab = ease((s.age + 0.025) / 0.14);
            if s.radius > 0. {
                let k = if hold { grab } else { s.carry };
                let dip = (0.05 + 0.032 * s.pull - 0.25 * (s.radius - 0.07)).clamp(0., 0.084);
                p.brace(k * dip, k * (0.17 + 0.54 * s.pull));
            }
            for sign in [-1, 1] {
                let k = if !hold {
                    s.carry
                } else if sign == 1 {
                    grab.max(s.carry)
                } else {
                    grab
                };
                let target = if s.radius > 0. {
                    s.target
                } else {
                    [s.target[0] + 0.024 * sign as f64, s.target[1] - 0.008]
                };
                p.reach(sign, target, k, true, s.radius);
            }
        }
        p.look(s);
    }
}
