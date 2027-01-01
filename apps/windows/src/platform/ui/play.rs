//! The preview lives only on the Settings thread. Local mouse coordinates
//! never enter the desktop input queue. A one-shot timer advances the scene
//! until its next deadline, including an indefinite wait after sleep.
use super::*;
use sovushka::playground::{Playground, WIDTH};
use sovushka_windows::Tick;
use std::cell::RefCell;

const CLOCK: usize = 801;
#[cfg(test)]
pub(super) fn seek_demo() {
    PLAYER.with_borrow_mut(|opt| {
        let p = opt.as_mut().unwrap();
        p.start -= std::time::Duration::from_millis(1240);
        let frame = p.motion.frame(p.now());
        assert!((180..324).contains(&frame.output.frame));
    });
}
#[cfg(test)]
pub(super) fn assert_hotspot(at: [f64; 2]) {
    PLAYER.with_borrow_mut(|opt| {
        let p = opt.as_mut().unwrap();
        let o = p.motion.frame(p.now()).output;
        assert!((o.hot_x - at[0]).abs() < 0.1 && (o.hot_y + at[1]).abs() < 0.1);
    });
}
struct Player {
    start: Instant,
    motion: Playground,
    stage: Stage,
    next_move: f64,
    pressed: i32,
}
impl Player {
    fn new(options: Options, slow: bool) -> Self {
        Self {
            start: Instant::now(),
            motion: Playground::new(0., slow),
            stage: Stage::new(options.baked),
            next_move: 0.,
            pressed: 0,
        }
    }
    fn now(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }
}
thread_local! {static PLAYER:RefCell<Option<Player>>=const{RefCell::new(None)};}

