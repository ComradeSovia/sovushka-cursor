//! Offline slow-motion camera over the Windows frame compositor. It accepts
//! only the project's generated BGRA artwork and emits no desktop events.
use sovushka_windows::{Controller, Display, Event, Options, Stage};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
const W: usize = 1440;
const H: usize = 900;
const N: usize = 1125;
fn arc(a: [i32; 2], b: [i32; 2], t: f64, bow: f64) -> [i32; 2] {
    let t = t.clamp(0., 1.);
    let s = t * t * (3. - 2. * t);
    let at = |i: usize| a[i] as f64 + (b[i] - a[i]) as f64 * s;
    [
        at(0).round() as i32,
        (at(1) + bow * (t * std::f64::consts::PI).sin()).round() as i32,
    ]
}
fn main() {
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("Pass the artwork directory"),
    );
    let still = std::env::args().any(|a| a == "--stills");
    let background = |j| {
        let data = std::fs::read(dir.join(format!("plate{j}.bgra"))).unwrap();
        assert_eq!(data.len(), W * H * 4);
        data.as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from_le_bytes(*p))
            .collect::<Vec<_>>()
    };
    let mut plate = background(0);
    let mut night = Vec::new();
    let mut scene = 0;
    let mut image = vec![0u32; W * H];
    let mut bytes = vec![0u8; W * H * 4];
    let d = Display {
        bounds: [0, 0, W as i32, H as i32],
        dpi: 192,
        hz: 120,
    };
    let opts = Options {
        height: 139,
        diameter: 19,
        ball: true,
        ..Default::default()
    };
    let mut at = [380, 620];
    let mut control = Controller::new(opts, d, at, 0.);
    let mut stage = Stage::new(false);
    let mut out = BufWriter::new(std::io::stdout().lock());
    let mut last = None;
    for i in 0..N {
        let chapter = match i {
            0..=254 => 0,
            255..=324 => 1,
            325..=394 => 2,
            395..=574 => 3,
            575..=784 => 4,
            785..=939 => 5,
            _ => 6,
        };
        if chapter != scene {
            if chapter == 6 {
                night = background(6);
            } else {
                plate = background(chapter);
            }
            scene = chapter;
        }
        let t = i as f64 * 0.02 + if i >= 940 { 18.45 } else { 0. };
        let j = i as f64;
        let next = match i {
            37..=120 => arc([380, 620], [1000, 626], (j - 37.) / 83., -53.),
            121..=175 => arc([1000, 626], [1000, 371], (j - 120.) / 55., 0.),
            176..=245 => arc([1000, 371], [628, 596], (j - 175.) / 70., -20.),
            418..=476 => arc([628, 596], [1102, 532], (j - 418.) / 58., -61.),
            477..=544 => arc([1102, 532], [451, 592], (j - 476.) / 68., 67.),
            810 => [1134, 556],
            872 => [822, 631],
            _ => at,
        };
        let kind = match i {
            270 | 412 | 810 => 1,
            275 | 545 | 815 => 2,
            340 | 872 => 3,
            600 | 614 | 625 | 638 | 653 | 667 => 4,
            _ => 0,
        };
        if next != at || kind != 0 {
            control.event(
                Event {
                    kind,
                    point: next,
                    time: t,
                },
                d,
            );
        }
        at = next;
        let mut tick = control.tick(t);
        if last != Some(tick.sample.clip) {
            eprintln!("{i} {:?} at {:?}", tick.sample.clip, tick.center());
            last = Some(tick.sample.clip);
        }
        // Render time in the controller runs at half wall speed. Interpolate
        // new joint transforms for this export rather than duplicating frames.
        tick.repaint = true;
        let frame = stage.draw(&tick);
        if still
            && ![
                0, 85, 155, 278, 348, 455, 517, 628, 680, 715, 816, 876, 955, 1024, 1112,
            ]
            .contains(&i)
        {
            continue;
        }
        if chapter == 6 && i < 970 {
            let f = (i - 940) as u32 * 256 / 30;
            let g = 256 - f;
            for (dst, (a, b)) in image.iter_mut().zip(plate.iter().zip(&night)) {
                let rb = ((a & 0xff00ff) * g + (b & 0xff00ff) * f) >> 8;
                let ga = ((a >> 8) & 0xff00ff) * g + ((b >> 8) & 0xff00ff) * f;
                *dst = (rb & 0xff00ff) | (ga & 0xff00ff00);
            }
        } else {
            image.copy_from_slice(if chapter == 6 { &night } else { &plate });
        }
        frame.composite(&mut image, W, [0, 0]);
        if still {
            let rgb: Vec<u8> = image
                .iter()
                .flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8])
                .collect();
            let file = std::fs::File::create(dir.join(format!("replay-{i}.png"))).unwrap();
            let mut writer = png::Encoder::new(BufWriter::new(file), W as u32, H as u32);
            writer.set_color(png::ColorType::Rgb);
            writer
                .write_header()
                .unwrap()
                .write_image_data(&rgb)
                .unwrap();
        } else {
            for (dst, pixel) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(&image) {
                *dst = pixel.to_le_bytes();
            }
            out.write_all(&bytes).unwrap();
        }
    }
    out.flush().unwrap();
}
