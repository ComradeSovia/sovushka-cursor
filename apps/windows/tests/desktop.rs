use sovushka::Clip;
use sovushka_windows::{Controller, Display, Event, Options, Stage};

fn event(kind: i32, point: [i32; 2], time: f64) -> Event {
    Event { kind, point, time }
}
fn controller(options: Options) -> Controller {
    Controller::new(options, Display::default(), [500, 440], 0.)
}
#[test]
fn previous_preferences_enable_both_acts_without_enabling_automatic_pause() {
    let old = Options::unpack(139 | (19 << 10) | (17 << 18));
    assert_eq!((old.height, old.diameter), (139, 19));
    assert!(old.ball && old.writing && old.reactions && old.stories);
    assert!(!old.full_screen && !old.presentations);
    for i in 0..16 {
        let value = Options {
            reactions: i & 1 != 0,
            stories: i & 2 != 0,
            full_screen: i & 4 != 0,
            presentations: i & 8 != 0,
            ..old
        };
        assert_eq!(Options::unpack(value.pack()), value);
    }
}

#[test]
fn rendering_mode_does_not_change_the_act_or_the_input_timeline() {
    let d = Display {
        bounds: [-2496, -344, 0, 1536],
        dpi: 144,
        hz: 144,
    };
    let at = [-1645, 624];
    let config = Options {
        height: 139,
        diameter: 19,
        ball: true,
        ..Default::default()
    };
    let mut live = Controller::new(config, d, at, 0.);
    let mut baked = Controller::new(
        Options {
            baked: true,
            ..config
        },
        d,
        at,
        0.,
    );
    let mut scenes = [false; 7];
    for i in 0..=1800 {
        let now = i as f64 / 60.;
        for c in [&mut live, &mut baked] {
            match i {
                810 | 830 | 850 => c.event(event(1, at, now), d),
                814 | 834 | 854 => c.event(event(2, at, now), d),
                _ => {}
            }
        }
        let a = live.tick(now);
        let b = baked.tick(now);
        assert_eq!(a.hot(), at);
        assert_eq!(b.hot(), at);
        assert_eq!(a.center(), b.center());
        assert_eq!(a.sample.performance.act, b.sample.performance.act);
        assert_eq!(a.output.frame, b.output.frame);
        assert_eq!(a.output.effect, b.output.effect);
        if a.sample.performance.act != sovushka::Act::None {
            scenes[a.sample.performance.act as usize] = true;
            assert!((180..324).contains(&a.output.frame));
        }
    }
    for act in [
        sovushka::Act::Proud,
        sovushka::Act::Hello,
        sovushka::Act::Letter,
    ] {
        assert!(scenes[act as usize]);
    }
    assert_eq!((live.edges, baked.edges), (6, 6));
}
#[test]
fn text_selection_is_distinct_from_dragging_the_marble() {
    let d = Display {
        bounds: [-2700, -320, 0, 1320],
        dpi: 168,
        hz: 120,
    };
    let start = [-1470, 620];
    let end = [-1160, 635];
    for (ibeam, writing, expected) in [
        (true, true, true),
        (false, true, false),
        (true, false, false),
    ] {
        let mut c = Controller::new(
            Options {
                writing,
                ball: true,
                height: 139,
                ..Default::default()
            },
            d,
            start,
            0.,
        );
        c.tick(0.);
        c.cursor(u8::from(ibeam), 0.18);
        c.event(event(1, start, 0.2), d);
        c.cursor(u8::from(!ibeam), 0.23);
        c.event(event(0, end, 0.28), d);
        let tick = c.tick(0.7);
        assert_eq!(tick.hot(), end);
        assert_eq!(tick.sample.reading, expected);
        assert_eq!(tick.output.hidden & 6 == 6, expected);
        if expected {
            assert_ne!(tick.sample.clip, Clip::Hold);
        }
        c.event(event(2, end, 0.74), d);
        let t = c.tick(0.78);
        assert_eq!(t.sample.reading, expected);
        c.event(event(0, [-940, 433], 0.87), d);
        assert!(!c.tick(0.91).sample.reading);
        assert_eq!(c.edges, 2);
    }
}
#[test]
fn native_popup_keeps_the_tap_then_clears_the_menu() {
    let mut c = controller(Options {
        height: 139,
        ball: true,
        ..Default::default()
    });
    let d = Display::default();
    c.tick(0.);
    c.event(event(3, [500, 440], 0.2), d);
    c.popup(true, Some([500, 430, 877, 891]), 0.22);
    assert_eq!(c.tick(0.23).sample.clip, Clip::Tap);
    for i in 0..68 {
        let t = c.tick(0.36 + i as f64 / 25.);
        assert_eq!(t.hot(), [500, 440]);
        assert!(t.sample.reading && t.output.hidden & 6 == 6);
        let [x, y] = t.center();
        if t.output.hidden & 1 == 0 {
            assert!(!(420..=957).contains(&x) || !(350..=971).contains(&y));
        }
    }
    assert_eq!(c.tick(3.12).output.hidden & 1, 0);
    c.popup(false, None, 3.2);
    let t = c.tick(3.21);
    assert_eq!(t.output.hidden, 0);
    assert!(!t.sample.reading);
    c.popup(true, None, 3.3);
    c.switch_app(3.72);
    assert!(!c.tick(3.74).sample.reading);
}
#[test]
fn ambient_light_changes_surface_reusing_position_and_silhouette() {
    let mut c = controller(Options {
        height: 139,
        ..Default::default()
    });
    let tick = c.tick(0.);
    let mut stage = Stage::new(false);
    let mut before = vec![0; 360 * 360];
    let mut after = before.clone();
    stage.draw(&tick).composite(&mut before, 360, [320, 200]);
    stage.lighting(true);
    stage.draw(&tick).composite(&mut after, 360, [320, 200]);
    assert!(before.iter().zip(&after).filter(|(a, b)| a != b).count() > 1500);
    assert!(before
        .iter()
        .zip(&after)
        .all(|(a, b)| (a >> 24 == 255) == (b >> 24 == 255)));
}

