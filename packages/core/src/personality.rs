//! Short, interruptible performances. This is deliberately a handful of
//! counters, not a pointer history. Nothing here is written to preferences.
use crate::{ease, iso, Clip, Motion, Pose, Sample, FPS, HEAD};

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Act {
    #[default]
    None,
    Proud,
    Whew,
    Stalk,
    Grumble,
    Hello,
    Letter,
}

const LENGTHS: [usize; 7] = [0, 46, 62, 40, 43, 48, 82];
const SIDE: usize = 327;
const BYTES: usize = 4 + 30 * 24;
const DATA: &[u8; SIDE * 2 * BYTES] = include_bytes!("../../../art/runtime/assets/acting.bin");

impl Act {
    pub const ALL: [Self; 6] = [
        Self::Proud,
        Self::Whew,
        Self::Stalk,
        Self::Grumble,
        Self::Hello,
        Self::Letter,
    ];
    pub fn duration(self) -> f64 {
        LENGTHS[self as usize] as f64 / FPS
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Performance {
    pub act: Act,
    pub age: f64,
}
impl Performance {
    pub fn phase(self) -> f64 {
        (self.age / self.act.duration().max(0.001)).clamp(0., 1.)
    }
    pub fn cell(self, side: i8) -> Option<usize> {
        (self.act != Act::None).then(|| {
            (self.act as usize - 1) * 24
                + usize::from(side > 0) * 12
                + (self.phase() * 12.).min(11.) as usize
        })
    }
    // Six facial meshes are driven from the head on both native backends.
    // The remaining 30 matrices are stored as Q1.14 skinning coefficients.
    pub(super) fn write(self, pose: &mut Pose, side: i8) {
        let n = self.act as usize;
        let offset = LENGTHS[1..n].iter().sum::<usize>() + n - 1 + usize::from(side > 0) * SIDE;
        let frame = self.phase() * LENGTHS[n] as f64;
        let first = &DATA[(offset + frame.floor() as usize) * BYTES..][..BYTES];
        let last = &DATA[(offset + frame.ceil() as usize) * BYTES..][..BYTES];
        let read = |b: &[u8], i: usize| i16::from_le_bytes([b[i], b[i + 1]]) as f32;
        let mix = |i| {
            let a = read(first, i);
            (a + (read(last, i) - a) * frame.fract() as f32) / 16384.
        };
        pose.motion[..4].copy_from_slice(&[
            mix(0),
            read(if frame.fract() < 0.5 { first } else { last }, 2),
            0.,
            0.,
        ]);
        for (i, d) in pose.motion[4..4 + 30 * 12].iter_mut().enumerate() {
            *d = mix(4 + 2 * i);
        }
        for joint in 30..36 {
            pose.motion
                .copy_within(4 + HEAD * 12..4 + (HEAD + 1) * 12, 4 + joint * 12);
        }
    }
}

#[derive(Default)]
pub(super) struct Memory {
    kicks: u8,
    last_kick: f64,
    pressed: Option<f64>,
    pulled: f64,
    near: Option<([f64; 2], f64)>,
    escapes: u8,
    last_escape: f64,
    pending: Act,
    performing: bool,
    pub(super) visits: u32,
}

impl Motion {
    pub(super) fn forget_play(&mut self) {
        self.memory = Memory {
            visits: self.memory.visits,
            ..Memory::default()
        };
    }
    pub(super) fn remember(&mut self, kind: i32, pos: [f64; 2], time: f64) {
        if self.no_reactions {
            return;
        }
        if self.writing.is_some() || self.quiet {
            self.forget_play();
            return;
        }
        let h = self.walker.height.max(32.);
        let m = &mut self.memory;
        if m.performing {
            m.performing = false;
            m.pending = Act::None;
            m.near = None;
            m.escapes = 0;
            m.kicks = 0;
        }
        // A new button, wheel or keyboard event always owns its first frame.
        // Never count a mouse-down converted into a drag as a kick.
        match kind {
            1 => {
                // A mouse move immediately before the press has already
                // changed hot. Compare the two real button locations.
                if time - m.last_kick > 1.15 || iso::distance(self.order, pos) > h * 0.45 {
                    m.kicks = 0;
                }
                m.pressed = Some(time);
                m.pending = Act::None;
                m.near = None;
                m.escapes = 0;
                m.pulled = 0.;
            }
            2 if self.held => {
                if self.drag {
                    m.kicks = 0;
                    if m.pulled >= 2.8 && self.kind != 4 && self.kind != 7 {
                        m.pending = Act::Whew;
                    }
                } else if self.kind == 1 && m.pressed.is_some_and(|at| time - at < 0.65) {
                    m.kicks = m.kicks.saturating_add(1);
                    m.last_kick = time;
                    if m.kicks >= 3 {
                        m.pending = Act::Proud;
                    }
                } else {
                    m.kicks = 0;
                }
                m.pressed = None;
                m.pulled = 0.;
            }
            0 if self.held => {
                m.pulled = (m.pulled + iso::distance(self.hot, pos) / h).min(20.);
                m.pending = Act::None;
            }
            0 => {
                let startled = self.known && time - self.active >= 22.24;
                if startled {
                    m.visits = m.visits.wrapping_add(1);
                    m.pending = Act::Grumble;
                    m.near = None;
                } else if m.pending == Act::Grumble && time - self.stirred < 0.45 {
                    // Coalesced movement that woke the owl may span several samples.
                } else if m.pending != Act::Stalk || time - m.last_escape > 1.4 {
                    m.pending = Act::None;
                }
                if !self.commands && !self.hide_marble && !startled {
                    if let Some((at, since)) = m.near {
                        if iso::distance(pos, at) > h * 0.55 {
                            if (0.10..=2.0).contains(&(time - since)) {
                                m.escapes = if time - m.last_escape < 2.9 {
                                    m.escapes.saturating_add(1)
                                } else {
                                    1
                                };
                                if m.escapes >= 2 {
                                    m.pending = Act::Stalk;
                                    m.escapes = 0;
                                }
                                m.last_escape = time;
                            }
                            m.near = None;
                        }
                    }
                }
            }
            5 if self.known && time - self.active >= 22.24 => {
                self.forget_play();
                self.memory.pending = Act::Grumble;
                self.memory.visits = self.memory.visits.wrapping_add(1);
            }
            2 | 11 => {}
            _ => self.forget_play(),
        }
    }

    pub(super) fn acting(&mut self, s: &Sample, time: f64) -> Performance {
        let m = &mut self.memory;
        let still = Performance::default();
        if self.writing.is_some() || self.quiet || self.held || self.drag || self.waiting {
            m.near = None;
            return still;
        }
        if self.walker.travel {
            m.near = None;
            return still;
        }
        let since = self.active.max(self.walker.arrived.unwrap_or(self.active));
        let age = time - since;
        let near = !self.hide_marble
            && !self.commands
            && !s.below
            && s.target[0].abs() < 0.48
            && s.target[1] > 0.12
            && s.target[1] < 0.60;
        if near && (0.025..2.).contains(&age) && !s.clip.rolling() && !s.clip.napping() {
            m.near.get_or_insert((self.hot, since));
        }
        if !matches!(
            s.clip,
            Clip::Rest
                | Clip::Watch
                | Clip::Peek
                | Clip::Tilt
                | Clip::Shuffle
                | Clip::Preen
                | Clip::Glance
                | Clip::Stretch
        ) {
            return still;
        }
        let waiting = match m.pending {
            Act::Proud => (time - self.action - Clip::Kick.duration()).min(age),
            Act::Whew => time - self.action - Clip::Land.duration(),
            Act::Grumble => age - (self.stirred + Clip::Wake.duration() - since).max(0.12),
            Act::Stalk if near => age - 0.38,
            _ => -1.,
        };
        if (0.0..m.pending.duration()).contains(&waiting) {
            m.performing = true;
            return Performance {
                act: m.pending,
                age: waiting,
            };
        }
        // One small story in the long idle gap. Never displace a scheduled
        // ball tug, a steering turn, a writing gaze or the 20 s sleep deadline.
        if self.no_stories {
            return still;
        }
        let visit = self.walker.trips.wrapping_add(m.visits);
        let (act, at) = if visit.is_multiple_of(3) {
            (Act::Letter, 9.16)
        } else {
            (Act::Hello, 9.61)
        };
        if (at..at + act.duration()).contains(&age) {
            return Performance { act, age: age - at };
        }
        if visit.is_multiple_of(3) && (5.00..5.00 + Act::Hello.duration()).contains(&age) {
            return Performance {
                act: Act::Hello,
                age: age - 5.,
            };
        }
        still
    }
}

/// Two hops after a runaway letter. Displace only the body, while the
/// cursor, the ball and the destination stay fixed. Move sideways only
/// while the boots are clear of the snow, then return to the same marks.
pub(super) fn mail_step(beat: Performance, side: i8, h: f64, x: f64, l: f64, r: f64) -> f64 {
    if beat.act != Act::Letter {
        return 0.;
    }
    let f = beat.phase();
    let space = if side > 0 { r - x } else { x - l };
    let room = (space - 0.60 * h).clamp(0., 0.265 * h);
    side as f64 * room * (ease((f - 0.426) / 0.197) - ease((f - 0.686) / 0.14))
}

/// A second independent cue, used by IK and the ball surface.
pub(super) fn catch_weight(beat: Performance) -> f64 {
    let f = beat.phase();
    if beat.act == Act::Stalk {
        ease((f - 0.46) / 0.16) * (1. - ease((f - 0.76) / 0.18))
    } else {
        0.
    }
}
