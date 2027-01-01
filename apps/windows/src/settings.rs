//! Pure geometry for the modeless Windows settings panel. The artboard,
//! figure's foot and ball contact point match the AppKit OwlScene.
use crate::{
    image::{over, Sheet},
    Options,
};

pub const PANEL: [i32; 2] = [690, 580];
pub const SIDEBAR: i32 = 264;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Dimension {
    Height,
    Diameter,
}

impl Dimension {
    pub fn limits(self) -> [u16; 2] {
        match self {
            Self::Height => [32, 320],
            Self::Diameter => [8, 64],
        }
    }

    pub fn get(self, options: Options) -> u16 {
        match self {
            Self::Height => options.height,
            Self::Diameter => options.diameter,
        }
    }

    pub fn set(self, options: &mut Options, value: i32) {
        let [lo, hi] = self.limits();
        let value = value.clamp(i32::from(lo), i32::from(hi)) as u16;
        match self {
            Self::Height => options.height = value,
            Self::Diameter => options.diameter = value,
        }
    }

    pub fn from_track(self, x: i32, width: i32, inset: i32) -> i32 {
        let [lo, hi] = self.limits().map(i32::from);
        let span = (width - 2 * inset).max(1);
        let pos = (x - inset).clamp(0, span);
        lo + ((hi - lo) * pos + span / 2) / span
    }

    pub fn center(self, opts: Options, width: i32, inset: i32) -> i32 {
        let [lo, hi] = self.limits().map(i32::from);
        let span = (width - 2 * inset).max(1);
        inset + ((i32::from(self.get(opts)) - lo) * span + (hi - lo) / 2) / (hi - lo)
    }
}

/// Keep the whole panel on short displays. Only the settings artwork and
/// controls shrink. Desktop dimensions remain in native logical pixels.
pub fn fit_dpi(dpi: u32, available: [i32; 2]) -> u32 {
    let fit = PANEL
        .into_iter()
        .zip(available)
        .map(|(length, room)| (room.max(0) as u32 * 96) / length as u32)
        .min()
        .unwrap_or(dpi);
    dpi.min(fit).clamp(48, 480)
}

static SNOW: Sheet = Sheet {
    data: include_bytes!(concat!(env!("OUT_DIR"), "/airmail.bgra")),
    columns: 1,
    width: 792,
    height: 1740,
};
static OWL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/perch.bgra"));
static BALL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ball.bgra"));

#[derive(Default)]
pub struct Scene {
    snow: Vec<u32>,
    width: usize,
    height: usize,
}

impl Scene {
    fn background(&mut self, w: usize, h: usize) {
        if (w, h) == (self.width, self.height) {
            return;
        }
        self.snow.resize(w * h, 0);
        self.width = w;
        self.height = h;
        let dx = SNOW.width as f32 / w as f32;
        let dy = SNOW.height as f32 / h as f32;
        for (y, row) in self.snow.chunks_exact_mut(w).enumerate() {
            for (x, pixel) in row.iter_mut().enumerate() {
                let u = (x as f32 + 0.5) * dx;
                let v = (y as f32 + 0.5) * dy;
                *pixel = if dx > 1.4 {
                    use crate::image::mix;
                    let a = dx * 0.25;
                    let b = dy * 0.25;
                    let line = |t| mix(SNOW.sample(u - a, t, 0), SNOW.sample(u + a, t, 0), 128);
                    mix(line(v - b), line(v + b), 128)
                } else {
                    SNOW.sample(u, v, 0)
                };
            }
        }
    }

    pub fn snowfield(&mut self, dst: &mut [u32], width: usize) {
        let h = dst.len() / width;
        self.background(width, h);
        dst.copy_from_slice(&self.snow);
    }