#[test]
fn settings_round_trip_and_bounds() {
    let o = Options {
        height: 139,
        diameter: 26,
        ball: true,
        commands: true,
        baked: true,
        ..Options::default()
    };
    assert_eq!(Options::from_text(&o.to_text()), o);
    assert_eq!(Options::unpack(o.pack()), o);
    let s = Options::from_text("height=65535\ndiameter=0\nball=false\nclick_to_move=no\nother=bad");
    assert_eq!(
        (s.height, s.diameter, s.ball, s.commands),
        (320, 8, false, false)
    );
    assert!(!Options::default().ball);
    assert!(!Options::default().baked);
}

#[test]
fn eight_khz_is_one_pending_position_and_no_lost_edges() {
    let d = Display::default();
    let mut c = controller(Options::default());
    c.tick(0.);
    for i in 1..=8000 {
        c.event(event(0, [500 + i / 8, 440], i as f64 / 8000.), d);
    }
    assert_eq!(c.coalesced, 7999);
    assert_eq!(c.tick(1.).hot(), [1500, 440]);
    for i in 0..300 {
        let t = 1.002 + i as f64 * 0.003;
        c.event(event(1, [1500, 440], t), d);
        c.event(event(2, [1500, 440], t + 0.001), d);
    }
    assert_eq!(c.edges, 600);
    let v = c.tick(1.901);
    assert_eq!(v.hot(), [1500, 440]);
    assert!(v.output.pulse > 0.95);
    c.event(event(0, [1470, 445], 1.902), d);
    assert_ne!(c.tick(1.903).sample.clip, Clip::Hold);
}

