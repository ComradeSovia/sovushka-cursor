//! Native text and antialiased control surfaces for the Settings window.
//! Only the UI thread touches these resources. The scene and scratch DIBs
//! exist on demand and are released when the panel is hidden.
use super::*;
use sovushka_windows::settings::Scene;
use surface::Buffer;
use windows_sys::Win32::{
    Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
    },
    System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD},
    UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
};

pub(super) const FONT_COUNT: usize = 6;
const REGULAR: usize = 0;
const TITLE: usize = 1;
const DETAIL: usize = 2;
const MEDIUM: usize = 3;
const CONTROL: usize = 4;
const CAPTION: usize = 5;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Palette {
    paper: u32,
    pub(super) ink: u32,
    muted: u32,
    line: u32,
    pub(super) field: u32,
    border: u32,
    well: u32,
    switch: u32,
    selected: u32,
    accent: u32,
    thumb: u32,
    focus: u32,
    pub(in crate::platform) dark: bool,
    pub(super) high_contrast: bool,
    action_text: u32,
    action_fill: u32,
}

impl Palette {
    pub(super) fn colors(dark: bool) -> Self {
        if dark {
            Self {
                paper: 0x202020,
                ink: 0xf9f9fa,
                muted: 0xc2c7d0,
                line: 0x414650,
                field: 0x181b20,
                border: 0x4c515b,
                well: 0x353a43,
                switch: 0x636b78,
                selected: 0x525a66,
                accent: 0x60b5ff,
                thumb: 0xffffff,
                focus: 0x8dc5ff,
                high_contrast: false,
                action_text: 0xffffff,
                action_fill: 0x0067c0,
                dark,
            }
        } else {
            Self {
                paper: 0xf3f3f3,
                ink: 0x19191b,
                muted: 0x555963,
                line: 0xdfdfdf,
                field: 0xffffff,
                border: 0xd6d5d4,
                well: 0xeae9e6,
                switch: 0x9ca3ad,
                selected: 0xffffff,
                accent: 0x0067c0,
                thumb: 0xffffff,
                focus: 0x3179bb,
                high_contrast: false,
                action_text: 0xffffff,
                action_fill: 0x0067c0,
                dark,
            }
        }
    }

    pub(super) unsafe fn system() -> Self {
        let mut contrast = HIGHCONTRASTW {
            cbSize: size_of::<HIGHCONTRASTW>() as u32,
            ..Default::default()
        };
        if SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            (&mut contrast as *mut HIGHCONTRASTW).cast(),
            0,
        ) != 0
            && contrast.dwFlags & HCF_HIGHCONTRASTON != 0
        {
            let paper = colorref(GetSysColor(COLOR_WINDOW));
            let ink = colorref(GetSysColor(COLOR_WINDOWTEXT));
            let accent = colorref(GetSysColor(COLOR_HIGHLIGHT));
            return Self {
                paper,
                ink,
                muted: ink,
                line: ink,
                field: paper,
                border: ink,
                well: paper,
                switch: ink,
                selected: paper,
                accent,
                thumb: paper,
                focus: ink,
                dark: paper < ink,
                high_contrast: true,
                action_text: colorref(GetSysColor(COLOR_HIGHLIGHTTEXT)),
                action_fill: accent,
            };
        }
        let mut light = 1u32;
        let mut bytes = size_of::<u32>() as u32;
        let ok = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut light as *mut u32).cast(),
            &mut bytes,
        );
        let mut p = Self::colors(ok == ERROR_SUCCESS && light == 0);
        p.accent = colorref(GetSysColor(COLOR_HIGHLIGHT));
        p.action_fill = p.accent;
        p.action_text = colorref(GetSysColor(COLOR_HIGHLIGHTTEXT));
        p
    }
}

// DIBs read as 0x00RRGGBB. COLORREF uses the reverse byte order.
pub(super) fn colorref(color: u32) -> u32 {
    (color & 0x00ff00) | ((color & 255) << 16) | ((color >> 16) & 255)
}

