//! Alternate page of the same modeless panel. Borrow application identifiers
//! only when the user requests this page. Never store an application path.
use super::*;
use std::cell::RefCell;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
#[derive(Default)]
struct Choices {
    last: Option<String>,
    muted: Vec<String>,
}
thread_local! {static CHOICES:RefCell<Choices>=RefCell::default();}

pub(super) fn visible(id: i32, second: bool) -> bool {
    matches!(
        id,
        PREVIEW | PLAY | NEXT_ACT | SPEED | MORE | STATUS | DONE | 118
    ) || (id >= 200) == second
}
unsafe fn refresh(h: HWND, error: bool) {
    let (name, count, selected) = CHOICES.with_borrow(|apps| {
        let selected = apps.last.as_ref().is_some_and(|s| apps.muted.contains(s));
        (apps.last.clone(), apps.muted.len(), selected)
    });
    let button = GetDlgItem(h, MUTE_APP);
    EnableWindow(button, (name.is_some() && (count < 256 || selected)) as i32);
    EnableWindow(GetDlgItem(h, CLEAR_APPS), (count > 0) as i32);
    SendMessageW(button, BM_SETCHECK, selected as usize, 0);
    label(
        h,
        APP_NAME,
        name.as_deref()
            .unwrap_or("Switch to an app, then open Settings again."),
    );
    let note = if error {
        "Unable to save the app list".to_owned()
    } else if count == 1 {
        "1 paused app".to_owned()
    } else {
        format!("{count} paused apps")
    };
    label(h, APP_COUNT, &note);
    redraw(h, MUTE_APP);
    redraw(h, CLEAR_APPS);
}
pub(super) unsafe fn page(h: HWND, second: bool) {
    let state = STATE.get();
    if second {
        CHOICES.set(if state.test {
            Choices {
                last: Some("video-player.exe".to_owned()),
                muted: Vec::new(),
            }
        } else {
            Choices {
                last: focus::last(),
                muted: focus::rules(),
            }
        });
        refresh(h, false);
    } else {
        CHOICES.set(Choices::default());
    }
    update(|s| s.behavior = second);
    for &(id, _, _, _) in ITEMS {
        if visible(id, false) != visible(id, true) {
            ShowWindow(
                GetDlgItem(h, id),
                if visible(id, second) {
                    SW_SHOWNA
                } else {
                    SW_HIDE
                },
            );
        }
    }
    label(h, MORE, if second { "Back" } else { "Behavior…" });
    if !state.test {
        SetFocus(GetDlgItem(h, if second { REACTIONS } else { HEIGHT }));
    }
    RedrawWindow(h, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
}
pub(super) unsafe fn edit(h: HWND, id: i32) {
    let state = STATE.get();
    let checked = SendMessageW(GetDlgItem(h, MUTE_APP), BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
    let ok = CHOICES.with_borrow_mut(|apps| {
        let mut next = apps.muted.clone();
        if id == CLEAR_APPS {
            next.clear();
        } else if let Some(s) = &apps.last {
            next.retain(|v| v != s);
            if checked && next.len() < 256 {
                next.push(s.clone());
            }
        }
        next.sort();
        if !state.test && focus::save(&next).is_err() {
            return false;
        }
        apps.muted = next;
        true
    });
    if ok && !state.test {
        PostMessageW(state.host as HWND, APP_LIST, 0, 0);
    }
    refresh(h, !ok);
}
