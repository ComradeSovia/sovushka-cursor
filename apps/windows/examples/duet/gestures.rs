//! A frame-accurate event stream, entered through the desktop controller.
//! No call to Playground, no chosen pose and no system input.
use sovushka::Act;
use sovushka_windows::{Controller, Display, Event, Options, Point, Stage};
use std::io::Write;

const START: Point = [900, 540];

fn gesture(scene: usize, i: i32) -> Option<(i32, Point)> {
    let (kind, x, y) = match (scene, i) {
        (0, 10 | 28 | 46) | (1, 15) => (1, 0, 0),
        (0, 13 | 31 | 49) | (1, 116) => (2, 0, 0),
        (1, 19..=114) => {
            let phase = std::f64::consts::TAU * f64::from(i - 18) / 96.;
            let dx = 110. * (1. - phase.cos());
            let dy = 49. * phase.sin();
            (0, dx.round() as i32, dy.round() as i32)
        }
        (2, 18) => (0, 131, 0),
        (2, 97) => (0, 0, 0),
        (3, 19) => (0, 7, 0),
        _ => return None,
    };
    Some((kind, [START[0] + x, START[1] + y]))
}

pub fn render(out: &mut impl Write, audit: bool) {
    let options = Options {
        height: 139,
        diameter: 22,
        effects: false,
        ball: true,
        ..Default::default()
    };
    let display = Display {
        hz: 120,
        ..Default::default()
    };
    let mut buffer = vec![0_u32; 720 * 680];
    let mut bytes = vec![0_u8; buffer.len() * 4];
    let mut stage = Stage::new(false);
    stage.lighting(true);
    let specs = [
        (179, 245, 900, Act::Proud),
        (260, 166, 1010, Act::Whew),
        (232, 178, 966, Act::Stalk),
        (169, 245, 900, Act::Grumble),
    ];
    for (scene, (count, zoom, center, wanted)) in specs.into_iter().enumerate() {
        let scale = f64::from(zoom) * 0.01;
        let origin = [
            (scale * f64::from(center)).round() as i32 - 360,
            (scale * 540.).round() as i32 - 457,
        ];
        let mut controller = Controller::new(options, display, START, 0.);
        if scene == 3 {
            controller.tick(0.);
        }
        stage.invalidate();
        let mut hot = START;
        let mut seen = 0;
        for i in 0..count {
            let ms = i * 20 + if scene == 3 { 23200 } else { 0 };
            let time = f64::from(ms) * 0.001;
            let mut kind = if i == 0 { 5 } else { -1 };
            if let Some((action, point)) = gesture(scene, i) {
                controller.event(
                    Event {
                        kind: action,
                        point,
                        time,
                    },
                    display,
                );
                hot = point;
                kind = action;
            }
            let mut tick = controller.tick(time);
            assert_eq!(tick.hot(), hot);
            let act = tick.sample.performance.act;
            if act != Act::None {
                assert_eq!(act, wanted);
                seen += 1;
            }
            if audit {
                continue;
            }
            let [x, y] = tick.center();
            for v in [
                ms,
                kind,
                hot[0],
                hot[1],
                tick.output.frame,
                x,
                y,
                origin[0],
                origin[1],
                zoom,
                act as i32,
            ] {
                out.write_all(&v.to_le_bytes()).unwrap();
            }
            // Zoom both outputs after motion is sampled in the same logical field.
            tick.scale = scale;
            tick.hot_scale = scale;
            tick.repaint = true;
            buffer.fill(0);
            stage.draw(&tick).composite(&mut buffer, 720, origin);
            for (dst, px) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(&buffer) {
                *dst = px.to_le_bytes();
            }
            out.write_all(&bytes).unwrap();
        }
        assert!(seen >= 35, "{wanted:?} appeared for only {seen} samples");
        eprintln!("{wanted:?} appeared for {seen} of {count} samples");
    }
    out.flush().unwrap();
}
