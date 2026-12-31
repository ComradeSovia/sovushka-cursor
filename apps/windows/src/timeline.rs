use sovushka::{Clip, Motion, Output, Sample};

pub type Point = [i32; 2];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Display {
    /// Physical screen coordinates, including negative secondary origins.
    pub bounds: [i32; 4],
    pub dpi: u32,
    pub hz: u32,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            bounds: [0, 0, 1920, 1080],
            dpi: 96,
            hz: 60,
        }
    }
}

impl Display {
    pub fn scale(self) -> f64 {
        self.dpi.clamp(96, 480) as f64 / 96.
    }
    pub fn period(self) -> f64 {
        1. / self.hz.clamp(24, 480) as f64
    }
    pub fn contains(self, [x, y]: Point) -> bool {
        let [l, t, r, b] = self.bounds;
        x >= l && y >= t && x < r && y < b
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Options {
    pub height: u16,
    pub diameter: u16,
    pub ball: bool,
    pub effects: bool,
    pub commands: bool,
    pub baked: bool,
    pub writing: bool,
    pub reactions: bool,
    pub stories: bool,
    pub full_screen: bool,
    pub presentations: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            height: 48,
            diameter: 14,
            ball: false,
            effects: true,
            commands: false,
            baked: false,
            writing: true,
            reactions: true,
            stories: true,
            full_screen: false,
            presentations: false,
        }
    }
}