#[test]
fn same_point_release_is_immediate_without_an_extra_skin_pass() {
    let d = Display::default();
    let mut c = controller(Options::default());
    let mut stage = Stage::new(false);
    c.tick(0.);
    let at = [500, 440];
    c.event(event(1, at, 0.1), d);
    let kick = c.tick(0.1);
    assert_eq!(kick.sample.clip, Clip::Kick);
    let stamp = stage.draw(&kick).layers[1].revision;
    let deadline = c.deadline().unwrap();
    c.event(event(2, at, 0.102), d);
    assert_eq!(c.deadline(), Some(0.102));
    let release = c.tick(0.102);
    assert_eq!(release.latest, Some(0.102));
    assert!(!release.repaint);
    assert_eq!(stage.draw(&release).layers[1].revision, stamp);
    assert_eq!(c.deadline(), Some(deadline));
    c.event(event(1, at, 0.105), d);
    assert_eq!(c.deadline(), Some(0.105));
    assert!(c.tick(0.105).repaint);
    c.event(event(0, [540, 440], 0.112), d);
    let held = c.tick(0.12);
    assert_eq!(held.sample.clip, Clip::Hold);
    c.event(event(2, [540, 440], 0.123), d);
    assert_eq!(c.deadline(), Some(0.123));
    assert!(c.tick(0.123).repaint);
    assert_eq!(c.edges, 4);
}

#[test]
fn movement_never_coalesces_across_a_press_or_release() {
    let mut c = controller(Options::default());
    let d = Display::default();
    c.tick(0.);
    c.event(event(0, [503, 440], 0.001), d);
    c.event(event(1, [503, 440], 0.002), d);
    c.event(event(0, [538, 450], 0.003), d);
    c.event(event(0, [608, 458], 0.004), d);
    assert_eq!(c.tick(0.005).sample.clip, Clip::Hold);
    c.event(event(2, [608, 460], 0.006), d);
    c.event(event(0, [628, 475], 0.007), d);
    let tick = c.tick(0.008);
    assert_eq!(tick.hot(), [628, 475]);
    assert_ne!(tick.sample.clip, Clip::Hold);
    assert_eq!((c.edges, c.coalesced), (2, 1));
}

#[test]
fn button_interrupts_pending_display_deadline() {
    let mut c = controller(Options::default());
    let d = Display::default();
    c.tick(0.);
    c.event(event(0, [502, 440], 0.010), d);
    c.tick(0.010);
    c.event(event(0, [503, 440], 0.011), d);
    assert!(c.deadline().unwrap() > 0.02);
    c.event(event(1, [503, 440], 0.012), d);
    assert_eq!(c.deadline(), Some(0.012));
    let frame = c.tick(0.012);
    assert!(frame.repaint);
    assert!(frame.output.pulse > 0.99);
    assert_eq!(frame.latest, Some(0.012));
}

#[test]
fn wheel_can_interrupt_and_reverse_slowly() {
    let mut c = controller(Options::default());
    let d = Display::default();
    c.tick(0.);
    c.event(event(1, [500, 440], 0.01), d);
    c.event(event(2, [500, 440], 0.03), d);
    c.tick(0.04);
    let mut rolling = false;
    for i in 0..64 {
        let t = 0.08 + i as f64 * 0.04;
        if i % 7 == 0 {
            c.event(event(if i < 32 { 4 } else { 7 }, [500, 440], t), d);
        }
        let clip = c.tick(t).sample.clip;
        assert!(matches!(clip, Clip::Curl | Clip::Roll), "{i} {clip:?}");
        rolling |= clip == Clip::Roll;
    }
    assert!(rolling);
    assert!(!matches!(
        c.tick(5.5).sample.clip,
        Clip::Roll | Clip::Rise | Clip::Curl
    ));
}

