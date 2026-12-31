//! Offline bridge between a page's isolated JavaScript world and the same
//! Rust controller used by both desktop apps. Memory belongs to this single
//! WebAssembly instance. Each slot holds its input, clock and rig. The host
//! only borrows read-only views. The bridge never accepts a caller's pointer.
use sovushka::{
    playground::{Playground, SceneFrame},
    Act, Motion, Pose, Rig, Sample, JOINTS, LETTER, MOTION, SPARKS, SUPPORT,
};
use std::cell::RefCell;

// No padding, alignments or Rust enum layouts cross the frame boundary.
// Export the names alongside the numbers so the JS reader cannot silently
// shift fields after a new output is added.
macro_rules! layout {
    ($($name:ident),+ $(,)?) => {
        const FIELDS: &str = concat!($(stringify!($name), " "),+);
        #[derive(Default)]
        #[repr(C)]
        struct Frame { $($name: f64),+ }
    };
}

layout!(
    left,
    top,
    deadline,
    cell,
    clip,
    age,
    heading,
    side,
    actor,
    below,
    target_x,
    target_y,
    pointer_x,
    pointer_y,
    goal_x,
    goal_y,
    effect,
    advance,
    guide,
    pulse,
    trail,
    hidden,
    ball_x,
    ball_y,
    squash,
    radius,
    opacity,
    echo_x,
    echo_y,
    echo,
    echo_yaw,
    spin_x,
    spin_y,
    spin_z,
    spin_w,
    stretch,
    shear,
    waist,
    inflation,
    performance,
    phase,
    pillow,
    cuddle,
    reading,
    gaze_x,
    gaze_y,
    travel,
    speed,
    yaw,
    lead,
    time,
    height,
    diameter,
    delay,
    coasting,
    menu
);

