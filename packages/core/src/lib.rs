//! Shared motion, actions and pose solver. Logical units and monotonic seconds.
mod courtesy;
mod ik;
pub mod iso;
pub mod marble;
mod personality;
pub mod playground;
pub use personality::{Act, Performance};
pub const LETTER: &[u8] = include_bytes!("../../../art/runtime/assets/letter.bin");
mod pursuit;
mod tow;
mod tracks;
mod tumble;
mod writing;
use pursuit::{Field, Walker};
pub use tracks::{Clip, JOINTS};
use tracks::{FPS, GAZE, HALF, HEAD, LASHES, TRACKS};

const STRIDE: usize = JOINTS * 12 + 4;
pub static MOTION: [u8; HALF * 2 * STRIDE * 4] =
    *include_bytes!("../../../art/runtime/assets/motion.bin");
pub const SPARK_STRIDE: usize = 144;
pub static SPARKS: &[u8; HALF * 2 * SPARK_STRIDE] =
    include_bytes!("../../../art/runtime/assets/fx.bin");
const STILL_YAW: f32 = std::f32::consts::FRAC_PI_4;
const FRAME: f64 = 1.0 / FPS;

pub fn resolution(size: f64, scale: f64) -> i32 {
    [32, 48, 64, 96, 128, 192, 256, 320]
        .into_iter()
        .find(|&n| n as f64 >= size * scale)
        .unwrap_or(320)
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Clip {
    pub fn duration(self) -> f64 {
        TRACKS[self as usize].1 as f64 / FPS
    }
    fn moving(self) -> bool {
        matches!(
            self,
            Self::Walk | Self::Hop | Self::Glide | Self::Run | Self::Slide | Self::Blink
        )
    }
    fn striking(self) -> bool {
        matches!(self, Self::Tap | Self::Kick)
    }
    fn rolling(self) -> bool {
        matches!(self, Self::Curl | Self::Roll | Self::Rise)
    }
    fn napping(self) -> bool {
        matches!(self, Self::Sleep | Self::Wake)
    }
    fn recline(self, age: f64) -> f64 {
        let f = age / self.duration();
        match self {
            Self::Sleep => ease((f - 0.35) / 0.54),
            Self::Wake => 1. - ease((f - 0.095) / 0.67),
            _ => 0.,
        }
    }
    fn indices(self, side: i8, age: f64) -> (usize, usize, f32) {
        let (offset, length, repeat) = TRACKS[self as usize];
        let f = age.max(0.) * FPS;
        let f = if repeat {
            f % length as f64
        } else {
            f.min(length as f64)
        };
        let base = offset + if side > 0 { HALF } else { 0 };
        (
            base + f as usize,
            base + (f as usize + 1).min(length),
            f.fract() as f32,
        )
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    pub performance: Performance,
    /// Activate the secondary motion pass on a live, clocked desktop rig.
    pub secondary: bool,
    /// Keep a sleeping embrace on its original prop as the pointer wakes her.
    pub cuddle: Option<[f64; 2]>,
    pub pillow: bool,
    pub clip: Clip,
    pub age: f64,
    pub heading: f32,
    /// Placement relative to the hotspot, independent of the performing hand.
    pub side: i8,
    pub below: bool,
    /// Positive is anatomical left for wings, screen right for rolls.
    pub actor: i8,
    /// The latest pointer in character heights, +Y down from the mesh centre.
    pub target: [f64; 2],
    /// In order mode the eye target can move independently of the destination.
    pub gaze: Option<[f64; 2]>,
    pub velocity: [f64; 2],
    pub body_x: f64,
    pub body_y: f64,
    pub guided: bool,
    /// The eyes and neck follow an insertion point, independent of the ball.
    pub reading: bool,
    /// During a landing the legs keep their incoming compass heading.
    pub coasting: bool,
    pub marble: marble::Tug,
    pub radius: f64,
    pub lead: f64,
    pub bank: f64,
    /// Residual wing contact during the handoff between a tap, drag and release.
    pub carry: f64,
    /// Weight and gait phase of the scrambling legs under tension.
    pub pull: f64,
    pub dash: f64,
}
impl Sample {
    /// The base atlas has 180 cells. A shared performance sheet
    /// holds two sets of twelve key poses for each courier performance.
    pub fn native_frame(self) -> i32 {
        self.performance
            .cell(self.side)
            .map_or_else(|| self.atlas_index(), |cell| 180 + cell as i32)
    }
    pub fn performer(self) -> i8 {
        if self.actor == 0 {
            self.side
        } else {
            self.actor
        }
    }
    pub fn track_index(self) -> usize {
        if self.performance.act != Act::None {
            return 0;
        }
        let (a, b, f) = self.clip.indices(self.performer(), self.age);
        if f >= 0.5 {
            b
        } else {
            a
        }
    }
    pub fn atlas_index(self) -> i32 {
        let t = self.age / self.clip.duration();
        if self.coasting && (self.clip != Clip::Glance || self.age < 0.68) {
            let octant =
                ((self.heading / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8);
            return [156, 18, 157, 158, 159, 160, 161, 0][octant as usize];
        }
        let k = match self.clip {
            Clip::Glance => return 162 + (self.side > 0) as i32,
            Clip::Tug => {
                if self.marble.step < 0.22 {
                    0
                } else {
                    return 164
                        + 2 * (self.performer() > 0) as i32
                        + (self.marble.grip >= 0.78) as i32;
                }
            }
            Clip::Rest => 0,
            Clip::Watch => {
                if (0.07..0.15).contains(&t) {
                    1
                } else if (0.15..0.82).contains(&t) {
                    2
                } else {
                    0
                }
            }
            Clip::Kick => {
                let index = if t < 0.205 {
                    0
                } else if t < 0.425 {
                    1
                } else if t < 0.65 {
                    2
                } else {
                    3
                };
                return 132 + 4 * (self.performer() > 0) as i32 + index;
            }
            Clip::Curl | Clip::Rise => {
                let f = if self.clip == Clip::Curl { t } else { 1. - t };
                if f < 0.16 {
                    return 18 * (self.side > 0) as i32;
                }
                if f > 0.87 {
                    return 112 + 6 * (self.performer() > 0) as i32;
                }
                return 144 + 2 * (self.performer() > 0) as i32 + (f >= 0.55) as i32;
            }
            Clip::Shuffle | Clip::Preen | Clip::Peek | Clip::Stretch => {
                let mut on = (0.20..0.83).contains(&t);
                if self.clip == Clip::Shuffle && (0.46..0.57).contains(&t) {
                    on = false;
                }
                if on {
                    return 148
                        + 4 * (self.performer() > 0) as i32
                        + (self.clip as i32 - Clip::Shuffle as i32);
                }
                0
            }
            Clip::Tap => {
                if t < 0.16 {
                    4
                } else if t < 0.43 {
                    5
                } else if t < 0.65 {
                    6
                } else {
                    7
                }
            }
            Clip::Tilt => {
                if t < 0.65 {
                    8
                } else {
                    9
                }
            }
            Clip::Hold => 10 + (t.fract() >= 0.5) as i32,
            Clip::Flutter => 12 + (t > 0.52) as i32,
            Clip::Land => 14 + (t > 0.51) as i32,
            Clip::Sleep if t < 0.225 => return 140 + (self.side > 0) as i32,
            Clip::Sleep if t < 0.49 => return 142 + (self.side > 0) as i32,
            Clip::Sleep => 16 + (t > 0.74) as i32,
            Clip::Wake => {
                if t < 0.18 {
                    17
                } else if t < 0.49 {
                    16
                } else if t < 0.83 {
                    3
                } else {
                    0
                }
            }
            Clip::Blink => {
                return 176 + 2 * (self.side > 0) as i32 + (t >= pursuit::BLINK_CUT) as i32
            }
            Clip::Slide => {
                return 168
                    + ((self.heading / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8)
            }
            Clip::Hop | Clip::Glide | Clip::Run | Clip::Walk => {
                let dir =
                    ((self.heading / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8);
                return match self.clip {
                    Clip::Hop => 36 + 3 * dir + (t * 6.) as i32 % 3,
                    Clip::Glide => 60 + 2 * dir + (t * 2.) as i32 % 2,
                    _ => {
                        let n = if matches!(dir, 2 | 6) { 6 } else { 4 };
                        76 + 4 * dir
                            + 2 * ((dir > 2) as i32 + (dir > 6) as i32)
                            + (t * n as f64) as i32 % n
                    }
                };
            }
            Clip::Roll => {
                return 112 + 6 * (self.performer() > 0) as i32 + ((t * 6.) as i32).min(5)
            }
            Clip::Stumble => {
                return 124 + 4 * (self.performer() > 0) as i32 + ((t * 4.) as i32).min(3)
            }
        };
        k + if self.performer() > 0 { 18 } else { 0 }
    }
}

#[repr(C)]
#[derive(Default, Debug, Clone, Copy)]
pub struct Output {
    pub x: f64,
    pub y: f64,
    pub next: f64,
    pub frame: i32,
    pub clip: i32,
    pub hot_x: f64,
    pub hot_y: f64,
    pub effect: i32,
    pub actor: i32,
    /// Position deadlines are independent of pose deadlines.
    pub advance: i32,
    pub guide: f32,
    pub pulse: f32,
    pub trail: f32,
    pub goal_x: f64,
    pub goal_y: f64,
    /// Occluded surfaces during composition: body, order marker, raw dot.
    pub hidden: i32,
    /// Cosmetic displacement only. Positive Y in the artwork points down.
    pub ball_x: f32,
    pub ball_y: f32,
    pub squash: f32,
    pub spin: [f32; 4],
    pub radius: f32,
    pub opacity: f32,
    pub echo_x: f32,
    pub echo_y: f32,
    pub echo: f32,
    pub echo_yaw: f32,
    pub form: [f32; 4],
}

#[derive(Default)]
pub struct Motion {
    pub quiet: bool,
    base_tracks_only: bool,
    no_reactions: bool,
    no_stories: bool,
    memory: personality::Memory,
    courtesy: courtesy::Courtesy,
    /// In command mode the pointer is always live, but only a new order or
    /// active drag redirects the unit. This never changes real input delivery.
    pub commands: bool,
    pub hide_marble: bool,
    /// The ball is the only click marker. Keep it centred even during a tug.
    pub anchor_marble: bool,
    liquid: marble::Liquid,
    hot: [f64; 2],
    x: f64,
    y: f64,
    active: f64,
    action: f64,
    kind: i32,
    held: bool,
    drag: bool,
    drag_at: f64,
    drag_origin: [f64; 2],
    start: (f64, f64),
    order: [f64; 2],
    // The travel clock is independent from repeated impact pulses.
    order_at: f64,
    pressed: Option<f64>,
    waiting: bool,
    limb: i8,
    tumble: tumble::Tumble,
    tow: tow::Tow,
    writing: Option<writing::Writing>,
    caret: Option<[f64; 2]>,
    station: Option<[f64; 2]>,
    reading_start: f64,
    protection_changed: bool,
    delayed: bool,
    known: bool,
    awake: Option<f64>,
    rush_at: Option<f64>,
    ball_radius: Option<f64>,
    sleeping_side: i8,
    blanket: [f64; 2],
    sleep_toy: Option<[f64; 2]>,
    stirred: f64,
    spin: marble::Spin,
    walker: Walker,
    pub sample: Sample,
}

impl Motion {
    /// Settings affect only spontaneous acting. Physical button responses,
    /// gaze, dragging, rolling, sleep and the live costume stay enabled.
    pub fn behavior(&mut self, reactions: bool, stories: bool) {
        self.no_reactions = !reactions;
        self.no_stories = !stories;
        if !reactions {
            self.forget_play();
        }
    }
    /// Preserve the original GLB tracks for the offline browser parity
    /// adapter and the authors' frame scrubber, which have no live costume.
    pub fn studio() -> Self {
        Self {
            base_tracks_only: true,
            ..Self::default()
        }
    }
    /// Set a visual contour hint only. Never change the current destination.
    pub fn cursor_shape(&mut self, kind: u8, t: f64) {
        self.liquid.shape(kind, t);
    }
    /// A fixed logical diameter is independent of sprite height and scale.
    /// Zero keeps the proportional size used by legacy scenes and art tools.
    pub fn set_ball_diameter(&mut self, diameter: f64) {
        self.ball_radius =
            (diameter.is_finite() && diameter > 0.).then(|| diameter.clamp(8., 64.) * 0.5);
    }
    fn wake_age(&self, t: f64) -> Option<f64> {
        self.awake
            .map(|start| t - start + self.rush_at.map_or(0., |at| (t - at).max(0.) * 1.45))
    }
    /// Bounds use the platform coordinate convention (left, bottom, right,
    /// top). Releasing an area resumes the original command, never a click.
    pub fn reserve_text(&mut self, area: Option<[f64; 4]>) {
        self.set_editing_area(area, None);
    }
    /// The OS supplies only geometry, in screen points with +Y up.
    pub fn watch_text(&mut self, area: [f64; 4], caret: [f64; 2], t: f64) {
        self.clear_obstacles();
        if self.caret.is_none() {
            self.reading_start = t;
        }
        self.set_editing_area(Some(area), Some([caret[0], -caret[1]]));
    }
    fn set_editing_area(&mut self, area: Option<[f64; 4]>, caret: Option<[f64; 2]>) {
        if area.is_some() {
            self.forget_play();
        }
        let next = area
            .filter(|a| a.iter().all(|v| v.is_finite()) && a[0] < a[2] && a[1] < a[3])
            .map(|[l, b, r, t]| writing::Writing([l, -t, r, -b]));
        let focus = caret.filter(|point| {
            point.iter().all(|v| v.is_finite())
                && next.is_some_and(|region| region.covers(*point, 0.5))
        });
        if focus.is_none() {
            self.station = None;
        }
        if next != self.writing || self.caret != focus {
            self.caret = focus;
            self.writing = next;
            self.protection_changed = true;
        }
    }
    pub fn destination(&self) -> [f64; 2] {
        [self.x, self.y]
    }

    /// Travel, ground speed and heading for viewers. No input history.
    pub fn navigation(&self) -> (bool, f64, f64) {
        (self.walker.travel, self.walker.speed, self.walker.yaw)
    }

    pub fn holding(&self) -> bool {
        self.held
    }

    fn grip_origin(&self) -> [f64; 2] {
        if self.sample.clip == Clip::Hold {
            return self.sample.target;
        }
        if self.sample.side == 0 || self.sample.below {
            return [-0.40, 0.40];
        }
        self.sample.target.map(|v| v.clamp(-0.56, 0.56))
    }

    fn wake(&mut self, t: f64) {
        if self.known && t - self.active >= 20. && !self.drag {
            // An interrupted yawn must not first put her back on the ground.
            // Map the current body angle to the inverse track, even when
            // the yawn was interrupted halfway through a knee bend.
            let phase = (t - self.active - 20.) / Clip::Sleep.duration();
            let tilt = ((phase - 0.35) / 0.54).clamp(0., 1.);
            let entry = if tilt >= 1. {
                0.
            } else {
                0.095 + 0.67 * (1. - tilt)
            };
            self.awake = Some(t - entry * Clip::Wake.duration());
            self.rush_at = None;
            self.sleeping_side = self.sample.performer();
            self.stirred = t;
        }
    }
    /// Activity is not a mouse command. It never relocates the live cursor,
    /// changes the last order, or restarts a step or blink on every character.
    pub fn note_typing(&mut self, t: f64) {
        if t.is_finite() && t > self.active {
            self.forget_play();
            self.wake(t);
            self.active = t;
        }
    }

    /// Keep a single destination. Buttons update the state in arrival order.
    /// 0 move, 1/2 left down/up, 3 right, 4/7 wheel, 5 wake, 6 release,
    /// 8/9 balance, 10 middle press, 11 middle release.
    pub fn input(&mut self, kind: i32, x: f64, y: f64, t: f64) -> bool {
        let moved = self.hot != [x, y];
        if kind == 0 && self.known && !moved && (self.commands || [x, y] == [self.x, self.y]) {
            return false;
        }
        if !self.base_tracks_only {
            if self.obstacle_input(kind, [x, y], t) {
                return true;
            }
            self.remember(kind, [x, y], t);
        }
        self.wake(t);
        self.hot = [x, y];
        let keep = self.commands
            && self.known
            && !matches!(kind, 1 | 3 | 10)
            && !(self.held && matches!(kind, 0 | 2));
        if keep && kind == 0 {
            self.active = t;
            return true;
        }
        let [x, y] = if keep { self.destination() } else { self.hot };
        if self.caret.is_none() {
            self.walker.redirect([x, -y], t);
        }
        let mut immediate = true;
        if kind == 0 {
            if self.held && !self.drag && (x - self.start.0).hypot(y - self.start.1) >= 3. {
                self.drag_origin = self.grip_origin();
                self.tow.begin(t, [x, -y], self.walker.yaw);
                self.drag = true;
                self.drag_at = t;
            }
            // A new destination cancels a stale strike, never a real click.
            if !self.drag
                && matches!(self.kind, 1 | 3)
                && (x - self.order[0]).hypot(y - self.order[1]) > self.walker.height.max(32.) * 0.40
            {
                self.waiting = false;
                self.kind = 0;
                self.pressed = None;
            }
        } else {
            if kind == 1 {
                self.held = true;
                self.start = (x, y);
                self.drag = false;
            }
            if kind == 2 {
                self.held = false;
                if self.drag {
                    if matches!(self.kind, 4 | 7) && self.tumble.active(t) {
                        // Only the physical button is released during a wheel gesture.
                    } else if self.waiting {
                        self.kind = 0;
                    } else {
                        self.drag_origin = self.grip_origin();
                        self.kind = 6;
                        self.action = t;
                    }
                    self.waiting = false;
                    self.drag = false;
                }
            }
            let repeated = match kind {
                8 | 9 => {
                    matches!(self.kind, 8 | 9) && t - self.action < Clip::Stumble.duration() - 0.08
                }
                5 => matches!(self.kind, 8 | 9) && t - self.action < 0.80,
                _ => false,
            };
            if matches!(kind, 4 | 7) {
                immediate = self.tumble.push(
                    t,
                    if kind == 4 { 1 } else { -1 },
                    matches!(self.kind, 4 | 7),
                    (self.sample.clip.recline(self.sample.age) > 0.8)
                        .then_some(self.sample.performer()),
                );
                self.kind = kind;
                self.waiting = false;
                self.pressed = None;
                self.action = t;
            } else if repeated {
                immediate = false;
            } else if matches!(kind, 1 | 3 | 5 | 8 | 9 | 10) {
                let tap = matches!(kind, 1 | 3);
                let combo = tap && !self.waiting && self.kind == kind && t - self.action < 0.175;
                self.kind = kind;
                self.action = if combo {
                    t - if kind == 1 { 0.102 } else { 0.067 }
                } else {
                    t
                };
                let continuing = tap && self.waiting && iso::distance(self.order, [x, y]) <= 2.;
                if !continuing {
                    self.order_at = t;
                    self.delayed = false;
                }
                self.waiting = tap;
                if tap {
                    self.order = [x, y];
                    self.pressed = Some(t);
                }
            }
        }
        self.x = x;
        self.y = y;
        self.known = true;
        self.active = t;
        immediate || moved
    }

    /// Compare the projected contacts in the ready stance. Facing is used
    /// only to break ties. The result is latched for the entire attack.
    fn nearer(&self, pointer: [f64; 2], kick: bool) -> i8 {
        let c = self.walker.centre();
        let dx = (pointer[0] - c[0]) / self.walker.height;
        let dy = (pointer[1] - c[1]) / self.walker.height;
        let facing = self.walker.side as f64;
        let (x, y, half, depth) = if kick {
            (0.002 + facing * 0.058, 0.493, 0.026, 0.004)
        } else {
            (0.003 - facing * 0.009, 0.041, 0.047, 0.009)
        };
        let along = (dx - x) * half - (dy - y) * depth * facing;
        if along.abs() < 0.0004 {
            self.walker.side
        } else if along > 0. {
            1
        } else {
            -1
        }
    }

    fn rest(&self, t: f64, idle: f64) -> (Clip, f64, f64) {
        let origin = self.walker.arrived.unwrap_or(self.active).max(self.active);
        let time = (t - origin).max(0.);
        // The arrival beat is followed by pauses of varying length. Keep
        // breathing in the gaps, then disarm the clock when sleep settles.
        let alternate = self.walker.side > 0;
        let w = &self.walker;
        let ball = !self.no_stories
            && !self.hide_marble
            && !self.held
            && self.writing.is_none()
            && self.hot == [self.x, self.y]
            && (w.feet[0] - self.x).hypot(w.feet[1] + self.y) < w.height * 0.47;
        let play = if ball { w.trips % 3 } else { 3 };
        let early = if alternate {
            Clip::Preen
        } else {
            Clip::Shuffle
        };
        let late = if alternate {
            Clip::Shuffle
        } else {
            Clip::Preen
        };
        let beats = [
            (0.58, if alternate { Clip::Peek } else { Clip::Watch }),
            (2.76, if play == 0 { Clip::Tug } else { early }),
            (5.18, Clip::Tilt),
            (7.02, if play == 1 { Clip::Tug } else { late }),
            (9.63, if alternate { Clip::Watch } else { Clip::Peek }),
            (
                12.50,
                match play {
                    0 => early,
                    1 => late,
                    2 => Clip::Tug,
                    _ => Clip::Shuffle,
                },
            ),
            (15.10, Clip::Stretch),
            (17.88, Clip::Watch),
        ];
        let until_sleep = (20. - idle).max(0.001);
        for (start, clip) in beats {
            let age = time - start;
            if age < 0. {
                return (
                    Clip::Rest,
                    time,
                    FRAME.min(-age).min(until_sleep).max(0.001),
                );
            }
            if age < clip.duration() {
                return (clip, age, FRAME.min(until_sleep));
            }
        }
        (Clip::Rest, time, FRAME.min(until_sleep))
    }
    fn choose(&self, t: f64) -> (Clip, f64, f64) {
        let idle = t - self.active;
        let a = t - self.action;
        if matches!(self.kind, 4 | 7) {
            if let Some((clip, age)) = self.tumble.pose(t) {
                let pause = self.tumble.pause_left(t);
                return (clip, age, if pause > 0. { pause } else { FRAME });
            }
        }
        if self.drag && !self.waiting {
            return (Clip::Hold, t - self.drag_at, FRAME);
        }
        if let Some(jump) = self.walker.shortcut.filter(|m| m.reading) {
            return (
                Clip::Blink,
                ((t - jump.at) / jump.duration).clamp(0., 1.) * Clip::Blink.duration(),
                FRAME,
            );
        }
        let action = match self.kind {
            1 if !self.waiting => Clip::Kick,
            3 if !self.waiting => Clip::Tap,
            8 | 9 => Clip::Stumble,
            10 => Clip::Flutter,
            6 => Clip::Land,
            _ => Clip::Rest,
        };
        if action != Clip::Rest && a < action.duration() {
            return (action, a.max(0.), FRAME);
        }
        if self.walker.travel {
            return (self.walker.gait(), self.walker.phase, FRAME);
        }
        if let Some(at) = self.walker.arrived {
            let since = t - at;
            if since < Clip::Land.duration() && (self.kind == 0 || at > self.action) {
                return (Clip::Land, since.max(0.), FRAME);
            }
        }
        if let Some(age) = self.wake_age(t) {
            if age < Clip::Wake.duration() {
                return (Clip::Wake, age, FRAME);
            }
        }
        if idle >= 20. {
            let nap = idle - 20.;
            return (
                Clip::Sleep,
                nap,
                if nap + 1e-6 >= Clip::Sleep.duration() {
                    -1.
                } else {
                    FRAME
                },
            );
        }
        if self.caret.is_some() {
            return (
                Clip::Rest,
                (t - self.reading_start).max(0.),
                FRAME.min(20. - idle).max(0.001),
            );
        }
        self.rest(t, idle)
    }
    pub fn sample(&mut self, t: f64, size: f64, rect: [f64; 4]) -> Output {
        let [l, b, r, u] = rect;
        let h = size.min((r - l) / 1.10).min((u - b) / 1.24);
        let radius = self.ball_radius.unwrap_or_else(|| marble::radius(size));
        let field = Field {
            radius,
            rect: [l, -u, r, -b],
            h,
        };
        let pointer = [self.x, -self.y];
        let temporary = self.obstacle(t);
        let caret = temporary.map(|o| o.1).or(self.caret).filter(|_| !self.drag);
        let protected = temporary.map(|o| o.0).or(self.writing);
        let aim = match (protected, caret) {
            (Some(area), Some(point)) => {
                let feet = area.station(field, point, self.station);
                self.station = Some(feet);
                feet
            }
            (Some(area), None) => area.berth(field, pointer),
            _ => pointer,
        };
        let parked = caret.is_some() || aim != pointer;
        if self.protection_changed {
            self.walker.redirect(aim, t);
            self.protection_changed = false;
        }
        if parked && matches!(self.kind, 1 | 3 | 10) && !self.drag {
            self.waiting = false;
            self.kind = 0;
            self.pressed = None;
        }
        let rolling = matches!(self.kind, 4 | 7) && self.tumble.active(t);
        if self.drag {
            self.waiting = false;
        }
        let order = self.waiting.then_some(self.order_at);
        // A sleeping or rolling body can lie beside its last standing place.
        // Begin a shortcut at the visible pose, even after a long timer gap.
        if order.is_some()
            && !self.delayed
            && (self.sample.clip.napping() || self.sample.clip.rolling())
            && iso::distance(
                self.walker.feet,
                iso::stance_with_radius(aim, h, self.walker.side, radius),
            ) > 0.16 * h
        {
            self.walker.feet = [
                self.sample.body_x * size,
                self.sample.body_y * size + iso::FLOOR * h,
            ];
            self.blanket = [0.; 2];
        }
        // A move changes the marker immediately. Let the planted sleeve
        // lift the body before passing control to the running feet. An
        // explicit click, hold or wheel gesture still owns the first frame.
        let rising = order.is_none()
            && caret.is_none()
            && !rolling
            && !self.drag
            && !self.held
            && self
                .wake_age(t)
                .is_some_and(|age| age < Clip::Wake.duration() * 0.84);
        if rising && self.rush_at.is_none() {
            let stand = if caret.is_some() {
                aim
            } else {
                iso::stance_with_radius(aim, h, self.walker.side, radius)
            };
            if iso::distance(self.walker.feet, stand) > h * 0.16 {
                self.rush_at = Some(t);
            }
        }
        let wake_clock = self.wake_age(t);
        self.walker
            .advance(t, field, aim, order, rolling || self.drag || rising, caret);
        if order.is_some() && self.walker.shortcut.is_some() {
            self.awake = None;
        }
        if parked && caret.is_none() {
            let dx = pointer[0] - self.walker.feet[0];
            if dx.abs() > 0.05 * h {
                self.walker.side = if dx > 0. { 1 } else { -1 };
            }
        }
        if self.waiting {
            let ready = !self.walker.travel;
            if ready {
                self.limb = self.nearer(pointer, self.kind == 1);
                if self.delayed || self.walker.arrived.is_some_and(|at| at > self.action) {
                    // Do not play a stale strike after a suspended display.
                    self.action = self.walker.arrived.unwrap_or(t).max(self.action);
                    self.drag_at = self.action;
                    self.drag_origin = self.grip_origin();
                }
                self.waiting = false;
            } else {
                self.delayed = true;
            }
        }
        let (mut clip, mut age, mut next) = self.choose(t);
        if temporary.is_some() && !clip.moving() && !clip.napping() && clip != Clip::Blink {
            clip = Clip::Rest;
            age = (t - self.reading_start).max(0.);
            next = FRAME;
        }
        let w = &mut self.walker;
        let ordinary = matches!(clip, Clip::Rest | Clip::Land | Clip::Watch | Clip::Peek)
            && !parked
            && !self.held;
        let settle = w.settle(t, self.active, ordinary);
        let mut side = if clip.striking() { self.limb } else { w.side };
        if let Some((elapsed, facing)) = settle {
            if elapsed >= 0. {
                clip = Clip::Glance;
                age = elapsed;
                next = FRAME;
                side = facing;
            }
        }
        if clip == Clip::Wake && self.sleeping_side != 0 {
            side = self.sleeping_side;
        }
        let actor = match clip {
            Clip::Kick | Clip::Tap => self.limb,
            Clip::Curl | Clip::Roll | Clip::Rise => self.tumble.side,
            Clip::Stumble => {
                if self.kind == 8 {
                    1
                } else {
                    -1
                }
            }
            Clip::Run | Clip::Hop | Clip::Glide | Clip::Walk | Clip::Slide => w.facing,
            _ => side,
        };
        let mut center = w.centre();
        let below = w.at_top && caret.unwrap_or(pointer)[1] < center[1] + 0.08 * h;
        let mut s = Sample {
            clip,
            age,
            heading: w.yaw as f32,
            side,
            below,
            actor,
            velocity: w.velocity.map(|v| v.clamp(-8., 8.)),
            guided: true,
            reading: caret.is_some(),
            radius: radius / size,
            coasting: settle.is_some(),
            lead: w.lead,
            bank: w.bank,
            ..Default::default()
        };
        let [ox, oy] = self.drag_origin;
        let released = clip == Clip::Land && self.kind == 6 && t - self.action < 0.24;
        let mut ease_into_strike = false;
        if clip.striking() && !below {
            let f = age / clip.duration();
            let k = ease(f / 0.22) * (1. - ease((f - 0.42) / 0.5));
            let stand = iso::stance_with_radius([self.order[0], -self.order[1]], h, side, radius);
            let dx = stand[0] - center[0];
            let dy = stand[1] - iso::FLOOR * h - center[1];
            // If already planted, animate only the bones and local effects.
            ease_into_strike = dx.abs().max(dy.abs()) > 0.125 && f < 0.92;
            center[0] += dx.clamp(-0.15 * h, 0.15 * h) * k;
            center[1] += dy.clamp(-0.09 * h, 0.09 * h) * k;
        } else if clip == Clip::Tug {
            s.marble = marble::tug(age / clip.duration(), side, h, radius);
            s.marble.offset = if self.anchor_marble {
                [0.; 2]
            } else {
                s.marble.offset.map(|d| d / size)
            };
            let stand = iso::stance_with_radius(pointer, h, side, radius);
            center[0] += (stand[0] + h * 0.026 * side as f64 - center[0]) * s.marble.step;
            center[1] += (stand[1] + h * (0.012 - iso::FLOOR) - center[1]) * s.marble.step;
        } else if clip.rolling() {
            center[0] += h * self.tumble.drift(t);
            // Keep the face and hat clear of a stationary red dot while
            // lying on either shoulder. The feet and the order stay put.
            let gap = pointer[1] - center[1];
            let room = if below { -0.22 * h } else { 0.654 * h };
            let near = ease((1.42 * h - w.distance) / (0.72 * h));
            center[1] += (gap - room).clamp(-0.385 * h, 0.385 * h) * near * self.tumble.lying(t);
        } else if clip == Clip::Hold {
            let k = ease(age / 0.145);
            let dest = self.tow.step(t, pointer, h, &mut s);
            center[0] = pointer[0] - h * (ox + (dest[0] - ox) * k);
            center[1] = pointer[1] - h * (oy + (dest[1] - oy) * k);
            s.carry = ease((0.5 - ox.abs()) / 0.31) * (1. - k);
            w.hold(field, pointer);
        } else if released {
            let k = ease(age / 0.24);
            center[0] += (pointer[0] - h * ox - center[0]) * (1. - k);
            center[1] += (pointer[1] - h * oy - center[1]) * (1. - k) - 0.15 * h * k * (1. - k);
            let skid = 1.84 * h * k * (1. - k);
            center[0] += self.tow.lag[0] * skid;
            center[1] += self.tow.lag[1] * iso::SIN * skid;
            s.carry = ease((0.50 - ox.abs()) / 0.31) * (1. - ease(age / 0.14));
        }
        // Make room for the stationary marble before settling onto a cheek.
        // Save the actual clamped displacement so a remote wake order cannot
        // move the resting body on the very first frame.
        s.pillow =
            clip.napping() && !self.base_tracks_only && self.ball_radius.is_some() && !self.quiet;
        if clip == Clip::Sleep {
            self.sleep_toy = None;
        }
        if clip == Clip::Sleep && !self.hide_marble && !parked {
            let k = ease((age / clip.duration() - 0.18) / 0.64);
            let gap = pointer[1] - center[1];
            if gap > -0.07 * h && gap < 0.65 * h && (pointer[0] - center[0]).abs() < 0.63 * h {
                let nest = [
                    pointer[0] - side as f64 * 0.013 * h,
                    pointer[1]
                        - (iso::FLOOR * h + iso::SIN * (0.232 * h + 0.53 * radius)
                            - radius * iso::COS),
                ];
                let hug = s.pillow
                    && !below
                    && radius < h * 0.19
                    && self.hot == [self.x, self.y]
                    && nest[0] > l + h * 0.62
                    && nest[0] < r - h * 0.62
                    && nest[1] > -u + h * 0.61
                    && nest[1] < -b - h * 0.55;
                if hug {
                    center[0] += (nest[0] - center[0]) * k;
                    self.sleep_toy =
                        Some([(pointer[0] - nest[0]) / size, (pointer[1] - nest[1]) / size]);
                }
                let up = if hug { nest[1] } else { pointer[1] - h * 0.65 };
                let goal = if up >= -u + 0.585 * h {
                    up
                } else {
                    pointer[1] + h * 0.165
                };
                center[1] += (goal - center[1]) * k;
            }
        } else if let Some(awake) = self.awake {
            let fade = if clip == Clip::Wake {
                (awake + clip.duration() - self.stirred).max(0.001) * 0.88
            } else if clip.striking() {
                0.075
            } else {
                0.21
            };
            let weight = if clip.rolling() {
                0.
            } else {
                let elapsed = if clip == Clip::Wake {
                    wake_clock.unwrap_or(age) - (self.stirred - awake)
                } else {
                    t - self.stirred
                };
                1. - ease(elapsed / fade)
            };
            center[0] += self.blanket[0] * weight;
            center[1] += self.blanket[1] * weight;
        }
        if !w.travel || matches!(clip, Clip::Kick | Clip::Tap | Clip::Hold) {
            let pad = if clip.napping() {
                0.382 + 0.231 * clip.recline(age)
            } else if clip.rolling() {
                0.541
            } else if matches!(clip, Clip::Kick | Clip::Tap | Clip::Hold) {
                0.302
            } else {
                0.382
            };
            center[0] = if h * pad * 2. >= r - l {
                (l + r) * 0.5
            } else {
                center[0].clamp(l + h * pad, r - h * pad)
            };
            center[1] =
                center[1].clamp(-u + (1.012 - iso::FLOOR) * h, -b - (iso::FLOOR + 0.134) * h);
        }
        if clip == Clip::Sleep {
            let base = w.centre();
            self.blanket = [center[0] - base[0], center[1] - base[1]];
        }
        if s.pillow {
            s.cuddle = self.sleep_toy;
        }
        s.body_x = center[0] / size;
        s.body_y = center[1] / size;
        s.target = [
            (pointer[0] - center[0]) / size,
            (pointer[1] - center[1]) / size,
        ];
        if let Some([x, y]) = caret {
            s.gaze = Some([(x - center[0]) / size, (y - center[1]) / size]);
        } else if self.commands && !clip.striking() && clip != Clip::Hold {
            s.gaze = Some([
                (self.hot[0] - center[0]) / size,
                (-self.hot[1] - center[1]) / size,
            ]);
        }
        let guide = if !parked && w.travel && clip.moving() {
            ease((w.distance / h - 0.42) / 0.74)
        } else {
            0.
        };
        let pulse = self
            .pressed
            .map_or(0., |p| (1. - (t - p) / 0.31).clamp(0., 1.));
        let mut opacity = 1.;
        let mut echo = [0.; 4];
        let reading_flash = w.shortcut.is_some_and(|m| m.reading);
        if let Some(blink) = w.shortcut.filter(|m| !m.slide) {
            let f = (t - blink.at) / blink.duration;
            opacity = if f < pursuit::BLINK_CUT {
                1. - ease((f - 0.06) / 0.30)
            } else {
                ease((f - pursuit::BLINK_CUT) / 0.24)
            };
            echo = [
                blink.from[0],
                -blink.from[1] + iso::FLOOR * h,
                ease(f / 0.28) * (1. - ease((f - 0.32) / 0.68)),
                blink.initial,
            ];
            if reading_flash {
                // Both sides of the cut have nonzero coverage. No blank
                // frame, even when decorative effects are disabled.
                opacity = if f < pursuit::BLINK_CUT {
                    1. - 0.83 * ease(f / pursuit::BLINK_CUT)
                } else {
                    0.34 + 0.66 * ease((f - pursuit::BLINK_CUT) / 0.40)
                };
                echo[2] *= 0.65;
            }
        }
        let spin = self.spin.follow(
            [
                self.hot[0] + s.marble.offset[0] * size,
                -self.hot[1] + s.marble.offset[1] * size,
            ],
            radius,
        );
        let trail = if matches!(clip, Clip::Run | Clip::Walk | Clip::Slide) {
            let dir = w.shortcut.map_or(w.yaw, |m| m.yaw);
            dir.cos().atan2(dir.sin().abs().max(0.001)) * actor as f64
        } else {
            0.
        };
        let travel = w.travel;
        s.secondary = !self.base_tracks_only;
        if s.secondary && temporary.is_none() {
            s.performance = self.acting(&s, t);
        }
        if s.performance.act != Act::None {
            s.coasting = false;
            let dx = personality::mail_step(s.performance, s.side, h, center[0], l, r);
            center[0] += dx;
            s.body_x += dx / size;
            s.target[0] -= dx / size;
        }
        let catch = personality::catch_weight(s.performance);
        let impact = if clip.striking() {
            let contact = if clip == Clip::Kick { 0.142 } else { 0.093 };
            marble::impact(
                age - contact,
                if clip == Clip::Kick { 0.235 } else { 0.157 },
            )
        } else if clip == Clip::Hold {
            0.075 * s.pull
        } else {
            0.
        };
        if s.secondary && !self.hide_marble && self.hot == [self.x, self.y] && !parked && !below {
            s.marble.squash += impact + 0.146 * catch;
        }
        self.sample = s;
        let form = self.liquid.sample(t);
        if self.liquid.active() && !self.hide_marble && (next < 0. || next > FRAME) {
            next = FRAME;
        }
        Output {
            form,
            x: center[0] - size * 0.75,
            y: -center[1] - size * 0.75,
            next,
            frame: s.atlas_index(),
            clip: clip as i32,
            hot_x: self.hot[0],
            hot_y: self.hot[1],
            goal_x: self.x,
            goal_y: self.y,
            hidden: protected.map_or(0, |area| {
                i32::from(
                    (!reading_flash || temporary.is_some()) && area.covers(center, size * 0.625),
                ) | (i32::from(temporary.is_some() || area.covers(pointer, size * 0.32)) << 1)
                    | (i32::from(
                        temporary.is_some()
                            || area.covers(
                                [self.hot[0], -self.hot[1]],
                                if self.base_tracks_only {
                                    10.
                                } else {
                                    radius.max(10.)
                                },
                            ),
                    ) << 2)
            }),
            ball_x: (s.marble.offset[0] * size) as f32,
            ball_y: (s.marble.offset[1] * size) as f32,
            squash: s.marble.squash as f32,
            spin,
            radius: radius as f32,
            opacity: opacity as f32,
            echo_x: echo[0] as f32,
            echo_y: echo[1] as f32,
            echo: if temporary.is_some() {
                0.
            } else {
                echo[2] as f32
            },
            echo_yaw: echo[3] as f32,
            effect: s.track_index() as i32,
            actor: actor as i32,
            advance: (travel
                || ease_into_strike
                || (clip.rolling() && self.tumble.pause_left(t) == 0.)
                || released
                || (clip == Clip::Hold && (age < 0.15 || self.tow.moving())))
                as i32,
            guide: guide as f32,
            pulse: pulse as f32,
            trail: trail as f32,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Pose {
    pub view: [f32; 4],
    pub motion: [f32; STRIDE],
}

fn value(frame: usize, index: usize) -> f32 {
    let k = (frame * STRIDE + index) * 4;
    f32::from_le_bytes(MOTION[k..k + 4].try_into().unwrap())
}

pub struct Rig {
    current: Pose,
    previous: [f32; STRIDE],
    yaw: f32,
    last_time: Option<f64>,
    previous_clip: Clip,
    previous_act: Act,
    transition_start: f64,
    transition_length: f64,
    solver: ik::Solver,
}
impl Default for Rig {
    fn default() -> Self {
        Self {
            current: Pose {
                view: [0.; 4],
                motion: [0.; STRIDE],
            },
            previous: [0.; STRIDE],
            yaw: 0.,
            last_time: None,
            previous_clip: Clip::Rest,
            previous_act: Act::None,
            transition_start: 0.,
            transition_length: 0.,
            solver: ik::Solver::default(),
        }
    }
}
// The generated lower envelope contains only vertices which can support
// the roll. A hood-to-wing handoff therefore needs a few scalar operations
// instead of re-skinning all 38,990 vertices on the CPU between poses.
const SUPPORT_BYTES: &[u8] = include_bytes!("../../../art/runtime/assets/support.bin");
pub static SUPPORT: [u8; SUPPORT_BYTES.len()] =
    *include_bytes!("../../../art/runtime/assets/support.bin");
fn ground_gap(frame: usize, f: f32) -> f32 {
    if f <= 0. || f >= 1. {
        return 0.;
    }
    const HEADER: usize = (HALF * 2 + 1) * 2;
    let offset = |i: usize| {
        HEADER + 8 * usize::from(u16::from_le_bytes([SUPPORT[2 * i], SUPPORT[2 * i + 1]]))
    };
    let mut gap = f32::INFINITY;
    for pair in SUPPORT[offset(frame)..offset(frame + 1)].as_chunks::<8>().0 {
        let a = f32::from_le_bytes(pair[..4].try_into().unwrap());
        let b = f32::from_le_bytes(pair[4..].try_into().unwrap());
        gap = gap.min(a + f * (b - a));
    }
    if gap.is_finite() {
        gap.max(0.)
    } else {
        0.
    }
}

impl Rig {
    /// The table is shared with WebGL. Each entry contains clip metadata and
    /// 36 precomposed joint matrices. No decoding or heap allocation per draw.
    pub fn pose(&mut self, s: Sample, t: f64) -> Pose {
        let dt = self.last_time.map_or(1., |last| t - last).max(0.);
        let compass = s.clip.moving() || s.coasting || (s.guided && s.clip == Clip::Hold);
        let down = s.clip.recline(s.age) as f32;
        let act = s.performance.act;
        let goal = if act != Act::None {
            let f = s.performance.phase();
            let turn = match act {
                Act::Whew | Act::Proud | Act::Grumble => 0.30,
                Act::Letter => 0.47,
                _ => 0.,
            };
            s.side as f32
                * (STILL_YAW - turn * (ease(f / 0.28) * (1. - ease((f - 0.7) / 0.3))) as f32)
        } else if compass {
            // Preserve all rear headings, including the instant the boots stop.
            s.heading
        } else if s.clip.napping() {
            let upright = if s.reading { 0.49 } else { STILL_YAW };
            s.performer() as f32 * (upright - (upright - 0.09) * down)
        } else if s.clip.rolling() {
            s.actor as f32 * 0.16
        } else if s.reading {
            s.side as f32 * 0.49
        } else if s.clip == Clip::Kick {
            s.performer() as f32 * 1.01
        } else if s.clip == Clip::Stumble {
            s.side as f32 * 0.41
        } else if s.clip == Clip::Tap && s.performer() != s.side {
            s.side as f32 * 0.40
        } else {
            s.side as f32 * STILL_YAW
        };
        let delta = goal - self.yaw;
        let factor = if dt > 0.30 || s.clip.striking() || s.clip.napping() || (s.guided && compass)
        {
            1.
        } else {
            1. - (-dt as f32 * 23.).exp()
        };
        self.yaw += delta.sin().atan2(delta.cos()) * factor;
        self.yaw = self.yaw.sin().atan2(self.yaw.cos());
        // Elevation is a property of the map. Only the actor turns.
        self.current.view = [
            self.yaw.cos(),
            self.yaw.sin(),
            iso::COS as f32,
            iso::SIN as f32,
        ];
        if self.previous_act != act || (act == Act::None && self.previous_clip != s.clip) {
            self.previous = self.current.motion;
            self.transition_start = t;
            self.transition_length = if self.last_time.is_none()
                || s.clip.striking()
                || s.clip.rolling()
                || matches!(s.clip, Clip::Blink | Clip::Slide)
                || (s.clip == Clip::Wake && self.previous_clip == Clip::Sleep && s.age < 0.04)
                || (s.clip == Clip::Sleep && s.age >= s.clip.duration())
            {
                0.
            } else if s.clip == Clip::Land {
                0.105
            } else {
                0.12
            };
        }
        let blend = if self.transition_length == 0. {
            1.
        } else {
            ease((t - self.transition_start) / self.transition_length) as f32
        };
        let (a, b, f) = s.clip.indices(s.performer(), s.age);
        // Layer a faster footfall cycle under the live two-wing IK. Both
        // tracks share the same rest skeleton and mesh contact tables.
        let mut floor = ground_gap(a, f);
        let mut face = value(if f >= 0.5 { b } else { a }, 1);
        if act != Act::None {
            s.performance.write(&mut self.current, s.side);
            face = self.current.motion[1];
            floor = 0.;
            if blend < 1. {
                for (idx, slot) in self.current.motion.iter_mut().enumerate() {
                    *slot = self.previous[idx] + (*slot - self.previous[idx]) * blend;
                }
            }
        } else if s.pull > 0.001 {
            let (c, d, g) = Clip::Run.indices(s.performer(), s.dash * Clip::Run.duration());
            let pull = s.pull as f32;
            for i in 0..STRIDE {
                let grip = value(a, i) + (value(b, i) - value(a, i)) * f;
                let step = value(c, i) + (value(d, i) - value(c, i)) * g;
                let dst = grip + (step - grip) * pull;
                self.current.motion[i] = self.previous[i] + (dst - self.previous[i]) * blend;
            }
            floor += (ground_gap(c, g) - floor) * pull;
            if s.pull > 0.41 {
                face = if s.bank.abs() > 0.96 {
                    32.
                } else if s.pull > 0.75 {
                    16.
                } else {
                    4.
                };
            }
        } else {
            for i in 0..STRIDE {
                let from = value(a, i);
                let dst = from + (value(b, i) - from) * f;
                self.current.motion[i] = self.previous[i] + (dst - self.previous[i]) * blend;
            }
        }
        self.current.motion[1] = face;
        {
            let gap = floor * blend;
            if gap > 0. {
                for joint in self.current.motion[4..].as_chunks_mut::<12>().0 {
                    joint[7] -= gap;
                }
            }
        }
        self.previous_act = act;
        self.previous_clip = s.clip;
        self.last_time = Some(t);
        let mut pose = self.current;
        pose.eyelids();
        if s.below && !s.clip.moving() && pose.motion[1] == 0. {
            // The body sits below the cursor at the top edge. Reflect only
            // pupil travel about the head's local horizontal plane. The bag,
            // wings, UVs and the next cross-fade keep their original transforms.
            let h = 4 + HEAD * 12;
            let a = &mut pose.motion;
            let axis = [a[h + 1], a[h + 5], a[h + 9]];
            let norm = axis.iter().map(|x| x * x).sum::<f32>().max(1e-8);
            for joint in GAZE {
                let j = 4 + joint * 12;
                let local = (0..3)
                    .map(|k| axis[k] * (a[j + 4 * k + 3] - a[h + 4 * k + 3]))
                    .sum::<f32>();
                for k in 0..3 {
                    a[j + 4 * k + 3] -= axis[k] * (2. * local / norm);
                }
            }
        }
        self.solver.solve(&mut pose, s, dt);
        self.solver.costume(&mut pose, s, dt);
        pose
    }
}

#[cfg(test)]
mod personality_tests;
#[cfg(test)]
mod tests;
