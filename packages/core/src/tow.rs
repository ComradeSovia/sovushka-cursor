//! The marble stays on the system hotspot. A bounded trailing displacement
//! and a separate body heading give the courier some weight around corners.
use super::{ease, iso, pursuit::turn, Sample};
use std::f64::consts::{FRAC_PI_4, TAU};

#[derive(Default)]
pub(super) struct Tow {
    point: [f64; 2],
    time: f64,
    pub lag: [f64; 2],
    pull: f64,
    phase: f64,
    heading: f64,
    bank: f64,
}

impl Tow {
    pub fn begin(&mut self, t: f64, point: [f64; 2], heading: f64) {
        *self = Self {
            point,
            time: t,
            heading,
            ..Self::default()
        };
    }
    pub fn moving(&self) -> bool {
        self.pull > 0.003 || self.lag[0].abs() + self.lag[1].abs() > 0.0007
    }
    pub fn step(&mut self, t: f64, point: [f64; 2], h: f64, s: &mut Sample) -> [f64; 2] {
        let dt = (t - self.time).max(0.);
        self.time = t;
        // Exact solution of lag' = v - 13 lag for the latest pointer segment.
        // Normalized ground distances are independent of device DPI and Hz.
        let decay = (-13. * dt).exp();
        let k = if dt > 1e-7 {
            (1. - decay) / (13. * dt)
        } else {
            1.
        };
        let dx = (point[0] - self.point[0]) / h;
        let dz = (point[1] - self.point[1]) / (h * iso::SIN);
        self.point = point;
        let x = self.lag[0] * decay + dx * k;
        let z = self.lag[1] * decay + dz * k;
        let length = x.hypot(z);
        let limit = 0.26 + (s.radius * 0.38).min(0.094);
        let scale = limit / length.max(limit);
        self.lag = [x * scale, z * scale];

        let effort = ease((length - 0.012) / 0.118);
        let blend = if effort > self.pull { 26. } else { 10.5 };
        self.pull += (effort - self.pull) * (1. - (-dt * blend).exp());
        let target = if length > 0.018 {
            x.atan2(z)
        } else if self.pull > 0.18 {
            self.heading
        } else {
            s.side as f64 * FRAC_PI_4
        };
        let error = turn(target - self.heading);
        let pivot = (error * (1. - (-dt * 19.).exp())).clamp(-14. * dt, 14. * dt);
        self.heading = turn(self.heading + pivot);
        self.bank += (error.clamp(-1., 1.) - self.bank) * (1. - (-dt * 12.).exp());
        self.phase = (self.phase
            + dt * (1.25 + 2.45 * self.pull) * (length / 0.115 + self.pull).min(1.))
        .fract();
        s.pull = self.pull;
        s.dash = self.phase;
        s.heading = self.heading as f32;
        s.lead = error.clamp(-0.88, 0.88) * self.pull;
        s.bank = (self.bank * 1.36 + 0.47 * (TAU * self.phase).sin()) * self.pull;

        // Both wings still solve against the true 3D sphere. A motionless
        // hold closes the distance, while the leading ball stretches the grip.
        let idle = 1. - self.pull;
        let taut = (0.057 + s.radius * 0.41) * self.pull;
        let sx = self.lag[0] + self.heading.sin() * taut + s.side as f64 * 0.01 * idle;
        let sz = self.lag[1] + self.heading.cos() * taut + (0.125 + 0.47 * s.radius) * idle;
        let sy = iso::FLOOR + iso::SIN * sz - iso::COS * s.radius;
        [sx, if s.below { -0.35 } else { sy }]
    }
}
