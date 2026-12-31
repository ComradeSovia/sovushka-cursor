//! Foreground and display policy. Out-of-context WinEvents run on the
//! receiving thread. Callbacks post one pending check and never open a
//! process. The optional app rule compares a basename only, outside input.
use super::*;
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};
use windows_sys::Win32::UI::{
    Accessibility::*,
    Shell::{SHQueryUserNotificationState, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN},
};

thread_local! {
    static TARGET:Cell<HWND>=const{Cell::new(null_mut())};
    static ACTIVE:Cell<HWND>=const{Cell::new(null_mut())};
    static PENDING:Cell<bool>=const{Cell::new(false)};
}
static RECENT: AtomicU32 = AtomicU32::new(0);

unsafe extern "system" fn changed(
    _: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if event == EVENT_OBJECT_LOCATIONCHANGE && (object != OBJID_WINDOW || ACTIVE.get() != window) {
        return;
    }
    let host = TARGET.get();
    if !host.is_null() && !PENDING.replace(true) && PostMessageW(host, CONTEXT, 0, 0) == 0 {
        PENDING.set(false);
    }
}

fn executable(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    // SAFETY: limited query access only. The owned handle closes here.
    // The local path buffer is dropped after extracting the final name.
    unsafe {
        let raw = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if raw.is_null() {
            return None;
        }
        let process = Handle(raw);
        let mut path = [0u16; 2048];
        let mut n = path.len() as u32;
        if QueryFullProcessImageNameW(process.0, 0, path.as_mut_ptr(), &mut n) == 0 {
            return None;
        }
        let tail = path[..n as usize].rsplit(|&v| v == 92 || v == 47).next()?;
        let name = String::from_utf16(tail).ok()?.to_lowercase();
        valid(&name).then_some(name)
    }
}
pub(super) fn last() -> Option<String> {
    executable(RECENT.load(Ordering::Relaxed))
}
fn valid(name: &str) -> bool {
    name.len() <= 1024
        && name.ends_with(".exe")
        && !name.contains(['\\', '/', ':', '\r', '\n', '\0'])
}
pub(super) fn rules() -> Vec<String> {
    ui::path()
        .map(|p| p.with_file_name("quiet-apps.txt"))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default()
        .lines()
        .filter(|s| valid(s))
        .take(256)
        .map(str::to_owned)
        .collect()
}
pub(super) fn save(names: &[String]) -> std::io::Result<()> {
    let dest = ui::path()
        .ok_or_else(|| std::io::Error::other("Local application data unavailable"))?
        .with_file_name("quiet-apps.txt");
    std::fs::create_dir_all(dest.parent().unwrap())?;
    let temp = dest.with_extension("tmp");
    std::fs::write(&temp, names.join("\n"))?;
    std::fs::rename(temp, dest)
}

