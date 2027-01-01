//! Offline parity test adapter. Input rows use seconds and browser-style pixels.
//! No desktop API is called and there is no real input capture.
use sovushka::{Motion, Rig};
use std::io::{self, BufRead};

fn main() {
    let live = std::env::args().any(|arg| arg == "--live");
    let create = || {
        if live {
            let mut m = Motion::default();
            m.set_ball_diameter(18.);
            m
        } else {
            Motion::studio()
        }
    };
    let mut m = create();
    let mut rig = Rig::default();
    for row in io::stdin().lock().lines().map_while(Result::ok) {
        let v = row
            .split_ascii_whitespace()
            .map(|s| s.parse::<f64>().unwrap())
            .collect::<Vec<_>>();
        let [t, kind, x, y, size, w, h] = v[..] else {
            panic!("Expected seven numbers");
        };
        // A 100 prefix starts an independent offline test on this row.
        if kind >= 100. {
            m = create();
            rig = Rig::default();
            // A live trace may set the diameter before the very first stance.
            if live && kind >= 800. {
                m.set_ball_diameter((kind / 100.).floor());
            }
        }
        if kind == -2. || kind == -3. {
            m.commands = kind == -2.;
        } else if kind == -4. {
            m.reserve_text(Some([x - 82., h - y - 154., x + 354., h - y + 37.]));
        } else if kind == -5. {
            m.reserve_text(None);
        } else if kind == -6. {
            m.watch_text(
                [x - 82., h - y - 154., x + 354., h - y + 37.],
                [x, h - y],
                t,
            );
            m.note_typing(t);
        } else if kind == -7. {
            m.cursor_shape(x as u8, t);
        } else if kind == -8. {
            m.set_ball_diameter(x);
        } else if live && kind == -9. {
            m.behavior(x != 0., y != 0.);
        } else if live && kind == -10. {
            m.text_press();
        } else if live && kind == -11. {
            m.popup(true, Some([x, h - y - 224., x + 224., h - y]), t);
        } else if live && kind == -12. {
            m.popup(false, None, t);
        } else if live && kind == -13. {
            m.hide_marble = x != 0.;
        } else if kind >= 0. {
            m.input(kind as i32 % 100, x, h - y, t);
        }
        let output = m.sample(t, size, [0., 0., w, h]);
        let pose = rig.pose(m.sample, t);
        if live {
            let s = m.sample;
            println!(
                "[{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:?},{:?},{:?},{:?}]",
                output.x,
                h - output.y - size * 1.5,
                output.next,
                s.native_frame(),
                output.clip,
                s.side,
                output.actor,
                output.effect,
                output.hidden,
                s.performance.act as u8,
                s.reading,
                s.pillow,
                s.cuddle.is_some(),
                output.hot_x,
                h - output.hot_y,
                output.goal_x,
                h - output.goal_y,
                output.squash,
                output.ball_x,
                output.ball_y,
                output.spin,
                output.form,
                pose.view,
                pose.motion
            );
            continue;
        }
        println!(
            "[{},{},{},{},{},{},{},{:?},{:?},{},{},{:?},{:?},{:?},{:?},{},{},{},{},{},{},{},{},{:?},{:?},{},[{},{},{}],{},{},{:?},{},[{}, {}, {}, {}, {}],{:?}]",
            output.x,
            h - output.y - size * 1.5,
            output.next,
            output.frame,
            output.clip,
            m.sample.side,
            m.sample.below,
            pose.view,
            pose.motion,
            output.actor,
            output.effect,
            m.sample.target,
            pose.wing_tip(1),
            pose.wing_tip(-1),
            m.sample.velocity,
            output.advance,
            output.guide,
            output.pulse,
            output.trail,
            output.hot_x,
            h - output.hot_y,
            output.goal_x,
            h - output.goal_y,
            pose.boot_tip(1),
            pose.boot_tip(-1),
            output.hidden,
            output.ball_x, output.ball_y, output.squash,
            m.sample.heading, m.sample.coasting, output.spin, output.radius,
            output.opacity,output.echo_x,h-output.echo_y as f64,output.echo,output.echo_yaw,output.form
        );
    }
}