#[derive(Default)]
struct Stage {
    motion: Motion,
    preview: Option<Playground>,
    rig: Rig,
    sample: Sample,
    frame: Frame,
    pose: Option<Pose>,
    height: f64,
    diameter: f64,
}
impl Stage {
    fn reset(&mut self, preview: bool, wall: f64) {
        *self = Self {
            preview: preview.then(|| Playground::new(wall, true)),
            height: 96.,
            diameter: 18.,
            ..Self::default()
        };
        self.motion.set_ball_diameter(18.);
    }
    fn configure(&mut self, height: f64, diameter: f64, flags: i32) {
        let height = height.clamp(32., 320.);
        let diameter = diameter.clamp(8., 64.);
        if height != self.height {
            self.rig = Rig::default();
        }
        self.height = height;
        self.diameter = diameter;
        let orders = flags & 1 != 0;
        let dot = flags & 2 != 0;
        let reactions = flags & 4 != 0;
        let stories = flags & 8 != 0;
        if let Some(player) = &mut self.preview {
            player.configure(height, diameter, orders, dot);
            player.behavior(reactions, stories);
        } else {
            self.motion.commands = orders;
            self.motion.hide_marble = !dot;
            self.motion.anchor_marble = flags & 16 != 0;
            self.motion.set_ball_diameter(diameter);
            self.motion.behavior(reactions, stories);
        }
    }
    fn event(&mut self, kind: i32, x: f64, y: f64, wall: f64) -> bool {
        if let Some(player) = &mut self.preview {
            match kind {
                -2 => player.slow(x != 0., wall),
                -3 => {
                    player.next_act(wall);
                    self.rig = Rig::default();
                }
                _ => player.input(kind, [x, y], wall),
            }
            return true;
        }
        match kind {
            -1 => self.motion.note_typing(wall),
            -2 => self.motion.cursor_shape(x as u8, wall),
            -3 => self.motion.text_press(),
            -4 => self.motion.clear_obstacles(),
            _ => return self.motion.input(kind, x, -y, wall),
        }
        true
    }
    fn sample(&mut self, wall: f64, width: f64, height: f64) {
        let frame = if let Some(scene) = &mut self.preview {
            scene.frame(wall)
        } else {
            // Use 0 as the upper edge. Changing the page height must not
            // shift the previous mouse event or the last destination.
            let output =
                self.motion
                    .sample(wall, self.height, [0., -height.max(1.), width.max(1.), 0.]);
            SceneFrame {
                sample: self.motion.sample,
                output,
                time: wall,
                height: self.height,
                ball: self.diameter,
                delay: output.next,
            }
        };
        let SceneFrame {
            output: o,
            sample: s,
            height: size,
            ball,
            delay,
            time,
        } = frame;
        let (travel, speed, yaw) = self.motion.navigation();
        self.sample = s;
        self.pose = None;
        let [gx, gy] = s.gaze.unwrap_or(s.target);
        self.frame = Frame {
            left: o.x,
            top: -o.y - 1.5 * size,
            deadline: o.next,
            cell: s.native_frame() as f64,
            clip: s.clip as usize as f64,
            age: s.age,
            heading: s.heading.into(),
            side: s.side.into(),
            actor: s.actor.into(),
            below: s.below.into(),
            target_x: s.target[0],
            target_y: s.target[1],
            pointer_x: o.hot_x,
            pointer_y: -o.hot_y,
            goal_x: o.goal_x,
            goal_y: -o.goal_y,
            effect: o.effect.into(),
            advance: o.advance.into(),
            guide: o.guide.into(),
            pulse: o.pulse.into(),
            trail: o.trail.into(),
            hidden: o.hidden.into(),
            ball_x: o.ball_x.into(),
            ball_y: o.ball_y.into(),
            squash: o.squash.into(),
            radius: f64::from(o.radius) / size,
            opacity: o.opacity.into(),
            echo_x: o.echo_x.into(),
            echo_y: -f64::from(o.echo_y),
            echo: o.echo.into(),
            echo_yaw: o.echo_yaw.into(),
            spin_x: o.spin[0].into(),
            spin_y: o.spin[1].into(),
            spin_z: o.spin[2].into(),
            spin_w: o.spin[3].into(),
            stretch: o.form[0].into(),
            shear: o.form[1].into(),
            waist: o.form[2].into(),
            inflation: o.form[3].into(),
            performance: s.performance.act as u8 as f64,
            phase: if s.performance.act == Act::None {
                0.
            } else {
                s.performance.phase()
            },
            pillow: s.pillow.into(),
            cuddle: s.cuddle.is_some().into(),
            reading: s.reading.into(),
            gaze_x: gx,
            gaze_y: gy,
            travel: travel.into(),
            speed,
            yaw,
            lead: s.lead,
            time,
            height: size,
            diameter: ball,
            delay,
            coasting: s.coasting.into(),
            menu: self.motion.popup_active(wall).into(),
        };
    }
    fn solve(&mut self) -> &Pose {
        self.pose
            .get_or_insert_with(|| self.rig.pose(self.sample, self.frame.time))
    }
}

