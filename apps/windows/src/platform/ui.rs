//! Dedicated Shell thread. Dialog navigation, slider capture and nested tray
//! menus never block the input sink or the desktop renderer. The dialog owns
//! native Win32 buttons, numeric edits, trackbars and accessible static labels.
use super::*;
use sovushka_windows::settings::{fit_dpi, Dimension, Dimension::*, PANEL, SIDEBAR};
use std::{cell::Cell, path::PathBuf, sync::mpsc, thread};
use windows_sys::Win32::System::SystemServices::SS_NOTIFY;
use windows_sys::Win32::UI::{
    Controls::*,
    Input::KeyboardAndMouse::{
        GetCapture, GetFocus, GetKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent,
        TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT,
        VK_UP,
    },
    Shell::*,
};
mod art;
mod behavior;
mod controls;
mod play;
#[cfg(test)]
mod replay;
mod system;
mod update;
use controls::*;

const TRAY: u32 = WM_APP + 47;
const SHOW_SETTINGS: usize = 501;
const TOGGLE: usize = 502;
const EXIT: usize = 503;
const TBM_GET_POSITION: u32 = WM_USER;
const WIN_STYLE: u32 = WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
const EX: u32 = WS_EX_CONTROLPARENT | WS_EX_TOOLWINDOW;

