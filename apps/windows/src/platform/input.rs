//! Background input is mouse-only. There is no keyboard device, event
//! suppression, cursor warp or text query. Optional caret tracking consumes
//! the foreground thread's insertion rectangle, never its contents.
use super::*;
use std::cell::Cell;
use windows_sys::Win32::{
    System::RemoteDesktop::*,
    UI::{Accessibility::*, Input::*},
};

pub(super) fn position() -> Result<Point, String> {
    let mut p = POINT::default();
    // SAFETY: the foreground desktop writes only to our local POINT.
    if unsafe { GetCursorPos(&mut p) } == 0 {
        Err(failed("GetCursorPos"))
    } else {
        Ok([p.x, p.y])
    }
}

pub(super) struct Monitors {
    sink: HWND,
    recent: [Option<Display>; 2],
}
impl Monitors {
    pub fn new(sink: HWND) -> Self {
        Self {
            sink,
            recent: [None; 2],
        }
    }
    pub fn invalidate(&mut self) {
        self.recent = [None; 2];
    }
    pub fn at(&mut self, p: Point) -> Display {
        if let Some(d) = self.recent.iter().flatten().find(|d| d.contains(p)) {
            return *d;
        }
        // SAFETY: the monitor is borrowed. The unshown per-monitor-aware
        // sink is moved only on cache misses to get effective DPI using
        // GetDpiForWindow. The physical pointer is never moved.
        unsafe {
            let monitor = MonitorFromPoint(POINT { x: p[0], y: p[1] }, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if monitor.is_null() || GetMonitorInfoW(monitor, &mut info.monitorInfo) == 0 {
                return self.recent[0].unwrap_or_default();
            }
            let r = info.monitorInfo.rcMonitor;
            let mut mode = DEVMODEW {
                dmSize: size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode);
            SetWindowPos(
                self.sink,
                null_mut(),
                r.left + (r.right - r.left) / 2,
                r.top + (r.bottom - r.top) / 2,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE,
            );
            let dpi = GetDpiForWindow(self.sink).max(96);
            let hz = if mode.dmDisplayFrequency >= 24 {
                mode.dmDisplayFrequency
            } else {
                60
            };
            let d = Display {
                bounds: [r.left, r.top, r.right, r.bottom],
                dpi,
                hz,
            };
            self.recent = [Some(d), self.recent[0]];
            d
        }
    }
}

fn listen(sink: HWND, on: bool) -> Result<(), String> {
    let descriptor = RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: 2,
        dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
        hwndTarget: if on { sink } else { null_mut() },
    };
    // SAFETY: RegisterRawInputDevices copies the descriptor and the caller
    // removes the registration before releasing its target HWND.
    if unsafe { RegisterRawInputDevices(&descriptor, 1, size_of::<RAWINPUTDEVICE>() as u32) } == 0 {
        return Err(failed("Registering mouse input"));
    }
    Ok(())
}

