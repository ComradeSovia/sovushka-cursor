//! Render test frames without touching the actual desktop or physical input.
use sovushka::{Clip, Sample};
use sovushka_windows::{Controller, Display, Options, Stage, Tick};
use std::io::BufWriter;
use std::time::Instant;

fn pose(height: u16, clip: Clip, yaw: f32, phase: f64, baked: bool) -> Tick {
    let opts = Options {
        height,
        diameter: ((height as f64 * 0.15).round() as u16).max(10),
        ball: true,
        baked,
        ..Options::default()
    };
    let mut scene = Controller::new(opts, Display::default(), [900, 530], 0.);
    let mut f = scene.tick(0.);
    let h = height as f64;
    let side = if yaw < 0. { -1 } else { 1 };
    let (sin, cos) = yaw.sin_cos();
    let walking = matches!(clip, Clip::Run | Clip::Walk);
    let sample = Sample {
        clip,
        age: phase * clip.duration(),
        side,
        actor: side,
        heading: yaw,
        target: if walking {
            [sin as f64 * 1.35, 0.5 + cos as f64 * 1.35]
        } else {
            [0.38 * side as f64, 0.365]
        },
        radius: f.output.radius as f64 / h,
        velocity: if walking {
            [sin as f64 * 2.7, cos as f64 * 2.7]
        } else {
            [0.; 2]
        },
        guided: true,
        ..Sample::default()
    };
    f.options.ball = !walking && clip != Clip::Sleep;
    f.output.x = 900. - 0.75 * h;
    f.output.y = -530. - 0.75 * h;
    f.output.hot_x = 900. + sample.target[0] * h;
    f.output.hot_y = -530. - sample.target[1] * h;
    f.output.goal_x = f.output.hot_x;
    f.output.goal_y = f.output.hot_y;
    f.output.frame = sample.atlas_index();
    f.output.effect = sample.track_index() as i32;
    f.output.clip = clip as i32;
    f.sample = sample;
    f
}
fn main() {
    let file = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "proof.png".into());
    let mut live = Stage::new(false);
    let mut baked = Stage::new(true);
    let (w, h) = (1184usize, 996usize);
    let mut canvas = vec![0xffe6f1fc; w * h];
    canvas[278 * w..556 * w].fill(0xff26364e);
    canvas[776 * w..].fill(0xff233149);
    for (row, y) in [143, 423].into_iter().enumerate() {
        for (i, (clip, yaw, phase)) in [
            (Clip::Glance, 0.71, 0.56),
            (Clip::Run, 1.58, 0.15),
            (Clip::Run, std::f32::consts::PI, 0.33),
            (Clip::Run, -2.36, 0.68),
            (Clip::Kick, -1., 0.38),
            (Clip::Tap, 0.7, 0.41),
            (Clip::Roll, 0.4, 0.44),
            (Clip::Sleep, -0.5, 1.),
        ]
        .into_iter()
        .skip(row * 4)
        .take(4)
        .enumerate()
        {
            let f = pose(212, clip, yaw, phase, false);
            live.invalidate();
            live.draw(&f)
                .composite(&mut canvas, w, [900 - 148 - 296 * i as i32, 530 - y]);
        }
    }
    for (i, size) in [32, 48, 64, 96, 128, 160].into_iter().enumerate() {
        let x = [85, 239, 410, 593, 816, 1059][i];
        for (y, low) in [(672, false), (889, true)] {
            let frame = pose(size, Clip::Rest, 0.70, 0.08, low);
            let stage = if low { &mut baked } else { &mut live };
            stage.invalidate();
            stage
                .draw(&frame)
                .composite(&mut canvas, w, [900 - x, 530 - y]);
        }
    }
    let bytes: Vec<u8> = canvas
        .iter()
        .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8])
        .collect();
    let mut encoder = png::Encoder::new(
        BufWriter::new(std::fs::File::create(file).unwrap()),
        w as u32,
        h as u32,
    );
    encoder.set_color(png::ColorType::Rgb);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&bytes)
        .unwrap();
    for size in [48, 96, 140, 256] {
        for low in [true, false] {
            let stage = if low { &mut baked } else { &mut live };
            let mut f = pose(size, Clip::Run, 0.7, 0.1, low);
            let _ = stage.draw(&f);
            let mut timings = Vec::with_capacity(150);
            for i in 0..150 {
                f.time = i as f64 * 0.04;
                f.sample.age = f.time;
                f.output.frame = f.sample.atlas_index();
                f.output.effect = f.sample.track_index() as i32;
                let start = Instant::now();
                std::hint::black_box(stage.draw(&f));
                timings.push(start.elapsed().as_micros());
            }
            timings.sort();
            println!(
                "height={size} baked={low} draw_us_p50={} draw_us_p95={}",
                timings[74], timings[142]
            );
        }
    }
}
