//! The main thread owns the input sink, timer, caret hooks and overlay windows.
//! The Shell and modeless Settings window live on one separate UI thread.
//! Only integer commands cross the thread boundary. No callback holds a Rust
//! reference to a renderer, controller or another thread's window storage.
#[cfg(feature = "cursor-lab")]
mod arrow;
mod bench;
mod check;
mod compat;
mod focus;
mod input;
mod surface;
mod ui;
use input::{Devices, Monitors, Reading};
use sovushka_windows::{Controller, Display, Event, Options, Point, Stage};
use std::mem::size_of;
use std::ptr::{null, null_mut};
use std::time::Instant;
use surface::Desktop;
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::*},
        UI::WindowsAndMessaging::*,
    },
};

const QUIT: u32 = WM_APP + 10;
const SET_OPTIONS: u32 = WM_APP + 11;
const PAUSE: u32 = WM_APP + 12;
const DISPLAY: u32 = WM_APP + 13;
const POWER: u32 = WM_APP + 14;
const SESSION: u32 = WM_APP + 15;
const CARET: u32 = WM_APP + 16;
const SWITCH: u32 = WM_APP + 17;
const OPEN: u32 = WM_APP + 18;
const CLOSE_UI: u32 = WM_APP + 19;
const PREVIEW_ACTIVE: u32 = WM_APP + 20;
const POPUP: u32 = WM_APP + 21;
const CONTEXT: u32 = WM_APP + 22;
const APP_LIST: u32 = WM_APP + 23;
#[cfg(feature = "cursor-lab")]
const USE_ARROW: u32 = WM_APP + 24;
const CLASS: *const u16 = w!("Sovushka.Controller.1");
const DIALOG: *const u16 = w!("Sovushka.Settings.1");

