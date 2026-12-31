//! A second, isolated motion clock for the illustrated Settings sidebar.
//! Both desktops feed local panel coordinates. No synthetic system events.
use crate::{Act, Clip, Motion, Output, Performance, Sample};

pub const WIDTH: f64 = 264.;
pub const START: [f64; 2] = [136., 386.];
const BOUNDS: [f64; 4] = [0., -470., WIDTH, -105.];

pub struct Playground {
    motion: Motion,
    wall: f64,
    time: f64,
    slow: bool,
    act: Option<(Act, f64)>,
    index: usize,
    last: [f64; 2],
    height: f64,
    ball: f64,
    orders: bool,
    dot: bool,
    manual: bool,
    behavior: [bool; 2],
}
#[derive(Clone, Copy)]
pub struct SceneFrame {
    pub output: Output,
    pub sample: Sample,
    pub time: f64,
    pub delay: f64,
    pub height: f64,
    pub ball: f64,
}
impl Playground {
    pub fn new(wall: f64, slow: bool) -> Self {
        let mut p = Self {
            motion: Motion::default(),
            wall,
            time: 0.,
            slow,
            act: None,
            index: 0,
            last: START,
            height: 96.,
            ball: 18.,
            orders: false,
            dot: true,
            manual: false,
            behavior: [true, true],
        };
        p.reset();
        p
    }
    fn reset(&mut self) {
        self.motion = Motion::default();
        self.motion.behavior(self.behavior[0], self.behavior[1]);
        self.motion.commands = self.orders;
        self.motion.hide_marble = !self.dot;
        self.motion.set_ball_diameter(self.ball);
        self.motion.input(5, START[0], -START[1], self.time);
        self.motion.sample(self.time, self.height, BOUNDS);
        self.last = START;
        self.manual = false;
    }
    fn rate(&self) -> f64 {
        if self.slow {
            0.5
        } else {
            1.
        }
    }
    fn advance(&mut self, wall: f64) {
        if wall > self.wall {
            self.time += (wall - self.wall) * self.rate();
            self.wall = wall;
        }
    }
    pub fn configure(&mut self, height: f64, diameter: f64, orders: bool, dot: bool) {
        let before = (self.height, self.ball);
        let zoom = (152. / height.clamp(32., 320.)).min(1.);
        self.height = (height * zoom).round().clamp(32., 152.);
        self.ball = (diameter * zoom).round().clamp(8., 64.);
        self.orders = orders;
        self.dot = dot;
        self.motion.commands = orders;
        self.motion.set_ball_diameter(self.ball);
        self.motion.hide_marble = !dot;
        if !self.manual && before != (self.height, self.ball) {
            self.reset();
        }
    }
    pub fn slow(&mut self, slow: bool, wall: f64) {
        self.advance(wall);
        self.slow = slow;
    }
    pub fn behavior(&mut self, reactions: bool, stories: bool) {
        self.behavior = [reactions, stories];
        self.motion.behavior(reactions, stories);
    }
    pub fn next_act(&mut self, wall: f64) -> Act {
        self.advance(wall);
        let act = Act::ALL[self.index];
        self.index = (self.index + 1) % Act::ALL.len();
        self.reset();
        self.act = Some((act, self.time));
        act
    }
    pub fn input(&mut self, kind: i32, point: [f64; 2], wall: f64) {
        self.advance(wall);
        let at = [point[0].clamp(6., 258.), point[1].clamp(122., 459.)];
        if kind == 0 && self.last == at {
            return;
        }
        self.last = at;
        self.manual = true;
        self.act = None;
        self.motion.input(kind, at[0], -at[1], self.time);
    }
    pub fn frame(&mut self, wall: f64) -> SceneFrame {
        self.advance(wall);
        let mut output = self.motion.sample(self.time, self.height, BOUNDS);
        let mut sample = self.motion.sample;
        if let Some((act, at)) = self.act {
            let age = self.time - at;
            if age < act.duration() {
                sample.performance = Performance { act, age };
                sample.clip = Clip::Rest;
                sample.age = age;
                sample.coasting = false;
                sample.marble = Default::default();
                output.effect = 0;
                output.clip = 0;
                output.ball_x = 0.;
                output.ball_y = 0.;
                let dx = crate::personality::mail_step(
                    sample.performance,
                    sample.side,
                    self.height,
                    output.x + self.height * 0.75,
                    BOUNDS[0],
                    BOUNDS[2],
                );
                output.x += dx;
                sample.body_x += dx / self.height;
                sample.target[0] -= dx / self.height;
                output.squash =
                    (crate::personality::catch_weight(sample.performance) * 0.146) as f32;
            } else {
                self.act = None;
                self.reset();
                output = self.motion.sample(self.time, self.height, BOUNDS);
                sample = self.motion.sample;
            }
        }
        output.frame = sample.native_frame();
        let delay = if output.next < 0. {
            -1.
        } else {
            // At half speed, still interpolate poses 25 times per real second.
            (output.next / self.rate()).min(if output.advance > 0 { 1. / 60. } else { 0.040 })
        };
        SceneFrame {
            output,
            sample,
            time: self.time,
            delay,
            height: self.height,
            ball: self.ball,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn player_has_its_own_clock_and_does_not_move_the_desktop() {
        let mut m = Motion::default();
        m.input(5, 43., 77., 0.);
        let mut p = Playground::new(1., true);
        p.configure(139., 19., false, true);
        p.input(1, START, 1.);
        let f = p.frame(1.34);
        assert_eq!(f.sample.clip, Clip::Kick);
        assert!((f.sample.age - 0.17).abs() < 0.0001);
        p.slow(false, 1.34);
        assert!((p.frame(1.4).sample.age - 0.23).abs() < 0.0001);
        p.input(2, START, 1.41);
        assert_eq!(m.destination(), [43., 77.]);
        assert!(p.frame(30.).delay < 0.);
    }
    #[test]
    fn next_act_and_local_mouse_share_the_live_rig() {
        let mut p = Playground::new(0., false);
        for (i, act) in Act::ALL.into_iter().enumerate() {
            let t = i as f64 * 2.;
            assert_eq!(p.next_act(t), act);
            let f = p.frame(t + 0.624);
            assert_eq!(f.sample.performance.act, act);
            assert!((180..324).contains(&f.output.frame));
            p.input(4, START, t + 0.65);
            assert!(p.frame(t + 0.66).sample.clip.rolling());
        }
        p.configure(317., 64., true, false);
        p.input(0, [6., 210.], 15.);
        let f = p.frame(15.);
        assert_ne!(f.output.goal_x, f.output.hot_x);
        assert_eq!((f.height, f.ball), (152., 31.));
    }
}
