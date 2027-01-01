#[path = "../../desktop.rs"]
mod services;

#[cfg(target_os = "macos")]
mod mac {
    use sovushka::playground::Playground;
    use sovushka::{resolution, Motion, Output, Pose, Rig};
    use std::cell::RefCell;
    thread_local! {
        static STATE:RefCell<Motion>=RefCell::default();
        static RIG:RefCell<Rig>=RefCell::default();
        static SCENE:RefCell<Option<(Playground,Rig)>>=const{RefCell::new(None)};
    }
    #[no_mangle]
    extern "C" fn play_event(kind: i32, x: f64, y: f64, t: f64) {
        SCENE.with_borrow_mut(|state| {
            if kind == -1 {
                *state = None;
                return;
            }
            let (player, rig) =
                state.get_or_insert_with(|| (Playground::new(t, true), Rig::default()));
            match kind {
                -2 => player.slow(x != 0., t),
                -4 => player.behavior(x != 0., y != 0.),
                -3 => {
                    player.next_act(t);
                    *rig = Rig::default();
                }
                _ => player.input(kind, [x, y], t),
            }
        });
    }
    #[repr(C)]
    struct PlayFrame {
        output: Output,
        pose: Pose,
        delay: f64,
        height: f64,
        ball: f64,
    }
    #[no_mangle]
    extern "C" fn play_frame(t: f64, h: f64, ball: f64, commands: i32, show: i32) -> PlayFrame {
        SCENE.with_borrow_mut(|state| {
            let (player, rig) =
                state.get_or_insert_with(|| (Playground::new(t, true), Rig::default()));
            player.configure(h, ball, commands != 0, show != 0);
            let f = player.frame(t);
            PlayFrame {
                output: f.output,
                pose: rig.pose(f.sample, f.time),
                delay: f.delay,
                height: f.height,
                ball: f.ball,
            }
        })
    }
    #[no_mangle]
    extern "C" fn reset_motion() {
        STATE.with_borrow_mut(|s| *s = Motion::default());
        RIG.with_borrow_mut(|r| *r = Rig::default());
    }
    #[no_mangle]
    extern "C" fn command_mode(on: i32) {
        STATE.with_borrow_mut(|s| s.commands = on != 0);
    }
    #[no_mangle]
    extern "C" fn show_marble(on: i32) {
        STATE.with_borrow_mut(|s| s.hide_marble = on == 0);
    }
    #[no_mangle]
    extern "C" fn set_behavior(reactions: i32, stories: i32) {
        STATE.with_borrow_mut(|s| s.behavior(reactions != 0, stories != 0));
    }
    #[no_mangle]
    extern "C" fn anchor_marble(on: i32) {
        STATE.with_borrow_mut(|s| s.anchor_marble = on != 0);
    }
    #[no_mangle]
    extern "C" fn cursor_shape(kind: u8, time: f64) {
        STATE.with_borrow_mut(|s| s.cursor_shape(kind, time));
    }
    #[no_mangle]
    extern "C" fn ball_diameter(value: f64) {
        STATE.with_borrow_mut(|s| s.set_ball_diameter(value));
    }
    #[no_mangle]
    extern "C" fn text_press() {
        STATE.with_borrow_mut(Motion::text_press);
    }
    #[no_mangle]
    extern "C" fn popup_active(t: f64) -> i32 {
        STATE.with_borrow(|s| s.popup_active(t)) as i32
    }
    #[no_mangle]
    extern "C" fn obstacle_event(k: i32, l: f64, b: f64, r: f64, u: f64, t: f64) {
        STATE.with_borrow_mut(|s| {
            if k < 0 {
                s.clear_obstacles()
            } else {
                s.popup(k != 0, Some([l, b, r, u]), t)
            }
        });
    }
    #[no_mangle]
    extern "C" fn reserve_text(l: f64, b: f64, r: f64, u: f64) {
        STATE.with_borrow_mut(|s| s.reserve_text((r > l && u > b).then_some([l, b, r, u])));
    }
    #[no_mangle]
    extern "C" fn focus_text(l: f64, b: f64, r: f64, u: f64, x: f64, y: f64, t: f64) {
        STATE.with_borrow_mut(|s| s.watch_text([l, b, r, u], [x, y], t));
    }
    #[no_mangle]
    extern "C" fn typing_activity(t: f64) {
        STATE.with_borrow_mut(|s| s.note_typing(t));
    }
    #[repr(C)]
    struct Point {
        x: f64,
        y: f64,
    }
    #[no_mangle]
    extern "C" fn destination() -> Point {
        STATE.with_borrow(|s| {
            let [x, y] = s.destination();
            Point { x, y }
        })
    }
    #[no_mangle]
    extern "C" fn input_event(k: i32, x: f64, y: f64, t: f64) -> i32 {
        STATE.with_borrow_mut(|s| s.input(k, x, y, t)) as i32
    }
    #[no_mangle]
    extern "C" fn sample_frame(t: f64, size: f64, l: f64, b: f64, r: f64, u: f64) -> Output {
        STATE.with_borrow_mut(|s| {
            let mut out = s.sample(t, size, [l, b, r, u]);
            out.frame = s.sample.native_frame();
            out
        })
    }
    #[no_mangle]
    extern "C" fn envelope_mesh() -> *const u8 {
        sovushka::LETTER.as_ptr()
    }
    #[no_mangle]
    extern "C" fn envelope_length() -> usize {
        sovushka::LETTER.len()
    }
    #[no_mangle]
    extern "C" fn pose_for(t: f64) -> Pose {
        let sample = STATE.with_borrow(|s| s.sample);
        RIG.with_borrow_mut(|r| r.pose(sample, t))
    }
    #[no_mangle]
    extern "C" fn pixels(size: f64, scale: f64) -> i32 {
        resolution(size, scale)
    }
    // The returned slice is read-only and lives for the lifetime of the app.
    // Each frame has twelve packed 12-byte entries. AppKit only borrows it.
    #[no_mangle]
    extern "C" fn sparks(index: i32) -> *const u8 {
        let start = (index as usize).saturating_mul(sovushka::SPARK_STRIDE);
        sovushka::SPARKS
            .get(start..)
            .filter(|s| s.len() >= sovushka::SPARK_STRIDE)
            .map_or(std::ptr::null(), |s| s.as_ptr())
    }
    extern "C" {
        fn desktop();
    }
    pub fn run() {
        // SAFETY: AppKit enters on the main thread. The delegate detaches
        // monitors before return. All cross-language values are copied.
        unsafe { desktop() }
    }
}
#[cfg(target_os = "macos")]
fn main() {
    mac::run()
}
#[cfg(target_os = "windows")]
fn main() {
    eprintln!(
        "Use cargo run --release --locked -p sovushka-windows to start the Windows companion."
    )
}
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn main() {
    eprintln!("Desktop builds target macOS and Windows.")
}
