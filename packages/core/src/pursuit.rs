//! Isometric steering. Store projected coordinates, integrate XZ ground distance.
//! Input only changes the destination. The boot position survives mouse events,
//! and keeps advancing on display deadlines until this unit actually arrives.
use super::{ease, iso, Clip};
use std::f64::consts::{FRAC_PI_4, PI, TAU};

const START: f64 = 0.16;
const STOP: f64 = 0.009;
const DIRECT: f64 = 0.16;
pub const SLIDE: f64 = 1.45;
pub const BLINK_TIME: f64 = 0.24;
pub const BLINK_CUT: f64 = 0.375;
const TOP: f64 = 1.012;
const BOTTOM: f64 = 0.134;
const MAX_STEP: f64 = 1. / 120.;

#[derive(Clone, Copy)]
pub(super) struct Intercept {
    pub at: f64,
    pub from: [f64; 2],
    to: [f64; 2],
    pub initial: f64,
    pub yaw: f64,
    pub duration: f64,
    pub slide: bool,
    pub reading: bool,
    side: i8,
}

#[derive(Clone, Copy)]
pub(super) struct Field {
    pub rect: [f64; 4],
    pub h: f64,
    pub radius: f64,
}

impl Field {
    /// Keep a reachable stopping point even when the real pointer is inside
    /// the menu bar or a screen corner. Never clamp the actual input.
    fn dock(self, cursor: [f64; 2], side: i8) -> [f64; 2] {
        self.constrain(iso::stance_with_radius(cursor, self.h, side, self.radius))
    }
    fn constrain(self, pos: [f64; 2]) -> [f64; 2] {
        let [l, t, r, b] = self.rect;
        let h = self.h;
        [
            pos[0].clamp(l + h * 0.382, r - h * 0.382),
            pos[1].clamp(t + h * TOP, b - h * BOTTOM),
        ]
    }
}

// Stable on the wrap seam, including a literal 180-degree reversal.
pub(super) fn turn(delta: f64) -> f64 {
    let a = (delta + PI).rem_euclid(TAU) - PI;
    if a < -PI + 1e-8 {
        PI
    } else {
        a
    }
}

#[derive(Default)]
pub(super) struct Walker {
    pub feet: [f64; 2],
    pub velocity: [f64; 2],
    pub yaw: f64,
    pub lead: f64,
    pub bank: f64,
    pub speed: f64,
    pub height: f64,
    pub distance: f64,
    pub travel: bool,
    pub arrived: Option<f64>,
    pub trips: u32,
    // Preserve the final bearing through braking, landing and short gaps.
    // The turn back to the user is a separate, two-step performance.
    bearing: Option<f64>,
    return_at: Option<(f64, i8)>,
    pub running: bool,
    pub shortcut: Option<Intercept>,
    pub phase: f64,
    pub stride: f64,
    quiet: f64,
    pub side: i8,
    pub facing: i8,
    pub at_right: bool,
    pub at_top: bool,
    target: [f64; 2],
    reading: bool,
    pending: Option<f64>,
    born: Option<f64>,
    last: Option<f64>,
    bounds: Option<[f64; 4]>,
}