impl Options {
    pub fn normalized(mut self) -> Self {
        self.height = self.height.clamp(32, 320);
        self.diameter = self.diameter.clamp(8, 64);
        self
    }
    pub fn flags(self) -> u32 {
        u32::from(self.ball)
            | (u32::from(self.effects) << 1)
            | (u32::from(self.commands) << 2)
            | (u32::from(self.baked) << 3)
            | (u32::from(self.writing) << 4)
            | (u32::from(!self.reactions) << 5)
            | (u32::from(!self.stories) << 6)
            | (u32::from(self.full_screen) << 7)
            | (u32::from(self.presentations) << 8)
    }
    pub fn pack(self) -> u32 {
        u32::from(self.height) | (u32::from(self.diameter) << 10) | (self.flags() << 18)
    }
    pub fn unpack(n: u32) -> Self {
        let f = n >> 18;
        Self {
            height: (n & 1023) as u16,
            diameter: ((n >> 10) & 255) as u16,
            ball: f & 1 != 0,
            effects: f & 2 != 0,
            commands: f & 4 != 0,
            baked: f & 8 != 0,
            writing: f & 16 != 0,
            reactions: f & 32 == 0,
            stories: f & 64 == 0,
            full_screen: f & 128 != 0,
            presentations: f & 256 != 0,
        }
        .normalized()
    }
    pub fn from_text(text: &str) -> Self {
        let mut v = Self::default();
        for line in text.lines() {
            if let Some((key, value)) = line.split_once('=') {
                match key.trim() {
                    "height" => v.height = value.trim().parse().unwrap_or(v.height),
                    "diameter" => v.diameter = value.trim().parse().unwrap_or(v.diameter),
                    "ball" => v.ball = value.trim().parse().unwrap_or(v.ball),
                    "effects" => v.effects = value.trim().parse().unwrap_or(v.effects),
                    "click_to_move" => v.commands = value.trim().parse().unwrap_or(v.commands),
                    "baked_frames" => v.baked = value.trim().parse().unwrap_or(v.baked),
                    "avoid_caret" => v.writing = value.trim().parse().unwrap_or(v.writing),
                    "reactions" => v.reactions = value.trim().parse().unwrap_or(v.reactions),
                    "idle_stories" => v.stories = value.trim().parse().unwrap_or(v.stories),
                    "quiet_full_screen" => {
                        v.full_screen = value.trim().parse().unwrap_or(v.full_screen)
                    }
                    "quiet_presentations" => {
                        v.presentations = value.trim().parse().unwrap_or(v.presentations)
                    }
                    _ => {}
                }
            }
        }
        v.normalized()
    }
    pub fn to_text(self) -> String {
        format!(
            concat!(
                "height={}\ndiameter={}\nball={}\neffects={}\nclick_to_move={}\n",
                "baked_frames={}\navoid_caret={}\nreactions={}\nidle_stories={}\n",
                "quiet_full_screen={}\nquiet_presentations={}\n"
            ),
            self.height,
            self.diameter,
            self.ball,
            self.effects,
            self.commands,
            self.baked,
            self.writing,
            self.reactions,
            self.stories,
            self.full_screen,
            self.presentations
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub kind: i32,
    pub point: Point,
    pub time: f64,
}

#[derive(Clone, Copy)]
pub struct Tick {
    pub output: Output,
    pub sample: Sample,
    pub time: f64,
    pub repaint: bool,
    pub latest: Option<f64>,
    pub options: Options,
    pub scale: f64,
    pub hot_scale: f64,
    pub offset: [f64; 2],
}

impl Tick {
    pub fn physical(&self, x: f64, y: f64) -> Point {
        [
            (x * self.scale + self.offset[0]).round() as i32,
            (-y * self.scale + self.offset[1]).round() as i32,
        ]
    }
    pub fn hot(&self) -> Point {
        self.physical(self.output.hot_x, self.output.hot_y)
    }
    pub fn goal(&self) -> Point {
        self.physical(self.output.goal_x, self.output.goal_y)
    }
    pub fn center(&self) -> Point {
        let r = f64::from(self.options.height) * 0.75;
        self.physical(self.output.x + r, self.output.y + r)
    }
}

/// A single mutable controller belongs to the event loop. Motion samples
/// coalesce up to the next edge, never across it. There is no input backlog.
pub struct Controller {
    motion: Motion,
    options: Options,
    display: Display,
    hot_display: Display,
    offset: [f64; 2],
    last: Point,
    held: bool,
    text_cursor: bool,
    pending: Option<(Event, Display)>,
    latest: Option<f64>,
    editing: Option<Point>,
    next_input: f64,
    animation: f64,
    travel: f64,
    force: bool,
    clip: Option<Clip>,
    pub edges: u64,
    pub coalesced: u64,
}

impl Controller {
    pub fn new(options: Options, screen: Display, at: Point, time: f64) -> Self {
        let mut c = Self {
            motion: Motion::default(),
            options: Options::default(),
            display: screen,
            hot_display: screen,
            offset: [0.; 2],
            last: at,
            held: false,
            text_cursor: false,
            pending: None,
            latest: None,
            editing: None,
            next_input: time,
            animation: time,
            travel: f64::INFINITY,
            force: true,
            clip: None,
            edges: 0,
            coalesced: 0,
        };
        c.configure(options, time);
        let [x, y] = c.logical(at);
        c.motion.input(5, x, y, time);
        c
    }
    pub fn configure(&mut self, options: Options, time: f64) {
        self.flush();
        let options = options.normalized();
        let returning = self.options.commands && !options.commands;
        self.options = options;
        self.motion.commands = options.commands;
        self.motion.behavior(options.reactions, options.stories);
        self.motion.set_ball_diameter(f64::from(options.diameter));
        self.motion.hide_marble = !options.ball;
        if !options.writing {
            self.leave_editor(time);
            self.motion.clear_obstacles();
        }
        if returning {
            self.deliver(
                Event {
                    point: self.last,
                    kind: 0,
                    time,
                },
                self.hot_display,
            );
        }
        self.redraw(time);
    }
    fn redraw(&mut self, t: f64) {
        self.animation = t;
        self.force = true;
    }
    fn logical(&self, p: Point) -> [f64; 2] {
        let k = self.display.scale();
        [
            (p[0] as f64 - self.offset[0]) / k,
            (self.offset[1] - p[1] as f64) / k,
        ]
    }
    fn bounds(&self, [l, t, r, b]: [i32; 4]) -> [f64; 4] {
        let [x0, y0] = self.logical([l, b]);
        let [x1, y1] = self.logical([r, t]);
        [x0, y0, x1, y1]
    }
    fn change_display(&mut self, screen: Display, t: f64) {
        if self.display == screen {
            return;
        }
        // Zoom about the last live point. This keeps normalized movement
        // continuous when the physical monitor origin is negative or nonzero.
        let [x, y] = self.logical(self.last);
        let scale = screen.scale();
        self.offset = [
            self.last[0] as f64 - x * scale,
            self.last[1] as f64 + y * scale,
        ];
        self.display = screen;
        self.redraw(t);
    }
    pub fn cursor(&mut self, kind: u8, time: f64) {
        self.text_cursor = kind == 1;
        if self.options.ball {
            self.motion.cursor_shape(kind, time);
        }
    }
    #[cfg(feature = "cursor-lab")]
    pub fn system_ball(&mut self, on: bool, time: f64) {
        self.motion.anchor_marble = on;
        self.redraw(time);
    }
    pub fn popup(&mut self, open: bool, rect: Option<[i32; 4]>, time: f64) {
        self.flush();
        if !self.options.writing {
            return;
        }
        if open {
            self.leave_editor(time);
        }
        self.motion.popup(open, rect.map(|r| self.bounds(r)), time);
        self.redraw(time);
    }
    pub fn switch_app(&mut self, time: f64) {
        self.leave_editor(time);
        self.motion.clear_obstacles();
        self.text_cursor = false;
        self.redraw(time);
    }
    pub fn caret(&mut self, area: [i32; 4], point: Point, screen: Display, time: f64) {
        self.flush();
        if self.held || !self.options.writing || !screen.contains(point) {
            return;
        }
        self.change_display(screen, time);
        let region = self.bounds(area);
        self.motion.watch_text(region, self.logical(point), time);
        self.motion.note_typing(time);
        if self.editing.is_none() {
            self.editing = Some(self.last);
            self.redraw(time);
        } else {
            self.animation = self.animation.min(time + 0.04);
        }
    }
    pub fn leave_editor(&mut self, time: f64) {
        if self.editing.take().is_some() {
            self.motion.reserve_text(None);
            self.redraw(time);
        }
    }
    pub fn event(&mut self, e: Event, screen: Display) {
        if e.kind == 0 {
            self.coalesced += u64::from(self.pending.replace((e, screen)).is_some());
        } else {
            self.flush();
            self.edges += 1;
            self.deliver(e, screen);
        }
        self.latest = Some(e.time);
    }
    fn flush(&mut self) {
        if let Some((e, screen)) = self.pending.take() {
            self.deliver(e, screen);
        }
    }
    fn deliver(&mut self, e: Event, screen: Display) {
        let [x, y] = e.point;
        // A release between two poses of the same stationary kick is still
        // urgent. Consume it without restarting the 25 Hz clock. A real clip
        // change (e.g. a drag ending between samples) repaints in tick().
        let release =
            e.kind == 2 && self.held && self.last == e.point && self.clip == Some(Clip::Kick);
        if self
            .editing
            .is_some_and(|p| e.kind != 0 || p[0].abs_diff(x).max(p[1].abs_diff(y)) >= 5)
        {
            self.leave_editor(e.time);
        }
        let order = matches!(e.kind, 1 | 3 | 10);
        if self.editing.is_none() && (!self.options.commands || order || self.held) {
            self.change_display(screen, e.time);
        }
        self.hot_display = screen;
        self.last = e.point;
        if e.kind == 1 {
            self.held = true;
        }
        if e.kind == 2 {
            self.held = false;
        }
        let [x, y] = self.logical(e.point);
        let changed = self.motion.input(e.kind, x, y, e.time);
        if e.kind == 1 && self.options.writing && self.text_cursor {
            self.motion.text_press();
        }
        if release {
            self.next_input = e.time;
        } else if order || (e.kind != 0 && changed) || self.clip == Some(Clip::Sleep) {
            self.redraw(e.time);
        }
    }
    pub fn deadline(&self) -> Option<f64> {
        let mut position = self.travel;
        if let Some(t) = self.latest {
            position = position.min(self.next_input.max(t));
        }
        // While moving, attach a pose to the next display submission. Urgent
        // button edges bypass this merge even if a refresh just completed.
        let due = if !self.force && position - self.animation <= self.display.period() + 1e-6 {
            position
        } else {
            self.animation.min(position)
        };
        due.is_finite().then_some(due)
    }
    pub fn tick(&mut self, now: f64) -> Tick {
        self.flush();
        let options = self.options;
        let mut output = self.motion.sample(
            now,
            f64::from(options.height),
            self.bounds(self.display.bounds),
        );
        let sample = self.motion.sample;
        output.frame = sample.native_frame();
        let latest = self.latest.take();
        if latest.is_some() {
            self.next_input = now + self.hot_display.period();
        }
        let repaint =
            self.force || self.animation <= now + 1.0e-6 || self.clip != Some(sample.clip);
        if output.next < 0. {
            self.animation = f64::INFINITY;
        } else {
            let when = now + output.next.max(0.0001);
            // Keep the 25 Hz phase across a non-divisible monitor cadence
            // (e.g. 60 or 144 Hz). A missed frame never causes a catch-up burst.
            self.animation = if !repaint {
                self.animation.min(when)
            } else if !self.force
                && self.clip == Some(sample.clip)
                && self.animation <= now
                && output.next <= 0.040001
                && now - self.animation < output.next
            {
                self.animation + output.next
            } else {
                when
            };
        }
        self.clip = Some(sample.clip);
        self.force = false;
        self.travel = if output.advance != 0 && output.next >= 0. {
            now + self.display.period()
        } else {
            f64::INFINITY
        };
        Tick {
            output,
            sample,
            time: now,
            repaint,
            latest,
            options,
            scale: self.display.scale(),
            hot_scale: self.hot_display.scale(),
            offset: self.offset,
        }
    }
}