pub(super) unsafe fn theme(h: HWND, p: Palette) {
    let old = STATE.get();
    if old.palette == p && !old.paper_brush.is_null() && !old.field_brush.is_null() {
        return;
    }
    let paper = CreateSolidBrush(colorref(p.paper));
    let field = CreateSolidBrush(colorref(p.field));
    update(|s| {
        s.palette = p;
        s.paper_brush = paper;
        s.field_brush = field;
    });
    for brush in [old.field_brush, old.paper_brush] {
        if !brush.is_null() {
            DeleteObject(brush);
        }
    }
    // Keep the system caption, hit targets, snap behavior and accessibility.
    if compat::api().caption_colors() {
        for (attr, value) in [
            (DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(p.dark)),
            (DWMWA_CAPTION_COLOR, colorref(p.paper)),
            (DWMWA_TEXT_COLOR, colorref(p.ink)),
        ] {
            DwmSetWindowAttribute(
                h,
                attr as u32,
                (&value as *const u32).cast(),
                size_of::<u32>() as u32,
            );
        }
    }
    RedrawWindow(h, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
}

pub(super) unsafe fn fonts(dpi: u32) -> [HFONT; FONT_COUNT] {
    [
        (14., 400),
        (24., 700),
        (12.5, 400),
        (14., 600),
        (13., 600),
        (12., 600),
    ]
    .map(|(height, weight)| {
        let face = if weight == 600 {
            w!("Segoe UI Semibold")
        } else {
            w!("Segoe UI")
        };
        CreateFontW(
            -((height * dpi as f32 / 96.).round() as i32),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            face,
        )
    })
}

#[derive(Default)]
struct Cache {
    large: Option<Buffer>,
    small: Option<Buffer>,
}
thread_local! { static CACHE: Cell<Cache> = Cell::new(Cache::default()); }
#[cfg(test)]
pub(super) fn cache_count() -> usize {
    let cache = CACHE.take();
    let n = usize::from(cache.large.is_some()) + usize::from(cache.small.is_some());
    CACHE.set(cache);
    n
}

pub(super) fn release() {
    CACHE.set(Cache::default());
}

struct Canvas<'a> {
    pixels: &'a mut [u32],
    stride: usize,
    width: i32,
    height: i32,
    dpi: f32,
}

fn mix(bg: u32, fg: u32, amount: f32) -> u32 {
    let n = (amount.clamp(0., 1.) * 256.) as u32;
    let rb = 0x00ff00ff;
    let g = 0x0000ff00;
    ((((fg & rb) * n + (bg & rb) * (256 - n)) >> 8) & rb)
        | ((((fg & g) * n + (bg & g) * (256 - n)) >> 8) & g)
}