impl Walker {
    pub fn redirect(&mut self, p: [f64; 2], t: f64) {
        if self.born.is_none() {
            self.born = Some(t);
            self.target = p;
        } else if self.pending.is_none() && p != self.target {
            self.pending = Some(t);
        }
    }
    pub fn centre(&self) -> [f64; 2] {
        [self.feet[0], self.feet[1] - self.height * iso::FLOOR]
    }
    pub fn gait(&self) -> Clip {
        if let Some(action) = self.shortcut {
            if action.slide {
                Clip::Slide
            } else {
                Clip::Blink
            }
        } else if self.running {
            Clip::Run
        } else {
            Clip::Walk
        }
    }
    fn spawn(&mut self, field: Field) {
        let [x, y] = self.target;
        let h = field.h;
        self.at_right = field.rect[2] - x < h * 1.1;
        self.side = if self.at_right { 1 } else { -1 };
        self.facing = self.side;
        self.yaw = self.side as f64 * FRAC_PI_4;
        self.feet = field.dock([x, y], self.side);
        self.last = self.born;
    }
    pub fn hold(&mut self, field: Field, target: [f64; 2]) {
        self.feet = field.dock(target, self.side);
        self.shortcut = None;
        self.stop(None);
        self.distance = 0.;
    }
    fn stop(&mut self, arrival: Option<f64>) {
        self.travel = false;
        self.running = false;
        self.speed = 0.;
        self.velocity = [0.; 2];
        self.arrived = arrival;
        self.bearing = arrival.map(|_| self.yaw);
        self.return_at = None;
        self.lead = 0.;
        self.bank = 0.;
    }
    pub fn settle(&mut self, t: f64, active: f64, ordinary: bool) -> Option<(f64, i8)> {
        if self.travel {
            return None;
        }
        let clear = |w: &mut Self| {
            w.bearing = None;
            w.return_at = None;
            w.yaw = w.side as f64 * FRAC_PI_4;
        };
        if !ordinary || self.bearing.is_none() {
            clear(self);
            return None;
        }
        let origin = self.bearing?;
        let threshold = self.arrived?.max(active) + 1.02;
        if self.return_at.is_none() && t >= threshold {
            self.return_at = Some((threshold, self.side));
        }
        let Some((at, side)) = self.return_at else {
            self.yaw = origin;
            return Some((-1., self.side));
        };
        let age = t - at;
        if age >= Clip::Glance.duration() {
            clear(self);
            return None;
        }
        let arc = turn(side as f64 * FRAC_PI_4 - origin);
        self.yaw = turn(origin + arc * ease(age / 0.74));
        Some((age, side))
    }

    /// Latch a destination side. Small movements near a boot cannot force
    /// the character across the ball. A new lane is chosen on a real reversal.
    fn lane(&mut self, field: Field, target: [f64; 2]) {
        let [l, t, r, _] = field.rect;
        let h = field.h;
        self.at_right = r - target[0] < h * if self.at_right { 1.30 } else { 1.10 };
        self.at_top = target[1] - t < h * if self.at_top { 1.30 } else { 1.10 };
        let dx = target[0] - self.feet[0];
        if self.at_right {
            self.side = 1;
        } else if target[0] - l < h * 0.84 {
            self.side = -1;
        } else if dx.abs() > h * 0.155 {
            self.side = if dx > 0. { 1 } else { -1 };
        }
    }

    /// The order is consumed once. Release events never cancel or replay it.
    fn intercept(&mut self, field: Field, pointer: [f64; 2], at: f64) {
        let to = field.dock(pointer, self.side);
        let distance = iso::distance(self.feet, to) / field.h;
        self.shortcut = None;
        self.stop(None);
        if distance <= DIRECT {
            self.distance = distance * field.h;
            return;
        }
        let slide = distance <= SLIDE;
        let duration = if slide {
            0.165 + 0.125 * ease(distance / SLIDE)
        } else {
            BLINK_TIME
        };
        let yaw = (to[0] - self.feet[0]).atan2((to[1] - self.feet[1]) / iso::SIN);
        if yaw.sin().abs() > 0.08 {
            self.facing = if yaw.sin() < 0. { -1 } else { 1 };
        }
        self.shortcut = Some(Intercept {
            at,
            from: self.feet,
            to,
            initial: self.yaw,
            yaw,
            duration,
            slide,
            reading: false,
            side: self.side,
        });
        self.trips = self.trips.wrapping_add(1);
        self.travel = true;
    }
    fn advance_order(&mut self, time: f64, m: Intercept) {
        let f = ((time - m.at) / m.duration).clamp(0., 1.);
        let k = if m.slide {
            1. - (1. - f).powi(3)
        } else {
            (f >= BLINK_CUT) as u8 as f64
        };
        self.side = m.side;
        self.feet = std::array::from_fn(|i| m.from[i] + (m.to[i] - m.from[i]) * k);
        self.distance = iso::distance(self.feet, m.to);
        let turn_to = if m.reading {
            m.yaw
        } else {
            m.side as f64 * FRAC_PI_4
        };
        if m.slide {
            let skid = m.initial + turn(m.yaw - m.initial) * ease(f / 0.21);
            self.yaw = turn(skid + turn(turn_to - skid) * ease((f - 0.72) / 0.28));
            self.velocity = std::array::from_fn(|i| {
                (m.to[i] - m.from[i]) * 3. * (1. - f).powi(2) / m.duration / self.height
            });
        } else {
            self.yaw = if f < BLINK_CUT { m.initial } else { turn_to };
            self.velocity = [0.; 2];
        }
        self.phase = f * self.gait().duration();
        if f >= 1. {
            self.shortcut = None;
            self.stop(Some(m.at + m.duration));
        }
    }