const PREVIEW: i32 = 100;
const ARROW_OPTION: i32 = 115;
const PLAY: i32 = 160;
const NEXT_ACT: i32 = 161;
const SPEED: i32 = 162;
const MORE: i32 = 163;
const REACTIONS: i32 = 201;
const STORIES: i32 = 203;
const FULL_SCREEN: i32 = 207;
const PRESENTATIONS: i32 = 208;
const MUTE_APP: i32 = 211;
const APP_NAME: i32 = 212;
const APP_COUNT: i32 = 213;
const CLEAR_APPS: i32 = 214;
const RESET: i32 = 102;
const HEIGHT: i32 = 110;
const DIAMETER: i32 = 111;
const HEIGHT_EDIT: i32 = 120;
const BALL_EDIT: i32 = 121;
const FOLLOW: i32 = 130;
const ORDER: i32 = 131;
const SHOW_BALL: i32 = 132;
const EFFECTS: i32 = 133;
const TYPING: i32 = 134;
const LIVE: i32 = 135;
const BAKED: i32 = 136;
const STATUS: i32 = 140;
const DONE: i32 = 141;
const MODE_NOTE: i32 = 151;
const TYPING_NOTE: i32 = 152;
const EDITS: [(i32, i32, Dimension); 2] = [
    (HEIGHT_EDIT, HEIGHT, Height),
    (BALL_EDIT, DIAMETER, Diameter),
];
const FIELDS: [(i32, [i32; 4]); 2] = [
    (HEIGHT_EDIT, [552, 64, 58, 28]),
    (BALL_EDIT, [552, 127, 58, 28]),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Preview,
    Heading,
    Restore,
    Body,
    Strong,
    Note,
    Unit,
    Divider,
    Slider(Dimension),
    Field(Dimension),
    Step(Dimension, i32),
    Switch,
    Segment(bool),
    Done,
}
use Kind::*;
type Item = (i32, Kind, &'static str, [i32; 4]);

// Logical pixels on the same 690 x 580 artboard as the Mac panel. Both
// edit controls sit inside rounded frames painted by the parent.
const ITEMS: &[Item] = &[
    (
        PREVIEW,
        Preview,
        "Sovushka character and ball preview",
        [0, 0, SIDEBAR, 514],
    ),
    (PLAY, Restore, "Test", [15, 523, 66, 32]),
    (NEXT_ACT, Restore, "Next pose", [85, 523, 93, 32]),
    (SPEED, Restore, "0.5×", [182, 523, 67, 32]),
    (101, Heading, "Settings", [298, 18, 184, 38]),
    (RESET, Restore, "Restore defaults", [503, 22, 157, 32]),
    (103, Strong, "Character height", [298, 62, 220, 31]),
    (HEIGHT_EDIT, Field(Height), "", [557, 68, 48, 20]),
    (104, Unit, "px", [613, 64, 18, 28]),
    (
        105,
        Step(Height, 1),
        "Increase character height",
        [637, 64, 21, 14],
    ),
    (
        106,
        Step(Height, -1),
        "Decrease character height",
        [637, 78, 21, 14],
    ),
    (
        HEIGHT,
        Slider(Height),
        "Character height",
        [296, 93, 364, 30],
    ),
    (107, Strong, "Ball diameter", [298, 125, 220, 31]),
    (BALL_EDIT, Field(Diameter), "", [557, 131, 48, 20]),
    (108, Unit, "px", [613, 127, 18, 28]),
    (
        112,
        Step(Diameter, 1),
        "Increase ball diameter",
        [637, 127, 21, 14],
    ),
    (
        113,
        Step(Diameter, -1),
        "Decrease ball diameter",
        [637, 141, 21, 14],
    ),
    (
        DIAMETER,
        Slider(Diameter),
        "Ball diameter",
        [296, 156, 364, 30],
    ),
    (109, Divider, "", [297, 193, 360, 1]),
    (114, Body, "Movement", [298, 207, 135, 32]),
    (FOLLOW, Segment(true), "Follow", [438, 207, 84, 32]),
    (ORDER, Segment(false), "Click to move", [522, 207, 137, 32]),
    (SHOW_BALL, Switch, "Show red ball", [296, 243, 364, 34]),
    #[cfg(not(feature = "cursor-lab"))]
    (
        ARROW_OPTION,
        Note,
        "The Windows pointer stays visible.",
        [298, 277, 360, 20],
    ),
    #[cfg(feature = "cursor-lab")]
    (
        ARROW_OPTION,
        Restore,
        "Try the ball as the system arrow…",
        [298, 277, 360, 26],
    ),
    (EFFECTS, Switch, "Action effects", [296, 304, 364, 34]),
    (TYPING, Switch, "Make room for typing", [296, 344, 364, 34]),
    (
        TYPING_NOTE,
        Note,
        "She steps aside in apps that share the text cursor.",
        [298, 378, 360, 20],
    ),
    (116, Divider, "", [297, 412, 360, 1]),
    (117, Body, "Animation", [298, 429, 135, 32]),
    (LIVE, Segment(true), "Live 3D", [438, 429, 108, 32]),
    (BAKED, Segment(false), "Baked", [546, 429, 113, 32]),
    (
        MODE_NOTE,
        Note,
        "Live 3D follows each turn and reach.",
        [298, 466, 360, 22],
    ),
    (118, Divider, "", [297, 513, 360, 1]),
    (MORE, Restore, "Behavior…", [294, 526, 105, 36]),
    (STATUS, Note, "Saved automatically", [409, 529, 158, 30]),
    (DONE, Done, "Done", [571, 526, 91, 36]),
    (200, Heading, "Behavior", [298, 18, 240, 38]),
    (REACTIONS, Switch, "Playful reactions", [296, 63, 364, 34]),
    (
        202,
        Note,
        "Try three kicks, a long drag or a sudden wake-up.",
        [298, 98, 360, 21],
    ),
    (STORIES, Switch, "Idle stories", [296, 125, 364, 34]),
    (
        204,
        Note,
        "She waves, plays with the ball and catches her mail.",
        [298, 160, 360, 21],
    ),
    (205, Divider, "", [297, 194, 360, 1]),
    (206, Strong, "Automatic pause", [298, 204, 360, 30]),
    (FULL_SCREEN, Switch, "Full-screen apps", [296, 237, 364, 34]),
    (
        PRESENTATIONS,
        Switch,
        "Presentations and capture protection",
        [296, 276, 364, 34],
    ),
    (
        209,
        Note,
        "Some sharing apps still need Pause in the tray.",
        [298, 312, 360, 21],
    ),
    (210, Divider, "", [297, 347, 360, 1]),
    (
        MUTE_APP,
        Switch,
        "Pause in the last app",
        [296, 363, 364, 34],
    ),
    (
        APP_NAME,
        Body,
        "Switch to an app, then open Settings again.",
        [298, 399, 360, 24],
    ),
    (APP_COUNT, Note, "0 paused apps", [298, 437, 220, 24]),
    (CLEAR_APPS, Restore, "Clear list", [548, 433, 112, 32]),
    (
        215,
        Note,
        "Only selected app names are saved on this PC.",
        [298, 475, 360, 21],
    ),
];

#[derive(Clone, Copy, Default)]
struct Ui {
    host: usize,
    options: Options,
    draft: Options,
    paused: bool,
    playing: bool,
    full_speed: bool,
    behavior: bool,
    test: bool,
    restart: u32,
    fonts: [HFONT; art::FONT_COUNT],
    palette: art::Palette,
    field_brush: HBRUSH,
    paper_brush: HBRUSH,
    dpi: u32,
    layout_dpi: u32,
    hover: i32,
    drag: i32,
    offset: i32,
    keyboard: bool,
    updating: bool,
    laying_out: bool,
    unsaved: bool,
}
impl Ui {
    fn px(self, n: i32) -> i32 {
        (n * self.layout_dpi.max(48) as i32 + 48) / 96
    }
    fn bounds(self, [x, y, w, h]: [i32; 4]) -> [i32; 4] {
        let (l, t) = (self.px(x), self.px(y));
        [
            l,
            t,
            (self.px(x + w) - l).max(1),
            (self.px(y + h) - t).max(1),
        ]
    }
}
thread_local! { static STATE:Cell<Ui>=Cell::new(Ui::default()); }
fn update(f: impl FnOnce(&mut Ui)) {
    let mut state = STATE.get();
    f(&mut state);
    STATE.set(state);
}

pub(super) fn path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Sovushka").join("settings.ini"))
}
pub(super) fn load() -> Options {
    path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|s| Options::from_text(&s))
        .unwrap_or_default()
}
pub(super) fn evening() -> bool {
    // SAFETY: system colors and the application palette are read-only.
    unsafe { art::Palette::system().dark }
}
fn save(options: Options) -> std::io::Result<()> {
    let dest =
        path().ok_or_else(|| std::io::Error::other("Local application data is unavailable"))?;
    std::fs::create_dir_all(dest.parent().unwrap())?;
    let temp = dest.with_extension("tmp");
    std::fs::write(&temp, options.to_text())?;
    std::fs::rename(temp, dest)
}