unsafe fn notify_parent(active: bool) {
    let state = STATE.get();
    if !state.test {
        PostMessageW(state.host as HWND, PREVIEW_ACTIVE, active as usize, 0);
    }
}
pub(super) unsafe fn stop(h: HWND) {
    if !STATE.get().playing {
        return;
    }
    update(|s| s.playing = false);
    let child = GetDlgItem(h, PREVIEW);
    KillTimer(child, CLOCK);
    PLAYER.set(None);
    if !child.is_null() && GetCapture() == child {
        ReleaseCapture();
    }
    notify_parent(false);
    SetDlgItemTextW(h, PLAY, w!("Test"));
    redraw(h, PLAY);
    redraw(h, PREVIEW);
}
pub(super) unsafe fn command(h: HWND, id: i32) {
    if id == PLAY && STATE.get().playing {
        stop(h);
        return;
    }
    if id == SPEED {
        update(|s| s.full_speed = !s.full_speed);
        SetDlgItemTextW(
            h,
            SPEED,
            if STATE.get().full_speed {
                w!("1×")
            } else {
                w!("0.5×")
            },
        );
        redraw(h, SPEED);
        if !STATE.get().playing {
            return;
        }
    }
    let before = STATE.get();
    if !before.playing {
        PLAYER.set(Some(Player::new(before.draft, !before.full_speed)));
        update(|s| s.playing = true);
        notify_parent(true);
        SetDlgItemTextW(h, PLAY, w!("Stop"));
        redraw(h, PLAY);
    }
    PLAYER.with_borrow_mut(|opt| {
        if let Some(p) = opt {
            let t = p.now();
            p.motion.slow(!before.full_speed, t);
            if id == NEXT_ACT {
                p.motion.next_act(t);
                p.stage.invalidate();
            }
        }
    });
    redraw(h, PREVIEW);
}
unsafe fn event(child: HWND, kind: i32, point: POINT) -> bool {
    let s = STATE.get();
    let unit = WIDTH / s.px(SIDEBAR) as f64;
    let at = [point.x as f64 * unit, point.y as f64 * unit];
    let Some((paint, capture)) = PLAYER.with_borrow_mut(|opt| {
        let p = opt.as_mut()?;
        if p.pressed == 0 && (!(94.0..480.).contains(&at[1]) || !(0.0..WIDTH).contains(&at[0])) {
            return None;
        }
        let t = p.now();
        let capture = match kind {
            1 | 10 => {
                p.pressed = kind;
                1
            }
            2 | 11 => {
                p.pressed = 0;
                -1
            }
            _ => 0,
        };
        p.motion.input(kind, at, t);
        Some((kind != 0 || t >= p.next_move, capture))
    }) else {
        return false;
    };
    if capture == 1 {
        SetCapture(child);
    }
    if capture < 0 && GetCapture() == child {
        ReleaseCapture();
    }
    if paint {
        InvalidateRect(child, null(), 0);
    }
    true
}
fn coords(l: LPARAM) -> POINT {
    POINT {
        x: l as i16 as i32,
        y: (l >> 16) as i16 as i32,
    }
}
pub(super) unsafe fn wheel(child: HWND, w: WPARAM, l: LPARAM) -> bool {
    let mut pt = coords(l);
    let delta = (w >> 16) as i16;
    delta != 0
        && ScreenToClient(child, &mut pt) != 0
        && event(child, if delta > 0 { 4 } else { 7 }, pt)
}
pub(super) unsafe fn handle(child: HWND, message: u32, w: WPARAM, l: LPARAM) -> bool {
    if message == WM_TIMER && w == CLOCK {
        KillTimer(child, CLOCK);
        if STATE.get().playing {
            InvalidateRect(child, null(), 0);
        }
        return true;
    }
    if !STATE.get().playing {
        return false;
    }
    match message {
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => return wheel(child, w, l),
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            let active = PLAYER.with_borrow(|p| p.as_ref().map_or(0, |p| p.pressed));
            if active != 0 {
                let mut pt = POINT::default();
                GetCursorPos(&mut pt);
                ScreenToClient(child, &mut pt);
                return event(child, active + 1, pt);
            }
            return false;
        }
        WM_CONTEXTMENU => return true,
        _ => {}
    }
    let kind = match message {
        WM_MOUSEMOVE => 0,
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => 1,
        WM_LBUTTONUP => 2,
        WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => 3,
        WM_RBUTTONUP => return true,
        WM_MBUTTONDOWN | WM_MBUTTONDBLCLK => 10,
        WM_MBUTTONUP => 11,
        _ => return false,
    };
    event(child, kind, coords(l))
}

pub(super) unsafe fn paint(child: HWND, dst: &mut [u32], width: usize, options: Options) {
    let delay = PLAYER.with_borrow_mut(|opt| {
        let Some(p) = opt.as_mut() else {
            return -1.;
        };
        let now = p.now();
        p.motion.behavior(options.reactions, options.stories);
        p.motion.configure(
            options.height as f64,
            options.diameter as f64,
            options.commands,
            options.ball,
        );
        let f = p.motion.frame(now);
        let scale = width as f64 / WIDTH;
        let y = (94. * scale).round() as usize;
        let end = ((480. * scale).round() as usize).min(dst.len() / width);
        let tick = Tick {
            output: f.output,
            sample: f.sample,
            time: f.time,
            repaint: true,
            latest: None,
            options: Options {
                height: f.height as u16,
                diameter: f.ball as u16,
                ..options
            },
            scale,
            hot_scale: scale,
            offset: [0.; 2],
        };
        p.stage
            .draw(&tick)
            .composite(&mut dst[y * width..end * width], width, [0, y as i32]);
        // An early coalesced move must still repaint a sleeping preview.
        p.next_move = if f.delay < 0. { now } else { now + 1. / 60. };
        if f.delay < 0. {
            -1.
        } else {
            (f.delay - (p.now() - now)).max(0.)
        }
    });
    KillTimer(child, CLOCK);
    if delay >= 0. {
        SetTimer(child, CLOCK, (delay * 1000.).ceil().max(1.) as u32, None);
    }
}