    pub fn advance(
        &mut self,
        time: f64,
        field: Field,
        pointer: [f64; 2],
        order: Option<f64>,
        suspended: bool,
        caret: Option<[f64; 2]>,
    ) {
        if self.last.is_none() {
            self.spawn(field);
        }
        let last = self.last.unwrap_or(time).min(time);
        let h = field.h;
        let [l, t, r, b] = field.rect;
        let was_inside = self.bounds.is_some_and(|[x, y, u, v]| {
            self.feet[0] >= x && self.feet[0] <= u && self.feet[1] >= y && self.feet[1] <= v
        });
        self.height = h;
        self.bounds = Some(field.rect);
        // Keep the walkable area open across a negative display origin.
        let mut path = field;
        if was_inside || self.travel {
            path.rect = [
                l.min(self.feet[0] - h * 0.382),
                t.min(self.feet[1] - h * TOP),
                r.max(self.feet[0] + h * 0.382),
                b.max(self.feet[1] + h * BOTTOM),
            ];
        }
        let changed = self.pending.take().unwrap_or(last).clamp(last, time);
        if caret.is_none() && self.shortcut.is_none() && changed > last && self.travel && !suspended
        {
            let previous = if self.reading {
                self.target
            } else {
                field.dock(self.target, self.side)
            };
            self.integrate(last, changed, path, previous);
        }
        self.target = pointer;
        self.reading = caret.is_some();
        self.last = Some(time);
        if suspended {
            self.shortcut = None;
            self.stop(None);
            self.distance = iso::distance(self.feet, field.dock(pointer, self.side));
            return;
        }
        if let Some(at) = order {
            if self.shortcut.is_none_or(|m| m.at != at) {
                self.lane(field, pointer);
                self.intercept(field, pointer, at);
                if self.shortcut.is_none() {
                    return;
                }
            }
            if let Some(move_to) = self.shortcut {
                self.advance_order(time, move_to);
            }
            return;
        }
        if let Some([x, y]) = caret {
            // Leave an echo at the old station and land beside the text.
            // Late accessibility measurements refine a single destination,
            // never restart the clock for each letter.
            let to = field.constrain(pointer);
            let side = if x > to[0] { 1 } else { -1 };
            self.at_top = y < to[1] - iso::FLOOR * h;
            if let Some(mut blink) = self.shortcut.filter(|m| m.reading) {
                blink.to = to;
                blink.side = side;
                self.shortcut = Some(blink);
                self.advance_order(time, blink);
                return;
            }
            self.shortcut = None;
            self.side = side;
            self.distance = iso::distance(self.feet, to);
            if self.distance > h * 0.14 {
                let initial = self.yaw;
                self.stop(None);
                self.shortcut = Some(Intercept {
                    at: time,
                    from: self.feet,
                    to,
                    initial,
                    yaw: side as f64 * 0.49,
                    duration: 0.30,
                    slide: false,
                    reading: true,
                    side,
                });
                self.travel = true;
                self.phase = 0.;
            } else if self.travel {
                self.stop(Some(time));
            }
            return;
        }
        if self.shortcut.take().is_some() {
            self.stop(None);
        }
        self.lane(field, pointer);
        self.integrate(changed, time, path, field.dock(pointer, self.side));
    }

