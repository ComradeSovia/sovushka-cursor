//! Offline contact sheet and premultiplied-to-straight conversion for the
//! small native fallback atlas. The Windows rasterizer also runs on macOS.
use sovushka::{Act, Clip, Performance};
use sovushka_windows::{Controller, Display, Options, Stage};
use std::io::BufWriter;

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let atlas = std::env::args().any(|a| a == "--atlas");
    let right = std::env::args().any(|a| a == "--right");
    let nap = std::env::args().any(|a| a == "--nap");
    let (size, edge, cols, rows) = if atlas {
        (96, 144, 12, 12)
    } else if nap {
        (216, 312, 4, 4)
    } else {
        (215, 270, 5, 6)
    };
    let mut scene = Controller::new(
        Options {
            height: size,
            diameter: (size as f64 * 0.145).round() as u16,
            ball: false,
            effects: false,
            ..Default::default()
        },
        Display::default(),
        [960, 540],
        0.,
    );
    let mut frame = scene.tick(0.);
    let (w, h) = (edge * cols, edge * rows);
    let mut pixels = vec![0; w * h];
    let mut stage = Stage::new(false);
    for row in 0..rows {
        let act = Act::ALL[if atlas { row / 2 } else { row }];
        let sign = if (atlas && row % 2 == 1) || (!atlas && right) {
            1
        } else {
            -1
        };
        if !atlas {
            stage.lighting(row % 2 == 1);
            pixels[row * edge * w..(row + 1) * edge * w].fill(if row % 2 == 0 {
                0xffe6f1fc
            } else {
                0xff29273c
            });
        }
        let mut tile = vec![0; edge * edge];
        for col in 0..cols {
            let frac = if atlas {
                (col as f64 + 0.5) / cols as f64
            } else {
                [0.20, 0.36, 0.50, 0.68, 0.82][col]
            };
            let age = frac * act.duration();
            let s = &mut frame.sample;
            s.performance = Performance { act, age };
            s.actor = sign;
            s.side = sign;
            s.coasting = false;
            s.clip = Clip::Rest;
            s.target = [sign as f64 * 0.26, 0.438];
            frame.time = age;
            frame.repaint = true;
            frame.options.ball = act == Act::Stalk && !atlas;
            let unit = size as f64;
            frame.output.x = 960. - unit * 0.75;
            frame.output.y = -540. - unit * 0.75;
            frame.output.hot_x = 960. + s.target[0] * unit;
            frame.output.hot_y = -540. - s.target[1] * unit;
            frame.output.squash = if (0.6..0.8).contains(&frac) {
                0.146
            } else {
                0.
            };
            if nap {
                let mut opts = frame.options;
                opts.ball = row < 2;
                let x = if row % 2 == 0 { 960 } else { 1700 };
                let mut nap = Controller::new(opts, Display::default(), [x, 540], 0.);
                nap.tick(0.);
                frame = nap.tick(20. + [1.16, 1.42, 1.65, 2.38][col]);
            }
            stage.invalidate();
            tile.fill(0);
            let [x, y] = frame.center();
            stage.draw(&frame).composite(
                &mut tile,
                edge,
                [x - edge as i32 / 2, y - edge as i32 / 2],
            );
            for (dy, line) in tile.chunks_exact(edge).enumerate() {
                let offset = (row * edge + dy) * w + col * edge;
                for (d, v) in pixels[offset..offset + edge].iter_mut().zip(line) {
                    let a = *v >> 24;
                    let comp = |i: u32| {
                        let c = (v >> i) & 255;
                        if atlas {
                            ((c * 255 + a / 2) / a.max(1)).min(255)
                        } else {
                            c + ((*d >> i) & 255) * (255 - a) / 255
                        }
                    };
                    *d = ((if atlas { a } else { 255 }) << 24)
                        | (comp(16) << 16)
                        | (comp(8) << 8)
                        | comp(0);
                }
            }
        }
    }
    let bytes: Vec<_> = pixels
        .iter()
        .flat_map(|p| {
            let [a, r, g, b] = p.to_be_bytes();
            [r, g, b, a]
        })
        .collect();
    let mut encoder = png::Encoder::new(
        BufWriter::new(std::fs::File::create(path).unwrap()),
        w as u32,
        h as u32,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&bytes)
        .unwrap();
}