// SAFETY: all functions below run exclusively on the Shell thread, with
// controls created by that thread. No mutable borrow spans a SendMessage.
unsafe fn notify(window: HWND, action: u32) -> bool {
    let own = if action == NIM_DELETE {
        null_mut()
    } else {
        system::tray_icon()
    };
    let mut icon = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
        uCallbackMessage: TRAY,
        hIcon: own,
        ..Default::default()
    };
    if icon.hIcon.is_null() {
        icon.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
    }
    let tip = if STATE.get().paused {
        "Sovushka Cursor (paused)"
    } else {
        "Sovushka Cursor"
    };
    for (out, ch) in icon.szTip.iter_mut().zip(tip.encode_utf16()) {
        *out = ch;
    }
    let success = Shell_NotifyIconW(action, &icon) != 0;
    if !own.is_null() {
        DestroyIcon(own);
    }
    success
}
unsafe fn popup(window: HWND) {
    let Ok([x, y]) = input::position() else {
        return;
    };
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let mut state = STATE.get();
    AppendMenuW(menu, MF_STRING, SHOW_SETTINGS, w!("Settings…"));
    AppendMenuW(
        menu,
        MF_STRING,
        TOGGLE,
        if state.paused {
            w!("Resume")
        } else {
            w!("Pause")
        },
    );
    system::append(menu);
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, EXIT, w!("Quit"));
    SetForegroundWindow(window);
    let command = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        x,
        y,
        0,
        window,
        null(),
    ) as usize;
    DestroyMenu(menu);
    PostMessageW(window, WM_NULL, 0, 0);
    match command {
        SHOW_SETTINGS => show(window),
        system::LOGIN | system::CHECK | system::REMIND => system::command(window, command),
        TOGGLE => {
            play::stop(window);
            state = STATE.get();
            state.paused = !state.paused;
            STATE.set(state);
            notify(window, NIM_MODIFY);
            PostMessageW(state.host as HWND, PAUSE, state.paused as usize, 0);
        }
        EXIT => {
            PostMessageW(state.host as HWND, QUIT, 0, 0);
        }
        _ => {}
    }
}
unsafe fn show(window: HWND) {
    #[cfg(feature = "cursor-lab")]
    if !STATE.get().test {
        PostMessageW(STATE.get().host as HWND, USE_ARROW, 0, 0);
    }
    if STATE.get().behavior {
        behavior::page(window, false);
    }
    if IsIconic(window) != 0 {
        ShowWindow(window, SW_RESTORE);
    } else {
        ShowWindow(window, SW_SHOW);
    }
    SetForegroundWindow(window);
    SetFocus(GetDlgItem(window, HEIGHT));
}

unsafe fn layout(window: HWND, dpi: u32, anchor: Option<Point>) {
    if STATE.get().laying_out {
        return;
    }
    let dpi = dpi.clamp(96, 480);
    let frame = compat::api().frame(WIN_STYLE, EX, dpi);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let monitor = match anchor {
        Some([x, y]) => {
            // The suggested top-left corner may still be on the previous
            // monitor. Select by overlap so a straddling panel can cross.
            let projected = RECT {
                left: x,
                top: y,
                right: x + PANEL[0] * dpi as i32 / 96 + frame[0],
                bottom: y + PANEL[1] * dpi as i32 / 96 + frame[1],
            };
            MonitorFromRect(&projected, MONITOR_DEFAULTTONEAREST)
        }
        None => MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST),
    };
    let work = if GetMonitorInfoW(monitor, &mut info) != 0 {
        info.rcWork
    } else {
        let mut r = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut r as *mut RECT).cast(), 0);
        r
    };
    let room = [work.right - work.left, work.bottom - work.top];
    let fit = if STATE.get().test || room[0] == 0 {
        dpi
    } else {
        fit_dpi(dpi, [room[0] - frame[0] - 8, room[1] - frame[1] - 8])
    };
    let old = STATE.get();
    if old.drag != 0 && GetCapture() == GetDlgItem(window, old.drag) {
        ReleaseCapture();
    }
    let old = STATE.get();
    let mut state = old;
    state.laying_out = true;
    state.layout_dpi = fit;
    state.dpi = dpi;
    state.fonts = art::fonts(fit);
    STATE.set(state);
    art::release();
    let width = state.px(PANEL[0]) + frame[0];
    let height = state.px(PANEL[1]) + frame[1];
    let mut at = anchor.unwrap_or([
        work.left + (room[0] - width) / 2,
        work.top + (room[1] - height) / 2,
    ]);
    if !state.test {
        at[0] = at[0].clamp(work.left, (work.right - width).max(work.left));
        at[1] = at[1].clamp(work.top, (work.bottom - height).max(work.top));
    }
    // A window can cross monitors before USER32 changes the metrics of its
    // non-client frame. Reconcile the measured client area once to avoid
    // either clipping the footer or leaving a strip under the artboard.
    let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOREDRAW | SWP_NOSENDCHANGING;
    SetWindowPos(window, null_mut(), at[0], at[1], width, height, flags);
    let mut actual = RECT::default();
    let mut outer = RECT::default();
    if GetClientRect(window, &mut actual) != 0 && GetWindowRect(window, &mut outer) != 0 {
        let dw = state.px(PANEL[0]) - actual.right;
        let dh = state.px(PANEL[1]) - actual.bottom;
        if dw != 0 || dh != 0 {
            SetWindowPos(
                window,
                null_mut(),
                at[0],
                at[1],
                outer.right - outer.left + dw,
                outer.bottom - outer.top + dh,
                flags,
            );
        }
    }
    for &(id, kind, _, bounds) in ITEMS {
        let c = GetDlgItem(window, id);
        let [x, mut y, w, mut h] = state.bounds(bounds);
        let font = if matches!(kind, Field(_)) {
            state.fonts[3]
        } else {
            state.fonts[0]
        };
        SendMessageW(c, WM_SETFONT, font as usize, 0);
        if matches!(kind, Field(_)) {
            let dc = GetDC(c);
            if !dc.is_null() {
                let previous = SelectObject(dc, font);
                let mut metrics = TEXTMETRICW::default();
                if GetTextMetricsW(dc, &mut metrics) != 0 {
                    let measured = metrics.tmHeight.min(h + state.px(2));
                    y += (h - measured) / 2;
                    h = measured;
                }
                SelectObject(dc, previous);
                ReleaseDC(c, dc);
            }
        }
        MoveWindow(c, x, y, w, h, 0);
    }
    for font in old.fonts {
        if !font.is_null() {
            DeleteObject(font);
        }
    }
    update(|s| s.laying_out = false);
    RedrawWindow(window, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
}