fn failed(what: &str) -> String {
    format!("{what} failed ({})", std::io::Error::last_os_error())
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn instance() -> HINSTANCE {
    // SAFETY: a null file name obtains a borrowed process module handle.
    unsafe { GetModuleHandleW(null()) }
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: only non-null, owned kernel handles enter this type.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

struct OwnedWindow(HWND);
impl OwnedWindow {
    fn create(class: *const u16, style: u32) -> Result<Self, String> {
        // SAFETY: classes are registered with static UTF-16 names and static
        // callbacks. All windows start hidden and have no owner or user data.
        let h = unsafe {
            CreateWindowExW(
                style,
                class,
                w!(""),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                instance(),
                null(),
            )
        };
        if h.is_null() {
            Err(failed("CreateWindowExW"))
        } else {
            Ok(Self(h))
        }
    }
}
impl Drop for OwnedWindow {
    fn drop(&mut self) {
        // SAFETY: HWNDs never leave their owner thread through this wrapper.
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
fn register(class: *const u16, proc: WNDPROC, settings: bool) -> Result<(), String> {
    let mut desc = WNDCLASSW {
        lpfnWndProc: proc,
        hInstance: instance(),
        lpszClassName: class,
        ..Default::default()
    };
    // SAFETY: class data is copied by USER32. Stock cursors and class icons
    // loaded with LoadIconW are shared and must not be destroyed by callers.
    unsafe {
        if settings {
            desc.hbrBackground = (COLOR_BTNFACE + 1) as HBRUSH;
            desc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
            desc.hIcon = LoadIconW(instance(), 101usize as *const u16);
        }
        if RegisterClassW(&desc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(failed("RegisterClassW"));
        }
    }
    Ok(())
}

// The callback forwards broadcast notifications as values only. It can run
// reentrantly inside USER32. Normal input is consumed outside the callback.
unsafe extern "system" fn sink(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_DISPLAYCHANGE => {
            PostMessageW(window, DISPLAY, 0, 0);
            0
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE => {
            // A theme or cursor broadcast is not a change of monitor layout.
            // Preserve a running action and never reset a guard in response
            // to a notification caused by its own installation.
            PostMessageW(window, CONTEXT, 1, 0);
            0
        }
        WM_WTSSESSION_CHANGE => {
            PostMessageW(window, SESSION, w, 0);
            0
        }
        WM_POWERBROADCAST => {
            PostMessageW(window, POWER, w, 0);
            1
        }
        WM_CLOSE => {
            PostMessageW(window, QUIT, 0, 0);
            0
        }
        _ => DefWindowProcW(window, msg, w, l),
    }
}
fn host() -> Result<OwnedWindow, String> {
    register(CLASS, Some(sink), false)?;
    OwnedWindow::create(CLASS, WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)
}

struct Clock {
    epoch: Instant,
    timer: Handle,
    armed: Option<f64>,
    wakes: u64,
    timed: u64,
    #[cfg(feature = "cursor-lab")]
    watcher: HANDLE,
}
impl Clock {
    fn new() -> Result<Self, String> {
        // SAFETY: the auto-reset timer is private, not inheritable and uses
        // no APC. High resolution is per timer. No global period is changed.
        unsafe {
            let mut handle = CreateWaitableTimerExW(
                null(),
                null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            );
            if handle.is_null() {
                handle = CreateWaitableTimerExW(null(), null(), 0, TIMER_ALL_ACCESS);
            }
            if handle.is_null() {
                return Err(failed("CreateWaitableTimerExW"));
            }
            Ok(Self {
                epoch: Instant::now(),
                timer: Handle(handle),
                armed: None,
                wakes: 0,
                timed: 0,
                #[cfg(feature = "cursor-lab")]
                watcher: null_mut(),
            })
        }
    }
    fn now(&self) -> f64 {
        self.epoch.elapsed().as_secs_f64()
    }
    fn wait(&mut self, due: Option<f64>) -> Result<(), String> {
        let now = self.now();
        if due.is_some_and(|t| t <= now) {
            return Ok(());
        }
        // SAFETY: kernel copies the relative deadline synchronously. An
        // unarmed sleep is a message-only wait, with no animation timeout.
        unsafe {
            if due != self.armed {
                if let Some(t) = due {
                    let dt = -((t - now) * 10_000_000.).ceil().max(1.) as i64;
                    if SetWaitableTimer(self.timer.0, &dt, 0, None, null(), 0) == 0 {
                        return Err(failed("SetWaitableTimer"));
                    }
                } else {
                    CancelWaitableTimer(self.timer.0);
                }
                self.armed = due;
            }
            let timer_count = u32::from(due.is_some());
            #[cfg(feature = "cursor-lab")]
            let guard = self.watcher;
            #[cfg(not(feature = "cursor-lab"))]
            let guard: HANDLE = null_mut();
            let mut handles = [self.timer.0, null_mut()];
            handles[timer_count as usize] = guard;
            let n = timer_count + u32::from(!guard.is_null());
            let status = MsgWaitForMultipleObjectsEx(
                n,
                handles.as_ptr(),
                INFINITE,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            if status == WAIT_FAILED {
                return Err(failed("Waiting for input"));
            }
            self.wakes += 1;
            if timer_count > 0 && status == WAIT_OBJECT_0 {
                self.armed = None;
                self.timed += 1;
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct Gate {
    automatic: bool,
    paused: bool,
    playing: bool,
    locked: bool,
    disconnected: bool,
    suspended: bool,
}
impl Gate {
    fn blocked(&self) -> bool {
        self.automatic
            || self.paused
            || self.playing
            || self.locked
            || self.disconnected
            || self.suspended
    }
    fn update(&mut self, msg: u32, value: u32) {
        match msg {
            PAUSE => self.paused = value != 0,
            PREVIEW_ACTIVE => self.playing = value != 0,
            SESSION => match value {
                WTS_SESSION_LOCK => self.locked = true,
                WTS_SESSION_UNLOCK => self.locked = false,
                WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT => self.disconnected = true,
                WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT => self.disconnected = false,
                _ => {}
            },
            POWER => match value {
                PBT_APMSUSPEND => self.suspended = true,
                PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => self.suspended = false,
                _ => {}
            },
            _ => {}
        }
    }
}

fn run_desktop() -> Result<(), String> {
    // SAFETY: the local-session mutex exists only while this process holds
    // the handle. Termination and crashes release it automatically.
    let mutex = unsafe { CreateMutexW(null(), 0, w!("Local\\Sovushka.Cursor.085")) };
    if mutex.is_null() {
        return Err(failed("CreateMutexW"));
    }
    let _guard = Handle(mutex);
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // SAFETY: request the existing Settings dialog by its class name.
        unsafe {
            let dialog = FindWindowW(DIALOG, null());
            if !dialog.is_null() {
                PostMessageW(dialog, OPEN, 0, 0);
            }
        }
        return Ok(());
    }
    let host = host()?;
    let mut settings = ui::load();
    let mut displays = Monitors::new(host.0);
    let mut desktop = Desktop::new([0; 2])?;
    let mut stage = Stage::new(settings.baked);
    stage.lighting(ui::evening());
    let mut clock = Clock::new()?;
    let mut gate = Gate::default();
    let pointer = input::position()?;
    let mut controller = Controller::new(settings, displays.at(pointer), pointer, clock.now());
    let mut devices = Devices::new(host.0, settings.writing)?;
    let mut focus = focus::Focus::new(host.0, settings);
    if settings.presentations {
        desktop.exclude_from_capture(true);
    }
    gate.automatic = focus.check(settings);
    if gate.blocked() {
        devices.reading(false);
        devices.listening(false)?;
    }
    let _ui = ui::Shell::start(host.0, settings)?;
    let mut mouse = input::Mouse::default();
    #[cfg(feature = "cursor-lab")]
    let mut lease: Option<arrow::Lease> = None;
    let mut msg = MSG::default();
    loop {
        #[cfg(feature = "cursor-lab")]
        if lease.as_ref().is_some_and(|guard| !guard.alive()) {
            lease = None;
            clock.watcher = null_mut();
            controller.system_ball(false, clock.now());
        }
        // Bound each drain so continuous 8 kHz input cannot starve a pose.
        for _ in 0..256 {
            // SAFETY: PeekMessage fills a live MSG on this owning thread.
            if unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } == 0 {
                break;
            }
            let now = clock.now();
            #[cfg(feature = "cursor-lab")]
            if lease.as_ref().is_some_and(|guard| {
                matches!(
                    msg.message,
                    DISPLAY | POWER | SESSION | PAUSE | SET_OPTIONS | PREVIEW_ACTIVE | USE_ARROW
                ) || (msg.message == CONTEXT && msg.wParam == 1 && !guard.owns_arrow())
            }) {
                lease = None;
                clock.watcher = null_mut();
                controller.system_ball(false, now);
            }
            match msg.message {
                WM_QUIT | QUIT => return Ok(()),
                #[cfg(feature = "cursor-lab")]
                USE_ARROW if msg.wParam == 1 && !gate.blocked() && settings.ball => {
                    match arrow::Lease::start(settings.diameter) {
                        Ok(guard) => {
                            clock.watcher = guard.handle();
                            lease = Some(guard);
                            controller.system_ball(true, now);
                        }
                        Err(why) => {
                            notifications(&format!("{why}\nCompanion mode remains active."))
                        }
                    }
                }
                WM_INPUT => {
                    if !gate.blocked() {
                        mouse.receive(&msg, now, &mut controller, &mut displays, &devices);
                    }
                    // SAFETY: foreground raw input requires DefWindowProc
                    // cleanup. The input handle is borrowed only until here.
                    unsafe {
                        DefWindowProcW(msg.hwnd, msg.message, msg.wParam, msg.lParam);
                    }
                }
                SET_OPTIONS => {
                    let requested = Options::unpack(msg.wParam as u32);
                    if requested.writing != settings.writing {
                        devices.reading(requested.writing && !gate.blocked());
                    }
                    if requested.presentations != settings.presentations {
                        desktop.exclude_from_capture(requested.presentations);
                    }
                    focus.configure(requested);
                    // SAFETY: recheck asynchronously, using the same resume
                    // path as an external change of foreground application.
                    unsafe {
                        PostMessageW(host.0, CONTEXT, 0, 0);
                    }
                    settings = requested;
                    controller.configure(settings, now);
                    stage.invalidate();
                }
                DISPLAY | POWER | SESSION | PAUSE | PREVIEW_ACTIVE | CONTEXT | APP_LIST => {
                    if msg.message == DISPLAY || (msg.message == CONTEXT && msg.wParam == 1) {
                        stage.lighting(ui::evening());
                    }
                    let was_blocked = gate.blocked();
                    if msg.message == APP_LIST {
                        focus.reload();
                    }
                    gate.update(msg.message, msg.wParam as u32);
                    gate.automatic = focus.check(settings);
                    if gate.blocked() != was_blocked {
                        devices.reading(settings.writing && !gate.blocked());
                        devices.listening(!gate.blocked())?;
                    }
                    if gate.blocked() {
                        #[cfg(feature = "cursor-lab")]
                        if lease.is_some() {
                            lease = None;
                            clock.watcher = null_mut();
                            controller.system_ball(false, now);
                        }
                        desktop.hide();
                    } else if was_blocked || msg.message == DISPLAY {
                        displays.invalidate();
                        stage.invalidate();
                        mouse = input::Mouse::default();
                        let p = input::position().unwrap_or(pointer);
                        controller = Controller::new(settings, displays.at(p), p, now);
                        desktop.raise()?;
                    }
                }
                CARET => {
                    Reading::consume();
                    if settings.writing && !gate.blocked() {
                        if let Some((rect, p)) = input::caret() {
                            let monitor = displays.at(p);
                            controller.caret(input::candidate_area(rect, monitor), p, monitor, now);
                        }
                    }
                }
                SWITCH => {
                    controller.switch_app(now);
                }
                POPUP if settings.writing && !gate.blocked() => {
                    let open = msg.wParam != 0;
                    let rect = if open {
                        input::popup_rect(msg.lParam as HWND)
                    } else {
                        None
                    };
                    controller.popup(open, rect, now);
                }
                _ => {
                    // SAFETY: dispatch only messages retrieved on this thread.
                    unsafe {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            }
        }
        if !gate.blocked() {
            mouse.flush(&mut controller, &mut displays);
            let now = clock.now();
            if controller.deadline().is_some_and(|due| due <= now) {
                if settings.ball {
                    controller.cursor(devices.shape(), now);
                }
                let tick = controller.tick(now);
                #[cfg(feature = "cursor-lab")]
                let tick = if lease.is_some() {
                    let mut t = tick;
                    t.output.hidden |= 4;
                    t
                } else {
                    tick
                };
                desktop.present(&stage.draw(&tick))?;
            }
        }
        clock.wait(if gate.blocked() {
            None
        } else {
            controller.deadline()
        })?;
    }
}

pub(super) fn notifications(message: &str) {
    // SAFETY: the temporary zero-terminated buffers live through MessageBox.
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(message).as_ptr(),
            w!("Sovushka Cursor"),
            MB_OK | MB_ICONERROR,
        );
    }
}

pub fn run() {
    if let Some(arg) = std::env::args_os().nth(1) {
        #[cfg(feature = "cursor-lab")]
        if arg == "--arrow-guard" {
            std::process::exit(if arrow::guard() { 0 } else { 2 });
        }
        if let Err(e) = check::command(&arg) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    if let Err(e) = run_desktop() {
        notifications(&e);
    }
}

/// This test exits only its own disposable child. No real cursor is hidden
/// or replaced, and no preference file or tray icon is involved.
#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn abrupt_child_exit_releases_the_singleton_and_all_windows() {
        const KEY: &str = "SOVUSHKA_CHILD_CHECK";
        let parent = std::env::var(KEY).ok().and_then(|s| s.parse::<u32>().ok());
        let pid = parent.unwrap_or_else(std::process::id);
        let name = wide(&format!("Local\\Sovushka.Disposable.Check.{pid}"));
        let title = wide(&format!("Sovushka disposable {pid}"));
        if parent.is_some() {
            // SAFETY: this test process owns a private, initially hidden
            // message sink and a mutex named only for this test instance.
            let mutex = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
            assert!(!mutex.is_null());
            let _guard = Handle(mutex);
            let sink = host().unwrap();
            assert_ne!(unsafe { SetWindowTextW(sink.0, title.as_ptr()) }, 0);
            let mut desktop = Desktop::new([-12000, 0]).unwrap();
            let opts = Options {
                ball: true,
                baked: true,
                ..Options::default()
            };
            let mut controller = Controller::new(opts, Display::default(), [900, 530], 0.);
            let mut stage = Stage::new(true);
            desktop.present(&stage.draw(&controller.tick(0.))).unwrap();
            desktop.check().unwrap();
            // Skip Rust destruction to exercise OS handle cleanup.
            std::process::exit(24);
        }
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "platform::tests::abrupt_child_exit_releases_the_singleton_and_all_windows",
            ])
            .env(KEY, pid.to_string())
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(24));
        // SAFETY: no process is addressed. Look up only the test-specific
        // class and title and attempt to reacquire the test's own mutex.
        unsafe {
            assert!(FindWindowW(CLASS, title.as_ptr()).is_null());
            let mutex = CreateMutexW(null(), 0, name.as_ptr());
            let error = GetLastError();
            assert!(!mutex.is_null());
            let _guard = Handle(mutex);
            assert_ne!(error, ERROR_ALREADY_EXISTS);
        }
    }

    #[test]
    fn lock_power_and_pause_are_independent_gates() {
        let mut gate = Gate::default();
        for (msg, key) in [
            (SESSION, WTS_SESSION_LOCK),
            (SESSION, WTS_REMOTE_DISCONNECT),
            (PAUSE, 1),
            (PREVIEW_ACTIVE, 1),
            (POWER, PBT_APMSUSPEND),
            (SESSION, WTS_SESSION_UNLOCK),
            (POWER, PBT_APMRESUMEAUTOMATIC),
            (PAUSE, 0),
        ] {
            gate.update(msg, key);
            assert!(gate.blocked());
        }
        gate.update(SESSION, WTS_REMOTE_CONNECT);
        assert!(gate.blocked());
        gate.update(PREVIEW_ACTIVE, 0);
        assert!(!gate.blocked());
    }
}
