//! Transient obstacles. Menu bounds and text selection endpoints are
//! geometric hints. They never become click targets or persist to disk.
use crate::{writing::Writing, Motion};

#[derive(Default)]
pub(super) struct Courtesy {
    ink: bool,
    selection: Option<Writing>,
    menu: Option<Writing>,
    opened: f64,
}

impl Motion {
    /// AppKit must release its menu-only cursor and keyboard gate when the
    /// shared reservation expires, even if the app omitted a close event.
    pub fn popup_active(&self, t: f64) -> bool {
        self.courtesy.menu.is_some() && t - self.courtesy.opened <= 19.
    }

    /// Latch the I-beam at press time. Crossing a text box while moving a
    /// file must not turn a file drag into a selection.
    pub fn text_press(&mut self) {
        self.courtesy.ink = self.held && !self.drag;
    }
    pub fn clear_obstacles(&mut self) {
        if self.courtesy.selection.is_some() || self.courtesy.menu.is_some() {
            self.protection_changed = true;
            self.station = None;
        }
        self.courtesy = Courtesy::default();
    }
    /// An actual popup event opens this reservation. A short grace period
    /// lets a nearby right sleeve touch down. A closing event cancels it
    /// immediately. Invalid or missing geometry uses the anchor as a hint.
    pub fn popup(&mut self, open: bool, rect: Option<[f64; 4]>, t: f64) {
        if !open {
            if self.courtesy.menu.take().is_some() {
                self.station = None;
                self.protection_changed = true;
            }
            return;
        }
        if self.drag {
            return;
        }
        self.forget_play();
        self.courtesy.ink = false;
        self.courtesy.selection = None;
        let [x, y] = self.hot;
        let bounds = rect
            .filter(|v| v.iter().all(|n| n.is_finite()) && v[2] > v[0] + 4. && v[3] > v[1] + 4.)
            .unwrap_or([x - 16., y - 340., x + 276., y + 18.]);
        let [l, b, r, u] = bounds;
        self.courtesy.menu = Some(Writing([l - 7., -u - 7., r + 7., -b + 7.]));
        self.courtesy.opened = if self.kind == 3 {
            (self.action + 0.148).max(t)
        } else {
            t
        };
        self.protection_changed = true;
        self.station = None;
    }
    pub(super) fn obstacle_input(&mut self, kind: i32, pos: [f64; 2], t: f64) -> bool {
        if matches!(kind, 1 | 3 | 5 | 8 | 9 | 10) {
            self.clear_obstacles();
        }
        if self.courtesy.ink && matches!(kind, 0 | 2) {
            let (x, y) = self.start;
            if self.courtesy.selection.is_some() || (x - pos[0]).hypot(y - pos[1]) >= 3. {
                if self.courtesy.selection.is_none() {
                    self.forget_play();
                    self.station = None;
                    self.reading_start = t;
                }
                self.courtesy.selection = Some(Writing([
                    x.min(pos[0]) - 24.,
                    -y.max(pos[1]) - 26.,
                    x.max(pos[0]) + 24.,
                    -y.min(pos[1]) + 34.,
                ]));
                self.held = kind != 2;
                self.courtesy.ink = self.held;
                self.active = t;
                self.hot = pos;
                self.kind = 0;
                self.waiting = false;
                self.drag = false;
                self.pressed = None;
                self.protection_changed = true;
                if !self.commands {
                    [self.x, self.y] = pos;
                }
                return true;
            }
        }
        if kind == 2 {
            self.courtesy.ink = false;
        }
        if self.courtesy.selection.is_some() && (kind != 0 || !self.held) {
            self.clear_obstacles();
        }
        if let Some(menu) = self.courtesy.menu {
            // Recover from a missed close in a custom menu implementation.
            if t - self.courtesy.opened > 0.14 && !menu.covers([pos[0], -pos[1]], 54.) {
                self.popup(false, None, t);
            }
        }
        false
    }
    pub(super) fn obstacle(&mut self, t: f64) -> Option<(Writing, [f64; 2])> {
        let p = [self.hot[0], -self.hot[1]];
        if let Some(a) = self.courtesy.selection {
            return Some((a, p));
        }
        let a = self.courtesy.menu?;
        if t < self.courtesy.opened {
            return None;
        }
        if !self.popup_active(t) {
            self.popup(false, None, t);
            return None;
        }
        let [l, top, r, b] = a.0;
        Some((a, [p[0].clamp(l, r), p[1].clamp(top, b)]))
    }
}
