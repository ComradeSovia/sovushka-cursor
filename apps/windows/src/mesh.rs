//! CPU backend for small layered windows. Skin the same indexed Tripo mesh
//! and 36-joint pose as the Mac renderer. Orthographic interpolation is
//! affine, so depth and attributes need no perspective correction.
use crate::image::{over, Image};
use sovushka::Pose;

const MODEL: &[u8] = include_bytes!("../../../art/runtime/assets/owl.bin");
const TEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/texture.rgb"));
const VERTICES: usize = 38_990;
const SHADOW: usize = 64;
const EMPTY: f32 = -10.;

#[derive(Clone, Copy, Default)]
struct Vertex {
    at: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    hair: f32,
    joint: u8,
    blend: u16,
    dye: [u8; 4],
}

impl Vertex {
    fn decode(b: &[u8; 32], blend: u16) -> Self {
        let f = |i| f32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        let uv = |i| u16::from_le_bytes(b[i..i + 2].try_into().unwrap()) as f32 * (1. / 65535.);
        let n = |q: u8| q as i8 as f32 * (1. / 127.);
        Self {
            at: [f(0), f(4), f(8)],
            normal: [n(b[12]), n(b[13]), n(b[14])],
            uv: [uv(16), uv(18)],
            joint: b[20],
            blend,
            hair: ((f(0).abs() - 0.108) * 19.).clamp(0., 1.)
                * ((0.221 - f(4)) * 6.8).clamp(0., 1.)
                * ((f(4) - 0.018) * 23.).clamp(0., 1.),
            dye: b[28..32].try_into().unwrap(),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Screen {
    x: f32,
    y: f32,
    z: f32,
    light: f32,
    rim: f32,
    blush: f32,
}
pub struct Mesh {
    groups: Vec<[u8; 8]>,
    matrices: Vec<[f32; 12]>,
    rest: Vec<Vertex>,
    projected: Vec<Screen>,
    faces: Vec<[u16; 3]>,
    depth: Vec<f32>,
    color: Vec<u32>,
    mask: Vec<f32>,
    blur: Vec<f32>,
    width: usize,
    scale: usize,
}

impl Default for Mesh {
    fn default() -> Self {
        let (vertices, indices) = MODEL.split_at(VERTICES * 32);
        let mut faces: Vec<_> = indices
            .as_chunks::<6>()
            .0
            .iter()
            .map(|p| {
                [
                    u16::from_le_bytes([p[0], p[1]]),
                    u16::from_le_bytes([p[2], p[3]]),
                    u16::from_le_bytes([p[4], p[5]]),
                ]
            })
            .collect();
        // Vertices with identical joint IDs and quantized weights share one
        // blended transform per pose. The index is built only at load time.
        let mut groups = Vec::new();
        let mut ids = std::collections::HashMap::new();
        let decode = |v: &[u8; 32]| {
            let mut tuple: [u8; 8] = v[20..28].try_into().unwrap();
            // Face pieces follow the head. The mutually exclusive envelope
            // and pillow use the spare prop transform. Retain the source ID
            // on each vertex for visibility and local deformations.
            tuple[0] = match tuple[0] {
                36.. => 35,
                30.. => 4,
                id => id,
            };
            let index = *ids.entry(tuple).or_insert_with(|| {
                groups.push(tuple);
                u16::try_from(groups.len() - 1).expect("too many skin groups")
            });
            Vertex::decode(v, index)
        };
        let extras = sovushka::LETTER.as_chunks::<32>().0;
        for i in (VERTICES..VERTICES + extras.len()).step_by(3) {
            faces.push([i as u16, i as u16 + 1, i as u16 + 2]);
        }
        Self {
            rest: vertices
                .as_chunks::<32>()
                .0
                .iter()
                .chain(extras)
                .map(decode)
                .collect(),
            matrices: vec![[0.; 12]; groups.len()],
            groups,
            projected: vec![Screen::default(); VERTICES + extras.len()],
            faces,
            depth: Vec::new(),
            color: Vec::new(),
            mask: vec![0.; SHADOW * SHADOW],
            blur: vec![0.; SHADOW * SHADOW],
            width: 0,
            scale: 1,
        }
    }
}

#[inline]
fn map(uv: [f32; 2], level: u32) -> [f32; 3] {
    let edge = 1024usize >> level;
    let offset = 4 * (1024 * 1024 - edge * edge);
    let [u, v] = uv.map(|v| (v * edge as f32 - 0.5).clamp(0., edge as f32 - 1.001));
    // Coordinates are already clamped to this mip level. The same
    // integer part addresses the sample and gives its blend weight.
    let x = u as i32;
    let y = v as i32;
    let i = offset + (x as usize + y as usize * edge) * 3;
    let tx = u - x as f32;
    let ty = v - y as f32;
    let channel = |k: usize| {
        let a = i + k;
        let b = a + 3 * edge;
        let r0 = TEX[a] as f32 * (1. - tx) + TEX[a + 3] as f32 * tx;
        let r1 = TEX[b] as f32 * (1. - tx) + TEX[b + 3] as f32 * tx;
        r0 + (r1 - r0) * ty
    };
    [channel(0), channel(1), channel(2)]
}

impl Mesh {
    pub fn z(&self, x: f32, y: f32) -> f32 {
        let px = ((x + self.width as f32 * 0.5) * self.scale as f32).floor() as i32;
        let py = ((y + self.width as f32 * 0.5) * self.scale as f32).floor() as i32;
        let w = (self.width * self.scale) as i32;
        if px < 0 || py < 0 || px >= w || py >= w {
            EMPTY
        } else {
            self.depth[(py * w + px) as usize]
        }
    }
    fn skin(&mut self, pose: &Pose, pixels: f32) {
        let [c, s, a, b] = pose.view;
        let lids = pose.motion[1] as i32;
        let centre = (self.width * self.scale) as f32 * 0.5 - 0.5;
        let span = pixels * self.scale as f32;
        self.mask.fill(0.);
        for (group, matrix) in self.groups.iter().zip(&mut self.matrices) {
            let (ids, weights) = group.split_at(4);
            let start = 4 + ids[0] as usize * 12;
            let mut rows: [f32; 12] = pose.motion[start..start + 12].try_into().unwrap();
            if weights[1] != 0 {
                let w = weights[0] as f32 * (1. / 255.);
                for r in &mut rows {
                    *r *= w;
                }
                for (id, weight) in ids[1..].iter().zip(&weights[1..]) {
                    if *weight == 0 {
                        break;
                    }
                    let j = 4 + *id as usize * 12;
                    let w = *weight as f32 * (1. / 255.);
                    for (dst, m) in rows.iter_mut().zip(&pose.motion[j..j + 12]) {
                        *dst += *m * w;
                    }
                }
            }
            *matrix = rows;
        }
        for (v, dst) in self.rest.iter().zip(&mut self.projected) {
            let [mut rx, mut ry, mut rz] = v.at;
            let [nx, ny, nz] = v.normal;
            let joint = v.joint;
            let letter = joint >= 36;
            if letter {
                if lids & (if joint == 36 { 256 } else { 512 }) == 0 {
                    dst.z = EMPTY;
                    continue;
                }
            } else if joint >= 30 {
                let lid = joint - 30;
                if lids & (1 << lid) == 0 {
                    dst.z = EMPTY;
                    continue;
                }
                rz += if matches!(lid, 2 | 4) { 0.068 } else { 0.038 };
                if lid == 2 && lids & 64 != 0 && v.dye[0] < 160 {
                    let d = (rx - 0.0069) / 0.0138;
                    ry += 0.0068 * (1. - d * d);
                    rz += 0.0031 * (1. - d * d);
                }
            } else if joint == 4 {
                let hair = v.hair;
                rx += hair * pose.motion[3];
                rz -= hair * pose.motion[3].abs() * 0.47;
            }
            let blush = if lids & 128 != 0 && !letter && rz > 0.081 {
                let x = ((rx - 0.005).abs() - 0.082) / 0.043;
                let y = (ry - 0.129) / 0.025;
                (1. - x * x - y * y).max(0.)
            } else {
                0.
            };
            let rows = &self.matrices[v.blend as usize];
            let point = |i| rows[i] * rx + rows[i + 1] * ry + rows[i + 2] * rz + rows[i + 3];
            let normal = |i| rows[i] * nx + rows[i + 1] * ny + rows[i + 2] * nz;
            let (x, y, z) = (point(0), point(4), point(8) - 0.064);
            let (x, z) = (x * c + z * s, z * c - x * s);
            let (vx, vy, vz) = (normal(0), normal(4), normal(8));
            let (vx, vz) = (vx * c + vz * s, vz * c - vx * s);
            let (vy, vz) = (vy * a - vz * b, vz * a + vy * b);
            let inv = (vx * vx + vy * vy + vz * vz).max(0.001).sqrt().recip();
            let rim = 1. - (vz * inv).abs();
            *dst = Screen {
                x: centre + x * span,
                y: centre - (y * a - z * b) * span,
                z: y * b + z * a,
                light: 0.909 + 0.168 * (-0.39 * vx + 0.66 * vy + 0.64 * vz) * inv,
                rim: rim * rim,
                blush,
            };
            // Flatten the actual moving silhouette on the floor, then filter
            // this small density mask. Contact darkens under the boots only.
            let h = (y + 0.5).max(0.);
            let u = ((x + 0.30 * h) / 1.6 + 0.5) * SHADOW as f32;
            let v = ((0.5 * a + (z + 0.115 * h) * b) / 1.6 + 0.5) * SHADOW as f32;
            if u >= 1. && v >= 1. && u < 63. && v < 63. {
                let i = v as usize * SHADOW + u as usize;
                let val = 0.15 + 0.49 / (1. + 12. * h + 100. * h * h);
                self.mask[i] = self.mask[i].max(val);
            }
        }
        let w = SHADOW;
        for i in 1..self.mask.len() - 1 {
            self.blur[i] = (self.mask[i - 1] + self.mask[i] * 2. + self.mask[i + 1]) * 0.25;
        }
        for i in w..self.mask.len() - w {
            self.mask[i] = (self.blur[i - w] + self.blur[i] * 2. + self.blur[i + w]) * 0.25;
        }
    }

    fn raster(&mut self, evening: bool) {
        let edge = if evening {
            [28.82, 37.74, 49.73]
        } else {
            [6.12, 5.1, 4.34]
        };
        let fill = if evening { 0.016 } else { 0. };
        let n = self.width * self.scale;
        self.depth.fill(EMPTY);
        self.color.fill(0);
        for &[a, b, c] in &self.faces {
            let (i, j, k) = (a as usize, b as usize, c as usize);
            let (a, b, c) = (self.projected[i], self.projected[j], self.projected[k]);
            if a.z == EMPTY || b.z == EMPTY || c.z == EMPTY {
                continue;
            }
            let (l, r) = span(a.x, b.x, c.x, n);
            if l >= r {
                continue;
            }
            let (t, d) = span(a.y, b.y, c.y, n);
            if t >= d {
                continue;
            }
            let (bx, by, cx, cy) = (b.x - a.x, b.y - a.y, c.x - a.x, c.y - a.y);
            let det = bx * cy - cx * by;
            if det.abs() < 1e-8 {
                continue;
            }
            let inv = det.recip();
            let (du, dv) = (cy * inv, -by * inv);
            let (va, vb, vc) = (&self.rest[i], &self.rest[j], &self.rest[k]);
            let level = if va.dye[3] == 0 {
                let su = (vb.uv[0] - va.uv[0]) * 1024.;
                let sv = (vb.uv[1] - va.uv[1]) * 1024.;
                let tu = (vc.uv[0] - va.uv[0]) * 1024.;
                let tv = (vc.uv[1] - va.uv[1]) * 1024.;
                let ratio = ((su * tv - sv * tu) * inv).abs();
                // Approximate log2(sqrt(area ratio)) with an exponent.
                (((ratio.to_bits() >> 23) as i32 - 126).max(0) as u32 / 2).min(5)
            } else {
                0
            };
            for y in t..d {
                let dy = y as f32 - a.y;
                let u0 = -dy * cx * inv;
                let v0 = dy * bx * inv;
                for x in l..r {
                    let dx = x as f32 - a.x;
                    let u = u0 + dx * du;
                    let v = v0 + dx * dv;
                    let w = 1. - u - v;
                    if u < -0.00001 || v < -0.00001 || w < -0.00001 {
                        continue;
                    }
                    let idx = y * n + x;
                    let z = w * a.z + u * b.z + v * c.z;
                    if z <= self.depth[idx] {
                        continue;
                    }
                    self.depth[idx] = z;
                    let lerp = |p: f32, q: f32, r: f32| w * p + u * q + v * r;
                    let mut rgb = if va.dye[3] != 0 {
                        let dye =
                            |c: usize| lerp(va.dye[c] as f32, vb.dye[c] as f32, vc.dye[c] as f32);
                        [dye(0), dye(1), dye(2)]
                    } else {
                        map(
                            [
                                lerp(va.uv[0], vb.uv[0], vc.uv[0]),
                                lerp(va.uv[1], vb.uv[1], vc.uv[1]),
                            ],
                            level,
                        )
                    };
                    let light = lerp(a.light, b.light, c.light) + fill;
                    let blush = 0.46 * lerp(a.blush, b.blush, c.blush);
                    if blush > 0. {
                        for (v, c) in rgb.iter_mut().zip([255., 71., 66.]) {
                            *v += (c - *v) * blush;
                        }
                    }
                    let rim = lerp(a.rim, b.rim, c.rim);
                    let tint =
                        |k: usize, bias: f32| (rgb[k] * light + rim * bias + 0.5).min(255.) as u32;
                    self.color[idx] = 0xff000000
                        | (tint(0, edge[0]) << 16)
                        | (tint(1, edge[1]) << 8)
                        | tint(2, edge[2]);
                }
            }
        }
    }

    pub fn draw(&mut self, image: &mut Image, pose: &Pose, pixels: f32, evening: bool) {
        self.scale = if pixels <= 72. {
            3
        } else if pixels <= 320. {
            2
        } else {
            1
        };
        self.width = image.edge;
        let edge = self.width;
        let n = edge * self.scale;
        self.depth.resize(n * n, EMPTY);
        self.color.resize(n * n, 0);
        self.skin(pose, pixels);
        self.raster(evening);
        let (strength, [red, green, blue]) = if evening {
            (1.25, [8, 4, 19])
        } else {
            (1., [40, 27, 51])
        };
        let k = self.scale;
        let count = (k * k) as u32;
        for y in 0..edge {
            let py = (y as f32 + 0.5 - edge as f32 * 0.5) / pixels;
            for x in 0..edge {
                let mut rb = 0u32;
                let mut ga = 0u32;
                for sy in 0..k {
                    let base = (y * k + sy) * n + x * k;
                    for p in &self.color[base..base + k] {
                        rb += p & 0xff00ff;
                        ga += (p >> 8) & 0xff00ff;
                    }
                }
                let mut color = if count == 1 {
                    rb | (ga << 8)
                } else {
                    ((rb & 65535) / count)
                        | (((rb >> 16) / count) << 16)
                        | (((ga & 65535) / count) << 8)
                        | (((ga >> 16) / count) << 24)
                };
                if py > -0.10 && color >> 24 != 255 {
                    let px = (x as f32 + 0.5 - edge as f32 * 0.5) / pixels;
                    let u = px * 40. + 31.5;
                    let v = py * 40. + 31.5;
                    if (0.0..63.0).contains(&u) && (0.0..63.0).contains(&v) {
                        let j = v as usize * SHADOW + u as usize;
                        let (tx, ty) = (u.fract(), v.fract());
                        let read = |i: usize| self.mask[i] * (1. - tx) + self.mask[i + 1] * tx;
                        let g = py - pose.view[2] * 0.5;
                        let occlusion = 0.15 * (-px * px * 24.9 - g * g * 214.).exp();
                        let density = read(j) * (1. - ty) + read(j + SHADOW) * ty + occlusion;
                        let edge_fade = ((0.6 - px.abs().max(py.abs())) * 16.).clamp(0., 1.);
                        let a = (density * edge_fade * 255. * strength).min(255.) as u32;
                        let ink = (a << 24)
                            | ((a * red / 255) << 16)
                            | ((a * green / 255) << 8)
                            | (a * blue / 255);
                        color = over(color, ink);
                    }
                }
                image.pixels[y * edge + x] = color;
            }
        }
    }
}

// Finite projected coordinates and the small surface fit in signed 32-bit
// pixels. Avoid four float-to-usize conversions per triangle on x64.
#[inline]
fn span(x: f32, y: f32, z: f32, n: usize) -> (usize, usize) {
    let min = |a, b| if a < b { a } else { b };
    let max = |a, b| if a > b { a } else { b };
    let lo = min(min(x, y), z);
    let hi = max(max(x, y), z);
    let i = lo as i32;
    let start = i.saturating_add(i32::from(lo > i as f32)).max(0);
    let end = ((hi + 1.) as i32).clamp(0, n as i32);
    (start as usize, end as usize)
}

#[test]
fn pixel_spans_match_inclusive_centers_at_clipped_edges() {
    let points = [-4., -1., -0.5, 0., 0.00001, 1., 1.5, 31.99999, 32., 33.25];
    for x in points {
        for y in points {
            for z in points {
                let (lo, hi) = span(x, y, z, 32);
                assert_eq!(lo, x.min(y).min(z).ceil() as usize);
                assert_eq!(hi, ((x.max(y).max(z) + 1.) as usize).min(32));
            }
        }
    }
}