// One slot per independent surface. There is no global desktop session.
// A frame may be sampled at display rate, with IK only on a pose deadline.
thread_local! {
    static STAGES: RefCell<[Stage; 3]> = RefCell::default();
}
fn with_stage<T>(id: usize, f: impl FnOnce(&mut Stage) -> T) -> T {
    STAGES.with_borrow_mut(|stages| f(&mut stages[id]))
}
#[no_mangle]
pub extern "C" fn reset(id: usize, t: f64) {
    with_stage(id, |s| s.reset(id == 2, t))
}
#[no_mangle]
pub extern "C" fn configure(id: usize, size: f64, diameter: f64, flags: i32) {
    with_stage(id, |s| s.configure(size, diameter, flags))
}
#[no_mangle]
pub extern "C" fn event(id: usize, kind: i32, x: f64, y: f64, t: f64) -> i32 {
    with_stage(id, |s| {
        s.event(kind, x, y, t) as i32 | ((s.motion.holding() as i32) << 1)
    })
}
#[no_mangle]
pub extern "C" fn reserve(
    id: usize,
    kind: i32,
    l: f64,
    top: f64,
    r: f64,
    b: f64,
    x: f64,
    y: f64,
    t: f64,
) {
    with_stage(id, |s| {
        let region = [l, -b, r, -top];
        match kind {
            1 => s.motion.watch_text(region, [x, -y], t),
            2 => s.motion.popup(true, Some(region), t),
            3 => s.motion.popup(false, None, t),
            _ => s.motion.reserve_text(None),
        }
    })
}
#[no_mangle]
pub extern "C" fn sample(id: usize, t: f64, width: f64, height: f64) -> *const f64 {
    with_stage(id, |s| {
        s.sample(t, width, height);
        &s.frame.left as *const _
    })
}
#[no_mangle]
pub extern "C" fn solve(id: usize) -> *const f32 {
    with_stage(id, |s| s.solve().view.as_ptr())
}
#[no_mangle]
pub extern "C" fn fields() -> *const u8 {
    FIELDS.as_ptr()
}
#[no_mangle]
pub extern "C" fn count() -> usize {
    FIELDS.len()
}

const MESH: &[u8] = include_bytes!("../../../art/runtime/assets/owl.bin");
const MAP: &[u8] = include_bytes!("../../../art/runtime/assets/plumage.jpg");
const ASSETS: [&[u8]; 6] = [MESH, MAP, SPARKS, LETTER, &MOTION, &SUPPORT];
#[no_mangle]
pub extern "C" fn asset(index: usize) -> *const u8 {
    ASSETS[index].as_ptr()
}
#[no_mangle]
pub extern "C" fn length(index: usize) -> usize {
    ASSETS[index].len()
}
const _: () = assert!(size_of::<Pose>() == (8 + 12 * JOINTS) * 4);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_is_flat_and_matches_the_key_table() {
        assert_eq!(size_of::<Frame>(), FIELDS.split_whitespace().count() * 8);
        assert!(ASSETS.iter().all(|data| !data.is_empty()));
    }

    #[test]
    fn screen_coordinates_survive_an_independent_rehearsal_and_a_resize() {
        reset(0, 0.);
        configure(0, 139., 19., 14);
        event(0, 0, 327.5, 463., 0.);
        sample(0, 0., 960., 740.);
        reset(2, 0.);
        configure(2, 139., 19., 14);
        event(2, -3, 0., 0., 0.);
        sample(2, 1.6, 264., 470.);
        with_stage(2, |s| {
            assert_eq!(s.sample.performance.act, Act::Proud);
            assert!((s.frame.time - 0.8).abs() < 1e-8);
        });
        sample(0, 0.1, 960., 650.);
        with_stage(0, |s| {
            assert_eq!(s.sample.performance.act, Act::None);
            assert_eq!((s.frame.pointer_x, s.frame.pointer_y), (327.5, 463.));
            let first = s.solve().motion;
            assert_eq!(first, s.solve().motion);
        });
    }

    #[test]
    fn a_real_wink_is_interruptible_and_a_selection_is_not_a_drag() {
        let mut s = Stage::default();
        s.reset(false, 0.);
        s.configure(139., 19., 14);
        for i in 0..3 {
            let at = i as f64 * 0.32;
            s.event(1, 404., 280., at);
            s.sample(at, 1280., 800.);
            s.event(2, 404., 280., at + 0.04);
        }
        s.sample(1.34, 1280., 800.);
        assert_eq!(s.sample.performance.act, Act::Proud);
        s.event(1, 404., 280., 1.35);
        s.event(-3, 0., 0., 1.35);
        s.event(0, 203., 396., 1.38);
        s.sample(1.4, 1280., 800.);
        assert_eq!(s.sample.performance.act, Act::None);
        assert!(s.sample.reading);
        assert_ne!(s.sample.clip, sovushka::Clip::Hold);
    }
}
