//! Windows 10 1507 and 1511 predate the per-window DPI exports. Linking them
//! directly would prevent the executable from reaching main on those builds.
use super::*;
use std::sync::OnceLock;
use windows_sys::Win32::System::{
    LibraryLoader::GetProcAddress,
    SystemInformation::{GetVersionExW, OSVERSIONINFOW},
};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};

type WindowDpi = unsafe extern "system" fn(HWND) -> u32;
type Adjust = unsafe extern "system" fn(*mut RECT, u32, i32, u32, u32) -> i32;

#[derive(Default)]
pub(super) struct Api {
    window_dpi: Option<WindowDpi>,
    adjust: Option<Adjust>,
    pub build: u32,
}

pub(super) fn api() -> &'static Api {
    static USER: OnceLock<Api> = OnceLock::new();
    USER.get_or_init(|| {
        let mut version = OSVERSIONINFOW {
            dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
            ..Default::default()
        };
        // SAFETY: user32 is a process-lifetime import. Each optional function
        // uses the exact ABI of its named export. The manifest declares Win10.
        unsafe {
            GetVersionExW(&mut version);
            let user = GetModuleHandleW(w!("user32.dll"));
            Api {
                window_dpi: std::mem::transmute::<FARPROC, Option<WindowDpi>>(GetProcAddress(
                    user,
                    c"GetDpiForWindow".as_ptr().cast(),
                )),
                adjust: std::mem::transmute::<FARPROC, Option<Adjust>>(GetProcAddress(
                    user,
                    c"AdjustWindowRectExForDpi".as_ptr().cast(),
                )),
                build: version.dwBuildNumber,
            }
        }
    })
}

pub(super) fn system_dpi() -> u32 {
    // SAFETY: this screen DC is released on its acquiring thread.
    unsafe {
        let dc = GetDC(null_mut());
        if dc.is_null() {
            return 96;
        }
        let dpi = GetDeviceCaps(dc, LOGPIXELSX as i32);
        ReleaseDC(null_mut(), dc);
        dpi.max(96) as u32
    }
}

impl Api {
    pub fn dpi(&self, window: HWND) -> u32 {
        // SAFETY: the caller owns the window. No monitor handle is retained.
        unsafe {
            if let Some(get) = self.window_dpi {
                let dpi = get(window);
                if dpi > 0 {
                    return dpi;
                }
            }
            let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
            let (mut x, mut y) = (0, 0);
            if !monitor.is_null()
                && GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) == 0
                && x != 0
            {
                return x;
            }
        }
        system_dpi()
    }

    pub fn frame(&self, style: u32, ex: u32, dpi: u32) -> Point {
        let mut r = RECT::default();
        // SAFETY: both functions only update this local rectangle. On per-
        // monitor v1, the system still sizes the non-client area at system DPI.
        unsafe {
            if !self
                .adjust
                .is_some_and(|adjust| adjust(&mut r, style, 0, ex, dpi) != 0)
            {
                r = RECT::default();
                AdjustWindowRectEx(&mut r, style, 0, ex);
            }
        }
        [r.right - r.left, r.bottom - r.top]
    }

    pub fn capture_exclusion(&self) -> bool {
        // Older versions interpret this value as WDA_MONITOR, which inserts
        // black boxes in captures instead of leaving the desktop visible.
        self.build >= 19041
    }

    pub fn caption_colors(&self) -> bool {
        self.build >= 22000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compositor_capabilities_follow_windows_builds() {
        for (build, capture, colors) in [
            (10240, false, false),
            (18363, false, false),
            (19041, true, false),
            (19045, true, false),
            (22000, true, true),
        ] {
            let api = Api {
                build,
                ..Default::default()
            };
            assert_eq!(api.capture_exclusion(), capture);
            assert_eq!(api.caption_colors(), colors);
        }
    }
}