    fn integrate(&mut self, from: f64, to: f64, field: Field, goal: [f64; 2]) {
        let h = field.h;
        let d = iso::distance(goal, self.feet);
        self.distance = d;
        if !self.travel {
            if d <= h * if self.reading { 0.035 } else { START } {
                return;
            }
            self.travel = true;
            self.bearing = None;
            self.return_at = None;
            self.trips = self.trips.wrapping_add(1);
            self.arrived = None;
            self.phase = 0.;
            self.stride = 0.;
            self.quiet = 0.;
            self.running = d > h * 0.87;
        }
        let span = (to - from).clamp(0., 2.);
        let steps = ((span / MAX_STEP - 1e-8).ceil() as usize).max(1);
        let dt = span / steps as f64;
        for i in 1..=steps {
            self.step(field, goal, dt, from + i as f64 * dt);
            if !self.travel {
                break;
            }
        }
    }

    fn step(&mut self, field: Field, goal: [f64; 2], dt: f64, t: f64) {
        let h = field.h;
        let dx = goal[0] - self.feet[0];
        let dz = (goal[1] - self.feet[1]) / iso::SIN;
        let gap = dx.hypot(dz);
        if gap <= h * STOP {
            self.stop(Some(t));
            return;
        }
        let aim = dx.atan2(dz);
        let error = turn(aim - self.yaw);
        let pivot = error.signum() * (error.abs() * (1. - (-28. * dt).exp())).min(dt * 15.4);
        self.yaw = turn(self.yaw + pivot);
        let correction = error - pivot;
        self.lead += (correction.clamp(-0.74, 0.74) - self.lead) * (1. - (-28. * dt).exp());
        self.bank += (correction.clamp(-1., 1.) - self.bank) * (1. - (-12. * dt).exp());
        let agreement = ease((correction.cos() - 0.06) / 0.92);
        // Only a button can trigger a warp. A mouse move travels over the
        // physical floor, and cadence follows sole travel instead of a timer.
        let g = gap / h;
        let accel = h * (13. + 14. * (g * 0.51).tanh());
        let cruise = h * (0.57 + 2.67 * (g * 0.55).tanh());
        let wanted = cruise.min(gap * 8.6 + h * 0.16) * agreement;
        self.speed +=
            (wanted - self.speed).clamp(-dt * (accel * 1.6 + self.speed * 8.), dt * accel);
        let (sx, cz) = self.yaw.sin_cos();
        let delta = (self.speed * dt).min(gap);
        let next = field.constrain([
            self.feet[0] + sx * delta,
            self.feet[1] + cz * delta * iso::SIN,
        ]);
        let mx = next[0] - self.feet[0];
        let my = next[1] - self.feet[1];
        let moved = iso::distance(next, self.feet);
        self.feet = next;
        self.distance = iso::distance(goal, next);
        if dt > 1e-8 {
            self.velocity = [mx / dt / h, my / dt / h];
        }
        if sx.abs() > 0.19 {
            self.facing = if sx < 0. { -1 } else { 1 };
        }
        let before = self.gait();
        self.quiet = if self.speed < h * 0.91 && g < 0.35 {
            self.quiet + dt
        } else {
            0.
        };
        self.running = if self.running {
            self.quiet < 0.15
        } else {
            self.speed > h * 1.33 || g > 0.87
        };
        let stride = moved / h + pivot.abs() * 0.053;
        self.stride += stride;
        if self.gait() != before {
            self.phase = self.phase / before.duration() * self.gait().duration();
        }
        let length = if self.running { 0.648 } else { 0.376 };
        self.phase += stride / length * self.gait().duration();
        let blocked = dt > 1e-5 && moved < h * 0.000001 && agreement > 0.93;
        if self.distance <= h * STOP || blocked {
            self.stop(Some(t));
        }
    }
}
