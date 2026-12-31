//! Small, top-down premultiplied BGRA surfaces. A u32 reads as AARRGGBB.
#[derive(Default)]
pub struct Image {
    pub edge: usize,
    pub pixels: Vec<u32>,
}

#[inline]
pub fn over(front: u32, back: u32) -> u32 {
    let a = front >> 24;
    if a == 255 {
        return front;
    }
    if a == 0 {
        return back;
    }
    front + scale(back, 255 - a)
}

#[inline]
pub fn scale(c: u32, a: u32) -> u32 {
    const MASK: u32 = 0xff00ff;
    let rb = (c & MASK) * (a + 1);
    let ga = ((c >> 8) & MASK) * (a + 1);
    ((rb >> 8) & MASK) | (ga & !MASK)
}

#[inline]
pub fn mix(a: u32, b: u32, t: u32) -> u32 {
    const MASK: u32 = 0xff00ff;
    let rb = (a & MASK) * (256 - t) + (b & MASK) * t;
    let ga = ((a >> 8) & MASK) * (256 - t) + ((b >> 8) & MASK) * t;
    ((rb >> 8) & MASK) | (ga & !MASK)
}

pub struct Sheet {
    pub data: &'static [u8],
    pub columns: usize,
    pub width: usize,
    pub height: usize,
}

impl Sheet {
    pub(crate) fn sample(&self, x: f32, y: f32, cell: usize) -> u32 {
        let pitch = self.width * self.columns * 4;
        let x = (x - 0.5).clamp(0., self.width as f32 - 1.001);
        let y = (y - 0.5).clamp(0., self.height as f32 - 1.001);
        let i = (self.height * (cell / self.columns) + y as usize) * pitch
            + (self.width * (cell % self.columns) + x as usize) * 4;
        let sample = |k| u32::from_le_bytes(self.data[k..k + 4].try_into().unwrap());
        let dx = (x.fract() * 256.) as u32;
        let dy = (y.fract() * 256.) as u32;
        mix(
            mix(sample(i), sample(i + 4), dx),
            mix(sample(i + pitch), sample(i + pitch + 4), dx),
            dy,
        )
    }
}

impl Image {
    pub(crate) fn begin(&mut self, edge: usize) {
        if edge != self.edge {
            self.edge = edge;
            self.pixels.resize(edge * edge, 0);
        }
        self.pixels.fill(0);
    }

    pub(crate) fn sprite(
        &mut self,
        sheet: &Sheet,
        cell: usize,
        rect: [f32; 4],
        angle: f32,
        alpha: u32,
    ) {
        let [cx, cy, w, h] = rect;
        if alpha == 0 || w < 0.1 || h < 0.1 {
            return;
        }
        let (s, c) = angle.sin_cos();
        let dx = (c.abs() * w + s.abs() * h) * 0.5;
        let dy = (s.abs() * w + c.abs() * h) * 0.5;
        let sw = sheet.width as f32 / w;
        let sh = sheet.height as f32 / h;
        for y in (cy - dy) as usize..self.edge.min((cy + dy).ceil() as usize) {
            for x in (cx - dx) as usize..self.edge.min((cx + dx).ceil() as usize) {
                let px = x as f32 + 0.5 - cx;
                let py = y as f32 + 0.5 - cy;
                let u = (px * c + py * s + w * 0.5) * sw;
                let v = (py * c - px * s + h * 0.5) * sh;
                if u >= 0. && u < sheet.width as f32 && v >= 0. && v < sheet.height as f32 {
                    let rgba = scale(sheet.sample(u, v, cell), alpha);
                    let p = &mut self.pixels[y * self.edge + x];
                    *p = over(rgba, *p);
                }
            }
        }
    }

    pub fn composite(&self, dst: &mut [u32], width: usize, at: [i32; 2], opacity: u8) {
        let height = dst.len() / width;
        for y in 0..self.edge {
            let py = at[1] + y as i32;
            if py < 0 || py >= height as i32 {
                continue;
            }
            for x in 0..self.edge {
                let px = at[0] + x as i32;
                if px < 0 || px >= width as i32 {
                    continue;
                }
                let p = &mut dst[py as usize * width + px as usize];
                *p = over(scale(self.pixels[y * self.edge + x], opacity as u32), *p);
            }
        }
    }
}