// SAFETY: USER32 calls this on the owning thread. The window and controls
// retain no borrowed UI data. Posted commands to the main thread contain
// only value types and never block the caller.
unsafe extern "system" fn dialog(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let state = STATE.get();
    if state.restart != 0 && message == state.restart && !state.test {
        if notify(window, NIM_ADD) {
            KillTimer(window, system::RETRY_ICON);
        } else {
            SetTimer(window, system::RETRY_ICON, 3000, None);
        }
        return 0;
    }
    match message {
        WM_TIMER if !state.test && w == system::POLL => {
            system::poll(window);
            0
        }
        WM_TIMER if !state.test && w == system::RECHECK => {
            system::schedule(window);
            0
        }
        WM_TIMER if !state.test && w == system::RETRY_ICON => {
            if notify(window, NIM_ADD) || notify(window, NIM_MODIFY) {
                KillTimer(window, system::RETRY_ICON);
            }
            0
        }
        TRAY => {
            match l as u32 {
                WM_LBUTTONUP => show(window),
                NIN_BALLOONUSERCLICK => system::review(window),
                WM_RBUTTONUP | WM_CONTEXTMENU => popup(window),
                _ => {}
            }
            0
        }
        OPEN => {
            show(window);
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(window, &mut ps);
            art::background(window, dc);
            EndPaint(window, &ps);
            0
        }
        WM_PRINTCLIENT if w != 0 => {
            art::background(window, w as HDC);
            0
        }
        WM_CTLCOLOREDIT => {
            let dc = w as HDC;
            SetBkColor(dc, art::colorref(state.palette.field));
            SetTextColor(dc, art::colorref(state.palette.ink));
            state.field_brush as LRESULT
        }
        WM_COMMAND => {
            on_command(window, (w & 65535) as i32, ((w >> 16) & 65535) as u32);
            0
        }
        WM_HSCROLL if l != 0 => {
            on_scroll(window, l as HWND, (w & 65535) as u32);
            0
        }
        WM_DPICHANGED if l != 0 && state.layout_dpi > 0 => {
            let offered = *(l as *const RECT);
            layout(
                window,
                (w & 65535) as u32,
                Some([offered.left, offered.top]),
            );
            0
        }
        WM_THEMECHANGED | WM_SYSCOLORCHANGE | WM_SETTINGCHANGE if state.layout_dpi > 0 => {
            art::theme(window, art::Palette::system());
            if !state.test {
                notify(window, NIM_MODIFY);
            }
            if message == WM_SETTINGCHANGE && w == SPI_SETWORKAREA as usize {
                layout(window, compat::api().dpi(window), None);
            }
            0
        }
        WM_DISPLAYCHANGE if state.layout_dpi > 0 => {
            layout(window, compat::api().dpi(window), None);
            0
        }
        WM_ACTIVATEAPP if w == 0 => {
            play::stop(window);
            DefWindowProcW(window, message, w, l)
        }
        WM_SIZE if w == SIZE_MINIMIZED as usize => {
            dismiss(window, true);
            0
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL
            if state.playing && play::wheel(GetDlgItem(window, PREVIEW), w, l) =>
        {
            0
        }
        WM_SHOWWINDOW if w == 0 => {
            play::stop(window);
            art::release();
            update(|s| {
                s.hover = 0;
                s.keyboard = false;
            });
            DefWindowProcW(window, message, w, l)
        }
        WM_CLOSE => {
            dismiss(window, true);
            0
        }
        WM_ENDSESSION if w != 0 => {
            PostMessageW(state.host as HWND, QUIT, 0, 0);
            0
        }
        CLOSE_UI => {
            play::stop(window);
            EndMenu();
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(window, message, w, l),
    }
}

struct Panel {
    window: OwnedWindow,
}
impl Panel {
    fn new(host: usize, options: Options, test: bool) -> Result<Self, String> {
        // SAFETY: all controls are children owned by this UI thread. The
        // panel drops them before releasing brushes or selected fonts.
        unsafe {
            let init = INITCOMMONCONTROLSEX {
                dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_BAR_CLASSES | ICC_STANDARD_CLASSES,
            };
            if InitCommonControlsEx(&init) == 0 {
                return Err(failed("InitCommonControlsEx"));
            }
            register(DIALOG, Some(dialog), true)?;
            let restart = RegisterWindowMessageW(w!("TaskbarCreated"));
            STATE.set(Ui {
                host,
                options,
                draft: options,
                test,
                restart,
                ..Default::default()
            });
            let h = CreateWindowExW(
                EX,
                DIALOG,
                w!("Sovushka Settings"),
                WIN_STYLE,
                0,
                0,
                PANEL[0],
                PANEL[1],
                null_mut(),
                null_mut(),
                instance(),
                null(),
            );
            if h.is_null() {
                return Err(failed("Settings window"));
            }
            let panel = Self {
                window: OwnedWindow(h),
            };
            for (index, &(id, kind, label, _)) in ITEMS.iter().enumerate() {
                let (class, style) = match kind {
                    Slider(_) => (TRACKBAR_CLASSW, TBS_NOTICKS | WS_TABSTOP | WS_GROUP),
                    Field(_) => (
                        WC_EDITW,
                        (ES_NUMBER | ES_CENTER | ES_AUTOHSCROLL) as u32 | WS_TABSTOP | WS_GROUP,
                    ),
                    Switch => (WC_BUTTONW, BS_AUTOCHECKBOX as u32 | WS_TABSTOP | WS_GROUP),
                    Segment(first) => (
                        WC_BUTTONW,
                        BS_AUTORADIOBUTTON as u32 | if first { WS_TABSTOP | WS_GROUP } else { 0 },
                    ),
                    Step(_, _) => (WC_BUTTONW, BS_PUSHBUTTON as u32 | WS_GROUP),
                    Done => (WC_BUTTONW, BS_DEFPUSHBUTTON as u32 | WS_TABSTOP | WS_GROUP),
                    Restore => (WC_BUTTONW, BS_PUSHBUTTON as u32 | WS_TABSTOP | WS_GROUP),
                    Preview => (WC_STATICW, SS_NOTIFY | WS_GROUP),
                    _ => (WC_STATICW, WS_GROUP),
                };
                let c = CreateWindowExW(
                    0,
                    class,
                    wide(label).as_ptr(),
                    WS_CHILD | if id < 200 { WS_VISIBLE } else { 0 } | style,
                    0,
                    0,
                    1,
                    1,
                    h,
                    id as HMENU,
                    instance(),
                    null(),
                );
                if c.is_null() {
                    return Err(failed("Settings control"));
                }
                if SetWindowSubclass(c, Some(control), 1, index) == 0 {
                    return Err(failed("Settings control subclass"));
                }
                if matches!(kind, Field(_)) {
                    SendMessageW(c, EM_SETLIMITTEXT, 6, 0);
                }
            }
            art::theme(h, art::Palette::system());
            layout(h, compat::api().dpi(h).max(96), None);
            set_controls(h, options);
            if !test {
                // At sign-in Explorer may still be starting.
                if !notify(h, NIM_ADD) && SetTimer(h, system::RETRY_ICON, 3000, None) == 0 {
                    return Err(failed("Adding notification icon"));
                }
                system::schedule(h);
            }
            Ok(panel)
        }
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        let s = STATE.get();
        // SAFETY: callbacks can still fire while individual controls close.
        // Suppress edits on teardown, then release all owned GDI resources.
        unsafe {
            update(|s| s.updating = true);
            if !s.test {
                notify(self.window.0, NIM_DELETE);
            }
            for &(id, _, _, _) in ITEMS {
                let c = GetDlgItem(self.window.0, id);
                if !c.is_null() {
                    DestroyWindow(c);
                }
            }
            for obj in s.fonts.into_iter().chain([s.paper_brush, s.field_brush]) {
                if !obj.is_null() {
                    DeleteObject(obj);
                }
            }
        }
        art::release();
        STATE.set(Ui::default());
    }
}

pub(super) struct Shell {
    dialog: usize,
    join: Option<thread::JoinHandle<()>>,
}
impl Shell {
    pub fn start(host: HWND, options: Options) -> Result<Self, String> {
        let target = host as usize;
        let (sender, receiver) = mpsc::sync_channel(1);
        let join = thread::Builder::new()
            .name("Sovushka Settings".into())
            .spawn(move || {
                let panel = match Panel::new(target, options, false) {
                    Ok(panel) => panel,
                    Err(e) => {
                        let _ = sender.send(Err(e));
                        return;
                    }
                };
                let window = panel.window.0;
                if sender.send(Ok(window as usize)).is_err() {
                    return;
                }
                let mut msg = MSG::default();
                // SAFETY: USER32 owns the nested menu loop. No controller access
                // is needed here, even during tab traversal and slider capture.
                unsafe {
                    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                        if msg.message == WM_KEYDOWN {
                            let code = msg.wParam as u16;
                            if code == VK_ESCAPE
                                || (code == b'W' as u16 && GetKeyState(VK_CONTROL as i32) < 0)
                            {
                                dismiss(window, code != VK_ESCAPE);
                                continue;
                            }
                            if code == 9
                                || code == VK_LEFT
                                || code == VK_RIGHT
                                || code == VK_DOWN
                                || code == VK_UP
                            {
                                update(|s| s.keyboard = true);
                                let focus = GetFocus();
                                if !focus.is_null() {
                                    InvalidateRect(focus, null(), 0);
                                }
                            }
                            if let Some(&(_, _, d)) =
                                EDITS.iter().find(|e| GetDlgItem(window, e.0) == msg.hwnd)
                            {
                                if edit_key(window, msg.hwnd, d, msg.wParam) {
                                    continue;
                                }
                                if code == b'A' as u16 && GetKeyState(VK_CONTROL as i32) < 0 {
                                    SendMessageW(msg.hwnd, EM_SETSEL, 0, -1);
                                    continue;
                                }
                            }
                        }
                        if IsDialogMessageW(window, &msg) == 0 {
                            TranslateMessage(&msg);
                            DispatchMessageW(&msg);
                        }
                    }
                    PostMessageW(target as HWND, QUIT, 0, 0);
                }
            })
            .map_err(|e| e.to_string())?;
        let dialog = receiver.recv().map_err(|e| e.to_string())??;
        Ok(Self {
            dialog,
            join: Some(join),
        })
    }
}
impl Drop for Shell {
    fn drop(&mut self) {
        // SAFETY: close on the UI thread, then wait for icon removal and
        // destruction before the input sink can go out of scope.
        unsafe {
            PostMessageW(self.dialog as HWND, CLOSE_UI, 0, 0);
        }
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

pub(super) fn check() -> Result<(), String> {
    let panel = Panel::new(0, Options::default(), true)?;
    let h = panel.window.0;
    let requested = Options {
        height: 139,
        diameter: 26,
        ball: true,
        ..Default::default()
    };
    // SAFETY: the test targets only this hidden private panel. It does not
    // show a tray icon, write preferences, activate a window or send input.
    unsafe {
        set_controls(h, requested);
        if STATE.get().options != requested {
            return Err("Settings round trip failed".into());
        }
        let slider = GetDlgItem(h, HEIGHT);
        SendMessageW(slider, TBM_SETPOS, 1, 211);
        SendMessageW(h, WM_HSCROLL, TB_THUMBTRACK as usize, slider as isize);
        if STATE.get().options != requested {
            return Err("Slider committed during capture".into());
        }
        SendMessageW(h, WM_HSCROLL, TB_ENDTRACK as usize, slider as isize);
        if STATE.get().options.height != 211 || STATE.get().options.diameter != 26 {
            return Err("Independent slider commit failed".into());
        }
        SendMessageW(h, WM_COMMAND, RESET as usize, 0);
        if STATE.get().options != Options::default() {
            return Err("Reset failed".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hidden_native_controls_scale_and_round_trip() {
        let options = Options {
            height: 139,
            diameter: 24,
            ball: true,
            ..Default::default()
        };
        let panel = Panel::new(0, options, true).unwrap();
        let h = panel.window.0;
        let ids = ITEMS.iter().map(|item| item.0).collect::<Vec<_>>();
        for dpi in [96, 120, 144, 192] {
            // SAFETY: all controls belong to the hidden panel created above.
            unsafe {
                layout(h, dpi, Some([-6000, 0]));
            }
            assert_eq!(STATE.get().options, options);
            assert_eq!(unsafe { IsWindowVisible(h) }, 0);
            let mut r = RECT::default();
            assert_ne!(unsafe { GetClientRect(h, &mut r) }, 0);
            assert_eq!(
                [r.right, r.bottom],
                PANEL.map(|v| STATE.get().px(v)),
                "Wrong client bounds at {dpi} DPI"
            );
            if let Some(dir) = std::env::var_os("SOVUSHKA_QA_DIR") {
                let folder = PathBuf::from(dir);
                for (dark, suffix) in [(false, ""), (true, "-dark")] {
                    // Theme changes apply only to this hidden test window.
                    unsafe {
                        art::theme(h, art::Palette::colors(dark));
                    }
                    surface::render_settings(
                        h,
                        &ids,
                        &folder.join(format!("settings{suffix}-{dpi}.png")),
                    );
                }
            }
        }
        if let Some(dir) = std::env::var_os("SOVUSHKA_WALKTHROUGH") {
            replay::export(h, &ids, &PathBuf::from(dir));
        }
        drop(panel);
        check().unwrap();
    }

    #[test]
    fn both_fields_and_steppers_preview_then_commit() {
        let original = Options {
            height: 139,
            diameter: 24,
            ball: true,
            ..Default::default()
        };
        let panel = Panel::new(0, original, true).unwrap();
        let h = panel.window.0;
        // SAFETY: all handles below refer to our hidden local controls.
        unsafe {
            let input = GetDlgItem(h, HEIGHT_EDIT);
            assert_ne!(SetWindowTextW(input, w!("321")), 0);
            assert_eq!(STATE.get().draft.height, 320);
            assert_eq!(STATE.get().options, original);
            SendMessageW(input, WM_KEYDOWN, VK_RETURN as usize, 0);
            assert_eq!(STATE.get().options.height, 320);
            assert_eq!(GetDlgItemInt(h, HEIGHT_EDIT, null_mut(), 0), 320);
            SendMessageW(input, WM_KEYDOWN, VK_DOWN as usize, 0);
            assert_eq!(STATE.get().options.height, 319);
            SendMessageW(GetDlgItem(h, 106), BM_CLICK, 0, 0);
            assert_eq!(STATE.get().options.height, 318);
            let d = GetDlgItem(h, BALL_EDIT);
            SetWindowTextW(d, w!("3"));
            SendMessageW(
                h,
                WM_COMMAND,
                (EN_KILLFOCUS as usize) << 16 | BALL_EDIT as usize,
                d as isize,
            );
            assert_eq!(STATE.get().options.diameter, 8);
            SendMessageW(GetDlgItem(h, 112), BM_CLICK, 0, 0);
            assert_eq!(STATE.get().options.diameter, 9);
            SetWindowTextW(d, w!(""));
            SendMessageW(d, WM_KEYDOWN, VK_RETURN as usize, 0);
            assert_eq!(STATE.get().options.diameter, 9);
            assert_eq!(GetDlgItemInt(h, BALL_EDIT, null_mut(), 0), 9);
            SetWindowTextW(d, w!("52x"));
            SendMessageW(d, WM_KEYDOWN, VK_RETURN as usize, 0);
            assert_eq!(STATE.get().options.diameter, 9);
            SetWindowTextW(d, w!("47"));
            assert_eq!(STATE.get().draft.diameter, 47);
            dismiss(h, false);
            assert_eq!(STATE.get().draft.diameter, 9);
            assert_eq!(STATE.get().options.height, 318);
            SendMessageW(GetDlgItem(h, RESET), BM_CLICK, 0, 0);
        }
        assert_eq!(STATE.get().options, Options::default());
        assert_eq!(STATE.get().draft, Options::default());
    }

    #[test]
    fn buttons_remain_native_and_update_only_the_selected_mode() {
        let options = Options {
            height: 139,
            diameter: 24,
            ball: true,
            ..Default::default()
        };
        let panel = Panel::new(0, options, true).unwrap();
        let h = panel.window.0;
        // SAFETY: BM_CLICK addresses the hidden panel's own child controls.
        unsafe {
            let click = |id| SendMessageW(GetDlgItem(h, id), BM_CLICK, 0, 0);
            let checked = |id| SendMessageW(GetDlgItem(h, id), BM_GETCHECK, 0, 0) == 1;
            assert!(checked(FOLLOW) && checked(LIVE) && checked(SHOW_BALL));
            click(ORDER);
            assert!(STATE.get().options.commands);
            assert!(!checked(FOLLOW) && checked(ORDER));
            click(BAKED);
            assert!(checked(BAKED) && !checked(LIVE) && checked(ORDER));
            click(SHOW_BALL);
            click(TYPING);
            click(EFFECTS);
            let changed = Options {
                ball: false,
                writing: false,
                effects: false,
                commands: true,
                baked: true,
                ..options
            };
            assert_eq!(STATE.get().options, changed);
            assert_eq!(STATE.get().draft, changed);
            assert_eq!(Options::from_text(&changed.to_text()), changed);
            if let Some(dir) = std::env::var_os("SOVUSHKA_QA_DIR") {
                let folder = PathBuf::from(dir);
                let ids = ITEMS.iter().map(|item| item.0).collect::<Vec<_>>();
                layout(h, 144, Some([-6000, 0]));
                art::theme(h, art::Palette::colors(true));
                surface::render_settings(h, &ids, &folder.join("settings-baked.png"));
                set_controls(
                    h,
                    Options {
                        height: 320,
                        diameter: 64,
                        ball: true,
                        ..changed
                    },
                );
                surface::render_settings(h, &ids, &folder.join("settings-max.png"));
                art::theme(h, art::Palette::colors(false));
                set_controls(h, Options::default());
                surface::render_settings(h, &ids, &folder.join("settings-default.png"));
                set_controls(h, changed);
            }
            click(FOLLOW);
            click(LIVE);
            assert!(!STATE.get().options.baked && !STATE.get().options.commands);
            assert!(!STATE.get().options.ball);
            click(DONE);
            assert_eq!(IsWindowVisible(h), 0);
        }
    }

    #[test]
    fn behavior_page_is_opt_in_and_does_not_mutate_movement_or_size() {
        let options = Options {
            height: 139,
            commands: true,
            ..Default::default()
        };
        let panel = Panel::new(0, options, true).unwrap();
        let h = panel.window.0;
        // SAFETY: this test uses synthetic application IDs in memory.
        unsafe {
            layout(h, 144, Some([-6000, 0]));
            art::theme(h, art::Palette::colors(false));
            let click = |id| SendMessageW(GetDlgItem(h, id), BM_CLICK, 0, 0);
            let checked = |id| SendMessageW(GetDlgItem(h, id), BM_GETCHECK, 0, 0) == 1;
            click(MORE);
            assert!(STATE.get().behavior && checked(REACTIONS) && checked(STORIES));
            assert!(!checked(FULL_SCREEN) && !checked(PRESENTATIONS));
            click(MUTE_APP);
            assert!(checked(MUTE_APP));
            if let Some(dir) = std::env::var_os("SOVUSHKA_QA_DIR") {
                let ids = ITEMS.iter().map(|item| item.0).collect::<Vec<_>>();
                surface::render_settings(h, &ids, &PathBuf::from(dir).join("behavior.png"));
            }
            click(CLEAR_APPS);
            assert!(!checked(MUTE_APP));
            for id in [REACTIONS, STORIES, FULL_SCREEN, PRESENTATIONS] {
                click(id);
            }
            let v = STATE.get().options;
            assert_eq!(
                v,
                Options {
                    reactions: false,
                    stories: false,
                    full_screen: true,
                    presentations: true,
                    ..options
                }
            );
            assert_eq!(Options::from_text(&v.to_text()), v);
            assert_eq!(Options::unpack(v.pack()), v);
            click(MORE);
            assert!(!STATE.get().behavior);
            click(RESET);
            assert_eq!(STATE.get().options, Options::default());
        }
    }

    #[test]
    fn preview_switches_speeds_handles_input_and_never_changes_choices() {
        let options = Options {
            height: 139,
            diameter: 24,
            ball: true,
            ..Default::default()
        };
        let panel = Panel::new(0, options, true).unwrap();
        let h = panel.window.0;
        // SAFETY: local messages address our own hidden controls only.
        unsafe {
            layout(h, 144, Some([-6000, 0]));
            art::theme(h, art::Palette::colors(false));
            let click = |id| SendMessageW(GetDlgItem(h, id), BM_CLICK, 0, 0);
            let c = GetDlgItem(h, PREVIEW);
            click(PLAY);
            assert!(STATE.get().playing && !STATE.get().full_speed);
            for i in 0..6 {
                click(NEXT_ACT);
                play::seek_demo();
                if i == 5 {
                    if let Some(dir) = std::env::var_os("SOVUSHKA_QA_DIR") {
                        let ids = ITEMS.iter().map(|item| item.0).collect::<Vec<_>>();
                        surface::render_settings(
                            h,
                            &ids,
                            &PathBuf::from(dir).join("settings-play.png"),
                        );
                    }
                }
            }
            click(SPEED);
            assert!(STATE.get().full_speed);
            let pt = |x: i32, y: i32| ((y << 16) | x) as isize;
            SendMessageW(c, WM_LBUTTONDOWN, 1, pt(204, 579));
            assert_eq!(GetCapture(), c);
            SendMessageW(c, WM_MOUSEMOVE, 1, pt(347, 570));
            SendMessageW(c, WM_LBUTTONUP, 0, pt(350, 570));
            assert_ne!(GetCapture(), c);
            play::assert_hotspot([350. / 1.5, 380.]);
            click(PLAY);
            assert!(!STATE.get().playing);
            click(NEXT_ACT);
            assert!(STATE.get().playing);
            SendMessageW(h, WM_ACTIVATEAPP, 0, 0);
            assert!(!STATE.get().playing);
            assert_eq!(STATE.get().options, options);
        }
    }

    #[test]
    fn slider_drag_releases_and_does_not_change_the_other_dimension() {
        let panel = Panel::new(0, Options::default(), true).unwrap();
        let h = panel.window.0;
        // SAFETY: private messages only. The physical mouse never moves.
        unsafe {
            layout(h, 144, Some([-6000, 0]));
            let c = GetDlgItem(h, HEIGHT);
            let at = |x: i16| ((20u32 << 16) | x as u16 as u32) as isize;
            SendMessageW(c, WM_LBUTTONDOWN, 1, at(200));
            assert_eq!(GetCapture(), c);
            assert_ne!(STATE.get().draft.height, 48);
            assert_eq!(STATE.get().options, Options::default());
            SendMessageW(c, WM_MOUSEMOVE, 1, at(720));
            assert_eq!(STATE.get().draft.height, 320);
            SendMessageW(c, WM_LBUTTONUP, 0, at(700));
            assert_eq!(STATE.get().options.height, 320);
            assert_eq!(STATE.get().options.diameter, 14);
            assert_ne!(GetCapture(), c);
            let b = GetDlgItem(h, DIAMETER);
            SendMessageW(b, WM_LBUTTONDOWN, 1, at(310));
            SendMessageW(b, WM_MOUSEMOVE, 1, at(-28));
            assert_eq!(STATE.get().draft.diameter, 8);
            SendMessageW(b, WM_CANCELMODE, 0, 0);
            assert_eq!(STATE.get().options.diameter, 8);
            assert_eq!(STATE.get().options.height, 320);
            assert_eq!(STATE.get().drag, 0);
            assert_ne!(GetCapture(), b);
        }
    }

    #[test]
    fn repaint_and_hide_release_ui_surfaces_across_dpi_and_theme_changes() {
        let options = Options {
            height: 139,
            diameter: 24,
            ball: true,
            ..Default::default()
        };
        let panel = Panel::new(0, options, true).unwrap();
        let h = panel.window.0;
        // SAFETY: all paints target a memory DC owned by this test thread.
        unsafe {
            let outer = surface::Buffer::rect(1380, 1160).unwrap();
            let mut first = 0;
            let mut peak = 0;
            for step in 0..16 {
                let dpi = [96, 120, 144, 192][step % 4];
                layout(h, dpi, Some([-6000, 0]));
                art::theme(h, art::Palette::colors(step % 2 == 1));
                SendMessageW(h, WM_PRINTCLIENT, outer.dc as usize, PRF_CLIENT as isize);
                for &(id, _, _, _) in ITEMS {
                    let child = GetDlgItem(h, id);
                    SendMessageW(
                        child,
                        WM_PRINT,
                        outer.dc as usize,
                        (PRF_CLIENT | PRF_ERASEBKGND) as isize,
                    );
                }
                assert_eq!(art::cache_count(), 2);
                let active = GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS);
                SendMessageW(h, WM_SHOWWINDOW, 0, 0);
                assert_eq!(art::cache_count(), 0);
                let closed = GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS);
                if step == 3 {
                    first = closed;
                } else if step >= 4 {
                    assert!(
                        closed <= first + 2,
                        "GDI count grew from {first} to {closed}"
                    );
                }
                peak = peak.max(active);
                if closed != 0 {
                    assert!(
                        closed + 4 <= active,
                        "Handles retained after hiding Settings"
                    );
                }
            }
            if peak == 0 {
                eprintln!(
                    "UI DIB caches released after all 16 layouts. OS GDI counts unavailable."
                );
            } else {
                eprintln!("UI resources after 16 layouts: baseline={first} peak={peak}");
            }
            assert_eq!(STATE.get().options, options);
        }
    }

    #[test]
    fn control_bounds_do_not_overlap_at_fractional_scales() {
        let mut ids = std::collections::BTreeSet::new();
        for &(id, _, _, _) in ITEMS {
            assert!(ids.insert(id));
        }
        for dpi in [72, 87, 96, 102, 120, 132, 144, 168, 192, 216, 240, 288, 384] {
            let s = Ui {
                layout_dpi: dpi,
                ..Default::default()
            };
            for (i, &(id, _, _, bounds)) in ITEMS.iter().enumerate() {
                let [x, y, w, h] = s.bounds(bounds);
                assert!(x >= 0 && y >= 0 && x + w <= s.px(PANEL[0]) && y + h <= s.px(PANEL[1]));
                for &(other, _, _, rect) in &ITEMS[..i] {
                    if ![true, false]
                        .into_iter()
                        .any(|page| behavior::visible(id, page) && behavior::visible(other, page))
                    {
                        continue;
                    }
                    let [a, b, u, v] = s.bounds(rect);
                    assert!(
                        x + w <= a || a + u <= x || y + h <= b || b + v <= y,
                        "Items {id} and {other} overlap at {dpi}"
                    );
                }
            }
        }
    }

    #[test]
    fn shell_responds_independently_and_closes() {
        let sink = host().unwrap();
        let shell = Shell::start(sink.0, Options::default()).unwrap();
        let window = shell.dialog as HWND;
        // SAFETY: only address our own hidden dialog. Do not activate it or
        // change live preferences. The tray icon lives just for this scope.
        unsafe {
            assert_ne!(
                GetWindowThreadProcessId(window, null_mut()),
                GetCurrentThreadId()
            );
            assert_eq!(IsWindowVisible(window), 0);
            let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
            assert_ne!(style & WS_EX_TOOLWINDOW, 0);
            assert_eq!(style & WS_EX_APPWINDOW, 0);
            let mut result = 0;
            assert_ne!(
                SendMessageTimeoutW(window, WM_NULL, 0, 0, SMTO_ABORTIFHUNG, 3000, &mut result),
                0
            );
        }
        drop(shell);
        assert_eq!(unsafe { IsWindow(window) }, 0);
    }
}
