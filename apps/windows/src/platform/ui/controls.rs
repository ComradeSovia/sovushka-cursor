//! Control updates have two phases. Edits and captured drags update the
//! left preview. Only accepted values cross the UI thread boundary.
use super::*;

pub(super) unsafe fn redraw(h: HWND, id: i32) {
    let child = GetDlgItem(h, id);
    if !child.is_null() {
        InvalidateRect(child, null(), 0);
    }
}

pub(super) unsafe fn label(h: HWND, id: i32, text: &str) {
    SetDlgItemTextW(h, id, wide(text).as_ptr());
    redraw(h, id);
}

fn parts(d: Dimension) -> (i32, i32) {
    match d {
        Height => (HEIGHT_EDIT, HEIGHT),
        Diameter => (BALL_EDIT, DIAMETER),
    }
}

unsafe fn set_number(h: HWND, d: Dimension, value: i32, rewrite: bool) {
    let before = STATE.get().draft;
    update(|s| d.set(&mut s.draft, value));
    let now = STATE.get().draft;
    let (field, slider) = parts(d);
    let pos = d.get(now);
    let track = GetDlgItem(h, slider);
    if SendMessageW(track, TBM_GET_POSITION, 0, 0) != pos as isize {
        SendMessageW(track, TBM_SETPOS, 0, pos as isize);
    }
    if rewrite {
        // SetWindowText synchronously sends EN_CHANGE. Only user edits may
        // change the draft while the insertion point is in the numeric field.
        update(|s| s.updating = true);
        SetDlgItemInt(h, field, u32::from(pos), 0);
        update(|s| s.updating = false);
    }
    if now != before {
        redraw(h, PREVIEW);
    }
    redraw(h, slider);
}

unsafe fn commit(h: HWND) {
    let state = STATE.get();
    let next = state.draft;
    if next == state.options {
        return;
    }
    update(|s| s.options = next);
    if !state.test {
        PostMessageW(state.host as HWND, SET_OPTIONS, next.pack() as usize, 0);
        let unsaved = save(next).is_err();
        if unsaved != state.unsaved {
            update(|s| s.unsaved = unsaved);
            label(
                h,
                STATUS,
                if unsaved {
                    "Session only"
                } else {
                    "Saved automatically"
                },
            );
        }
    }
}

unsafe fn from_field(h: HWND, d: Dimension, finish: bool) {
    let (id, _) = parts(d);
    // ES_NUMBER filters keystrokes. Validate the entire string as well
    // because pastes and accessibility tools can supply mixed text.
    let mut raw = [0u16; 8];
    let len = GetDlgItemTextW(h, id, raw.as_mut_ptr(), raw.len() as i32) as usize;
    let valid = (1..=6).contains(&len) && raw[..len].iter().all(|n| (48..=57).contains(n));
    if valid {
        let n = raw[..len]
            .iter()
            .fold(0, |acc, &digit| acc * 10 + i32::from(digit - 48));
        set_number(h, d, n, finish);
    } else if finish {
        set_number(h, d, d.get(STATE.get().options) as i32, true);
    }
    if finish {
        commit(h);
    }
}

unsafe fn step(h: HWND, d: Dimension, delta: i32) {
    let n = d.get(STATE.get().draft) as i32 + delta;
    set_number(h, d, n, true);
    commit(h);
}

pub(super) unsafe fn edit_key(h: HWND, child: HWND, d: Dimension, key: usize) -> bool {
    match key as u16 {
        VK_UP => step(h, d, 1),
        VK_DOWN => step(h, d, -1),
        VK_RETURN => from_field(h, d, true),
        _ => return false,
    }
    SendMessageW(child, EM_SETSEL, 0, -1);
    true
}

pub(super) unsafe fn on_scroll(h: HWND, track: HWND, part: u32) {
    let kind = match GetDlgCtrlID(track) {
        HEIGHT => Height,
        DIAMETER => Diameter,
        _ => return,
    };
    let value = SendMessageW(track, TBM_GET_POSITION, 0, 0);
    set_number(h, kind, value as i32, true);
    if part != TB_THUMBTRACK {
        commit(h);
    }
}

