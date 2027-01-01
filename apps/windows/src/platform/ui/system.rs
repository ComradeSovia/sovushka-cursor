//! All optional desktop integration is per user. Update checks never download
//! a binary. Only a deliberate click opens the fixed project release page.
use super::*;
use crate::services;
use std::{
    cell::RefCell,
    ffi::c_void,
    os::windows::ffi::{OsStrExt, OsStringExt},
    time::SystemTime,
};
use windows_sys::Win32::{
    Networking::WinHttp::*,
    System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD},
};

pub(super) const LOGIN: usize = 504;
pub(super) const CHECK: usize = 505;
pub(super) const REMIND: usize = 506;
pub(super) const RECHECK: usize = 861;
pub(super) const POLL: usize = 862;
pub(super) const RETRY_ICON: usize = 863;
const HOUR: u32 = 3600 * 1000;

extern "C" {
    fn sovia_startup_link(path: *const u16, exe: *const u16, toggle: i32) -> i32;
}
fn startup_at(file: &std::path::Path, exe: &std::path::Path, toggle: bool) -> i32 {
    let path: Vec<_> = file.as_os_str().encode_wide().chain([0]).collect();
    let target: Vec<_> = exe.as_os_str().encode_wide().chain([0]).collect();
    if path.len() > MAX_PATH as usize || target.len() > MAX_PATH as usize {
        return -1;
    }
    // SAFETY: both paths are terminated and live until the COM call returns.
    unsafe { sovia_startup_link(path.as_ptr(), target.as_ptr(), i32::from(toggle)) }
}
unsafe fn startup(toggle: bool) -> i32 {
    let Ok(exe) = std::env::current_exe() else {
        return -1;
    };
    let mut name = [0u16; MAX_PATH as usize];
    if SHGetFolderPathW(
        null_mut(),
        CSIDL_STARTUP as i32,
        null_mut(),
        0,
        name.as_mut_ptr(),
    ) != 0
    {
        return -1;
    }
    let len = name.iter().position(|v| *v == 0).unwrap_or_default();
    if len == 0 {
        return -1;
    }
    let folder = PathBuf::from(std::ffi::OsString::from_wide(&name[..len]));
    startup_at(&folder.join("Sovushka Cursor.lnk"), &exe, toggle)
}

// Explorer can use a different appearance from application windows.
unsafe fn icon_ink() -> u32 {
    let palette = art::Palette::system();
    if palette.high_contrast {
        return palette.ink;
    }
    let mut light = 0u32;
    let mut size = size_of::<u32>() as u32;
    RegGetValueW(
        HKEY_CURRENT_USER,
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
        w!("SystemUsesLightTheme"),
        RRF_RT_REG_DWORD,
        null_mut(),
        (&mut light as *mut u32).cast(),
        &mut size,
    );
    if light == 1 {
        0x151515
    } else {
        0xffffff
    }
}

pub(super) unsafe fn tray_icon() -> HICON {
    let n = GetSystemMetrics(SM_CXSMICON).clamp(16, 96);
    let alpha = services::owl_mask(n as usize);
    let ink = icon_ink();
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: n,
            biHeight: -n,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut memory = null_mut();
    let color = CreateDIBSection(
        null_mut(),
        &info,
        DIB_RGB_COLORS,
        &mut memory,
        null_mut(),
        0,
    );
    if color.is_null() || memory.is_null() {
        if !color.is_null() {
            DeleteObject(color);
        }
        return null_mut();
    }
    let data = std::slice::from_raw_parts_mut(memory.cast::<u32>(), alpha.len());
    for (p, a) in data.iter_mut().zip(alpha) {
        let a = u32::from(a);
        let channel = |shift: u32| (((ink >> shift) & 255) * a / 255) << shift;
        *p = (a << 24) | channel(16) | channel(8) | channel(0);
    }
    let bits = vec![0u8; (n as usize).div_ceil(16) * 2 * n as usize];
    let mask = CreateBitmap(n, n, 1, 1, bits.as_ptr().cast());
    let icon = if mask.is_null() {
        null_mut()
    } else {
        let icon = CreateIconIndirect(&ICONINFO {
            fIcon: 1,
            hbmMask: mask,
            hbmColor: color,
            ..Default::default()
        });
        DeleteObject(mask);
        icon
    };
    DeleteObject(color);
    icon
}