#[test]
fn no_sleep_deadline_and_immediate_wake() {
    let mut c = controller(Options {
        ball: true,
        ..Default::default()
    });
    let mut f = c.tick(0.);
    for _ in 0..1200 {
        let Some(t) = c.deadline() else {
            break;
        };
        assert!(t > f.time);
        f = c.tick(t);
    }
    assert_eq!(c.deadline(), None);
    assert_eq!(f.sample.clip, Clip::Sleep);
    assert!((22.0..22.5).contains(&f.time));
    c.event(event(0, [512, 441], 91.), Display::default());
    assert_eq!(c.deadline(), Some(91.));
    let t = c.tick(91.);
    assert_eq!(t.sample.clip, Clip::Wake);
    assert!(t.repaint);
}

#[test]
fn negative_origins_and_fractional_dpi_keep_every_hotspot() {
    let a = Display {
        bounds: [-2560, -370, 0, 1070],
        dpi: 144,
        hz: 120,
    };
    let b = Display {
        bounds: [0, 0, 3840, 2160],
        dpi: 216,
        hz: 144,
    };
    let mut c = Controller::new(
        Options {
            height: 139,
            diameter: 26,
            ball: true,
            ..Options::default()
        },
        a,
        [-120, 18],
        0.,
    );
    c.tick(0.);
    for (i, p) in [
        [-2560, -370],
        [-2559, 995],
        [-1, 240],
        [0, 240],
        [3839, 2159],
        [4, 2],
        [-1, 2],
        [-1300, 744],
    ]
    .into_iter()
    .enumerate()
    {
        let d = if a.contains(p) { a } else { b };
        let now = i as f64 * 0.02 + 0.012;
        c.event(event(0, p, now), d);
        let f = c.tick(now);
        assert_eq!((f.hot(), f.goal()), (p, p));
        assert_eq!(f.hot_scale, d.scale());
        assert_eq!(f.output.radius, 13.);
        assert!(f.output.x.is_finite() && f.output.y.is_finite());
    }
}

#[test]
fn click_to_move_holds_the_order_across_monitors() {
    let primary = Display::default();
    let other = Display {
        bounds: [-1920, 0, 0, 1080],
        dpi: 192,
        hz: 144,
    };
    let options = Options {
        commands: true,
        ball: true,
        ..Options::default()
    };
    let mut c = controller(options);
    c.tick(0.);
    c.event(event(0, [-226, 817], 0.1), other);
    let f = c.tick(0.1);
    assert_eq!(f.hot(), [-226, 817]);
    assert_eq!(f.goal(), [500, 440]);
    assert_eq!((f.hot_scale, f.scale), (2., 1.));
    c.event(event(1, [-226, 817], 0.2), other);
    c.event(event(2, [-226, 817], 0.215), other);
    assert_eq!(c.tick(0.22).goal(), [-226, 817]);
    c.event(event(0, [332, 564], 0.3), primary);
    assert_eq!(c.tick(0.31).goal(), [-226, 817]);
    c.configure(
        Options {
            commands: false,
            ..options
        },
        0.32,
    );
    assert_eq!(c.tick(0.32).goal(), [332, 564]);
}

#[test]
fn caret_geometry_tracks_writing_without_warping_pointer() {
    let d = Display::default();
    let mut c = controller(Options::default());
    c.tick(0.);
    c.caret([380, 390, 700, 535], [522, 425], d, 0.1);
    let line = c.tick(0.4);
    assert!(line.sample.reading && line.sample.gaze.is_some());
    assert_eq!(line.hot(), [500, 440]);
    c.caret([421, 410, 765, 555], [585, 457], d, 0.6);
    let moved = c.tick(0.8);
    assert_ne!(line.sample.gaze, moved.sample.gaze);
    assert!(c.tick(3.).sample.reading);
    c.event(event(0, [572, 410], 3.1), d);
    let resume = c.tick(3.1);
    assert!(!resume.sample.reading);
    assert_eq!(resume.hot(), [572, 410]);
    c.caret([395, 435, 760, 555], [622, 460], d, 3.3);
    assert!(c.tick(3.3).sample.reading);
    c.configure(
        Options {
            writing: false,
            ..Default::default()
        },
        3.5,
    );
    assert!(!c.tick(3.5).sample.reading);
}

