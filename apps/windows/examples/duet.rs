//! Right half of the silent A/B reel. These are ordinary Windows Stage
//! frames, composited onto transparent black. The macOS side supplies the sky.
use sovushka::playground::Playground;
use sovushka_windows::{Options, Stage, Tick};
use std::io::{BufWriter, Write};

#[path = "duet/gestures.rs"]
mod gestures;

const STILL: [usize; 7] = [62, 94, 50, 59, 61, 73, 170];

fn sizes(out: &mut impl Write) {
    let mut tile = vec![0_u32; 256 * 256];
    let mut bytes = vec![0_u8; tile.len() * 4];
    let mut stage = Stage::new(false);
    for (row, &end) in STILL.iter().enumerate() {
        stage.lighting(row % 2 == 1);
        for (height, diameter) in [(32, 8), (48, 14), (64, 16), (96, 18), (139, 19)] {
            let mut player = Playground::new(0., true);
            player.configure(height as f64, diameter as f64, false, true);
            if row < 6 {
                for _ in 0..=row {
                    player.next_act(0.);
                }
            }
            stage.invalidate();
            tile.fill(0);
            for i in 0..=end {
                let wall = if row == 6 { 38.86 } else { 0. } + i as f64 / 25.;
                let frame = player.frame(wall);
                let tick = Tick {
                    output: frame.output,
                    sample: frame.sample,
                    time: frame.time,
                    latest: None,
                    repaint: true,
                    scale: 1.,
                    hot_scale: 1.,
                    offset: [0.; 2],
                    options: Options {
                        height,
                        diameter,
                        ball: true,
                        effects: false,
                        ..Default::default()
                    },
                };
                let surface = stage.draw(&tick);
                if i == end {
                    surface.composite(&mut tile, 256, tick.center().map(|n| n - 128));
                }
            }
            let occupied = tile.iter().filter(|v| **v >> 24 > 204).count();
            assert!(occupied > usize::from(height).pow(2) / 8);
            for (dst, pixel) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(&tile) {
                *dst = pixel.to_le_bytes();
            }
            out.write_all(&bytes).unwrap();
        }
    }
}

fn main() {
    const W: usize = 720;
    const H: usize = 680;
    let mut out = BufWriter::new(std::io::stdout().lock());
    if std::env::args().any(|a| a == "--gestures" || a == "--audit") {
        gestures::render(&mut out, std::env::args().any(|a| a == "--audit"));
        return;
    }
    if std::env::args().any(|a| a == "--sizes") {
        sizes(&mut out);
        out.flush().unwrap();
        return;
    }
    let mut stage = Stage::new(false);
    stage.lighting(true);
    let mut buffer = vec![0; W * H];
    let mut bytes = vec![0; W * H * 4];
    let proofs = std::env::args().any(|a| a == "--proofs");
    let scale = 2.60;
    for (row, count) in [120, 150, 110, 115, 125, 194, 186].into_iter().enumerate() {
        let mut p = Playground::new(0., true);
        p.configure(139., 22., false, true);
        if row < 6 {
            for _ in 0..=row {
                p.next_act(0.);
            }
        }
        stage.invalidate();
        let mut origin = [0; 2];
        for i in 0..count {
            let time = if row == 6 { 38.86 } else { 0. } + i as f64 / 25.;
            let f = p.frame(time);
            let tick = Tick {
                output: f.output,
                sample: f.sample,
                time: f.time,
                latest: None,
                repaint: true,
                scale,
                hot_scale: scale,
                offset: [0.; 2],
                options: Options {
                    height: 139,
                    diameter: 22,
                    ball: true,
                    effects: false,
                    ..Default::default()
                },
            };
            if i == 0 {
                let [x, y] = tick.center();
                origin = [x - 335, y - 345];
            }
            let frame = stage.draw(&tick);
            if proofs && i != STILL[row] {
                continue;
            }
            buffer.fill(0);
            frame.composite(&mut buffer, W, origin);
            assert!(buffer.iter().filter(|v| **v >> 24 > 235).count() > 11000);
            for (dst, pixel) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(&buffer) {
                *dst = pixel.to_le_bytes();
            }
            out.write_all(&bytes).unwrap();
        }
    }
    out.flush().unwrap();
}
