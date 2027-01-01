//! One owning thread for all top-down DIBs, HDCs and layered HWNDs.
//! No bitmap is borrowed across a present. Windows copies the submitted DIB.
use super::*;
use sovushka_windows::{Frame, Layer, LAYERS};

pub(super) const STYLE: u32 =
    WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
const CLASS: *const u16 = w!("Sovushka.Surface.1");

unsafe extern "system" fn overlay(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_ERASEBKGND => 1,
        WM_CLOSE => 0,
        _ => DefWindowProcW(window, msg, w, l),
    }
}

pub(super) struct Buffer {
    pub(super) dc: HDC,
    bitmap: HBITMAP,
    original: HGDIOBJ,
    pixels: *mut u32,
    edge: usize,
    height: usize,
}

impl Buffer {
    fn new(edge: usize) -> Result<Self, String> {
        Self::rect(edge, edge)
    }

    pub(super) fn dimensions(&self) -> [usize; 2] {
        [self.edge, self.height]
    }

    pub(super) fn pixels_mut(&mut self) -> &mut [u32] {
        // SAFETY: this top-down DIB is owned by the current thread. Flush
        // pending GDI work before lending its memory to the software painter.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.pixels, self.edge * self.height)
        }
    }

    pub(super) fn rect(edge: usize, height: usize) -> Result<Self, String> {
        if edge == 0 || height == 0 || edge > 8192 || height > 8192 {
            return Err("Invalid bitmap dimensions".into());
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: edge as i32,
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: a 32-bit DIB has exactly edge*4 bytes per scan line. The
        // selected bitmap stays owned here until its previous object is restored.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err(failed("CreateCompatibleDC"));
            }
            let mut addr = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut addr, null_mut(), 0);
            if bitmap.is_null() || addr.is_null() {
                let e = failed("CreateDIBSection");
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
                DeleteDC(dc);
                return Err(e);
            }
            let original = SelectObject(dc, bitmap);
            if original.is_null() || original as isize == -1 {
                let e = failed("SelectObject");
                DeleteObject(bitmap);
                DeleteDC(dc);
                return Err(e);
            }
            Ok(Self {
                dc,
                bitmap,
                original,
                pixels: addr.cast(),
                edge,
                height,
            })
        }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: the previous selection belongs to this private memory DC.
        unsafe {
            SelectObject(self.dc, self.original);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

struct Surface {
    window: OwnedWindow,
    buffer: Option<Buffer>,
    revision: u64,
    at: Point,
    alpha: u8,
}

#[derive(Default, Clone, Copy)]
pub(super) struct Counts {
    pub positions: u64,
    pub uploads: u64,
    pub hides: u64,
}

impl Surface {
    fn new() -> Result<Self, String> {
        let window = OwnedWindow::create(CLASS, STYLE)?;
        Ok(Self {
            window,
            buffer: None,
            revision: 0,
            at: [0; 2],
            alpha: 0,
        })
    }
    fn hide(&mut self) -> bool {
        if self.alpha == 0 {
            return false;
        }
        // SAFETY: this is a top-level window owned by the event-loop thread.
        unsafe {
            ShowWindow(self.window.0, SW_HIDE);
        }
        self.alpha = 0;
        true
    }
    fn present(&mut self, l: &Layer, origin: Point, counts: &mut Counts) -> Result<bool, String> {
        if l.opacity == 0 || l.image.edge == 0 {
            let changed = self.hide();
            counts.hides += u64::from(changed);
            return Ok(changed);
        }
        let edge = l.image.edge;
        let at = [l.at[0] + origin[0], l.at[1] + origin[1]];
        let size_changed = self.buffer.as_ref().is_none_or(|b| b.edge != edge);
        if size_changed {
            self.buffer = Some(Buffer::new(edge)?);
        }
        let buf = self.buffer.as_ref().unwrap();
        let show = self.alpha == 0;
        let upload = size_changed || self.revision != l.revision;
        let window = self.window.0;
        // SAFETY: all pointers below are to live, sized stack values or to
        // the DIB owned by this surface. No external thread uses this DC.
        unsafe {
            if upload || self.alpha != l.opacity {
                if upload {
                    assert_eq!(l.image.pixels.len(), edge * edge);
                    std::ptr::copy_nonoverlapping(l.image.pixels.as_ptr(), buf.pixels, edge * edge);
                }
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: l.opacity,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                let dest = POINT { x: at[0], y: at[1] };
                let size = SIZE {
                    cx: edge as i32,
                    cy: edge as i32,
                };
                if UpdateLayeredWindow(
                    window,
                    null_mut(),
                    &dest,
                    &size,
                    buf.dc,
                    &POINT::default(),
                    0,
                    &blend,
                    ULW_ALPHA,
                ) == 0
                {
                    return Err(failed("UpdateLayeredWindow"));
                }
                counts.uploads += 1;
            } else if self.at != at {
                if SetWindowPos(
                    window,
                    null_mut(),
                    at[0],
                    at[1],
                    0,
                    0,
                    SWP_NOZORDER | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOSENDCHANGING,
                ) == 0
                {
                    return Err(failed("SetWindowPos"));
                }
                counts.positions += 1;
            } else {
                return Ok(false);
            }
        }
        self.revision = l.revision;
        self.at = at;
        self.alpha = l.opacity;
        Ok(show)
    }
}

pub(super) struct Desktop {
    windows: [Surface; LAYERS],
    pub counts: Counts,
    pub origin: Point,
}

impl Desktop {
    pub fn exclude_from_capture(&self, exclude: bool) -> bool {
        if !compat::api().capture_exclusion() {
            return !exclude;
        }
        let affinity = if exclude {
            WDA_EXCLUDEFROMCAPTURE
        } else {
            WDA_NONE
        };
        let mut complete = true;
        for layer in &self.windows {
            // SAFETY: only our own top-level overlay windows are targeted.
            // A compositor can reject this hint. Manual pause remains available.
            complete &= unsafe { SetWindowDisplayAffinity(layer.window.0, affinity) } != 0;
        }
        complete
    }
    pub fn new(origin: Point) -> Result<Self, String> {
        register(CLASS, Some(overlay), false)?;
        Ok(Self {
            windows: [
                Surface::new()?,
                Surface::new()?,
                Surface::new()?,
                Surface::new()?,
            ],
            counts: Counts::default(),
            origin,
        })
    }
    pub fn present(&mut self, frame: &Frame<'_>) -> Result<(), String> {
        let mut changed = false;
        for (window, layer) in self.windows.iter_mut().zip(frame.layers) {
            changed |= window.present(layer, self.origin, &mut self.counts)?;
        }
        if changed {
            self.raise()?;
        }
        Ok(())
    }
    pub fn raise(&self) -> Result<(), String> {
        // SAFETY: re-establish stacking only on visibility transitions or
        // display changes. SWP_NOACTIVATE is present on every operation.
        for s in &self.windows {
            if s.alpha != 0
                && unsafe {
                    SetWindowPos(
                        s.window.0,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                    )
                } == 0
            {
                return Err(failed("Show overlay"));
            }
        }
        Ok(())
    }
    pub fn hide(&mut self) {
        for s in &mut self.windows {
            self.counts.hides += u64::from(s.hide());
        }
    }
    pub fn check(&self) -> Result<(), String> {
        for s in &self.windows {
            // SAFETY: these handles and the output rectangle belong to this thread.
            unsafe {
                if GetWindowLongW(s.window.0, GWL_EXSTYLE) as u32 & STYLE != STYLE
                    || SendMessageW(s.window.0, WM_NCHITTEST, 0, 0) != HTTRANSPARENT as isize
                    || SendMessageW(s.window.0, WM_MOUSEACTIVATE, 0, 0) != MA_NOACTIVATE as isize
                {
                    return Err("The overlay accepts input or activation".into());
                }
                if (IsWindowVisible(s.window.0) != 0) != (s.alpha != 0) {
                    return Err("Visibility mismatch".into());
                }
                if s.alpha != 0 {
                    let mut rect = RECT::default();
                    let edge = s.buffer.as_ref().unwrap().edge as i32;
                    if GetWindowRect(s.window.0, &mut rect) == 0
                        || [rect.left, rect.top] != s.at
                        || rect.right - rect.left != edge
                        || rect.bottom - rect.top != edge
                    {
                        return Err(format!(
                            "Unexpected window rectangle at {},{} for {:?} with edge {edge}",
                            rect.left, rect.top, s.at
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(super) fn render_settings(window: HWND, controls: &[i32], path: &std::path::Path) {
    render_panel(window, controls, path, None);
}

#[cfg(test)]
pub(super) fn render_panel(
    window: HWND,
    controls: &[i32],
    path: &std::path::Path,
    pointer: Option<[i32; 2]>,
) {
    // SAFETY: draw only the test-owned hidden controls into a private
    // bitmap. No desktop DC or other application is ever read.
    unsafe {
        let mut rect = RECT::default();
        assert_ne!(GetClientRect(window, &mut rect), 0);
        let w = rect.right as usize;
        let h = rect.bottom as usize;
        let mut panel = Buffer::rect(w, h).unwrap();
        SendMessageW(
            window,
            WM_PRINTCLIENT,
            panel.dc as usize,
            PRF_CLIENT as isize,
        );
        for id in controls {
            let child = GetDlgItem(window, *id);
            if GetWindowLongW(child, GWL_STYLE) as u32 & WS_VISIBLE == 0 {
                continue;
            }
            let mut off = POINT::default();
            MapWindowPoints(child, window, &mut off, 1);
            let mut bounds = RECT::default();
            GetClientRect(child, &mut bounds);
            let width = bounds.right as usize;
            let height = bounds.bottom as usize;
            assert!(
                off.x >= 0
                    && off.y >= 0
                    && off.x as usize + width <= w
                    && off.y as usize + height <= h
            );
            // Each common control can reset its own viewport origin during
            // WM_PRINT. Give it a fresh DC and composite at the measured offset.
            let canvas = Buffer::rect(width, height).unwrap();
            let dc = canvas.dc;
            FillRect(dc, &bounds, GetSysColorBrush(COLOR_BTNFACE));
            SendMessageW(
                child,
                WM_PRINT,
                dc as usize,
                (PRF_CLIENT | PRF_ERASEBKGND | PRF_CHILDREN) as isize,
            );
            assert_ne!(
                BitBlt(
                    panel.dc,
                    off.x,
                    off.y,
                    width as i32,
                    height as i32,
                    dc,
                    0,
                    0,
                    SRCCOPY
                ),
                0
            );
        }
        // Optional demonstration pointer is drawn only into our test bitmap.
        if let Some([x, y]) = pointer {
            let arrow = LoadCursorW(null_mut(), IDC_ARROW);
            let edge = (w as i32 * 29 / 690).max(16);
            DrawIconEx(panel.dc, x, y, arrow, edge, edge, 0, null_mut(), DI_NORMAL);
        }
        let mut rgb = Vec::with_capacity(w * h * 3);
        for &v in panel.pixels_mut().iter() {
            rgb.extend_from_slice(&[(v >> 16) as u8, (v >> 8) as u8, v as u8]);
        }
        let mut encoder =
            png::Encoder::new(std::fs::File::create(path).unwrap(), w as u32, h as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&rgb)
            .unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_dpi_changes_release_dibs_and_dcs() {
        let mut desktop = Desktop::new([-9000, 0]).unwrap();
        let mut stage = Stage::new(true);
        let foreground = unsafe { GetForegroundWindow() };
        let mut baseline = 0;
        for i in 0..72 {
            let d = Display {
                dpi: [96, 120, 144, 192][i % 4],
                ..Default::default()
            };
            let options = Options {
                height: 64,
                ball: true,
                baked: true,
                ..Default::default()
            };
            let mut c = Controller::new(options, d, [500, 420], 0.);
            let f = c.tick(0.);
            desktop.present(&stage.draw(&f)).unwrap();
            desktop.check().unwrap();
            let count = unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) };
            if i == 7 {
                baseline = count;
            }
            if i > 7 {
                assert!(
                    count <= baseline + 2,
                    "GDI object count grew from {baseline} to {count}"
                );
            }
            if i % 6 == 0 {
                desktop.hide();
                desktop.check().unwrap();
            }
        }
        assert_eq!(unsafe { GetForegroundWindow() }, foreground);
    }
}