#[test]
fn pose_and_position_clocks_are_independent() {
    let d = Display {
        hz: 120,
        ..Display::default()
    };
    let mut c = Controller::new(Options::default(), d, [500, 440], 0.);
    c.tick(0.);
    let mut paints = 0;
    for i in 1..=120 {
        let t = i as f64 / 120.;
        c.event(event(0, [500 + 4 * i, 440], t), d);
        let f = c.tick(t);
        paints += usize::from(f.repaint);
        assert_eq!(f.hot(), [500 + 4 * i, 440]);
    }
    assert!((22..=33).contains(&paints), "{paints}");
}

#[test]
fn precomposed_surface_reuses_position_only_moves() {
    let opts = Options {
        baked: true,
        ball: true,
        commands: true,
        effects: false,
        ..Default::default()
    };
    let mut c = controller(opts);
    let mut stage = Stage::new(true);
    let f = c.tick(0.);
    let initial = stage.draw(&f);
    assert_eq!(initial.paints, 2);
    let stamps = std::array::from_fn::<_, 4, _>(|i| initial.layers[i].revision);
    let mut again = f;
    again.repaint = false;
    again.output.hot_x += 450.;
    let moved = stage.draw(&again);
    assert_eq!(moved.paints, 0);
    assert_eq!(
        std::array::from_fn::<_, 4, _>(|i| moved.layers[i].revision),
        stamps
    );
    let ball = &moved.layers[3];
    assert_eq!(ball.at[0] + ball.image.edge as i32 / 2, 950);
}

#[test]
fn desktop_pixels_are_premultiplied_and_change_with_the_pose() {
    for baked in [false, true] {
        let options = Options {
            height: 64,
            ball: true,
            baked,
            ..Default::default()
        };
        let mut stage = Stage::new(baked);
        let mut c = controller(options);
        let mut tick = c.tick(0.);
        let first = stage.draw(&tick);
        let body = first.layers[1].image.pixels.clone();
        let marble = first.layers[3].revision;
        assert!(body.iter().filter(|v| **v >> 24 > 0).count() > 500);
        let idle = stage.draw(&tick);
        assert_eq!(idle.layers[3].revision, marble);
        tick.sample.clip = Clip::Run;
        tick.sample.heading = std::f32::consts::PI;
        tick.sample.age = 0.27;
        tick.output.frame = tick.sample.atlas_index();
        tick.output.effect = tick.sample.track_index() as i32;
        tick.time = 0.63;
        let next = stage.draw(&tick);
        assert_ne!(body, next.layers[1].image.pixels);
        for layer in next.layers {
            for color in &layer.image.pixels {
                let a = color >> 24;
                assert!([color & 255, (color >> 8) & 255, (color >> 16) & 255]
                    .into_iter()
                    .all(|v| v <= a));
            }
        }
    }
}

#[test]
fn continuous_motion_merges_pose_deadlines_at_each_monitor_rate() {
    for hz in [60, 90, 120, 144, 240] {
        let d = Display {
            hz,
            ..Display::default()
        };
        let mut controller = Controller::new(Options::default(), d, [500, 440], 0.);
        controller.tick(0.);
        let (mut frames, mut paints) = (0, 0);
        for i in 1..=2000 {
            let time = i as f64 / 1000.;
            let x = (720. + 270. * (time * 3.).sin()) as i32;
            controller.event(event(0, [x, 440], time), d);
            if controller.deadline().is_some_and(|due| due <= time) {
                let frame = controller.tick(time);
                frames += 1;
                paints += u32::from(frame.repaint);
                assert_eq!(frame.hot(), [x, 440]);
            }
        }
        assert!(
            frames <= hz * 2 + 2,
            "{hz} Hz produced {frames} frames in two seconds"
        );
        assert!(
            (46..=61).contains(&paints),
            "{hz} Hz produced {paints} poses in two seconds"
        );
    }
}