pub(super) struct Devices {
    sink: HWND,
    wts: bool,
    enabled: bool,
    watcher: Option<Reading>,
    shared: [HCURSOR; 8],
}
impl Devices {
    pub fn new(window: HWND, watch: bool) -> Result<Self, String> {
        listen(window, true)?;
        // SAFETY: cursor handles from the system are borrowed. Notifications
        // are directed only to this thread's hidden window in its own session.
        let wts = unsafe { WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION) != 0 };
        let shared = [
            IDC_IBEAM,
            IDC_HAND,
            IDC_SIZEWE,
            IDC_SIZENS,
            IDC_SIZENWSE,
            IDC_SIZENESW,
            IDC_SIZEALL,
            IDC_CROSS,
        ]
        .map(|id| unsafe { LoadCursorW(null_mut(), id) });
        let mut dev = Self {
            sink: window,
            wts,
            enabled: true,
            watcher: None,
            shared,
        };
        dev.reading(watch);
        Ok(dev)
    }
    pub fn listening(&mut self, on: bool) -> Result<(), String> {
        if self.enabled != on {
            listen(self.sink, on)?;
            self.enabled = on;
        }
        Ok(())
    }
    pub fn reading(&mut self, on: bool) {
        if on != self.watcher.is_some() {
            self.watcher = on.then(|| Reading::install(self.sink));
        }
    }
    pub fn shape(&self) -> u8 {
        let mut cursor = CURSORINFO {
            cbSize: size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: query only. Custom cursors remain unmodified.
        if unsafe { GetCursorInfo(&mut cursor) } == 0 || cursor.hCursor.is_null() {
            return 0;
        }
        self.shared
            .iter()
            .position(|v| *v == cursor.hCursor)
            .map_or(0, |i| [1, 2, 3, 4, 5, 6, 7, 9][i])
    }
}
impl Drop for Devices {
    fn drop(&mut self) {
        self.watcher = None;
        let _ = self.listening(false);
        if self.wts {
            // SAFETY: registration belongs to this window and its owner thread.
            unsafe {
                WTSUnRegisterSessionNotification(self.sink);
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Mouse {
    latest: Option<Event>,
}
impl Mouse {
    pub fn flush(&mut self, c: &mut Controller, monitors: &mut Monitors) {
        if let Some(mut motion) = self.latest.take() {
            // The final physical position includes pointer acceleration,
            // device scaling and OS clipping. Raw counts alone do not.
            motion.point = position().unwrap_or(motion.point);
            c.event(motion, monitors.at(motion.point));
        }
    }
    pub fn receive(
        &mut self,
        msg: &MSG,
        t: f64,
        c: &mut Controller,
        monitors: &mut Monitors,
        devices: &Devices,
    ) {
        let mut input = RAWINPUT::default();
        let mut len = size_of::<RAWINPUT>() as u32;
        // SAFETY: WM_INPUT supplies a live, borrowed HRAWINPUT. The union is
        // read only after checking both the byte count and RIM_TYPEMOUSE.
        let bytes = unsafe {
            GetRawInputData(
                msg.lParam as HRAWINPUT,
                RID_INPUT,
                (&mut input as *mut RAWINPUT).cast(),
                &mut len,
                size_of::<RAWINPUTHEADER>() as u32,
            )
        };
        if bytes == u32::MAX
            || bytes < (size_of::<RAWINPUTHEADER>() + size_of::<RAWMOUSE>()) as u32
            || input.header.dwType != RIM_TYPEMOUSE
        {
            return;
        }
        let m = unsafe { input.data.mouse };
        // Inspect the pointer only at a physical press, even if a drag and
        // release arrive in the same display interval.
        if unsafe { u32::from(m.Anonymous.Anonymous.usButtonFlags) } & RI_MOUSE_LEFT_BUTTON_DOWN
            != 0
        {
            c.cursor(devices.shape(), t);
        }
        self.packet([msg.pt.x, msg.pt.y], m, t, c, monitors);
    }
    fn packet(
        &mut self,
        point: Point,
        m: RAWMOUSE,
        t: f64,
        c: &mut Controller,
        monitors: &mut Monitors,
    ) {
        // SAFETY: the button flags and signed wheel delta are the two words of the same union.
        let buttons = unsafe { m.Anonymous.Anonymous };
        let flags = u32::from(buttons.usButtonFlags);
        if flags == 0 {
            self.latest = Some(Event {
                kind: 0,
                point,
                time: t,
            });
            return;
        }
        // Preserve the queued position at each button edge, including a fast
        // click and release which have already passed by the time we run.
        if let Some(e) = self.latest.take() {
            c.event(e, monitors.at(e.point));
        }
        let d = monitors.at(point);
        let mut send = |kind| {
            c.event(
                Event {
                    kind,
                    point,
                    time: t,
                },
                d,
            )
        };
        if m.lLastX != 0 || m.lLastY != 0 {
            send(0);
        }
        for (flag, k) in [
            (RI_MOUSE_LEFT_BUTTON_DOWN, 1),
            (RI_MOUSE_LEFT_BUTTON_UP, 2),
            (RI_MOUSE_RIGHT_BUTTON_DOWN, 3),
            (RI_MOUSE_MIDDLE_BUTTON_DOWN, 10),
            (RI_MOUSE_MIDDLE_BUTTON_UP, 11),
        ] {
            if flags & flag != 0 {
                send(k);
            }
        }
        if flags & (RI_MOUSE_WHEEL | RI_MOUSE_HWHEEL) != 0 {
            let delta = buttons.usButtonData as i16;
            if delta != 0 {
                send(if (delta < 0) ^ (flags & RI_MOUSE_HWHEEL != 0) {
                    4
                } else {
                    7
                });
            }
        }
    }
}

thread_local! {
    static TARGET:Cell<HWND>=const {Cell::new(null_mut())};
    static PENDING:Cell<bool>=const {Cell::new(false)};
}

// SAFETY: OUTOFCONTEXT delivers callbacks on the registering message thread.
// Only the event type and object ID are inspected. No HWND is dereferenced.
unsafe extern "system" fn observe(
    _: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    let target = TARGET.get();
    if target.is_null() {
        return;
    }
    if event == EVENT_SYSTEM_FOREGROUND {
        PostMessageW(target, SWITCH, 0, 0);
    } else if matches!(
        event,
        EVENT_SYSTEM_MENUPOPUPSTART | EVENT_SYSTEM_MENUPOPUPEND
    ) {
        PostMessageW(
            target,
            POPUP,
            (event == EVENT_SYSTEM_MENUPOPUPSTART) as usize,
            window as isize,
        );
    } else if object == OBJID_CARET
        && !PENDING.replace(true)
        && PostMessageW(target, CARET, 0, 0) == 0
    {
        PENDING.set(false);
    }
}
pub(super) struct Reading([HWINEVENTHOOK; 4]);
impl Reading {
    fn install(sink: HWND) -> Self {
        TARGET.set(sink);
        PENDING.set(false);
        // SAFETY: this static callback is valid for process lifetime. The
        // out-of-context subscription never loads code into another process.
        Self(
            [
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_MENUPOPUPSTART,
                EVENT_SYSTEM_MENUPOPUPEND,
            ]
            .map(|event| unsafe {
                SetWinEventHook(
                    event,
                    event,
                    null_mut(),
                    Some(observe),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            }),
        )
    }
    pub fn consume() {
        PENDING.set(false);
    }
}
impl Drop for Reading {
    fn drop(&mut self) {
        TARGET.set(null_mut());
        PENDING.set(false);
        for hook in self.0 {
            if !hook.is_null() {
                // SAFETY: on the same thread that registered this exact hook.
                unsafe {
                    UnhookWinEvent(hook);
                }
            }
        }
    }
}

pub(super) fn popup_rect(menu: HWND) -> Option<[i32; 4]> {
    let mut r = RECT::default();
    // SAFETY: event HWNDs are borrowed. An inaccessible or expired window
    // simply falls back to the last pointer anchor. Never inspect its text.
    if menu.is_null()
        || unsafe { GetWindowRect(menu, &mut r) } == 0
        || !(8..=2200).contains(&(r.right - r.left))
        || !(8..=3200).contains(&(r.bottom - r.top))
    {
        return None;
    }
    Some([r.left, r.top, r.right, r.bottom])
}

pub(super) fn candidate_area([x, y, r, b]: [i32; 4], monitor: Display) -> [i32; 4] {
    let [l, t, right, bottom] = monitor.bounds;
    let px = |n: f64| (n * monitor.scale()).round() as i32;
    let width = px(436.).max((r - x) + px(124.)).min(right - l);
    let start = (x - px(82.)).clamp(l, right - width);
    let mut above = px(27.);
    let mut below = px(144.);
    if bottom - b < px(150.) && y - t > px(150.) {
        std::mem::swap(&mut above, &mut below);
    }
    [
        start,
        (y - above).max(t),
        start + width,
        (b + below).min(bottom),
    ]
}
pub(super) fn caret() -> Option<([i32; 4], Point)> {
    let mut g = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: foreground GUI state and client-to-screen geometry only. The
    // returned window handle is borrowed and never cached across messages.
    unsafe {
        if GetGUIThreadInfo(0, &mut g) == 0 || g.hwndCaret.is_null() {
            return None;
        }
        let mut p = POINT {
            x: g.rcCaret.left,
            y: g.rcCaret.top,
        };
        let mut q = POINT {
            x: g.rcCaret.right,
            y: g.rcCaret.bottom,
        };
        if ClientToScreen(g.hwndCaret, &mut p) == 0 || ClientToScreen(g.hwndCaret, &mut q) == 0 {
            return None;
        }
        let h = (q.y - p.y).clamp(12, 128);
        Some(([p.x, p.y, q.x.max(p.x + 1), p.y + h], [p.x, p.y + h / 2]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sovushka::Clip;

    #[test]
    fn register_only_mouse_then_release_it() {
        let window = host().unwrap();
        let mut d = Devices::new(window.0, false).unwrap();
        let mut registrations = [RAWINPUTDEVICE::default(); 8];
        let mut count = registrations.len() as u32;
        // SAFETY: inspect the registration table of this test process only.
        let n = unsafe {
            GetRegisteredRawInputDevices(
                registrations.as_mut_ptr(),
                &mut count,
                size_of::<RAWINPUTDEVICE>() as u32,
            )
        };
        assert_ne!(n, u32::MAX);
        assert!(registrations[..n as usize]
            .iter()
            .any(|r| r.hwndTarget == window.0 && r.usUsagePage == 1 && r.usUsage == 2));
        assert!(registrations[..n as usize].iter().all(|r| r.usUsage != 6));
        d.listening(false).unwrap();
        d.listening(true).unwrap();
        d.listening(false).unwrap();
        eprintln!("Session registration returned {}", d.wts);
        d.reading(true);
        assert!(d.watcher.as_ref().unwrap().0.iter().all(|h| !h.is_null()));
        d.reading(false);
    }

    #[test]
    fn ime_reservation_flips_above_the_last_line_on_a_scaled_left_display() {
        let monitor = Display {
            bounds: [-2340, -60, 0, 1380],
            dpi: 144,
            hz: 60,
        };
        assert_eq!(
            candidate_area([-52, 1330, -51, 1360], monitor),
            [-654, 1114, 0, 1380]
        );
        assert_eq!(
            candidate_area([-2210, 0, -2208, 30], monitor),
            [-2333, -41, -1679, 246]
        );
    }
    #[test]
    fn combined_edges_middle_and_signed_wheel() {
        let window = host().unwrap();
        let mut monitors = Monitors::new(window.0);
        let mut c = Controller::new(Options::default(), monitors.at([500, 420]), [500, 420], 0.);
        c.tick(0.);
        let mut mouse = Mouse::default();
        let raw = |flags: u32, delta: i16| RAWMOUSE {
            Anonymous: RAWMOUSE_0 {
                Anonymous: RAWMOUSE_0_0 {
                    usButtonFlags: flags as u16,
                    usButtonData: delta as u16,
                },
            },
            ..Default::default()
        };
        mouse.packet(
            [501, 420],
            raw(RI_MOUSE_LEFT_BUTTON_DOWN | RI_MOUSE_LEFT_BUTTON_UP, 0),
            0.05,
            &mut c,
            &mut monitors,
        );
        assert_eq!(c.edges, 2);
        assert_eq!(c.tick(0.06).sample.clip, Clip::Kick);
        mouse.packet(
            [501, 420],
            raw(RI_MOUSE_RIGHT_BUTTON_DOWN, 0),
            0.17,
            &mut c,
            &mut monitors,
        );
        assert_eq!(c.tick(0.18).sample.clip, Clip::Tap);
        mouse.packet(
            [501, 420],
            raw(RI_MOUSE_MIDDLE_BUTTON_DOWN, 0),
            0.3,
            &mut c,
            &mut monitors,
        );
        assert_eq!(c.tick(0.32).sample.clip, Clip::Flutter);
        mouse.packet(
            [501, 420],
            raw(RI_MOUSE_MIDDLE_BUTTON_UP, 0),
            0.34,
            &mut c,
            &mut monitors,
        );
        mouse.packet(
            [501, 420],
            raw(RI_MOUSE_WHEEL, -120),
            0.36,
            &mut c,
            &mut monitors,
        );
        assert_eq!(c.tick(0.38).sample.clip, Clip::Curl);
        mouse.packet(
            [511, 420],
            raw(RI_MOUSE_HWHEEL, -30),
            0.60,
            &mut c,
            &mut monitors,
        );
        let f = c.tick(0.64);
        assert_eq!(f.hot(), [511, 420]);
        assert_eq!(f.sample.clip, Clip::Roll);
        assert_eq!(c.edges, 7);
    }
}