impl Canvas<'_> {
    fn rounded(&mut self, rect: [f32; 4], radius: f32, color: u32) {
        let [x, y, w, h] = rect;
        let radius = radius.min(h * 0.5).min(w * 0.5);
        if w <= 0. || h <= 0. {
            return;
        }
        let (left, right) = (
            x.floor().max(0.) as i32,
            self.width.min((x + w).ceil() as i32),
        );
        let (top, bottom) = (
            y.floor().max(0.) as i32,
            self.height.min((y + h).ceil() as i32),
        );
        let (a, b) = (x + w * 0.5, y + h * 0.5);
        for j in top..bottom {
            let v = ((j as f32 + 0.5 - b).abs() - h * 0.5 + radius).max(0.);
            let row = j as usize * self.stride;
            for i in left..right {
                let u = ((i as f32 + 0.5 - a).abs() - w * 0.5 + radius).max(0.);
                let alpha = radius + 0.5 - (u * u + v * v).sqrt();
                let p = &mut self.pixels[row + i as usize];
                *p = if alpha >= 1. {
                    color
                } else {
                    mix(*p, color, alpha)
                };
            }
        }
    }

    fn ring(&mut self, p: Palette) {
        let s = self.dpi;
        let (w, h) = (self.width as f32, self.height as f32);
        self.rounded([0., 0., w, h], 6. * s, p.focus);
        let rim = (1.6 * s).max(1.);
        self.rounded([rim, rim, w - 2. * rim, h - 2. * rim], 4.6 * s, p.paper);
    }

    fn switch(&mut self, p: Palette, on: bool, hot: bool, pressed: bool) {
        let s = self.dpi;
        let (w, h) = (self.width as f32, self.height as f32);
        let (x, y) = (w - 53. * s, (h - 24. * s) * 0.5);
        let color = if on { p.accent } else { p.switch };
        let track = if hot { mix(color, p.ink, 0.12) } else { color };
        self.rounded([x, y, 50. * s, 24. * s], 12. * s, track);
        let knob = (if pressed { 31. } else { 27. }) * s;
        let start = if on { x + 48. * s - knob } else { x + 2. * s };
        self.rounded(
            [start - 0.5 * s, y + 2.2 * s, knob + s, 21. * s],
            10.5 * s,
            mix(track, 0, 0.18),
        );
        self.rounded([start, y + 2. * s, knob, 20. * s], 10. * s, p.thumb);
    }

    fn track(&mut self, p: Palette, at: i32, hot: bool) {
        let s = self.dpi;
        let (w, h) = (self.width as f32, self.height as f32);
        let x = at as f32;
        let y = 0.5 * h;
        self.rounded(
            [3. * s, y - 2.7 * s, w - 6. * s, 5.4 * s],
            2.7 * s,
            if p.dark { p.border } else { p.line },
        );
        self.rounded(
            [3. * s, y - 2.7 * s, x - 3. * s, 5.4 * s],
            2.7 * s,
            p.accent,
        );
        for (inset, alpha) in [(2.1, 0.04), (1.2, 0.09), (0.5, 0.17)] {
            let a = (10. + inset) * s;
            let b = (8.5 + inset) * s;
            self.rounded(
                [x - a, y + s - b, 2. * a, 2. * b],
                b,
                mix(p.paper, 0, alpha),
            );
        }
        let (a, b) = if hot {
            (10.5 * s, 9. * s)
        } else {
            (10. * s, 8.5 * s)
        };
        self.rounded(
            [x - a, y - b, a * 2., b * 2.],
            b,
            if hot { p.accent } else { p.border },
        );
        let t = if hot { 1.5 * s } else { 0.6 * s };
        self.rounded(
            [x - a + t, y - b + t, 2. * (a - t), 2. * (b - t)],
            b - t,
            p.thumb,
        );
    }

    fn chevron(&mut self, p: Palette, delta: i32, hot: bool, down: bool) {
        let s = self.dpi;
        let (w, h) = (self.width as f32, self.height as f32);
        let up = delta > 0;
        let fill = if down {
            mix(p.well, p.ink, 0.16)
        } else if hot {
            mix(p.well, p.ink, 0.07)
        } else {
            p.well
        };
        let y = if up { 0. } else { -5. * s };
        self.rounded([0., y, w, h + 5. * s], 5. * s, fill);
        let mid = if up { h * 0.56 } else { h * 0.44 };
        let tint = if hot { p.accent } else { p.muted };
        for j in 0..self.height {
            for i in 0..self.width {
                let dx = ((i as f32 + 0.5) - w * 0.5).abs();
                let dy = (j as f32 + 0.5 - mid) * delta as f32 + 2. * s;
                let k = ((dx + dy) * 0.5).clamp(0., 4. * s);
                let dist = ((dx - k).powi(2) + (dy - k).powi(2)).sqrt();
                let v = &mut self.pixels[j as usize * self.stride + i as usize];
                *v = mix(*v, tint, 0.89 * s + 0.5 - dist);
            }
        }
        if up {
            let y = self.height as usize - 1;
            for x in 2..self.width as usize - 2 {
                self.pixels[y * self.stride + x] = p.border;
            }
        }
    }
}

fn surface(slot: &mut Option<Buffer>, w: i32, h: i32) -> Option<&mut Buffer> {
    if slot
        .as_ref()
        .is_none_or(|b| b.dimensions() != [w as usize, h as usize])
    {
        *slot = Buffer::rect(w as usize, h as usize).ok();
    }
    slot.as_mut()
}

// SAFETY: the owner thread lends a memory DC selected into the cache. Restore
// the previous font before any settings resource can be deleted.
unsafe fn text(dc: HDC, font: HFONT, color: u32, rect: RECT, align: u32, label: &str) {
    let mut bounds = rect;
    let mut data = [0u16; 128];
    let mut n = 0;
    for (out, ch) in data.iter_mut().zip(label.encode_utf16()) {
        *out = ch;
        n += 1;
    }
    let old = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, colorref(color));
    DrawTextW(
        dc,
        data.as_ptr(),
        n,
        &mut bounds,
        DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | align,
    );
    if !old.is_null() {
        SelectObject(dc, old);
    }
}