unsafe fn sync_modes(h: HWND) {
    let o = STATE.get().draft;
    for (id, on) in [
        (FOLLOW, !o.commands),
        (ORDER, o.commands),
        (SHOW_BALL, o.ball),
        (EFFECTS, o.effects),
        (TYPING, o.writing),
        (LIVE, !o.baked),
        (BAKED, o.baked),
        (REACTIONS, o.reactions),
        (STORIES, o.stories),
        (FULL_SCREEN, o.full_screen),
        (PRESENTATIONS, o.presentations),
    ] {
        let c = GetDlgItem(h, id);
        if SendMessageW(c, BM_GETCHECK, 0, 0) != on as isize {
            SendMessageW(c, BM_SETCHECK, on as usize, 0);
        }
        redraw(h, id);
    }
    label(
        h,
        TYPING_NOTE,
        if o.writing {
            "She avoids text, selections and supported menus."
        } else {
            "She stays by the pointer while you type."
        },
    );
    label(
        h,
        MODE_NOTE,
        if o.baked {
            "Baked frames use eight directions to reduce CPU load."
        } else {
            "Live 3D follows each turn and reach."
        },
    );
}

pub(super) unsafe fn set_controls(h: HWND, o: Options) {
    let o = o.normalized();
    update(|s| s.draft = o);
    for (_, id, d) in EDITS {
        let [lo, hi] = d.limits().map(|v| v as isize);
        let c = GetDlgItem(h, id);
        SendMessageW(c, TBM_SETRANGE, 0, lo | (hi << 16));
        SendMessageW(c, TBM_SETPAGESIZE, 0, if d == Height { 10 } else { 4 });
        set_number(h, d, d.get(o) as i32, true);
    }
    sync_modes(h);
    redraw(h, PREVIEW);
    commit(h);
}

pub(super) unsafe fn on_command(h: HWND, id: i32, code: u32) {
    if STATE.get().updating {
        return;
    }
    match id {
        #[cfg(feature = "cursor-lab")]
        ARROW_OPTION if code == BN_CLICKED => {
            let state = STATE.get();
            if state.test {
                return;
            }
            let title = w!("Arrow experiment");
            if !state.options.ball || state.paused {
                MessageBoxW(
                    h,
                    w!("Resume Sovushka and turn on Show red ball first."),
                    title,
                    MB_OK | MB_ICONINFORMATION,
                );
                return;
            }
            let warning = w!(
                "Replace the normal arrow across this Windows session with a fixed red ball?\n\n\
                 Text, link and resize cursors keep their shapes. A separate process helps \
                 restore the arrow. If both processes fail, you may need to reapply your \
                 pointer scheme in Windows.\n\nOpen Settings, pause or quit to restore it. \
                 This choice is never saved."
            );
            if MessageBoxW(h, warning, title, MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING) == IDYES {
                dismiss(h, true);
                PostMessageW(state.host as HWND, USE_ARROW, 1, 0);
            }
            return;
        }
        1 | DONE => {
            dismiss(h, true);
            return;
        }
        2 => {
            dismiss(h, false);
            return;
        }
        RESET if code == BN_CLICKED => {
            set_controls(h, Options::default());
            return;
        }
        PLAY | NEXT_ACT | SPEED if code == BN_CLICKED => {
            play::command(h, id);
            return;
        }
        MORE if code == BN_CLICKED => {
            behavior::page(h, !STATE.get().behavior);
            return;
        }
        MUTE_APP | CLEAR_APPS if code == BN_CLICKED => {
            behavior::edit(h, id);
            return;
        }
        _ => {}
    }
    let Some(&(_, kind, _, _)) = ITEMS.iter().find(|i| i.0 == id) else {
        return;
    };
    match kind {
        Field(d) if code == EN_CHANGE => from_field(h, d, false),
        Field(d) if code == EN_KILLFOCUS => from_field(h, d, true),
        Step(d, delta) if code == BN_CLICKED => step(h, d, delta),
        Switch | Segment(_) if code == BN_CLICKED => {
            let checked =
                SendMessageW(GetDlgItem(h, id), BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
            update(|s| match id {
                FOLLOW | ORDER => s.draft.commands = id == ORDER,
                LIVE | BAKED => s.draft.baked = id == BAKED,
                SHOW_BALL => s.draft.ball = checked,
                EFFECTS => s.draft.effects = checked,
                TYPING => s.draft.writing = checked,
                REACTIONS => s.draft.reactions = checked,
                STORIES => s.draft.stories = checked,
                FULL_SCREEN => s.draft.full_screen = checked,
                PRESENTATIONS => s.draft.presentations = checked,
                _ => {}
            });
            sync_modes(h);
            if id == SHOW_BALL || STATE.get().playing {
                redraw(h, PREVIEW);
            }
            commit(h);
        }
        _ => {}
    }
}

pub(super) unsafe fn dismiss(h: HWND, accept: bool) {
    let state = STATE.get();
    if !accept {
        set_controls(h, state.options);
    }
    if state.drag != 0 {
        ReleaseCapture();
    }
    for (id, _, d) in EDITS {
        if GetFocus() == GetDlgItem(h, id) {
            from_field(h, d, true);
        }
    }
    ShowWindow(h, SW_HIDE);
}

unsafe fn track_mouse(child: HWND, id: i32, kind: Dimension, message: u32, l: LPARAM) -> bool {
    let h = GetParent(child);
    let state = STATE.get();
    let x = l as i16 as i32;
    let mut r = RECT::default();
    GetClientRect(child, &mut r);
    let inset = state.px(12);
    match message {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            SetFocus(child);
            let center = kind.center(STATE.get().draft, r.right, inset);
            let offset = if (x - center).abs() <= inset {
                x - center
            } else {
                0
            };
            update(|s| {
                s.drag = id;
                s.offset = offset;
            });
            SetCapture(child);
            if GetCapture() != child {
                update(|s| s.drag = 0);
            }
        }
        WM_MOUSEMOVE | WM_LBUTTONUP if state.drag == id => {}
        WM_CAPTURECHANGED | WM_CANCELMODE if state.drag == id => {
            update(|s| s.drag = 0);
            if message == WM_CANCELMODE && GetCapture() == child {
                ReleaseCapture();
            }
            commit(h);
            redraw(h, id);
            return true;
        }
        _ => return false,
    }
    let value = kind.from_track(x - STATE.get().offset, r.right, inset);
    if value != i32::from(kind.get(STATE.get().draft)) {
        set_number(h, kind, value, true);
    }
    if message == WM_LBUTTONUP || STATE.get().drag == 0 {
        update(|s| s.drag = 0);
        if GetCapture() == child {
            ReleaseCapture();
        }
        commit(h);
        redraw(h, id);
    }
    true
}