struct Http(*mut c_void);
impl Http {
    fn own(raw: *mut c_void) -> Option<Self> {
        (!raw.is_null()).then_some(Self(raw))
    }
}
impl Drop for Http {
    fn drop(&mut self) {
        // SAFETY: a worker thread owns each WinHTTP handle until this drop.
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

type Release = Option<(String, bool)>;
fn fetch() -> Release {
    // SAFETY: all request handles are local to this worker. No async WinHTTP
    // callbacks retain borrowed storage. TLS uses the system trust store.
    unsafe {
        let session = Http::own(WinHttpOpen(
            w!("Sovushka Cursor"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        if WinHttpSetTimeouts(session.0, 5000, 5000, 7000, 7000) == 0 {
            return None;
        }
        let site = Http::own(WinHttpConnect(session.0, w!("github.com"), 443, 0))?;
        let path = wide(services::LATEST.strip_prefix("https://github.com")?);
        let req = Http::own(WinHttpOpenRequest(
            site.0,
            w!("HEAD"),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let disable =
            WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_REDIRECTS;
        if WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_DISABLE_FEATURE,
            (&disable as *const u32).cast(),
            4,
        ) == 0
            || WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return None;
        }
        let mut status = 0u32;
        let mut size = 4;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast(),
            &mut size,
            null_mut(),
        ) == 0
            || !(300..400).contains(&status)
        {
            return None;
        }
        let mut header = [0u16; 512];
        size = size_of_val(&header) as u32;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_LOCATION,
            null(),
            header.as_mut_ptr().cast(),
            &mut size,
            null_mut(),
        ) == 0
        {
            return None;
        }
        let url = String::from_utf16(&header[..size as usize / 2]).ok()?;
        let (version, newer) = services::check(&url)?;
        Some((version.to_owned(), newer))
    }
}

fn reminder_file() -> Option<PathBuf> {
    path().map(|p| p.with_file_name("update-reminders.txt"))
}
fn enabled() -> bool {
    reminder_file().is_some_and(|p| p.is_file())
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn configure(enable: bool) -> std::io::Result<()> {
    let file =
        reminder_file().ok_or_else(|| std::io::Error::other("No application data folder"))?;
    if enable {
        std::fs::create_dir_all(file.parent().unwrap())?;
        std::fs::write(file, "0")
    } else {
        std::fs::remove_file(file)
    }
}
struct Pending {
    result: mpsc::Receiver<Release>,
    manual: bool,
}
thread_local! {
    static CHECKING: RefCell<Option<Pending>> = const { RefCell::new(None) };
    static AVAILABLE: RefCell<Option<String>> = const { RefCell::new(None) };
}

unsafe fn result(h: HWND, found: Release, manual: bool) {
    if !manual && !enabled() {
        return;
    }
    let Some((version, newer)) = found else {
        if manual {
            MessageBoxW(
                h,
                w!("Could not check for updates. Check your connection and try again."),
                w!("Sovushka Cursor"),
                MB_OK | MB_ICONINFORMATION,
            );
        }
        return;
    };
    if !newer {
        AVAILABLE.set(None);
        if manual {
            let text = wide(&format!("Sovushka {} is up to date.", services::VERSION));
            MessageBoxW(
                h,
                text.as_ptr(),
                w!("Sovushka Cursor"),
                MB_OK | MB_ICONINFORMATION,
            );
        }
        return;
    }
    if manual {
        let text = wide(&format!(
            "Sovushka {version} is available.\n\nOpen the download page in your browser?"
        ));
        if MessageBoxW(
            h,
            text.as_ptr(),
            w!("Sovushka Cursor"),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION,
        ) == IDYES
        {
            ShellExecuteW(
                h,
                w!("open"),
                wide(services::LATEST).as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            );
        }
        return;
    }
    if AVAILABLE.with_borrow(|a| a.as_ref() == Some(&version)) {
        return;
    }
    let mut info = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: h,
        uID: 1,
        uFlags: NIF_INFO,
        dwInfoFlags: NIIF_INFO,
        ..Default::default()
    };
    for (dst, c) in info
        .szInfoTitle
        .iter_mut()
        .zip("Sovushka Cursor".encode_utf16())
    {
        *dst = c;
    }
    let text = format!("Version {version} is available. Click to review the download.");
    for (dst, c) in info.szInfo.iter_mut().zip(text.encode_utf16()) {
        *dst = c;
    }
    AVAILABLE.set(Some(version));
    Shell_NotifyIconW(NIM_MODIFY, &info);
}

unsafe fn begin(h: HWND, manual: bool) {
    if CHECKING.with_borrow_mut(|check| {
        if let Some(task) = check {
            task.manual |= manual;
            true
        } else {
            false
        }
    }) {
        return;
    }
    if let Some(path) = reminder_file().filter(|_| enabled()) {
        let last = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or_default();
        let clock = now();
        if !manual && clock >= last && clock - last < 86400 {
            return;
        }
        let _ = std::fs::write(path, clock.to_string());
    } else if !manual {
        return;
    }
    let (sender, receiver) = mpsc::channel();
    if SetTimer(h, POLL, 300, None) == 0
        || thread::Builder::new()
            .name("Sovushka version check".to_string())
            .spawn(move || {
                let _ = sender.send(fetch());
            })
            .is_err()
    {
        KillTimer(h, POLL);
        result(h, None, manual);
        return;
    }
    CHECKING.set(Some(Pending {
        result: receiver,
        manual,
    }));
}

pub(super) unsafe fn schedule(h: HWND) {
    KillTimer(h, RECHECK);
    if enabled() {
        SetTimer(h, RECHECK, HOUR, None);
        begin(h, false);
    }
}

pub(super) unsafe fn poll(h: HWND) {
    let Some(task) = CHECKING.take() else {
        KillTimer(h, POLL);
        return;
    };
    let reply = match task.result.try_recv() {
        Ok(v) => v,
        Err(mpsc::TryRecvError::Empty) => {
            CHECKING.set(Some(task));
            return;
        }
        Err(mpsc::TryRecvError::Disconnected) => None,
    };
    KillTimer(h, POLL);
    result(h, reply, task.manual);
}
pub(super) unsafe fn review(h: HWND) {
    if let Some(version) = AVAILABLE.take() {
        result(h, Some((version, true)), true);
    }
}

pub(super) unsafe fn append(menu: HMENU) {
    let flags = |checked| {
        if checked {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        }
    };
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(
        menu,
        flags(startup(false) == 1),
        LOGIN,
        w!("Start at sign-in"),
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    let title =
        AVAILABLE.with_borrow(|v| v.as_ref().map(|v| wide(&format!("Version {v} available…"))));
    AppendMenuW(
        menu,
        MF_STRING,
        CHECK,
        title
            .as_ref()
            .map_or(w!("Check for updates…"), |s| s.as_ptr()),
    );
    AppendMenuW(
        menu,
        flags(enabled()),
        REMIND,
        w!("Notify me about updates"),
    );
}
pub(super) unsafe fn command(h: HWND, id: usize) {
    match id {
        LOGIN => {
            if startup(true) < 0 {
                MessageBoxW(h, w!("Could not change the Startup shortcut. Check the Startup folder for a shortcut to another copy."),
                    w!("Sovushka Cursor"), MB_OK | MB_ICONWARNING);
            }
        }
        CHECK => {
            if AVAILABLE.with_borrow(Option::is_some) {
                review(h);
            } else {
                begin(h, true);
            }
        }
        REMIND => {
            if configure(!enabled()).is_err() {
                MessageBoxW(
                    h,
                    w!("Could not save your update preference."),
                    w!("Sovushka Cursor"),
                    MB_OK | MB_ICONWARNING,
                );
                return;
            }
            if !enabled() {
                AVAILABLE.set(None);
            }
            schedule(h);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_round_trip_is_limited_to_our_own_link() {
        let file = std::env::temp_dir().join(format!("Sovushka QA {}.lnk", std::process::id()));
        let exe = std::env::current_exe().unwrap();
        assert!(!file.exists());
        assert_eq!(startup_at(&file, &exe, false), 0);
        assert_eq!(startup_at(&file, &exe, true), 1);
        assert_eq!(startup_at(&file, &exe, false), 1);
        assert_eq!(
            startup_at(&file, &exe.with_file_name("other.exe"), true),
            -1
        );
        assert_eq!(startup_at(&file, &exe, true), 0);
        assert!(!file.exists());
    }
    #[test]
    fn icon_has_transparency_and_is_disposable() {
        unsafe {
            let icon = tray_icon();
            assert!(!icon.is_null());
            assert_ne!(DestroyIcon(icon), 0);
        }
    }
}