fn small(cache: &mut Cache, s: Ui) -> Option<(&mut Buffer, usize)> {
    let pitch = s.px(370);
    let b = surface(&mut cache.small, pitch, s.px(48))?;
    Some((b, pitch as usize))
}

pub(super) unsafe fn background(h: HWND, dc: HDC) {
    let state = STATE.get();
    let mut area = RECT::default();
    GetClientRect(h, &mut area);
    if state.paper_brush.is_null() {
        return;
    }
    FillRect(dc, &area, state.paper_brush);
    if state.behavior {
        return;
    }
    let p = state.palette;
    let mut cache = CACHE.take();
    if let Some((buf, stride)) = small(&mut cache, state) {
        for (id, rect) in FIELDS {
            let [x, y, w, height] = state.bounds(rect);
            let focused = GetFocus() == GetDlgItem(h, id);
            let mut canvas = Canvas {
                pixels: buf.pixels_mut(),
                stride,
                width: w,
                height,
                dpi: state.layout_dpi as f32 / 96.,
            };
            let s = canvas.dpi;
            canvas.pixels.fill(p.paper);
            canvas.rounded(
                [0., 0., w as f32, height as f32],
                7. * s,
                if focused { p.focus } else { p.border },
            );
            let k = (if focused { 1.8 } else { 1. }) * s;
            canvas.rounded(
                [k, k, w as f32 - 2. * k, height as f32 - 2. * k],
                7. * s - k,
                p.field,
            );
            BitBlt(dc, x, y, w, height, buf.dc, 0, 0, SRCCOPY);
        }
    }
    CACHE.set(cache);
}

unsafe fn scenery(child: HWND, cache: &mut Cache, dest: HDC, s: Ui, mut r: RECT) {
    let (w, h) = (r.right, r.bottom);
    let Some(b) = surface(&mut cache.large, w, s.px(PANEL[1])) else {
        return;
    };
    b.pixels_mut().fill(0xff000000 | s.palette.field);
    let percent = if s.playing {
        play::paint(child, b.pixels_mut(), w as usize, s.draft);
        100
    } else {
        Scene::draw_pointer(b.pixels_mut(), w as usize, s.dpi, s.draft)
    };
    r.top = s.px(56);
    r.bottom = s.px(85);
    text(
        b.dc,
        s.fonts[MEDIUM],
        s.palette.muted,
        r,
        DT_CENTER,
        "Mouse preview",
    );
    r.top = s.px(485);
    r.bottom = s.px(510);
    let scaled;
    let label = if s.playing {
        if s.draft.commands {
            "Click to move · Drag or scroll"
        } else {
            "Move · Click · Drag · Scroll"
        }
    } else if percent >= 100 {
        "Actual size"
    } else {
        scaled = format!("Preview at {percent}%");
        &scaled
    };
    text(b.dc, s.fonts[CAPTION], s.palette.muted, r, DT_CENTER, label);
    BitBlt(dest, 0, 0, w, h, b.dc, 0, 0, SRCCOPY);
}