pub(super) struct Focus {
    hooks: [HWINEVENTHOOK; 3],
    muted: Vec<String>,
    last_pid: u32,
    blocked: bool,
    watch_size: bool,
}
impl Focus {
    pub fn new(host: HWND, options: Options) -> Self {
        TARGET.set(host);
        let mut s = Self {
            hooks: [null_mut(); 3],
            muted: rules(),
            last_pid: 0,
            blocked: false,
            watch_size: false,
        };
        // SAFETY: out-of-context only. Hooks are released on this same
        // thread, independently of the caret and raw mouse subscriptions.
        unsafe {
            for (slot, event) in [EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MOVESIZEEND]
                .into_iter()
                .enumerate()
            {
                s.hooks[slot] = SetWinEventHook(
                    event,
                    event,
                    null_mut(),
                    Some(changed),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                );
            }
        }
        s.configure(options);
        s
    }
    pub fn configure(&mut self, options: Options) {
        let enabled = options.full_screen || options.presentations;
        if enabled == self.watch_size {
            return;
        }
        self.watch_size = enabled;
        // SAFETY: the location subscription is only active when requested.
        unsafe {
            if enabled {
                self.hooks[2] = SetWinEventHook(
                    EVENT_OBJECT_LOCATIONCHANGE,
                    EVENT_OBJECT_LOCATIONCHANGE,
                    null_mut(),
                    Some(changed),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                );
            } else if !self.hooks[2].is_null() {
                UnhookWinEvent(self.hooks[2]);
                self.hooks[2] = null_mut();
            }
        }
    }
    pub fn reload(&mut self) {
        self.last_pid = 0;
        self.blocked = false;
        self.muted = rules();
    }
    pub fn check(&mut self, options: Options) -> bool {
        PENDING.set(false);
        // SAFETY: these are short-lived borrowed HWNDs. Only class and
        // visible geometry are inspected. No pixels or window text.
        unsafe {
            let hwnd = GetForegroundWindow();
            ACTIVE.set(hwnd);
            let mut pid = 0;
            let mut class = [0u16; 64];
            let n = GetClassNameW(hwnd, class.as_mut_ptr(), 64).max(0) as usize;
            let shell = [
                "Progman",
                "WorkerW",
                "Shell_TrayWnd",
                "Shell_SecondaryTrayWnd",
                "NotifyIconOverflowWindow",
            ]
            .iter()
            .any(|name| name.encode_utf16().eq(class[..n].iter().copied()));
            GetWindowThreadProcessId(hwnd, &mut pid);
            let external = !shell && pid != 0 && pid != GetCurrentProcessId();
            if external {
                RECENT.store(pid, Ordering::Relaxed);
            }
            // Explorer owns the desktop, the taskbar and folder windows.
            // A shell window must never populate the application rule cache.
            let app_pid = if external { pid } else { 0 };
            if self.last_pid != app_pid {
                self.last_pid = app_pid;
                self.blocked = external
                    && !self.muted.is_empty()
                    && executable(pid).is_some_and(|s| self.muted.contains(&s));
            }
            if self.blocked && external {
                return true;
            }
            if !self.watch_size {
                return false;
            }
            let mut state = 0;
            if SHQueryUserNotificationState(&mut state) >= 0
                && ((options.presentations && state == QUNS_PRESENTATION_MODE)
                    || (external && options.full_screen && state == QUNS_RUNNING_D3D_FULL_SCREEN))
            {
                return true;
            }
            if !external || !options.full_screen || IsIconic(hwnd) != 0 {
                return false;
            }
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut rect = RECT::default();
            let mut p = POINT::default();
            if GetMonitorInfoW(monitor, &mut info) == 0
                || GetClientRect(hwnd, &mut rect) == 0
                || ClientToScreen(hwnd, &mut p) == 0
            {
                return false;
            }
            let r = info.rcMonitor;
            fills(
                [p.x, p.y, p.x + rect.right, p.y + rect.bottom],
                [r.left, r.top, r.right, r.bottom],
            )
        }
    }
}
fn fills([x, y, r, b]: [i32; 4], [l, t, u, v]: [i32; 4]) -> bool {
    x <= l + 1 && y <= t + 1 && r >= u - 1 && b >= v - 1
}
impl Drop for Focus {
    fn drop(&mut self) {
        TARGET.set(null_mut());
        ACTIVE.set(null_mut());
        PENDING.set(false);
        for hook in self.hooks {
            if !hook.is_null() {
                // SAFETY: these are the thread's own registered hooks.
                unsafe {
                    UnhookWinEvent(hook);
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normal_maximize_leaves_the_taskbar_exposed() {
        let screen = [-1920, 80, 0, 1160];
        assert!(!fills([-1920, 80, 0, 1100], screen));
        assert!(fills([-1919, 80, 0, 1160], screen));
        assert!(valid("video player.exe"));
        assert!(!valid("C:\\bad\\video.exe"));
        assert!(!valid("other.exe\nvideo.exe"));
    }
}
