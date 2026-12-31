use crate::{
    ball,
    image::{over, scale, Sheet},
    mesh::Mesh,
    Image, Tick,
};
use sovushka::{Output, Rig, SPARKS, SPARK_STRIDE};

static BAKED: Sheet = Sheet {
    data: include_bytes!(concat!(env!("OUT_DIR"), "/96.bgra")),
    columns: 12,
    width: 118,
    height: 124,
};
static ACTING: Sheet = Sheet {
    data: include_bytes!(concat!(env!("OUT_DIR"), "/acting.bgra")),
    columns: 12,
    width: 144,
    height: 144,
};
static ECHO: Sheet = Sheet {
    data: include_bytes!(concat!(env!("OUT_DIR"), "/echo.bgra")),
    columns: 4,
    width: 160,
    height: 160,
};
static FX: Sheet = Sheet {
    data: include_bytes!(concat!(env!("OUT_DIR"), "/effects.bgra")),
    columns: 8,
    width: 96,
    height: 96,
};
pub const LAYERS: usize = 4;
const FOG: usize = 0;
const OWL: usize = 1;
const TOUCH: usize = 2;
const BALL: usize = 3;

#[derive(Default)]
pub struct Layer {
    pub image: Image,
    pub at: [i32; 2],
    pub opacity: u8,
    pub revision: u64,
}
impl Layer {
    fn begin(&mut self, edge: usize) {
        self.image.begin(edge);
        self.revision += 1;
    }
    fn place(&mut self, center: [i32; 2], alpha: f32) {
        self.at = center.map(|c| c - self.image.edge as i32 / 2);
        self.opacity = (alpha.clamp(0., 1.) * 255.).round() as u8;
    }
}
pub struct Frame<'a> {
    pub layers: &'a [Layer; LAYERS],
    pub paints: u32,
}
impl Frame<'_> {
    pub fn composite(&self, dst: &mut [u32], width: usize, origin: [i32; 2]) {
        for layer in self.layers.iter().filter(|l| l.opacity != 0) {
            let at = [layer.at[0] - origin[0], layer.at[1] - origin[1]];
            layer.image.composite(dst, width, at, layer.opacity);
        }
    }
}

fn slots(p: &Output) -> impl Iterator<Item = &'static [u8; 12]> {
    let i = p.effect as usize * SPARK_STRIDE;
    SPARKS[i..i + SPARK_STRIDE]
        .as_chunks::<12>()
        .0
        .iter()
        .filter(|glyph| glyph[1] != 0)
}

fn decorate(dst: &mut Image, p: &Output, px: f32, on_target: bool) {
    let unit = px * 0.001;
    let centre = dst.edge as f32 * 0.5;
    for glyph in slots(p) {
        if (glyph[0] & 32 != 0) != on_target {
            continue;
        }
        let s = |i: usize| i16::from_le_bytes([glyph[i], glyph[i + 1]]) as f32;
        let mut x = s(2) * unit;
        let mut y = s(4) * unit;
        let mut w = s(6) * unit;
        let h = s(8) * unit;
        let mut angle = s(10) * 0.001;
        if !on_target && p.trail != 0. {
            let right = p.trail.cos();
            let down = p.trail.sin() * 0.57735026;
            y += x * down;
            x *= right;
            if glyph[0] == 21 {
                w *= right.hypot(down);
                angle += down.atan2(right);
            }
        }
        dst.sprite(
            &FX,
            (glyph[0] & 31) as usize,
            [centre + x, centre + y, w, h],
            angle,
            u32::from(glyph[1]),
        );
    }
}

fn ring(surface: &mut Image, r: f32, y_offset: f32, alpha: f32, color: u32) {
    if r < 0.5 || alpha <= 0. {
        return;
    }
    let c = surface.edge as f32 * 0.5;
    let h = r * 0.57735026;
    let cy = c + y_offset;
    let pen = (0.07 * r).clamp(0.7, 2.4);
    for y in (cy - h - pen - 2.) as usize..surface.edge.min((cy + h + pen + 2.) as usize) {
        let v = (y as f32 + 0.5 - cy) * 1.7320508;
        for x in (c - r - pen - 2.) as usize..surface.edge.min((c + r + pen + 2.) as usize) {
            let u = x as f32 + 0.5 - c;
            let d = ((u * u + v * v).sqrt() - r).abs();
            let a = (pen + 0.7 - d).clamp(0., 1.) * alpha;
            let i = y * surface.edge + x;
            surface.pixels[i] = over(scale(color, (a * 255.) as u32), surface.pixels[i]);
        }
    }
}

