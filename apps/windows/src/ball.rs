//! A tiny depth-tested counterpart to the lacquer shader. It renders a
//! premultiplied surface only when its orientation, contour or occlusion changes.
use crate::{image::Image, mesh::Mesh};
use sovushka::Output;

const SN: f32 = 0.57735026;
const CS: f32 = 0.8164966;

#[inline]
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn normalize([x, y, z]: [f32; 3]) -> [f32; 3] {
    let d = (x * x + y * y + z * z).max(0.000001).sqrt().recip();
    [x * d, y * d, z * d]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn turn(n: [f32; 3], q: [f32; 4]) -> [f32; 3] {
    let axis = [-q[0], -q[1], -q[2]];
    let a = cross(axis, n);
    let b = cross(axis, std::array::from_fn(|i| a[i] + q[3] * n[i]));
    std::array::from_fn(|i| n[i] + 2. * b[i])
}
fn plane(x: f32, y: f32, [a, b, waist, inflation]: [f32; 4]) -> [f32; 2] {
    let inv = ((1. + inflation) * (1. - a * a - b * b).max(0.52)).recip();
    let mut u = ((1. - a) * x - b * y) * inv;
    let mut v = ((1. + a) * y - b * x) * inv;
    if waist > 0.0001 {
        let tilt = smooth(-0.15, 0.15, a);
        let neck = |x: f32| 0.23 - 0.98 * (-6. * x * x).exp();
        let k = neck(u);
        u /= 1. + waist * (1. - tilt) * neck(v);
        v /= 1. + waist * tilt * k;
    } else if waist < -0.0001 {
        v -= waist * ((u * u + 0.0016).sqrt().sqrt() - 0.552);
    }
    [u, -v]
}
fn color(n: [f32; 3], p: &Output, px: f32) -> [f32; 3] {
    let [x, y, z] = n;
    let [u, v, w] = turn([x, CS * y + SN * z, -SN * y + CS * z], p.spin);
    let lit = ((-0.526 * x + 0.683 * y + 0.508 * z) * 0.66 + 0.45).clamp(0., 1.);
    let lower = (-y * 0.94 - 0.18).max(0.).powi(2);
    let stripe = (u * 0.4536 + v * 0.8529 - w * 0.2583).abs();
    let line = 1. - smooth(0.051 - px * 0.51, 0.051 + px * 0.51, stripe);
    let mark = (u * 0.88 + v * 0.475).abs().sqrt() + (v * 0.88 - u * 0.475).abs().sqrt();
    let badge = 1. - smooth(0.593 - px, 0.593 + px, mark);
    let gold = (0.81 * line).max(badge);
    let rim = (1. - z) * (1. - z) * 0.77;
    let shine = |a: f32, b: f32, c: f32, k| (x * a + y * b + z * c).clamp(0., 1.).powi(k);
    let bounce = shine(0.386, -0.833, 0.396, 15);
    let gleam =
        (1.44 * shine(-0.381, 0.492, 0.783, 31) + 0.66 * shine(-0.130, 0.628, 0.767, 210)).min(1.);
    std::array::from_fn(|i| {
        let red = [0.49, 0.014, 0.079][i]
            + lit * [0.51, 0.137, 0.033][i]
            + lower * [0.38, 0.125, 0.048][i];
        let yellow = [0.84, 0.26, 0.058][i] + lit * [0.16, 0.587, 0.363][i];
        let paint = red + (yellow - red) * gold;
        let edge =
            paint + rim * ([0.39, 0.032, 0.072][i] - paint) + bounce * [0.26, 0.187, 0.095][i];
        edge + gleam * ([1., 0.986, 0.931][i] - edge)
    })
}

#[derive(Default)]
pub struct Cache {
    base: Image,
    depth: Vec<f32>,
    // The true pointer may move every refresh, with a different pose rate.
    key: Option<(f32, [f32; 4], [f32; 4], f32)>,
    offset: [f32; 2],
    masked: bool,
}
impl Cache {
    pub fn update(
        &mut self,
        image: &mut Image,
        tick: &crate::Tick,
        offset: [f32; 2],
        mesh: Option<&Mesh>,
        repaint: bool,
    ) -> bool {
        let p = &tick.output;
        let r = p.radius * tick.hot_scale as f32;
        let size = tick.options.height as f32 * tick.scale as f32;
        let edge = 2 * (2.7 * r).ceil() as usize;
        let key = (r, p.form, p.spin, p.squash);
        let change = image.edge != edge
            || self.key.is_none()
            || self
                .key
                .is_some_and(|last| last.0 != r || (repaint && last != key));
        if change {
            self.base.begin(edge);
            self.depth.resize(edge * edge, 0.);
            draw(&mut self.base, &mut self.depth, p, r);
            self.key = Some(key);
        }
        let moved = self.offset != offset;
        self.offset = offset;
        if !change && !repaint && !moved {
            return false;
        }
        if image.edge != edge {
            image.begin(edge);
        }
        if let Some(model) = mesh {
            let origin = (offset[1] * CS - 0.5 * size) / SN;
            let half = edge as f32 * 0.5;
            let mut changed = false;
            self.masked = false;
            for (i, dst) in image.pixels.iter_mut().enumerate() {
                let mut color = self.base.pixels[i];
                if color != 0 {
                    let x = offset[0] + (i % edge) as f32 + 0.5 - half;
                    let y = offset[1] + (i / edge) as f32 + 0.5 - half;
                    if model.z(x, y) * size > origin + self.depth[i] {
                        color = 0;
                        self.masked = true;
                    }
                }
                changed |= *dst != color;
                *dst = color;
            }
            return changed;
        }
        if !change && !self.masked {
            return false;
        }
        self.masked = false;
        image.pixels.copy_from_slice(&self.base.pixels);
        true
    }
}

pub(crate) fn draw(image: &mut Image, depth: &mut [f32], p: &Output, r: f32) {
    let centre = image.edge as f32 * 0.5;
    let [a, b, waist, d] = p.form;
    let h = (1. + d) * ((1. - a) * (1. - a) + b * b).sqrt() + (-waist).max(0.) * 0.27;
    let w = (1. + d) * ((1. + a) * (1. + a) + b * b).sqrt();
    let k = p.squash * 0.52;
    let px = r.recip();
    let aa = 0.57 * px;
    for y in 0..image.edge {
        let sy = y as f32 + 0.5 - centre;
        let v = sy * px;
        for x in 0..image.edge {
            let sx = x as f32 + 0.5 - centre;
            let u = sx * px;
            let gx = u / w;
            let gy = (v - CS * h) / SN;
            let dx = gx - 0.30;
            let dy = gy - 0.115;
            let chord = dx * 0.30 + dy * 0.115;
            let cast = dx * dx + dy * dy - chord * chord / 1.103225;
            let shadow = 0.28 * (1. - smooth(0.55, 1.52, cast))
                + 0.49 * (-2.1 * (gx * gx + gy * gy)).exp()
                + 0.13 * (-0.74 * (dx * dx + dy * dy)).exp();
            let ray = [u / (1. + k), (v - CS * k) / (1. - k)];
            let [fx, fy] = plane(ray[0], ray[1], p.form);
            let d2 = fx * fx + fy * fy;
            let radial = d2.sqrt();
            let z = (1. - d2).max(0.).sqrt();
            if radial > 1.04 + aa && shadow < 0.002 {
                continue;
            }
            depth[y * image.edge + x] = if d2 > 1.11 {
                sy * CS / SN
            } else {
                h * r / SN - r * k * SN + r * z
            };
            let trim = (1. - smooth(1.04 - aa, 1.04 + aa, radial)) * 0.84;
            let cover = 1. - smooth(1. - aa, 1. + aa, radial);
            let rgb = if cover > 0. {
                let n = if a.abs() + b.abs() + waist.abs() + d.abs() > 0.001 {
                    let [rx, ry] = ray;
                    let grad = |u: f32, v: f32| {
                        let l = plane(rx - u, ry - v, p.form);
                        let r = plane(rx + u, ry + v, p.form);
                        fx * (r[0] - l[0]) + fy * (r[1] - l[1])
                    };
                    [grad(0.005, 0.), -grad(0., 0.005), z * 0.01]
                } else {
                    [fx, fy, z]
                };
                color(normalize(n), p, px)
            } else {
                [0.; 3]
            };
            let alpha = 1. - (1. - shadow) * (1. - trim) * (1. - cover);
            let c = |i: usize| {
                let base = [0.113, 0.071, 0.149][i] * shadow;
                let paint = base + ([1., 0.964, 0.89][i] - base) * trim;
                ((paint + (rgb[i] - paint) * cover).clamp(0., alpha) * 255. + 0.5) as u32
            };
            image.pixels[y * image.edge + x] =
                (((alpha * 255. + 0.5) as u32) << 24) | (c(0) << 16) | (c(1) << 8) | c(2);
        }
    }
}
