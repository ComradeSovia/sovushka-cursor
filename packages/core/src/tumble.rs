//! A wheel impulse lowers the same shoulder through the entire gesture.
//! The phase, not the pose, reverses on direction changes. There can be
//! at most one extra turn in flight, irrespective of the device rate.
use super::{ease, Clip};

// Enter a quarter of the way into the anticipation, taking 120 ms to
// reach the shoulder. The original 7-key curve remains available offline.
const DROP: f64 = 0.16;
const PAUSE: f64 = 0.50;

#[derive(Default)]
pub(super) struct Tumble {
    pub side: i8,
    direction: i8,
    down: f64,
    tick: f64,
    phase: f64,
    end: f64,
    last: f64,
    rate: f64,
}

impl Tumble {
    fn turns(&self, t: f64) -> f64 {
        self.phase + (t.min(self.end) - self.tick).max(0.) * self.direction as f64 * self.rate
    }
    pub fn deadline(&self) -> f64 {
        self.end + PAUSE + Clip::Rise.duration()
    }
    pub fn pause_left(&self, t: f64) -> f64 {
        if t >= self.end {
            (self.end + PAUSE - t).max(0.)
        } else {
            0.
        }
    }
    pub fn active(&self, t: f64) -> bool {
        self.side != 0 && t < self.deadline()
    }
    pub fn push(&mut self, t: f64, dir: i8, continuing: bool, lying_on: Option<i8>) -> bool {
        let period = Clip::Roll.duration();
        let gap = (t - self.last).max(0.);
        self.last = t;
        if !continuing || t >= self.deadline() || self.side == 0 {
            self.side = lying_on.unwrap_or(dir);
            self.down = if lying_on.is_some() {
                t
            } else {
                t + 0.75 * DROP
            };
            self.tick = self.down;
            self.phase = 0.;
            self.direction = dir * self.side;
            self.end = self.down + period;
            self.rate = period.recip();
            return true;
        }
        let sign = dir * self.side;
        if t < self.down {
            let changed = self.direction != sign;
            self.direction = sign;
            return changed;
        }
        if t >= self.end {
            let up = (t - self.end - PAUSE).max(0.) / Clip::Rise.duration();
            self.phase = self.turns(t).round();
            self.down = t + up * DROP;
            self.tick = self.down;
            self.direction = sign;
            let duration = if gap < 0.94 {
                period.max(gap + 0.08)
            } else {
                period
            };
            self.end = self.down + duration;
            self.rate = duration.recip();
            return true;
        }
        if self.direction == sign {
            // A detented mouse can be silent for most of a revolution.
            // Bridge the next expected tick, including timing jitter, at
            // the current angle. Pick one future shoulder contact, never
            // accumulate one full revolution per input.
            let coast = (gap * 1.24 + 0.055).clamp(0.10 * period, 0.98);
            if self.end - t < coast {
                self.phase = self.turns(t);
                self.tick = t;
                let signed = self.phase * sign as f64;
                let remainder = (signed + 1e-8).ceil() - signed;
                let turns = if remainder * period < coast {
                    remainder + 1.
                } else {
                    remainder
                };
                let duration = (turns * period).clamp(coast, 1.22);
                self.rate = turns / duration;
                self.end = t + duration;
            }
        } else {
            // Keep the exact exposed face and the same lateral position.
            self.phase = self.turns(t);
            self.tick = t;
            self.direction = sign;
            let signed = self.phase * sign as f64;
            self.rate = period.recip();
            self.end = t + ((signed + 0.125).ceil() - signed) * period;
            return true;
        }
        false
    }
    pub fn pose(&self, t: f64) -> Option<(Clip, f64)> {
        if self.side == 0 || t >= self.deadline() {
            None
        } else if t < self.down {
            Some((
                Clip::Curl,
                Clip::Curl.duration() * (1. - (self.down - t) / DROP).max(0.),
            ))
        } else if t < self.end {
            Some((
                Clip::Roll,
                self.turns(t).rem_euclid(1.) * Clip::Roll.duration(),
            ))
        } else if self.pause_left(t) > 0. {
            Some((Clip::Roll, 0.))
        } else {
            Some((Clip::Rise, (t - self.end - PAUSE).max(0.)))
        }
    }
    pub fn lying(&self, t: f64) -> f64 {
        if t < self.down {
            ease(1. - (self.down - t) / DROP)
        } else {
            1. - ease((t - self.end - PAUSE) / Clip::Rise.duration())
        }
    }

    pub fn drift(&self, t: f64) -> f64 {
        use std::f64::consts::{PI, TAU};
        let u = self.turns(t);
        // Keep travelling a little on each turn without rolling off the
        // desktop. All terms depend on the continuous, signed spin phase.
        let bias =
            0.09 + 0.285 * (1.36 * u).tanh() + 0.108 * (PI * u).sin() - 0.019 * (TAU * u).sin();
        self.side as f64 * bias * self.lying(t)
    }
}
