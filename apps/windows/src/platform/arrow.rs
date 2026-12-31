//! Optional, session-only experiment. The ordinary distribution does not
//! link this module. No cursor is made invisible. No registry values are
//! written and no scheme is loaded. Each process owns an independent copy
//! of the original static arrow before either is allowed to change it.
use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::os::windows::io::AsRawHandle;
use std::process::{Child, Command};
use windows_sys::Win32::System::Registry::{
    RegGetValueW, HKEY_CURRENT_USER, RRF_NOEXPAND, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
};

struct Bitmap(HBITMAP);
impl Drop for Bitmap {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: private bitmaps returned by GetIconInfo or CreateBitmap.
            unsafe {
                DeleteObject(self.0);
            }
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shape {
    signature: u64,
    width: i32,
    height: i32,
    x: u32,
    y: u32,
}
fn shape(h: HCURSOR) -> Option<Shape> {
    if h.is_null() {
        return None;
    }
    // SAFETY: only read the cursor's own image. GetIconInfo allocates fresh
    // GDI objects for the caller. Never select them into a screen DC.
    unsafe {
        let mut info = ICONINFO::default();
        if GetIconInfo(h, &mut info) == 0 {
            return None;
        }
        let mask = Bitmap(info.hbmMask);
        let color = Bitmap(info.hbmColor);
        if info.fIcon != 0 || mask.0.is_null() {
            return None;
        }
        let mut hash = DefaultHasher::new();
        let mut width = 0;
        let mut height = 0;
        for bm in [&mask, &color] {
            if bm.0.is_null() {
                continue;
            }
            let mut desc = BITMAP::default();
            let len = size_of::<BITMAP>() as i32;
            if GetObjectW(bm.0, len, (&mut desc as *mut BITMAP).cast()) != len {
                return None;
            }
            let n = desc.bmWidthBytes.checked_mul(desc.bmHeight)?;
            if !(1..=1048576).contains(&n) {
                return None;
            }
            let mut bytes = vec![0u8; n as usize];
            if GetBitmapBits(bm.0, n, bytes.as_mut_ptr().cast()) != n {
                return None;
            }
            width = desc.bmWidth;
            height = desc.bmHeight;
            desc.bmBitsPixel.hash(&mut hash);
            bytes.hash(&mut hash);
        }
        if color.0.is_null() {
            height /= 2;
        }
        width.hash(&mut hash);
        height.hash(&mut hash);
        info.xHotspot.hash(&mut hash);
        info.yHotspot.hash(&mut hash);
        Some(Shape {
            signature: hash.finish(),
            width,
            height,
            x: info.xHotspot,
            y: info.yHotspot,
        })
    }
}
fn borrowed() -> HCURSOR {
    // SAFETY: this is a shared handle. It is never consumed or destroyed.
    unsafe { LoadCursorW(null_mut(), IDC_ARROW) }
}
fn current() -> Option<Shape> {
    #[cfg(test)]
    if let Some(s) = tests::read_fake() {
        return Some(s);
    }
    shape(borrowed())
}
fn static_scheme() -> bool {
    // Reject animated or unknown custom types. This is a read of one
    // extension, never a request to change the user's pointer scheme.
    unsafe {
        let mut path = [0u16; 1024];
        let mut bytes = size_of::<[u16; 1024]>() as u32;
        let result = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Control Panel\\Cursors"),
            w!("Arrow"),
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND,
            null_mut(),
            path.as_mut_ptr().cast(),
            &mut bytes,
        );
        if result == ERROR_FILE_NOT_FOUND {
            return true;
        }
        if result != ERROR_SUCCESS {
            return false;
        }
        let n = path.iter().position(|v| *v == 0).unwrap_or(path.len());
        n == 0
            || String::from_utf16_lossy(&path[..n])
                .to_ascii_lowercase()
                .ends_with(".cur")
    }
}
struct Cursor(HCURSOR);
impl Drop for Cursor {
    fn drop(&mut self) {
        // SAFETY: this object owns a private cursor, never a shared IDC_*.
        unsafe {
            DestroyCursor(self.0);
        }
    }
}
impl Cursor {
    fn duplicate(src: HCURSOR) -> Option<Self> {
        if src.is_null() {
            return None;
        }
        // SAFETY: LR_COPYRETURNORG and LR_SHARED are deliberately absent.
        let copy = unsafe { CopyImage(src, IMAGE_CURSOR, 0, 0, LR_DEFAULTCOLOR) };
        if copy.is_null() || copy == src {
            None
        } else {
            Some(Self(copy))
        }
    }
    fn ball(edge: i32, diameter: u32) -> Option<Self> {
        if !(16..=256).contains(&edge) || edge % 2 != 0 {
            return None;
        }
        let image = sovushka_windows::cursor_image(edge as usize, diameter as f32);
        let half = edge as u32 / 2;
        if image.pixels[half as usize * (edge as usize + 1)] >> 24 != 255 {
            return None;
        }
        let stride = (edge as usize).div_ceil(16) * 2;
        let mut transparent = vec![0xff; stride * edge as usize];
        for (y, row) in image.pixels.chunks_exact(edge as usize).enumerate() {
            for (x, p) in row.iter().enumerate() {
                if p >> 24 >= 32 {
                    transparent[y * stride + x / 8] &= !(128u8 >> (x % 8));
                }
            }
        }
        // SAFETY: both bitmaps are private, unselected, have valid strides
        // and live through CreateIconIndirect, which copies their contents.
        unsafe {
            let mask = Bitmap(CreateBitmap(edge, edge, 1, 1, transparent.as_ptr().cast()));
            let header = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: edge,
                    biHeight: -edge,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut ptr = null_mut();
            let color = Bitmap(CreateDIBSection(
                null_mut(),
                &header,
                DIB_RGB_COLORS,
                &mut ptr,
                null_mut(),
                0,
            ));
            if mask.0.is_null() || color.0.is_null() || ptr.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(
                image.pixels.as_ptr(),
                ptr.cast::<u32>(),
                image.pixels.len(),
            );
            let desc = ICONINFO {
                fIcon: 0,
                xHotspot: half,
                yHotspot: half,
                hbmMask: mask.0,
                hbmColor: color.0,
            };
            let cursor = CreateIconIndirect(&desc);
            if cursor.is_null() {
                None
            } else {
                Some(Self(cursor))
            }
        }
    }
    #[cfg(test)]
    fn upload_copy(&self) -> bool {
        tests::write_fake(self)
    }
    #[cfg(not(test))]
    fn upload_copy(&self) -> bool {
        let Some(copy) = Self::duplicate(self.0) else {
            return false;
        };
        let raw = copy.0;
        // SAFETY: SetSystemCursor consumes the supplied copy. Only the
        // normal arrow is addressed. Text, links and resizing are untouched.
        std::mem::forget(copy);
        unsafe { SetSystemCursor(raw, OCR_NORMAL) != 0 }
    }
}
struct Backup {
    arrow: Cursor,
    original: Shape,
    red: Cursor,
    target: Shape,
}
impl Backup {
    fn prepare(diameter: u32) -> Option<Self> {
        if !static_scheme() {
            return None;
        }
        let original = current()?;
        if original.width != original.height || !(16..=256).contains(&original.width) {
            return None;
        }
        let arrow = Cursor::duplicate(borrowed())?;
        if shape(arrow.0)? != original {
            return None;
        }
        let red = Cursor::ball(original.width, diameter)?;
        let target = shape(red.0)?;
        if original == target
            || target.x != original.width as u32 / 2
            || target.x != target.y
            || shape(Cursor::duplicate(red.0)?.0)? != target
        {
            return None;
        }
        Some(Self {
            arrow,
            original,
            red,
            target,
        })
    }
    fn install(&self) -> bool {
        if current() != Some(self.original) || !self.red.upload_copy() {
            return false;
        }
        if current() == Some(self.target) {
            return true;
        }
        // USER32 transformed the bitmap or did not support the change.
        // Roll back synchronously before handing control to the user.
        if current() != Some(self.original) {
            self.arrow.upload_copy();
        }
        false
    }
    fn restore(&self) -> bool {
        match current() {
            Some(s) if s == self.target => {
                self.arrow.upload_copy() && current() == Some(self.original)
            }
            // Leave a newer choice by the user or another program alone.
            Some(_) => true,
            None => false,
        }
    }
}
fn event(pid: u32, key: &str, create: bool) -> Option<Handle> {
    let name = wide(&format!("Local\\Sovushka.Arrow.{key}.{pid}"));
    // SAFETY: these session objects carry no data and are closed by Handle.
    unsafe {
        let h = if create {
            CreateEventW(null(), 1, 0, name.as_ptr())
        } else {
            OpenEventW(
                EVENT_MODIFY_STATE | SYNCHRONIZATION_SYNCHRONIZE,
                0,
                name.as_ptr(),
            )
        };
        if h.is_null() {
            return None;
        }
        let event = Handle(h);
        if create && GetLastError() == ERROR_ALREADY_EXISTS {
            return None;
        }
        Some(event)
    }
}
fn child_process(pid: u32, diameter: u32, original: u64, target: u64) -> Option<()> {
    let ready = event(pid, "Ready", false)?;
    let stop = event(pid, "Stop", false)?;
    // SAFETY: synchronization right only. The guard cannot read, write,
    // suspend or terminate the parent. It owns its handle until completion.
    let raw = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if raw.is_null() {
        return None;
    }
    let parent = Handle(raw);
    let backup = Backup::prepare(diameter)?;
    if backup.original.signature != original || backup.target.signature != target {
        return None;
    }
    unsafe {
        if WaitForSingleObject(parent.0, 0) != WAIT_TIMEOUT || SetEvent(ready.0) == 0 {
            return None;
        }
        WaitForMultipleObjects(2, [parent.0, stop.0].as_ptr(), 0, INFINITE);
    }
    backup.restore().then_some(())
}
pub(super) fn guard() -> bool {
    let mut args = std::env::args().skip(2);
    let mut next = || args.next()?.parse::<u64>().ok();
    let (Some(pid), Some(d), Some(source), Some(red)) = (next(), next(), next(), next()) else {
        return false;
    };
    if pid == 0 || pid > u32::MAX as u64 || !(8..=256).contains(&d) {
        return false;
    }
    child_process(pid as u32, d as u32, source, red).is_some()
}
pub(super) struct Lease {
    backup: Backup,
    watcher: Child,
    stop: Handle,
}
impl Lease {
    fn prepare(d: u32) -> Result<Self, String> {
        let backup = Backup::prepare(d).ok_or("The current pointer cannot be copied safely.")?;
        let pid = std::process::id();
        let ready = event(pid, "Ready", true).ok_or("Unable to create the ready event.")?;
        let stop = event(pid, "Stop", true).ok_or("Unable to create the release event.")?;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        #[cfg(not(test))]
        let watcher = Command::new(exe)
            .arg("--arrow-guard")
            .arg(pid.to_string())
            .arg(d.to_string())
            .arg(backup.original.signature.to_string())
            .arg(backup.target.signature.to_string())
            .spawn()
            .map_err(|e| e.to_string())?;
        #[cfg(test)]
        let watcher = Command::new(exe)
            .args(["--exact", "platform::arrow::tests::guard_entry"])
            .env("OWL_GUARD_PID", pid.to_string())
            .env("OWL_GUARD_D", d.to_string())
            .env("OWL_BACK", backup.original.signature.to_string())
            .env("OWL_RED", backup.target.signature.to_string())
            .env("OWL_FAKE_BANK", tests::bank().to_string())
            .spawn()
            .map_err(|e| e.to_string())?;
        let lease = Self {
            backup,
            watcher,
            stop,
        };
        // SAFETY: both handles are held until this bounded wait returns.
        let result =
            unsafe { WaitForMultipleObjects(2, [lease.handle(), ready.0].as_ptr(), 0, 3800) };
        if result != WAIT_OBJECT_0 + 1 {
            return Err("The recovery process could not verify its own backup.".into());
        }
        Ok(lease)
    }
    pub fn start(points: u16) -> Result<Self, String> {
        // SAFETY: the base cursor belongs to the system DPI, not a window.
        let dpi = unsafe { GetDpiForSystem() }.clamp(96, 480);
        let d = (u32::from(points) * dpi + 48) / 96;
        let lease = Self::prepare(d.min(256))?;
        // Never keep a replacement unless an actual round trip succeeds
        // with exactly the original pixels and hotspot, with the guard alive.
        if !lease.alive()
            || !lease.backup.install()
            || !lease.backup.restore()
            || current() != Some(lease.backup.original)
            || !lease.alive()
            || !lease.backup.install()
        {
            return Err("The system did not confirm the arrow and its restoration.".into());
        }
        Ok(lease)
    }
    pub fn handle(&self) -> HANDLE {
        self.watcher.as_raw_handle()
    }
    pub fn owns_arrow(&self) -> bool {
        current() == Some(self.backup.target)
    }
    pub fn alive(&self) -> bool {
        // SAFETY: the Child owns this handle during the status query.
        unsafe { WaitForSingleObject(self.handle(), 0) == WAIT_TIMEOUT }
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        let ok = self.backup.restore();
        // SAFETY: normal closure and abrupt parent exit both release the
        // watcher. The bounded wait never delays further recovery on exit.
        unsafe {
            SetEvent(self.stop.0);
            WaitForSingleObject(self.handle(), 1800);
        }
        if !ok {
            self.backup.restore();
        }
    }
}

#[cfg(test)]
mod tests;
