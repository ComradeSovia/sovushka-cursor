//! Optional silent walkthrough for users without Windows hardware. Only the
//! test build contains this code. All messages address our hidden controls.
use super::*;
use std::path::Path;

fn motion(frame: i32, from: i32, to: i32) -> f64 {
    let v = ((frame - from) as f64 / (to - from) as f64).clamp(0., 1.);
    v * v * (3. - 2. * v)
}

fn cursor(frame: i32) -> [i32; 2] {
    // At 25 fps the camera holds on every change before the next gesture.
    let marks = [
        (0, 404, 58),
        (23, 404, 58),
        (50, 434, 108),
        (61, 434, 108),
        (125, 512, 108),
        (141, 512, 108),
        (168, 405, 171),
        (178, 405, 171),
        (224, 496, 171),
        (241, 496, 171),
        (263, 594, 223),
        (279, 594, 223),
        (311, 602, 445),
        (332, 602, 445),
        (353, 496, 445),
        (368, 496, 445),
        (395, 631, 260),
        (415, 631, 260),
        (430, 634, 260),
        (440, 634, 260),
        (462, 478, 222),
        (474, 478, 222),
        (491, 539, 409),
        (500, 539, 409),
    ];
    let w = marks.windows(2).find(|p| frame <= p[1].0).unwrap();
    let (a, x, y) = w[0];
    let (b, u, v) = w[1];
    let t = motion(frame, a, b);
    let at = |start: i32, end: i32| (2. * (start as f64 + t * (end - start) as f64)).round() as i32;
    [at(x, u), at(y, v)]
}

pub(super) fn export(h: HWND, ids: &[i32], folder: &Path) {
    // SAFETY: this test-owned window never shows, captures the desktop or
    // saves a preference. A cursor icon is painted only on the private DIB.
    unsafe {
        layout(h, 192, Some([-6000, 0]));
        art::theme(h, art::Palette::colors(false));
        set_controls(
            h,
            Options {
                height: 139,
                diameter: 24,
                ball: true,
                ..Default::default()
            },
        );
        for frame in 0..500 {
            let at = cursor(frame);
            let hot = ITEMS
                .iter()
                .find(|(_, _, _, [x, y, w, b])| {
                    (2 * x..2 * (x + w)).contains(&at[0]) && (2 * y..2 * (y + b)).contains(&at[1])
                })
                .map_or(0, |item| item.0);
            update(|s| s.hover = hot);
            for (id, kind, from, to) in [(HEIGHT, Height, 61, 125), (DIAMETER, Diameter, 178, 224)]
            {
                if (from..=to).contains(&frame) {
                    let pos = kind.from_track(at[0] - 592, 728, 24);
                    let c = GetDlgItem(h, id);
                    SendMessageW(c, TBM_SETPOS, 0, pos as isize);
                    let action = if frame == to {
                        TB_ENDTRACK
                    } else {
                        TB_THUMBTRACK
                    };
                    SendMessageW(h, WM_HSCROLL, action as usize, c as isize);
                }
            }
            if frame == 325 {
                art::theme(h, art::Palette::colors(true));
            }
            for (time, id) in [
                (268, ORDER),
                (316, BAKED),
                (358, LIVE),
                (400, SHOW_BALL),
                (432, SHOW_BALL),
                (465, FOLLOW),
            ] {
                if frame == time {
                    SendMessageW(GetDlgItem(h, id), BM_CLICK, 0, 0);
                }
            }
            surface::render_panel(
                h,
                ids,
                &folder.join(format!("frame-{frame:03}.png")),
                Some(at),
            );
        }
    }
    let end = STATE.get();
    assert!(end.draft.ball && !end.draft.commands && !end.draft.baked);
    assert_eq!(end.options, end.draft);
}