// SAFETY: the dialog installs this callback on its own thread only. The
// reference data is an index into a static table. No Rust borrow crosses a
// native control call. The subclass is removed with its child window.
pub(super) unsafe extern "system" fn control(
    child: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    key: usize,
    index: usize,
) -> LRESULT {
    let item = &ITEMS[index];
    let (id, kind, _, _) = *item;
    if kind == Preview && play::handle(child, message, w, l) {
        return 0;
    }
    if message == WM_NCDESTROY {
        RemoveWindowSubclass(child, Some(control), key);
        return DefSubclassProc(child, message, w, l);
    }
    if message == WM_SETFOCUS || message == WM_KILLFOCUS {
        let h = GetParent(child);
        let result = DefSubclassProc(child, message, w, l);
        InvalidateRect(child, null(), 0);
        if matches!(kind, Field(_)) {
            InvalidateRect(h, null(), 0);
        }
        return result;
    }
    if let Field(d) = kind {
        if message == WM_KEYDOWN && edit_key(GetParent(child), child, d, w) {
            return 0;
        }
        return DefSubclassProc(child, message, w, l);
    }
    if matches!(
        kind,
        Restore | Done | Slider(_) | Segment(_) | Step(_, _) | Switch
    ) {
        match message {
            WM_MOUSEMOVE if STATE.get().hover != id => {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: child,
                    ..Default::default()
                };
                TrackMouseEvent(&mut track);
                let old = STATE.get().hover;
                update(|s| s.hover = id);
                if old != 0 {
                    redraw(GetParent(child), old);
                }
                InvalidateRect(child, null(), 0);
            }
            WM_MOUSELEAVE if STATE.get().hover == id => {
                update(|s| s.hover = 0);
                InvalidateRect(child, null(), 0);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                update(|s| s.keyboard = false);
                InvalidateRect(child, null(), 0);
            }
            _ => {}
        }
    }
    if let Slider(d) = kind {
        if track_mouse(child, id, d, message, l) {
            return 0;
        }
    }
    match message {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(child, &mut ps);
            art::paint(child, dc, item);
            EndPaint(child, &ps);
            0
        }
        WM_PRINT | WM_PRINTCLIENT if w != 0 => {
            art::paint(child, w as HDC, item);
            0
        }
        BM_SETSTATE | BM_SETCHECK | WM_LBUTTONUP | WM_KEYUP | WM_ENABLE | WM_UPDATEUISTATE => {
            let result = DefSubclassProc(child, message, w, l);
            InvalidateRect(child, null(), 0);
            result
        }
        _ => DefSubclassProc(child, message, w, l),
    }
}