#[derive(Default)]
pub struct Stage {
    layers: [Layer; LAYERS],
    rig: Rig,
    mesh: Option<Mesh>,
    prior: Option<Output>,
    echo_index: Option<usize>,
    marble: ball::Cache,
    dirty: bool,
    evening: bool,
}
impl Stage {
    pub fn new(baked: bool) -> Self {
        Self {
            mesh: (!baked).then(Mesh::default),
            dirty: true,
            ..Self::default()
        }
    }
    pub fn invalidate(&mut self) {
        self.prior = None;
        self.rig = Rig::default();
        self.echo_index = None;
        self.dirty = true;
    }
    /// Based on the system palette, without sampling other windows.
    pub fn lighting(&mut self, evening: bool) {
        self.dirty |= self.evening != evening;
        self.evening = evening;
    }
    pub fn draw(&mut self, tick: &Tick) -> Frame<'_> {
        let options = tick.options;
        let p = &tick.output;
        let px = options.height as f32 * tick.scale as f32;
        let scale = tick.hot_scale as f32;
        let centre = tick.center();
        let goal = tick.goal();
        let hot = tick.hot();
        let radius = p.radius * scale;
        let old = self.prior;
        let effects = options.effects && (p.hidden & 2 == 0 || p.echo > 0.);
        let edges = |r: f32| 2 * (r.ceil().max(1.) as usize);
        let edge = edges(px * 0.80);
        let mut paints = 0;
        for surf in &mut self.layers {
            surf.opacity = 0;
        }
        if options.baked == self.mesh.is_some() {
            self.mesh = (!options.baked).then(Mesh::default);
            self.invalidate();
        }
        if p.echo > 0.001 && effects {
            let i =
                ((p.echo_yaw / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8) as usize;
            let fog = &mut self.layers[FOG];
            let side = edges(0.75 * px);
            if self.echo_index != Some(i) || fog.image.edge != side {
                fog.begin(side);
                let w = side as f32;
                fog.image
                    .sprite(&ECHO, i, [w * 0.5, w * 0.5, w, w], 0., 255);
                self.echo_index = Some(i);
                paints += 1;
            }
            fog.place(
                tick.physical(p.echo_x as f64, p.echo_y as f64),
                0.56 * p.echo,
            );
        }
        let body = &mut self.layers[OWL];
        let show = p.hidden & 1 == 0;
        let paint = self.dirty
            || body.image.edge != edge
            || old.is_none()
            || old.is_some_and(|last| last.hidden & 1 != 0 && show)
            || tick.repaint
                && (!options.baked
                    || old.is_some_and(|last| {
                        last.frame != p.frame
                            || (options.effects
                                && last.effect != p.effect
                                && (slots(&last).any(|s| s[0] & 32 == 0)
                                    || slots(p).any(|s| s[0] & 32 == 0)))
                    }));
        if paint && show {
            body.begin(edge);
            if let Some(model) = &mut self.mesh {
                let pose = self.rig.pose(tick.sample, tick.time);
                model.draw(&mut body.image, &pose, px, self.evening);
            } else if p.frame >= 180 {
                let c = edge as f32 * 0.5;
                body.image.sprite(
                    &ACTING,
                    (p.frame - 180) as usize,
                    [c, c, px * 1.5, px * 1.5],
                    0.,
                    255,
                );
            } else {
                let c = edge as f32 * 0.5;
                body.image.sprite(
                    &BAKED,
                    p.frame as usize,
                    [c, c, px * 118. / 96., px * 124. / 96.],
                    0.,
                    255,
                );
            }
            if effects {
                decorate(&mut body.image, p, px, false);
            }
            paints += 1;
        }
        if show {
            body.place(centre, p.opacity);
        }
        if effects
            && p.hidden & 2 == 0
            && (p.pulse > 0. || (options.ball && p.guide > 0.) || slots(p).any(|s| s[0] & 32 != 0))
        {
            let touch = &mut self.layers[TOUCH];
            let r = p.radius * tick.scale as f32;
            let side = edges((px * 0.52).max(23. * tick.scale as f32).max(2.4 * r));
            if tick.repaint || self.dirty || touch.image.edge != side {
                touch.begin(side);
                if options.ball && p.guide > 0. {
                    ring(
                        &mut touch.image,
                        1.81 * r,
                        r * 0.8165,
                        p.guide * 0.63,
                        0xfffff8e3,
                    );
                    ring(
                        &mut touch.image,
                        1.76 * r,
                        r * 0.8165,
                        p.guide * 0.72,
                        0xffe0412f,
                    );
                }
                let spread =
                    (px * 0.295).max(16.5 * tick.scale as f32) * (1. - 0.78 * p.pulse * p.pulse);
                ring(&mut touch.image, spread, r * 0.8165, p.pulse, 0xffffd4a0);
                decorate(&mut touch.image, p, px, true);
                paints += 1;
            }
            touch.place(goal, 1.);
        }
        if options.ball && p.hidden & 4 == 0 {
            let offset = [p.ball_x * scale, p.ball_y * scale];
            let at = [
                hot[0] + offset[0].round() as i32,
                hot[1] + offset[1].round() as i32,
            ];
            let delta = [(at[0] - centre[0]) as f32, (at[1] - centre[1]) as f32];
            let intersect = show
                && p.opacity > 0.2
                && self.mesh.is_some()
                && delta[0].abs().max(delta[1].abs()) < 0.60 * px + 2. * radius;
            let orb = &mut self.layers[BALL];
            let depth = if intersect { self.mesh.as_ref() } else { None };
            if self.marble.update(
                &mut orb.image,
                tick,
                delta,
                depth,
                tick.repaint || self.dirty,
            ) {
                orb.revision += 1;
                paints += 1;
            }
            orb.place(at, 1.);
        }
        if tick.repaint || paint {
            self.prior = Some(*p);
        }
        self.dirty = false;
        Frame {
            layers: &self.layers,
            paints,
        }
    }
}