pub(super) unsafe fn paint(child: HWND, dest: HDC, item: &Item) {
    let (id, kind, label, _) = *item;
    let state = STATE.get();
    let mut r = RECT::default();
    GetClientRect(child, &mut r);
    let (w, h) = (r.right, r.bottom);
    if w < 1 || h < 1 || dest.is_null() || state.layout_dpi == 0 {
        return;
    }
    let mut cache = CACHE.take();
    if kind == Preview {
        if [w, h] == [state.px(SIDEBAR), state.px(514)] {
            scenery(child, &mut cache, dest, state, r);
        }
        CACHE.set(cache);
        return;
    }
    if w > state.px(370) || h > state.px(48) {
        CACHE.set(cache);
        return;
    }
    let Some((b, stride)) = small(&mut cache, state) else {
        return;
    };
    let p = state.palette;
    let mut inherited = [0u16; 128];
    let dynamic;
    let label = if id == MORE && state.behavior {
        "Back"
    } else if id == PLAY && state.playing {
        "Stop"
    } else if id == SPEED && state.full_speed {
        "1×"
    } else if matches!(id, MODE_NOTE | TYPING_NOTE | STATUS | APP_NAME | APP_COUNT) {
        let n = GetWindowTextW(child, inherited.as_mut_ptr(), 128).clamp(0, 127) as usize;
        dynamic = String::from_utf16_lossy(&inherited[..n]);
        dynamic.as_str()
    } else {
        label
    };
    let hot = state.hover == id;
    let pressed = matches!(kind, Switch | Segment(_) | Restore | Done | Step(_, _))
        && SendMessageW(child, BM_GETSTATE, 0, 0) & BST_PUSHED as isize != 0;
    let checked = matches!(kind, Switch | Segment(_))
        && SendMessageW(child, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
    let focused = GetFocus() == child && state.keyboard;
    let mut c = Canvas {
        pixels: b.pixels_mut(),
        stride,
        width: w,
        height: h,
        dpi: state.layout_dpi as f32 / 96.,
    };
    let s = c.dpi;
    let (wf, hf) = (w as f32, h as f32);
    c.pixels.fill(p.paper);
    if focused {
        c.ring(p);
    }
    let mut font = REGULAR;
    let mut color = p.ink;
    let mut align = DT_LEFT;
    let mut caption = label;
    match kind {
        Heading => font = TITLE,
        Body => {}
        Strong => font = MEDIUM,
        Unit | Note => {
            color = if state.unsaved && id == STATUS {
                p.accent
            } else {
                p.muted
            };
            font = DETAIL;
            if kind == Unit {
                align = DT_CENTER;
            }
        }
        Divider => c.pixels.fill(p.line),
        Restore if matches!(id, PLAY | NEXT_ACT | SPEED | MORE | CLEAR_APPS) => {
            let fill = if pressed {
                p.border
            } else if hot {
                mix(p.well, p.ink, 0.06)
            } else {
                p.well
            };
            c.rounded([2. * s, 2. * s, wf - 4. * s, hf - 4. * s], 7. * s, fill);
            color = if id == PLAY { p.accent } else { p.ink };
            align = DT_CENTER;
            font = CONTROL;
        }
        Restore => {
            color = if hot || pressed { p.accent } else { p.muted };
            align = DT_RIGHT;
            font = CONTROL;
            r.right -= state.px(3);
        }
        Switch => {
            c.switch(p, checked, hot, pressed);
            r.left += state.px(if focused { 5 } else { 2 });
        }
        Step(_, delta) => {
            c.chevron(p, delta, hot, pressed);
            caption = "";
        }
        Slider(d) => {
            c.track(
                p,
                d.center(state.draft, w, state.px(12)),
                hot || state.drag == id,
            );
            caption = "";
        }
        Segment(first) => {
            let left = if first { 1.5 * s } else { -7. * s };
            let tone = if hot && !checked {
                mix(p.well, p.ink, 0.06)
            } else {
                p.well
            };
            c.rounded([left, 2. * s, wf + 5.5 * s, hf - 4. * s], 7. * s, tone);
            if checked || pressed {
                let fill = if pressed {
                    mix(p.selected, p.ink, 0.09)
                } else {
                    p.selected
                };
                let start = if first { 3. * s } else { 0. };
                c.rounded(
                    [start, 4. * s, wf - 3. * s, hf - 6.7 * s],
                    5.5 * s,
                    mix(p.well, 0, 0.11),
                );
                c.rounded([start, 3.5 * s, wf - 3. * s, hf - 7.5 * s], 5.5 * s, fill);
                if p.high_contrast {
                    c.rounded([wf * 0.25, hf - 6. * s, wf * 0.5, 2. * s], s, p.ink);
                }
            }
            font = if checked { CONTROL } else { REGULAR };
            align = DT_CENTER;
        }
        Done => {
            let fill = if (hot || pressed) && !p.high_contrast {
                mix(p.action_fill, 0, if pressed { 0.24 } else { 0.1 })
            } else {
                p.action_fill
            };
            c.rounded([2.5 * s, 3. * s, wf - 5. * s, hf - 6. * s], 7. * s, fill);
            color = p.action_text;
            font = CONTROL;
            align = DT_CENTER;
        }
        Preview | Field(_) => {}
    }
    if !caption.is_empty() {
        text(b.dc, state.fonts[font], color, r, align, caption);
    }
    BitBlt(dest, 0, 0, w, h, b.dc, 0, 0, SRCCOPY);
    CACHE.set(cache);
}