    /// Returns the displayed scale in percent, accounting for both available
    /// scene space and the actual monitor DPI. Caption text is native GDI.
    pub fn draw(&mut self, dst: &mut [u32], width: usize, dpi: u32, options: Options) -> u32 {
        self.snowfield(dst, width);
        Self::draw_pointer(dst, width, dpi, options)
    }
    /// Draw on a caller-provided background, including system theme colors.
    pub fn draw_pointer(dst: &mut [u32], width: usize, dpi: u32, options: Options) -> u32 {
        let opts = options.normalized();
        let zoom = width as f32 / SIDEBAR as f32;
        let native = dpi as f32 / 96. / zoom;
        let height = f32::from(opts.height);
        let diameter = f32::from(opts.diameter);
        let room = height * 0.69 + if opts.ball { diameter } else { 0. };
        let ratio = native.min(224. / height).min(212. / room);
        let p = height * ratio;
        let d = diameter * ratio;
        let foot = 284. + 0.44 * p;
        let x = 132. - if opts.ball { 0.135 * p + d * 0.16 } else { 0. };
        sprite(dst, width, OWL, 768, [x, foot - 0.439 * p, 1.5 * p], zoom);
        if opts.ball {
            let bx = x + 0.293 * p + d * 0.54 + 4.;
            let by = foot - d * 0.37 + 0.014 * p;
            sprite(dst, width, BALL, 216, [bx, by, 2.7 * d], zoom);
        }
        (100. * ratio / native).round() as u32
    }
}

fn sprite(
    dst: &mut [u32],
    width: usize,
    mut data: &'static [u8],
    mut edge: usize,
    rect: [f32; 3],
    zoom: f32,
) {
    let [cx, cy, span] = rect.map(|v| v * zoom);
    while edge >= 96 && edge as f32 >= 2. * span {
        data = &data[edge * edge * 4..];
        edge /= 2;
    }
    let img = Sheet {
        data,
        columns: 1,
        width: edge,
        height: edge,
    };
    let (left, top) = (cx - 0.5 * span, cy - 0.5 * span);
    let scale = edge as f32 / span;
    let end = width.min((left + span).ceil() as usize);
    let bottom = (dst.len() / width).min((top + span).ceil() as usize);
    for y in top as usize..bottom {
        let v = (y as f32 + 0.5 - top) * scale;
        for x in left as usize..end {
            let u = (x as f32 + 0.5 - left) * scale;
            let p = &mut dst[y * width + x];
            *p = over(img.sample(u, v, 0), *p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_clicks_are_round_trip_at_each_setting() {
        for kind in [Dimension::Height, Dimension::Diameter] {
            let [lo, hi] = kind.limits().map(i32::from);
            for (width, inset) in [(364, 11), (455, 14), (546, 17), (728, 22)] {
                for n in lo..=hi {
                    let mut o = Options::default();
                    kind.set(&mut o, n);
                    let x = kind.center(o, width, inset);
                    assert_eq!(kind.from_track(x, width, inset), n);
                }
                assert_eq!(kind.from_track(-700, width, inset), lo);
                assert_eq!(kind.from_track(width + 700, width, inset), hi);
            }
        }
    }

    #[test]
    fn compact_layout_does_not_change_physical_character_size() {
        assert_eq!(fit_dpi(192, [1800, 1300]), 192);
        assert!(fit_dpi(144, [1100, 726]) <= 120);
        let mut scene = Scene::default();
        let mut pixels = vec![0; 264 * 580];
        let normal = Options {
            height: 92,
            diameter: 24,
            ball: true,
            ..Options::default()
        };
        assert_eq!(scene.draw(&mut pixels, 264, 144, normal), 100);
        let standards = pixels.clone();
        let regular = Options {
            height: 138,
            diameter: 36,
            ..normal
        };
        assert_eq!(scene.draw(&mut pixels, 264, 96, regular), 100);
        assert_eq!(standards, pixels);
        assert_eq!(
            scene.draw(
                &mut pixels,
                264,
                96,
                Options {
                    height: 320,
                    diameter: 64,
                    ..normal
                }
            ),
            70
        );
    }

    #[test]
    fn preview_switch_and_both_limits_repaint_without_ghosts() {
        let mut scene = Scene::default();
        let mut pixels = vec![0; 330 * 725];
        let min = Options {
            height: 32,
            diameter: 8,
            ball: false,
            ..Default::default()
        };
        scene.draw(&mut pixels, 330, 120, min);
        let first = pixels.clone();
        scene.draw(&mut pixels, 330, 120, Options { ball: true, ..min });
        assert_ne!(pixels, first);
        assert_eq!(pixels[..330 * 235], first[..330 * 235]);
        scene.draw(&mut pixels, 330, 120, min);
        assert_eq!(pixels, first);
    }
}
