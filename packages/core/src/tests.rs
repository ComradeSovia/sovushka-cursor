use super::*;
const SCREEN: [f64; 4] = [-1440., -200., 0., 900.];

#[test]
fn burst_keeps_one_destination_without_moving_the_boots() {
    let mut m = Motion::default();
    m.input(5, -1200., 100., 1.);
    let first = m.sample(1., 48., SCREEN);
    for i in 0..10000 {
        m.input(0, -1200. + i as f64 / 10., 100., 1. + i as f64 / 1e6);
    }
    let p = m.sample(1.01, 48., SCREEN);
    assert!((m.x + 200.1).abs() < 0.001);
    assert!(m.sample.clip.moving());
    assert_eq!(p.advance, 1);
    assert!((p.hot_x + 200.1).abs() < 1e-6);
    assert!((p.x - first.x).abs() < 1.);
    assert!(p.guide > 0.9);
}

#[test]
fn click_bursts_retrigger() {
    let mut m = Motion::default();
    for i in 0..100 {
        let t = 2. + i as f64 * 0.06;
        m.input(1, -300., 200., t);
        m.input(2, -300., 200., t + 0.001);
        let p = m.sample(t + 0.002, 48., SCREEN);
        assert_eq!(p.frame, if i == 0 { 132 } else { 133 });
        assert_eq!(m.sample.clip, Clip::Kick);
        assert!(!m.held && !m.drag);
    }
}

#[test]
fn drag_sleep_and_wake() {
    let mut m = Motion::default();
    m.input(1, -400., 10., 2.);
    m.input(0, -380., 10., 2.1);
    assert!((10..12).contains(&(m.sample(23., 48., SCREEN).frame % 18)));
    assert_eq!(m.sample.clip, Clip::Hold);
    m.input(2, -380., 10., 24.);
    m.sample(24.01, 48., SCREEN);
    assert_eq!(m.sample.clip, Clip::Land);
    assert!(m.sample(44., 48., SCREEN).next > 0.);
    assert_eq!(
        m.sample(44. + Clip::Sleep.duration(), 48., SCREEN).next,
        -1.
    );
    assert_eq!(m.sample(95., 48., SCREEN).frame % 18, 17);
    m.input(5, -380., 10., 96.);
    assert_eq!(m.sample(96., 48., SCREEN).frame % 18, 17);
    m.input(0, -379., 10., 96.01);
    m.sample(96.01, 48., SCREEN);
    assert_eq!(m.sample.clip, Clip::Wake);
}

#[test]
fn edges_and_dpi() {
    let mut m = Motion::default();
    for (i, (x, left)) in [(-20., true), (-58., true), (-70., false)]
        .into_iter()
        .enumerate()
    {
        let now = i as f64 * 2. + 1.;
        m.input(0, x, 890., now);
        let p = m.sample(now + 1., 48., SCREEN);
        assert_eq!(m.walker.at_right, left);
        assert!(p.y < 850.);
        assert!(m.sample.below);
    }
    assert_eq!(resolution(48., 2.), 96);
    assert_eq!(resolution(128., 1.5), 192);
    assert_eq!(resolution(288., 2.), 320);
}

#[test]
fn compass() {
    for j in 0..8 {
        let mut m = Motion::default();
        let theta = j as f64 * std::f64::consts::FRAC_PI_4;
        m.input(5, -740., 340., 1.);
        m.sample(1., 96., SCREEN);
        let [fx, fy] = m.walker.feet;
        m.input(
            0,
            fx + theta.sin() * 400.,
            -fy - theta.cos() * 400. / 1.55,
            1.02,
        );
        for k in 0..55 {
            m.sample(1.02 + k as f64 / 120., 96., SCREEN);
        }
        assert!(
            pursuit::turn(m.walker.yaw - theta).abs() < 0.17,
            "{j} {}",
            m.walker.yaw
        );
    }
}

#[test]
fn speed_hysteresis() {
    let mut m = Motion::default();
    m.input(5, -1300., 200., 1.);
    m.sample(1., 48., SCREEN);
    m.input(0, -110., 200., 1.02);
    let mut modes = Vec::new();
    for i in 0..1260 {
        m.sample(1.02 + i as f64 / 120., 48., SCREEN);
        if modes.last() != Some(&m.sample.clip) {
            modes.push(m.sample.clip);
        }
    }
    assert!(
        modes.starts_with(&[Clip::Run, Clip::Walk, Clip::Land]),
        "{modes:?}"
    );
}

#[test]
fn rig_shortest_turn() {
    let mut r = Rig::default();
    let mut s = Sample {
        clip: Clip::Glide,
        heading: 3.12,
        side: -1,
        ..Default::default()
    };
    let a = r.pose(s, 1.);
    s.heading = -3.12;
    let b = r.pose(s, 1.04);
    assert!(a.view[0] < -0.99 && b.view[0] < -0.99);
    assert!((a.view[1] - b.view[1]).abs() < 0.05);
}

#[test]
fn wheel_middle_swipe_and_tilt() {
    for (kind, clip, sign) in [
        (3, Clip::Tap, -1),
        (4, Clip::Curl, 1),
        (7, Clip::Curl, -1),
        (8, Clip::Stumble, 1),
        (9, Clip::Stumble, -1),
        (10, Clip::Flutter, -1),
    ] {
        let mut m = Motion::default();
        m.input(kind, -300., 200., 30.);
        m.sample(30.04, 96., SCREEN);
        assert_eq!((m.sample.clip, m.sample.actor), (clip, sign));
        if matches!(kind, 4 | 7 | 8 | 9) {
            for i in 1..=200 {
                assert!(!m.input(kind, -300., 200., 30. + i as f64 / 500.));
            }
            m.sample(30.4, 96., SCREEN);
            if matches!(kind, 4 | 7) {
                assert_eq!(m.sample.clip, Clip::Roll);
                assert!((m.sample.age - 0.28).abs() < 0.00001);
            } else {
                assert!((m.sample.age - 0.4).abs() < 0.00001);
            }
        }
        m.sample(35.85, 96., SCREEN);
        assert_eq!(m.sample.clip, Clip::Tilt);
    }
}
#[test]
fn all_poses_and_skin_abi() {
    assert_eq!(std::mem::size_of::<Pose>(), (STRIDE + 4) * 4);
    assert_eq!(std::mem::size_of::<Output>(), 160);
    for chunk in MOTION.as_chunks::<4>().0 {
        assert!(f32::from_le_bytes(*chunk).is_finite());
    }
    for (offset, frames, _) in TRACKS {
        for side in [0, HALF] {
            let movement: f32 = (1..=frames)
                .map(|step| {
                    (4..STRIDE)
                        .map(|k| (value(offset + side, k) - value(offset + side + step, k)).abs())
                        .sum::<f32>()
                })
                .sum();
            assert!(movement > 0.01, "empty clip at {offset}");
        }
    }
}

// Project the authored contact normal independently. Neither the boot nor
// the wing should penetrate the marble to reach the 2D system hotspot.
fn contact(s: Sample) -> [f64; 2] {
    let side = s.performer() as f64;
    let [x, y, z] = if s.clip == Clip::Kick {
        [-0.71 * side, 0.28, -0.64]
    } else {
        [-0.355 * side, 0.83, -0.40]
    };
    let k = s.radius / (x * x + y * y + z * z).sqrt();
    [
        s.target[0] + s.marble.offset[0] + x * k,
        s.target[1] + s.marble.offset[1] + (z * iso::SIN - y * iso::COS) * k,
    ]
}

#[test]
fn both_boot_and_sleeve_reach_the_pointer_from_each_side() {
    for size in [32., 48., 96., 160., 320.] {
        for x in [-650., -0.81 * size] {
            for button in [1, 3] {
                let wing = if x == -650. { -1 } else { 1 };
                let mut m = Motion::default();
                let mut rig = Rig::default();
                m.input(button, x, 250., 1.);
                m.sample(1., size, SCREEN);
                rig.pose(m.sample, 1.);
                for dt in if button == 1 {
                    [0.12, 0.14, 0.16]
                } else {
                    [0.08, 0.09, 0.12]
                } {
                    let t = 1. + dt;
                    let p = m.sample(t, size, SCREEN);
                    assert_eq!(p.actor, wing);
                    assert_eq!(m.sample.side, if x == -650. { -1 } else { 1 });
                    let pose = rig.pose(m.sample, t);
                    let [tx, ty] = if button == 1 {
                        pose.boot_tip(wing as i8)
                    } else {
                        pose.wing_tip(wing as i8)
                    };
                    let [x0, y0] = contact(m.sample);
                    let diff = (tx - x0).hypot(ty - y0) * size;
                    assert!(diff < 0.08, "{size} {wing} {t} @ {x} error {diff}");
                }
            }
        }
    }
}

#[test]
fn dynamic_ik_reaches_moving_targets_without_moving_the_hotspot() {
    let mut m = Motion::default();
    let mut rig = Rig::default();
    m.input(3, -300., 300., 1.);
    let mut first = 0.;
    for i in 0..=50 {
        let t = 1.074 + i as f64 / 1000.;
        let x = -300. + (i as f64 * 0.15).sin() * 7.;
        m.input(0, x, 300., t);
        let out = m.sample(t, 160., SCREEN);
        assert_eq!(out.hot_x, x);
        assert_eq!(out.hot_y, 300.);
        let pose = rig.pose(m.sample, t);
        let [a, b] = pose.wing_tip(-1);
        let [tx, ty] = contact(m.sample);
        assert!((a - tx).hypot(b - ty) < 0.0002);
        if i == 0 {
            first = a
        }
        if i == 20 {
            assert!((a - first).abs() > 0.003)
        }
    }
}

#[test]
fn forty_five_degree_anchor_and_running_cadence() {
    let mut m = Motion::default();
    m.input(5, -500., 200., 0.);
    let p = m.sample(0., 128., SCREEN);
    let dx = p.x + 96. - p.hot_x;
    let dy = p.y + 96. - p.hot_y;
    let r = marble::radius(128.);
    assert!((dx - 0.208 * 128. - r * 0.69).abs() < 0.001);
    let z = (dy - iso::FLOOR * 128. + iso::COS * r) / iso::SIN;
    assert!((z - 0.123 * 128. - 0.70 * r).abs() < 0.001);
    assert!((m.walker.yaw + std::f64::consts::FRAC_PI_4).abs() < 1e-6);
    for i in 1..=80 {
        m.input(0, -500. - i as f64 * 2.8, 200., i as f64 * 0.01);
        m.sample(i as f64 * 0.01, 128., SCREEN);
    }
    m.sample(0.80, 128., SCREEN);
    assert_eq!(m.sample.clip, Clip::Run);
    assert!(m.walker.stride > 0.);
    let last = m.sample(2.42, 128., SCREEN);
    assert_eq!(last.advance, 0);
    assert!(!m.sample.clip.moving());
}

#[test]
fn no_invalid_pose_at_a_corner_or_during_a_turn() {
    let mut m = Motion::default();
    let mut rig = Rig::default();
    for i in 0..1024 {
        let x = if i % 2 == 0 { -1440. } else { -0.05 };
        let y = if i % 3 == 0 { 899.99 } else { -199.99 };
        let t = i as f64 * 0.021;
        m.input([1, 0, 2, 3, 7, 8, 4, 9, 10][i % 9], x, y, t);
        m.sample(t + 0.013, 320., SCREEN);
        let pose = rig.pose(m.sample, t + 0.013);
        assert!(pose.motion.iter().all(|n| n.is_finite() && n.abs() < 2.));
    }
}
#[test]
fn long_idle_avoids_busy_wait() {
    let mut m = Motion::default();
    m.input(5, -300., 0., 10.);
    let mut t = 10.;
    let mut calls = 0;
    loop {
        let next = m.sample(t, 48., SCREEN).next;
        calls += 1;
        if next < 0. {
            break;
        }
        assert!(next > 0. && calls <= ((20. + Clip::Sleep.duration()) * FPS) as usize + 12);
        t += next;
    }
    let end = 30. + Clip::Sleep.duration();
    assert!((end - 0.001..end + FRAME + 0.001).contains(&t));
}

#[test]
fn gaze_tracks_the_pointer_above_and_below() {
    let relative_y = |p: &Pose, eye: usize| {
        let h = 4 + HEAD * 12;
        let j = 4 + eye * 12;
        let v = &p.motion;
        (0..3)
            .map(|k| v[h + 4 * k + 1] * (v[j + 4 * k + 3] - v[h + 4 * k + 3]))
            .sum::<f32>()
    };
    for side in [-1, 1] {
        let pose = |below| {
            Rig::default().pose(
                Sample {
                    clip: Clip::Tilt,
                    side,
                    age: 0.31,
                    below,
                    heading: 0.,
                    ..Default::default()
                },
                3.,
            )
        };
        let down = pose(false);
        let up = pose(true);
        for eye in GAZE {
            let a = relative_y(&down, eye);
            let b = relative_y(&up, eye);
            assert!(a < -0.003 && b > 0.003);
            assert!((a + b).abs() < 1e-6);
        }
        // The entire torso, satchel and head stay on the original side.
        assert_eq!(&down.motion[..4 + 8 * 12], &up.motion[..4 + 8 * 12]);
    }
}

#[test]
fn expression_poses_are_discrete_and_recover() {
    let mut r = Rig::default();
    let mut s = Sample {
        clip: Clip::Sleep,
        age: 2.,
        side: -1,
        ..Default::default()
    };
    assert_eq!(r.pose(s, 22.).motion[1], 5.);
    s.clip = Clip::Tap;
    s.age = 0.20;
    assert_eq!(r.pose(s, 22.20).motion[1], 2.);
    s.age = 0.;
    assert_eq!(r.pose(s, 22.21).motion[1], 0.);
    s.clip = Clip::Rest;
    assert_eq!(r.pose(s, 22.7).motion[1], 0.);
}

#[test]
fn lashes_and_gaze_are_independent_during_a_wink() {
    for actor in [-1, 1] {
        let mut rig = Rig::default();
        for (t, age, expected) in [
            (0., 0.08, 0),
            (0.08, 0.16, if actor > 0 { 8 } else { 2 }),
            (0.16, 0.24, 10),
            (0.24, 0.32, 0),
        ] {
            let sample = Sample {
                clip: Clip::Tap,
                age,
                actor,
                side: -1,
                target: [-0.13, 0.385],
                ..Default::default()
            };
            let pose = rig.pose(sample, t);
            assert_eq!(pose.motion[1], expected as f32);
            let origin = 4 + HEAD * 12 + 3;
            let offset = |joint: usize| {
                let j = 4 + joint * 12 + 3;
                (0..3)
                    .map(|k| (pose.motion[j + 4 * k] - pose.motion[origin + 4 * k]).powi(2))
                    .sum::<f32>()
                    .sqrt()
            };
            for (i, (j, mask, _)) in LASHES.into_iter().enumerate() {
                if mask & expected != 0 {
                    assert!(offset(j) > 0.002);
                    assert!(offset(GAZE[i]) < 1e-6);
                } else {
                    assert!(offset(j) < 1e-6);
                    assert!(offset(GAZE[i]) > 0.002);
                }
            }
        }
    }
}

#[test]
fn sleep_and_recovery_expressions_have_their_own_timing() {
    let mut rig = Rig::default();
    let mut t = 0.;
    for (clip, phase, mask) in [
        (Clip::Stumble, 0.16, 16.),
        (Clip::Stumble, 0.39, 36.),
        (Clip::Stumble, 0.72, 1.),
        (Clip::Stumble, 0.83, 4.),
        (Clip::Stumble, 1., 0.),
        (Clip::Roll, 0.45, 32.),
        (Clip::Flutter, 0.55, 10.),
        (Clip::Sleep, 0.12, 1.),
        (Clip::Sleep, 0.24, 16.),
        (Clip::Sleep, 0.36, 17.),
        (Clip::Sleep, 1., 5.),
        (Clip::Wake, 0.3, 16.),
        (Clip::Wake, 1., 0.),
    ] {
        let pose = rig.pose(
            Sample {
                clip,
                age: phase * clip.duration(),
                side: -1,
                actor: 1,
                ..Default::default()
            },
            t,
        );
        assert_eq!(pose.motion[1], mask, "{clip:?} {phase}");
        t += 0.04;
    }
}

#[test]
fn grab_and_release_preserve_body_position_and_hotspot() {
    for size in [32., 96., 192., 320.] {
        let mut m = Motion::default();
        m.input(1, -700., 240., 0.);
        let tap = m.sample(0.09, size, SCREEN);
        m.input(0, -695., 240., 0.09);
        let grab = m.sample(0.09, size, SCREEN);
        assert_eq!(m.sample.clip, Clip::Hold);
        assert!((grab.x - tap.x - 5.).abs() < 1e-6);
        assert!((grab.y - tap.y).abs() < 1e-6);
        let grip = m.sample(1., size, SCREEN);
        m.input(2, -695., 240., 1.);
        let let_go = m.sample(1., size, SCREEN);
        assert!((let_go.x - grip.x).abs() < 1e-6);
        assert!((let_go.y - grip.y).abs() < 1e-6);
        let mut last = let_go;
        for i in 1..=36 {
            let frame = m.sample(1. + i as f64 / 120., size, SCREEN);
            assert_eq!((frame.hot_x, frame.hot_y), (-695., 240.));
            assert!((frame.x - last.x).hypot(frame.y - last.y) < 0.035 * size);
            last = frame;
        }
        assert!((last.x + size * 0.75 - iso::stance([-695., -240.], size, -1)[0]).abs() < 1e-6);
    }
}

#[test]
fn reversing_a_roll_preserves_the_angle_and_center() {
    for frame in 2..17 {
        let mut m = Motion::default();
        let mut rig = Rig::default();
        let t = frame as f64 / 25.;
        m.input(4, -700., 260., 0.);
        let first = m.sample(t, 160., SCREEN);
        let a = rig.pose(m.sample, t);
        m.input(7, -700., 260., t);
        let next = m.sample(t, 160., SCREEN);
        let b = rig.pose(m.sample, t);
        assert_eq!(next.actor, first.actor);
        assert!((first.x - next.x).abs() < 1e-5 && (first.y - next.y).abs() < 1e-5);
        for j in 4..16 {
            assert!((a.motion[j] - b.motion[j]).abs() < 1e-5);
        }
    }
}
#[test]
fn distant_release_waits_for_a_real_intercept() {
    for size in [48., 96., 160., 256.] {
        for kind in [1, 3] {
            let hand = 1;
            let mut m = Motion::default();
            let mut rig = Rig::default();
            m.input(5, -1180., 250., 0.);
            let start = m.sample(0., size, SCREEN);
            rig.pose(m.sample, 0.);
            m.input(kind, -278., 312., 5.);
            let first = m.sample(5., size, SCREEN);
            assert_eq!(first.hot_x, -278.);
            assert_eq!(first.x, start.x);
            assert!(first.pulse > 0.95 && first.guide > 0.9 && first.advance != 0);
            assert!(m.sample.clip.moving());
            if kind == 1 {
                m.input(2, -278., 312., 5.003);
            }
            let mut nearest = f64::INFINITY;
            let mut latest = first;
            let mut first_hit = None;
            for step in 1..=480 {
                let t = 5. + step as f64 / 120.;
                latest = m.sample(t, size, SCREEN);
                assert_eq!((latest.hot_x, latest.hot_y), (-278., 312.));
                let pose = rig.pose(m.sample, t);
                if m.sample.clip.striking() {
                    assert_eq!(
                        m.sample.clip,
                        if kind == 1 { Clip::Kick } else { Clip::Tap }
                    );
                    first_hit.get_or_insert(t);
                    assert_eq!(m.sample.actor, hand);
                    assert!(m.walker.distance < 0.54 * size);
                    let tip = if kind == 1 {
                        pose.boot_tip(hand)
                    } else {
                        pose.wing_tip(hand)
                    };
                    let target = contact(m.sample);
                    nearest = nearest.min((tip[0] - target[0]).hypot(tip[1] - target[1]) * size);
                }
            }
            assert!((5.24..5.25).contains(&first_hit.unwrap()));
            assert!(nearest < 0.005, "{hand} {size} {nearest}");
            assert_eq!(latest.advance, 0);
        }
    }
}

#[test]
fn a_new_order_keeps_the_old_position_and_turns_the_head_first() {
    let mut m = Motion::default();
    let mut r = Rig::default();
    m.input(5, -1150., 320., 0.);
    m.sample(0., 128., SCREEN);
    m.input(0, -140., 320., 0.1);
    for step in 0..=50 {
        let t = 0.1 + step as f64 / 120.;
        m.sample(t, 128., SCREEN);
        r.pose(m.sample, t);
    }
    let before = m.walker.feet;
    assert!(m.walker.velocity[0] > 2.);
    let time = 0.1 + 50. / 120.;
    m.input(0, -1300., 390., time);
    m.sample(time, 128., SCREEN);
    assert_eq!(m.walker.feet, before);
    let mut anticipation = false;
    for step in 1..=50 {
        let t = time + step as f64 / 120.;
        m.sample(t, 128., SCREEN);
        if m.walker.velocity[0] > 0. && m.sample.lead.abs() > 0.32 {
            let guided = r.pose(m.sample, t);
            let mut test = Rig::default();
            let plain = test.pose(
                Sample {
                    lead: 0.,
                    ..m.sample
                },
                t,
            );
            let i = 4 + HEAD * 12;
            anticipation |= (guided.motion[i + 2] - plain.motion[i + 2]).abs() > 0.1;
        }
    }
    assert!(anticipation);
    assert!(m.walker.velocity[0] < -1.);
    assert!(m.walker.feet[0] < before[0]);
}

#[test]
fn order_mode_keeps_the_command_separate_from_the_real_hotspot() {
    let mut m = Motion {
        commands: true,
        ..Default::default()
    };
    m.input(5, -1240., 300., 1.);
    m.sample(1., 140., SCREEN);
    m.input(3, -324., 260., 2.);
    let mut strikes = 0;
    for i in 0..=420 {
        let t = 2. + i as f64 / 120.;
        let x = -1100. + (i as f64 * 1.6).cos() * 87.;
        m.input(0, x, 642., t);
        let p = m.sample(t, 140., SCREEN);
        assert_eq!((p.hot_x, p.hot_y), (x, 642.));
        assert_eq!((p.goal_x, p.goal_y), (-324., 260.));
        if m.sample.clip == Clip::Tap {
            strikes += 1;
            assert_eq!(m.sample.actor, 1);
        }
    }
    assert!(strikes > 34);
    m.commands = false;
    m.input(0, m.hot[0], m.hot[1], 5.55);
    assert_eq!(m.sample(5.55, 140., SCREEN).advance, 1);
}

#[test]
fn pursuit_continues_across_a_negative_display_origin() {
    let mut m = Motion::default();
    m.input(5, -890., 290., 0.);
    let first = m.sample(0., 108., SCREEN);
    let second = [0., -470., 1920., 610.];
    m.input(0, 599., 65., 1.);
    let crossing = m.sample(1., 108., second);
    assert!((first.x - crossing.x).abs() < 1e-5);
    let mut last = crossing;
    let mut seam = false;
    for i in 1..=720 {
        let t = 1. + i as f64 / 120.;
        let p = m.sample(t, 108., second);
        seam |= (p.x + 81.).abs() < 26.;
        assert!((last.x - p.x).hypot(last.y - p.y) < 35.);
        last = p;
    }
    assert!(seam);
    assert_eq!(last.advance, 0);
    assert!((last.x + 81. - 599.).abs() < 36.);
}

#[test]
fn pursuit_is_consistent_across_display_rates() {
    let trial = |hz: u32| {
        let mut m = Motion::default();
        m.input(5, -1210., 82., 0.);
        m.sample(0., 128., SCREEN);
        m.input(0, -190., 495., 2.);
        let mut at = 0.;
        let mut taps = 0;
        for i in 0..=(hz * 5) {
            let t = 2. + i as f64 / hz as f64;
            let p = m.sample(t, 128., SCREEN);
            if i == hz / 2 {
                at = m.walker.feet[0];
            }
            if m.sample.clip.moving() {
                taps += 1;
                assert!(p.advance > 0);
            }
        }
        (at, m.walker.feet, m.walker.arrived.unwrap(), taps)
    };
    let base = trial(120);
    for hz in [30, 60, 90, 120, 144, 240] {
        let (x, feet, arrived, count) = trial(hz);
        assert!((x - base.0).abs() < 7., "{hz} {x} {}", base.0);
        assert!((feet[0] - base.1[0]).hypot(feet[1] - base.1[1]) < 2.);
        assert!((arrived - base.2).abs() < 0.04);
        assert!(count > hz / 2);
    }
}

#[test]
fn a_stationary_boot_can_look_at_nearby_targets_without_shuffle() {
    let mut m = Motion::default();
    m.input(5, -890., 318., 0.);
    let a = m.sample(0., 150., SCREEN);
    let first = m.sample.target;
    for i in 1..=70 {
        let t = i as f64 * 0.01;
        m.input(0, -890. + i as f64 * 0.32, 318., t);
        let b = m.sample(t, 150., SCREEN);
        assert_eq!(a.x, b.x);
        assert_eq!(a.y, b.y);
        assert_eq!(b.advance, 0);
    }
    assert!(m.sample.target[0] - first[0] > 0.14);
}

#[test]
fn every_heading_has_distinct_baked_footfalls() {
    let mut used = [false; 168];
    for dir in 0..8 {
        for clip in [Clip::Hop, Clip::Run, Clip::Glide] {
            let mut first = i32::MAX;
            let mut last = 0;
            for frame in 0..96 {
                let s = Sample {
                    clip,
                    heading: std::f32::consts::FRAC_PI_4 * dir as f32,
                    age: clip.duration() * frame as f64 / 96.,
                    ..Default::default()
                };
                let tile = s.atlas_index();
                first = first.min(tile);
                last = last.max(tile);
            }
            assert!(last > first);
            for tile in first..=last {
                assert!(!used[tile as usize]);
                used[tile as usize] = true;
            }
        }
    }
    assert!(used[36..112].iter().all(|v| *v));
}

#[test]
fn short_walking_orders_cannot_trigger_sprints() {
    for speed in [18., 42., 80., 150., 240., 480., 1900.] {
        let mut m = Motion::default();
        let screen = [0., 0., 4600., 910.];
        m.input(5, 2800., 460., 0.);
        m.sample(0., 96., screen);
        let mut counts = [0usize; 3];
        for i in 1..=150 {
            let t = i as f64 / 120.;
            m.input(0, 2800. - speed * t, 460., t);
            m.sample(t, 96., screen);
            match m.sample.clip {
                Clip::Walk => counts[0] += 1,
                Clip::Run => counts[1] += 1,
                Clip::Hop | Clip::Glide | Clip::Slide | Clip::Blink => counts[2] += 1,
                _ => (),
            }
        }
        if speed <= 80. {
            assert!(counts[0] > 18 && counts[1] == 0 && counts[2] == 0);
        } else {
            let minimum = if speed <= 150. { 36 } else { 90 };
            assert!(counts[1] > minimum && counts[2] == 0, "{speed}: {counts:?}");
        }
    }
}

#[test]
fn redirection_cancels_stale_contact_and_clicks_retarget() {
    for lock in [true, false] {
        let mut m = Motion {
            commands: lock,
            ..Default::default()
        };
        m.input(5, -1050., 270., 0.);
        m.sample(0., 96., SCREEN);
        m.input(1, -124., 350., 2.);
        m.input(2, -124., 350., 2.01);
        m.sample(2.02, 96., SCREEN);
        let mut landed = false;
        for i in 1..=600 {
            let t = 2.02 + i as f64 / 120.;
            if i == 15 {
                m.input(if lock { 3 } else { 0 }, -1120., 370., t);
            }
            let p = m.sample(t, 96., SCREEN);
            if m.sample.clip == Clip::Tap {
                assert!(lock);
                assert_eq!(p.actor, -1);
                assert_eq!(p.goal_x, -1120.);
                landed = true;
            }
        }
        assert_eq!(lock, landed);
        assert!(!m.walker.travel);
    }
}

#[test]
fn clicks_cannot_borrow_time_from_sleep() {
    let mut m = Motion::default();
    m.input(5, -1280., 70., 1.);
    let before = m.sample(21. + Clip::Sleep.duration(), 160., SCREEN);
    assert_eq!(before.next, -1.);
    m.input(3, -280., 325., 7140.);
    let order = m.sample(7140., 160., SCREEN);
    assert!((order.x - before.x).abs() < 0.001);
    assert!((order.y - before.y).abs() < 0.001);
    assert_eq!(order.hot_x, -280.);
    assert_eq!(order.advance, 1);
    assert!(order.pulse > 0.95);
    assert_eq!(m.sample.clip, Clip::Blink);
    assert!(!m.sample(7140.31, 160., SCREEN).x.is_nan());
    assert_eq!(m.sample(7163., 160., SCREEN).next, -1.);
}

#[test]
fn continuous_wheel_stays_on_the_floor_and_has_one_recovery() {
    for h in [32., 48., 96., 192., 320.] {
        for kind in [4, 7] {
            let mut m = Motion::default();
            let mut rig = Rig::default();
            let mut first = None;
            let mut second = None;
            let mut maximum = f64::NEG_INFINITY;
            let mut minimum = f64::INFINITY;
            for step in 0..=5000 {
                let t = step as f64 / 1000.;
                let changed = m.input(kind, -724., 242., t);
                assert_eq!(changed, step == 0);
                if step % 10 != 0 {
                    continue;
                }
                let p = m.sample(t, h, SCREEN);
                assert_eq!((p.hot_x, p.hot_y), (-724., 242.));
                assert_eq!(p.actor, if kind == 4 { 1 } else { -1 });
                if step >= 120 {
                    assert_eq!(m.sample.clip, Clip::Roll);
                    let pose = rig.pose(m.sample, t);
                    assert!(pose.motion[2] > 0.999);
                    assert!(m.sample.target[1] > 0.62);
                    if step == 120 {
                        first = Some(pose);
                    }
                    if step == 440 {
                        second = Some(pose);
                    }
                    if step > 2000 {
                        minimum = minimum.min(p.x);
                        maximum = maximum.max(p.x);
                    }
                }
            }
            // Half a turn must actually expose the opposite side of the
            // model. Moving a flat silhouette would fail this check.
            let (a, b) = (first.unwrap(), second.unwrap());
            let dot = (0..3)
                .map(|k| {
                    let j = 4 + HEAD * 12 + 4 * k + 2;
                    a.motion[j] * b.motion[j]
                })
                .sum::<f32>();
            assert!(dot < -0.65, "{dot}");
            assert!(maximum - minimum > h * 0.17);
            assert!(m.tumble.deadline() - 5. < 1.61);
            let mut rises = 0;
            let mut before = Clip::Roll;
            for step in 1..=165 {
                m.sample(5. + step as f64 / 100., h, SCREEN);
                if before != m.sample.clip && m.sample.clip == Clip::Rise {
                    rises += 1;
                }
                before = m.sample.clip;
                assert_ne!(before, Clip::Curl);
            }
            assert_eq!(rises, 1);
            assert!(!m.sample.clip.rolling());
        }
    }
}

#[test]
fn wheel_during_recovery_reuses_the_shoulder_and_clicks_interrupt() {
    for t in [1.275, 1.37, 1.54, 1.65] {
        let mut m = Motion::default();
        m.input(4, -610., 212., 0.);
        let first = m.sample(t, 160., SCREEN);
        assert_eq!(m.sample.clip, Clip::Rise);
        m.input(7, -610., 212., t);
        let second = m.sample(t, 160., SCREEN);
        assert_eq!(m.sample.clip, Clip::Curl);
        assert_eq!(first.actor, second.actor);
        assert!((first.x - second.x).hypot(first.y - second.y) < 0.00001);
        m.sample(t + 0.31, 160., SCREEN);
        assert_eq!(m.sample.clip, Clip::Roll);
        m.input(1, -610., 212., t + 0.32);
        assert_eq!(m.sample(t + 0.32, 160., SCREEN).clip, Clip::Kick as i32);
    }
}

#[test]
fn idle_beats_are_varied_interruptible_and_quiet_after_sleep() {
    for x in [-750., -65.] {
        let mut m = Motion::default();
        m.input(5, x, 341., 0.);
        let mut seen = [false; TRACKS.len()];
        for frame in 0..=550 {
            let t = frame as f64 / 25.;
            let p = m.sample(t, 128., SCREEN);
            assert_eq!(p.hot_x, x);
            assert!((0..168).contains(&p.frame));
            if !seen[p.clip as usize] && frame < 500 {
                let mut interrupted = Motion::default();
                interrupted.input(5, x, 341., 0.);
                interrupted.sample(t, 128., SCREEN);
                interrupted.input(3, x, 341., t + 0.001);
                interrupted.sample(t + 0.001, 128., SCREEN);
                assert_eq!(interrupted.sample.clip, Clip::Tap);
            }
            seen[p.clip as usize] = true;
        }
        for clip in [
            Clip::Peek,
            Clip::Stretch,
            Clip::Preen,
            Clip::Shuffle,
            Clip::Watch,
            Clip::Tilt,
            Clip::Sleep,
        ] {
            assert!(seen[clip as usize], "{clip:?}");
        }
        let p = m.sample(95., 128., SCREEN);
        assert_eq!(p.next, -1.);
        assert_eq!(p.advance, 0);
        m.input(0, x + 1., 341., 95.03);
        assert_eq!(m.sample(95.03, 128., SCREEN).clip, Clip::Wake as i32);
    }
}

#[test]
fn both_buttons_choose_the_closer_limb_and_latch_it_for_contact() {
    for button in [1, 3] {
        for side in [-1, 1] {
            let mut m = Motion::default();
            m.input(5, -730., 324., 0.);
            m.sample(0., 148., SCREEN);
            let [x, y] = m.walker.feet;
            let point = x + side as f64 * 148. * 0.205;
            m.input(button, point, -y, 1.);
            assert_eq!(m.sample(1., 148., SCREEN).actor, side);
            if button == 1 {
                m.input(2, point, -y, 1.005);
            }
            for i in 1..=20 {
                let t = 1. + i as f64 * 0.01;
                let x = point + 2.3 * (i as f64).sin();
                m.input(0, x, -y, t);
                let p = m.sample(t, 148., SCREEN);
                assert_eq!(p.actor, side);
                assert_eq!(p.hot_x, x);
                if i == if button == 1 { 14 } else { 9 } {
                    let pose = Rig::default().pose(m.sample, t);
                    let tip = if button == 1 {
                        pose.boot_tip(side as i8)
                    } else {
                        pose.wing_tip(side as i8)
                    };
                    let [tx, ty] = contact(m.sample);
                    assert!((tip[0] - tx).hypot(tip[1] - ty) * 148. < 0.01);
                }
            }
        }
    }
}

#[test]
fn speed_scales_with_the_gap_then_saturates() {
    let area = [-5200., -200., 0., 950.];
    let mut previous = 0.;
    for dx in [112., 180., 270., 400., 600., 900., 1350., 2100., 3400.] {
        let mut m = Motion::default();
        m.input(5, -4100., 330., 0.);
        m.sample(0., 96., area);
        m.input(0, -4100. + dx, 330., 1.);
        let mut top: f64 = 0.;
        for i in 0..=210 {
            m.sample(1. + i as f64 / 120., 96., area);
            top = top.max(m.walker.speed);
        }
        assert!(top > previous || (top - 96. * 3.24).abs() < 1e-8);
        assert!(top <= 96. * 3.24);
        previous = top;
    }
    assert!((previous - 96. * 3.24).abs() < 1e-8);
}

#[test]
fn eye_tracking_follows_hover_independently_of_the_order() {
    for direction in [-1., 1.] {
        let mut m = Motion {
            commands: true,
            ..Default::default()
        };
        m.input(5, -710., 306., 0.);
        let first = m.sample(0., 150., SCREEN);
        let x = -710. + direction * 386.;
        m.input(0, x, 390., 0.09);
        let p = m.sample(0.09, 150., SCREEN);
        assert_eq!((p.x, p.y), (first.x, first.y));
        assert_eq!((p.goal_x, p.hot_x), (-710., x));
        let pose = Rig::default().pose(m.sample, 0.09);
        for eye in GAZE {
            let shift = |row| {
                pose.motion[4 + eye * 12 + row * 4 + 3] - pose.motion[4 + HEAD * 12 + row * 4 + 3]
            };
            let across = pose.view[0] * shift(0usize) + pose.view[1] * shift(2usize);
            assert!(across * direction as f32 > 0.002, "{across}");
        }
    }
}

#[test]
fn composition_moves_the_body_and_keeps_the_order_and_hotspot() {
    for h in [32., 48., 96., 160., 320.] {
        let mut m = Motion {
            commands: true,
            ..Default::default()
        };
        m.input(5, -710., 304., 0.);
        m.sample(0., h, SCREEN);
        m.reserve_text(Some([-798., 150., -360., 349.]));
        let p = m.sample(0.01, h, SCREEN);
        assert_eq!(p.hidden & 6, 6);
        for i in 1..=300 {
            let t = 0.01 + i as f64 / 120.;
            m.input(0, -1125., 212., t);
            let q = m.sample(t, h, SCREEN);
            assert_eq!((q.hot_x, q.hot_y), (-1125., 212.));
            assert_eq!((q.goal_x, q.goal_y), (-710., 304.));
            assert_eq!(q.guide, 0.);
            if i >= 240 {
                assert_eq!(q.hidden, 2, "{h}");
                assert_eq!(q.advance, 0);
            }
        }
        m.reserve_text(None);
        m.sample(2.55, h, SCREEN);
        let resumed = m.sample(5., h, SCREEN);
        assert_eq!(resumed.hidden, 0);
        assert_eq!(m.destination(), [-710., 304.]);
        assert!(m.walker.distance < h * 0.387);
        assert!(!m.sample.clip.striking());
    }
}

#[test]
fn writing_fails_closed_in_a_tiny_view_and_ignores_invalid_bounds() {
    let mut m = Motion::default();
    let area = [-1420., -510., -1320., -410.];
    m.input(5, -1360., -460., 0.);
    m.sample(0., 320., area);
    m.reserve_text(Some(area));
    assert_eq!(m.sample(0.1, 320., area).hidden, 7);
    for r in [
        [f64::NAN, 0., 0., 1.],
        [5., 5., 4., 4.],
        [-1100., -9., -800., 210.],
    ] {
        m.reserve_text(Some(r));
        assert_eq!(m.sample(0.2, 320., area).hidden, 0);
    }
}

#[test]
fn the_subframe_ground_shift_reaches_the_whole_rolling_rig() {
    // All joints must receive the same downward correction, even when the
    // support point moves from a boot to one side of the bonnet.
    let mut largest = f32::default();
    let mut count = 0;
    for side in [-1, 1] {
        for clip in [Clip::Curl, Clip::Roll, Clip::Rise] {
            for i in 0..TRACKS[clip as usize].1 {
                for step in 1..=32 {
                    let age = (i as f64 + step as f64 / 33.) / FPS;
                    let sample = Sample {
                        clip,
                        age,
                        side,
                        actor: side,
                        ..Default::default()
                    };
                    let (a, b, f) = clip.indices(side, age);
                    let corrected = Rig::default().pose(sample, 0.);
                    let gap = ground_gap(a, f);
                    largest = largest.max(gap);
                    let mut authored = Pose {
                        view: corrected.view,
                        motion: std::array::from_fn(|p| {
                            value(a, p) + (value(b, p) - value(a, p)) * f
                        }),
                    };
                    // Eyelashes follow the stepped blink, not a weighted
                    // average of open and closed face translations.
                    authored.motion[1] = value(if f >= 0.5 { b } else { a }, 1);
                    authored.eyelids();
                    for j in 0..JOINTS {
                        let p = 4 + j * 12 + 7;
                        assert!(
                            (corrected.motion[p] - authored.motion[p] + gap).abs() < 0.000002,
                            "{j} {clip:?}"
                        );
                    }
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 2112);
    assert!((0.017..0.018).contains(&largest));
}

#[test]
fn high_frequency_mixed_wheel_input_remains_bounded() {
    let mut m = Motion::default();
    let mut last = None::<Output>;
    for i in 0..50000 {
        let t = i as f64 / 4000.;
        let kind = if i % 113 < 55 { 4 } else { 7 };
        m.input(kind, -701., 370., t);
        if i % 20 != 0 {
            continue;
        }
        let current = m.sample(t, 160., SCREEN);
        if let Some(p) = last {
            // The faster 120 ms drop travels further vertically than the spin.
            let delta = (current.x - p.x).hypot(current.y - p.y);
            assert!(delta < if t < 0.12 { 2.65 } else { 2.5 }, "{t} {delta}");
        }
        assert_eq!(current.actor, 1);
        assert!(m.tumble.deadline() - t < 1.67);
        last = Some(current);
    }
    m.sample(15., 160., SCREEN);
    assert!(!m.sample.clip.rolling());
    assert_eq!(
        m.sample(m.active + 20. + Clip::Sleep.duration(), 160., SCREEN)
            .next,
        -1.
    );
}

#[test]
fn wheel_interrupts_both_buttons_drag_idle_and_sleep_without_a_queue() {
    for k in [1, 3, 5, 8, 9, 10] {
        let mut m = Motion::default();
        let mut rig = Rig::default();
        m.input(k, -700., 350., 0.);
        m.sample(0.06, 160., SCREEN);
        let before = rig.pose(m.sample, 0.06);
        assert!(m.input(4, -700., 350., 0.07));
        let p = m.sample(0.07, 160., SCREEN);
        let now = rig.pose(m.sample, 0.07);
        assert_eq!(p.clip, Clip::Curl as i32);
        assert!(m.sample.age >= 0.069 && now.motion[2] > 0.07);
        assert!((now.motion[4 + 1] - before.motion[4 + 1]).abs() > 0.05);
        assert_eq!(p.pulse, 0.);
        if k == 1 {
            m.input(2, -700., 350., 0.08);
        }
        m.sample(0.191, 160., SCREEN);
        assert_eq!(m.sample.clip, Clip::Roll);
        assert!(m.input(7, -700., 350., 0.23));
        let p = m.sample(0.23, 160., SCREEN);
        assert_eq!((p.hot_x, p.hot_y), (-700., 350.));
        assert_eq!(p.clip, Clip::Roll as i32);
        assert!(!m.input(7, -700., 350., 0.24));
    }
    let mut m = Motion::default();
    m.input(1, -700., 350., 0.);
    m.sample(0.12, 160., SCREEN);
    m.input(0, -656., 321., 0.15);
    m.sample(0.22, 160., SCREEN);
    assert_eq!(m.sample.clip, Clip::Hold);
    m.input(7, -656., 321., 0.23);
    m.sample(0.23, 160., SCREEN);
    assert!(m.held && m.drag);
    assert_eq!(m.sample.clip, Clip::Curl);
    m.input(2, -656., 321., 0.28);
    m.sample(0.40, 160., SCREEN);
    assert_eq!(m.sample.clip, Clip::Roll);
    assert!(!m.held && !m.drag);
    m.sample(22.5, 160., SCREEN);
    assert_eq!(m.sample.clip, Clip::Sleep);
    let s = m.sample.performer();
    m.input(4, -656., 321., 22.51);
    m.sample(22.51, 160., SCREEN);
    assert_eq!((m.sample.clip, m.sample.actor), (Clip::Roll, s));
}

#[test]
fn rest_on_one_shoulder_then_resume_or_get_up_only_once() {
    for side in [4, 7] {
        let mut m = Motion::default();
        m.input(side, -700., 350., 0.);
        let at = m.sample(0.761, 160., SCREEN);
        assert_eq!(m.sample.clip, Clip::Roll);
        assert_eq!(at.advance, 0);
        assert!((at.next - 0.499).abs() < 1e-6);
        for i in 1..50 {
            let p = m.sample(0.76 + i as f64 * 0.01, 160., SCREEN);
            assert_eq!(p.advance, 0);
            assert_eq!((p.x, p.y, p.effect), (at.x, at.y, at.effect));
        }
        let mut m = Motion::default();
        m.input(side, -700., 350., 0.);
        let p = m.sample(1.13, 160., SCREEN);
        assert!(m.input(11 - side, -700., 350., 1.13));
        let q = m.sample(1.13, 160., SCREEN);
        assert_eq!((q.clip, q.actor), (Clip::Roll as i32, p.actor));
        assert_eq!(q.advance, 1);
        assert!((p.x - q.x).hypot(p.y - q.y) < 0.00001);
        m.sample(2.28, 160., SCREEN);
        assert_eq!(m.sample.clip, Clip::Rise);
        m.sample(2.68, 160., SCREEN);
        assert!(!m.sample.clip.rolling());
    }
}

#[test]
fn compass_has_no_front_camera_bias_and_waits_for_a_quiet_stop() {
    for i in 0..32 {
        let a = i as f32 * std::f32::consts::TAU / 32.;
        let mut rig = Rig::default();
        let s = Sample {
            clip: Clip::Run,
            actor: 1,
            side: 1,
            heading: a,
            guided: true,
            ..Default::default()
        };
        let p = rig.pose(s, 0.);
        assert!((p.view[0] - a.cos()).abs() < 1e-5 && (p.view[1] - a.sin()).abs() < 1e-5);
        assert!((p.view[2] - iso::COS as f32).abs() < 1e-6);
        assert!((p.view[3] - iso::SIN as f32).abs() < 1e-6);
    }
    for h in [48., 96., 160., 288.] {
        let mut m = Motion::default();
        let mut rig = Rig::default();
        m.input(5, -700., 16., 0.);
        m.sample(0., h, SCREEN);
        m.input(0, -700., 555., 0.1);
        let mut arrived = None;
        let mut look = false;
        for i in 0..660 {
            let t = 0.1 + i as f64 / 60.;
            m.sample(t, h, SCREEN);
            let p = rig.pose(m.sample, t);
            if m.sample.clip == Clip::Land && arrived.is_none() {
                arrived = m.walker.arrived;
            }
            if let Some(at) = arrived {
                let age = t - at;
                if age < 1.02 {
                    assert!(
                        m.sample.coasting && p.view[0] < -0.99,
                        "{age}: {:?}",
                        p.view
                    );
                    assert_eq!(m.sample.atlas_index(), 159);
                } else if age > 1.92 && age < 2.54 {
                    look = true;
                    assert!(p.view[0] > 0.69 && m.sample.clip == Clip::Glance);
                }
            }
        }
        assert!(look);
    }
}

#[test]
fn marble_moves_twice_under_the_same_wing_and_returns_on_any_real_input() {
    for size in [32., 48., 96., 160., 320.] {
        for x in [-750., -size * 0.72] {
            let mut m = Motion::default();
            let mut rig = Rig::default();
            m.input(5, x, 350., 0.);
            m.sample(0., size, SCREEN);
            let mut pulses = 0;
            let mut tugging = false;
            for k in 0..=210 {
                let t = 2.76 + 1.68 * k as f64 / 210.;
                let p = m.sample(t, size, SCREEN);
                let pose = rig.pose(m.sample, t);
                let marble = m.sample.marble;
                assert_eq!((p.hot_x, p.hot_y, p.goal_x, p.goal_y), (x, 350., x, 350.));
                assert!(p.ball_x.hypot(p.ball_y) < 7.);
                let pulled = p.ball_x * (m.sample.side as f32) < -0.75;
                if pulled && !tugging {
                    pulses += 1;
                }
                tugging = pulled;
                if marble.grip > 0.9999 {
                    let [a, b] = pose.wing_tip(m.sample.performer());
                    let [tx, ty] = contact(m.sample);
                    let error = (a - tx).hypot(b - ty);
                    assert!(error < 0.006, "{size} {x} {t} {error}");
                }
            }
            assert_eq!(pulses, 2);
        }
    }
    for kind in [0, 1, 3, 4, 5, 7, 8, 9, 10] {
        let mut m = Motion::default();
        m.input(5, -500., 330., 0.);
        m.sample(0., 160., SCREEN);
        let p = m.sample(3.45, 160., SCREEN);
        assert!(p.ball_x.abs() > 2.);
        m.input(kind, -499., 330., 3.451);
        let q = m.sample(3.451, 160., SCREEN);
        assert_eq!((q.ball_x, q.ball_y, q.squash), (0., 0., 0.));
        assert_eq!(q.hot_x, -499.);
        assert_ne!(m.sample.clip, Clip::Tug);
    }
}

#[test]
fn no_ball_game_while_writing_when_hidden_or_at_a_remote_order() {
    for mode in 0..3 {
        let mut m = Motion::default();
        m.input(5, -500., 330., 0.);
        m.sample(0., 160., SCREEN);
        match mode {
            0 => m.hide_marble = true,
            1 => m.reserve_text(Some([-980., 106., -770., 201.])),
            _ => {
                m.commands = true;
                m.input(0, -890., 560., 0.001);
            }
        }
        for i in 1..=500 {
            let p = m.sample(i as f64 * 0.04, 160., SCREEN);
            assert_ne!(m.sample.clip, Clip::Tug);
            assert_eq!((p.ball_x, p.ball_y, p.squash), (0., 0., 0.));
        }
    }
}

#[test]
fn folded_sleep_and_wake_share_the_same_bones_and_hotspot() {
    for h in [32., 96., 192., 320.] {
        for x in [-600., -h * 0.82] {
            let mut m = Motion::default();
            let mut rig = Rig::default();
            m.input(5, x, 260., 0.);
            for i in 0..=550 {
                let t = i as f64 * 0.04;
                m.sample(t, h, SCREEN);
                rig.pose(m.sample, t);
            }
            let p = m.sample(22.5, h, SCREEN);
            let sleep = rig.pose(m.sample, 22.5);
            assert!(p.next < 0. && sleep.motion[2] > 0.999);
            assert!((m.sample.target[1] - 0.65).abs() < 0.0001);
            m.input(5, x, 260., 22.51);
            let q = m.sample(22.51, h, SCREEN);
            assert_eq!(m.sample.clip, Clip::Wake);
            let wake = rig.pose(m.sample, 22.51);
            assert!((p.x - q.x).hypot(p.y - q.y) < 1e-5);
            for (a, b) in sleep.motion.iter().zip(wake.motion) {
                assert!((*a - b).abs() < 1e-5);
            }
        }
    }
    let mut m = Motion::default();
    m.input(5, 180., 370., 0.);
    m.sample(22., 320., [0., 0., 301., 640.]);
    assert!(m.sample.body_x.is_finite());
}

#[test]
fn the_entire_desktop_shares_one_isometric_camera() {
    let a = iso::project([1., 0., 0.]);
    let b = iso::project([0., 0., 1.]);
    let c = iso::project([0., 1., 0.]);
    for ray in [a, b, c] {
        assert!((ray[0].hypot(ray[1]) - iso::COS).abs() < 1e-12);
    }
    for (p, q) in [(a, b), (b, c), (c, a)] {
        assert!((p[0] * q[0] + p[1] * q[1] + 1. / 3.).abs() < 1e-12);
    }
    for u in [-5123.789, -709., 0., 121.5, 12080.25] {
        for v in [-1382., -3.25, 0., 422., 4667.] {
            for y in [0., 5.6, 9.198, 20.5, 320.] {
                let [x, z] = [u, v];
                let projected = iso::project([x, y, z]);
                let p = iso::unproject(projected, y);
                assert!((p[0] - x).hypot(p[2] - z) < 1e-10);
                let foot = iso::project([x, 0., z]);
                assert!((iso::contact_y(projected[1], y) - foot[1]).abs() < 1e-10);
            }
        }
    }
}

#[test]
fn red_ball_rolls_without_slipping_in_both_floor_axes() {
    let mut spin = marble::Spin::default();
    let r = marble::radius(96.);
    let half = std::f64::consts::PI * r;
    assert_eq!(spin.follow([0., 0.], r), [0., 0., 0., 1.]);
    let q = spin.follow([half, 0.], r);
    assert!((q[2] + 1.).abs() < 1e-6 && q[3].abs() < 1e-6);
    let q = spin.follow([0., 0.], r);
    assert!((q[3] - 1.).abs() < 1e-6);
    let q = spin.follow([0., half * iso::SIN], r);
    assert!((q[0] - 1.).abs() < 1e-6 && q[3].abs() < 1e-6);
    assert_eq!(q, spin.follow([0., half * iso::SIN], r));
    for n in 0..10000 {
        let q = spin.follow([(n % 745) as f64, (n % 423) as f64], r);
        assert!((q.iter().map(|x| x * x).sum::<f32>() - 1.).abs() < 2e-6);
    }
}

#[test]
fn intercept_is_based_on_the_gap_between_footholds_not_a_pixel_threshold() {
    let field = [-5000., -3800., 5100., 4200.];
    for size in [32., 48., 96., 192., 320.] {
        for event in [1, 3] {
            for gap in [0., 0.15, 0.161, 0.63, 1.449, 1.451, 7.8] {
                for along_x in [true, false] {
                    let mut m = Motion::default();
                    m.input(5, 0., 0., 0.);
                    let p = m.sample(0., size, field);
                    let (x, y) = if along_x {
                        (-gap * size, 0.)
                    } else {
                        (0., gap * size * iso::SIN)
                    };
                    m.input(event, x, y, 0.3);
                    if event == 1 {
                        m.input(2, x, y, 0.301);
                    }
                    let first = m.sample(0.301, size, field);
                    let strike = if event == 1 { Clip::Kick } else { Clip::Tap };
                    let want = if gap <= 0.16 {
                        strike
                    } else if gap <= 1.45 {
                        Clip::Slide
                    } else {
                        Clip::Blink
                    };
                    assert_eq!(m.sample.clip, want, "{gap} {size} {along_x}");
                    assert!(first.pulse > 0.98);
                    assert_eq!((first.hot_x, first.hot_y), (x, y));
                    let mut previous = 0.;
                    let mut first_hit = None;
                    let mut peak: f32 = 0.;
                    for step in 1..=144 {
                        let t = 0.3 + step as f64 / 240.;
                        let frame = m.sample(t, size, field);
                        let d = iso::distance([p.x, p.y], [frame.x, frame.y]) / size;
                        assert_eq!((frame.hot_x, frame.hot_y), (x, y));
                        if m.sample.clip == Clip::Slide {
                            assert!(d + 1e-10 >= previous && d <= gap + 1e-8);
                            assert!((d - previous) < 0.077);
                            assert_eq!((frame.echo, frame.opacity), (0., 1.));
                            previous = d;
                        } else if m.sample.clip == Clip::Blink {
                            let expected = if t < 0.39 { 0. } else { gap };
                            assert!((d - expected).abs() < 1e-7, "{t} {d} {expected}");
                            assert!((frame.echo_x as f64 - p.x - size * 0.75).abs() < 1e-4);
                            peak = peak.max(frame.echo);
                        } else if m.sample.clip == strike {
                            first_hit.get_or_insert(t);
                            assert_eq!((frame.opacity, frame.echo), (1., 0.));
                        }
                    }
                    let delay = first_hit.unwrap() - 0.3;
                    match want {
                        Clip::Blink => assert!((0.24..0.245).contains(&delay) && peak > 0.999),
                        Clip::Slide => {
                            assert!((0.165..0.295).contains(&delay) && previous > 0.997 * gap)
                        }
                        _ => assert!(delay < 0.005),
                    }
                }
            }
        }
    }
}

#[test]
fn wheel_interrupts_both_shortcuts_with_no_delayed_strike() {
    for gap in [0.59, 1.42, 5.] {
        for event in [1, 3] {
            for elapsed in [0.03, 0.11, 0.16] {
                let mut m = Motion::default();
                let x = -520. - 96. * gap;
                m.input(5, -520., 250., 0.);
                m.sample(0., 96., SCREEN);
                m.input(event, x, 250., 1.);
                if event == 1 {
                    m.input(2, x, 250., 1.001);
                }
                m.sample(1. + elapsed, 96., SCREEN);
                assert!(matches!(m.sample.clip, Clip::Blink | Clip::Slide));
                m.input(4, x, 250., 1. + elapsed);
                for i in 0..300 {
                    let out = m.sample(1. + elapsed + i as f64 / 60., 96., SCREEN);
                    if i == 0 {
                        assert_eq!(m.sample.clip, Clip::Curl);
                    }
                    assert_eq!((out.echo, out.opacity), (0., 1.));
                    assert!(!m.sample.clip.striking() && m.walker.shortcut.is_none());
                }
            }
        }
    }
}

#[test]
fn coalesced_press_and_release_start_at_arrival_even_after_a_late_display() {
    for (dt, clip) in [(0.131, Clip::Blink), (0.27, Clip::Kick), (0.70, Clip::Kick)] {
        let mut m = Motion::default();
        m.input(5, -800., 300., 0.);
        m.sample(0., 96., SCREEN);
        m.input(1, -310., 300., 4.);
        m.input(2, -310., 300., 4.005);
        let q = m.sample(4. + dt, 96., SCREEN);
        assert_eq!(m.sample.clip, clip);
        assert!((q.x + 72. + 310.).abs() < 31.);
        if clip == Clip::Kick {
            assert!((m.sample.age - (dt - 0.24)).abs() < 1e-8);
        }
    }
}

// A second button press may change the landing attack. It cannot rewind
// the slide or leave the character indefinitely charging a warp.
#[test]
fn repeated_orders_preserve_the_trip_and_retrigger_the_requested_limb() {
    for (dx, approach) in [(84., Clip::Slide), (463., Clip::Blink)] {
        for commands in [false, true] {
            let mut m = Motion {
                commands,
                ..Default::default()
            };
            m.input(5, -450., 400., 0.);
            let start = m.sample(0., 96., SCREEN);
            let x = -450. - dx;
            let mut changed = false;
            for step in 0..=96 {
                let t = 1. + step as f64 / 240.;
                if step <= 40 && step % 8 == 0 {
                    let k = if step == 40 { 3 } else { 1 };
                    m.input(k, x, 400., t);
                    if k == 1 {
                        m.input(2, x, 400., t + 0.0001);
                    }
                }
                let s = m.sample(t + 0.0002, 96., SCREEN);
                assert_eq!((s.hot_x, s.hot_y), (x, 400.));
                if step == 0 {
                    assert_eq!(m.sample.clip, approach);
                }
                if step <= 40 && step % 8 == 0 {
                    assert!(s.pulse > 0.995);
                }
                if approach == Clip::Blink && step >= 22 {
                    assert!((s.x - start.x + dx).abs() < 0.001, "Warp restarted at {t}");
                }
                if m.sample.clip == Clip::Tap {
                    assert!((40..=96).contains(&step));
                    changed = true;
                }
                assert_ne!(m.sample.clip, Clip::Kick);
            }
            assert!(changed);
            assert_eq!(m.walker.trips, 1);
        }
    }
}

#[test]
fn in_place_strikes_use_the_pose_clock_only() {
    for k in [1, 3] {
        let mut m = Motion::default();
        m.input(5, -355., 372., 0.);
        let first = m.sample(0., 96., SCREEN);
        m.input(k, -355., 372., 1.);
        for step in 0..7 {
            let hit = m.sample(1. + step as f64 / 25., 96., SCREEN);
            assert!(m.sample.clip.striking());
            assert_eq!((hit.x, hit.y), (first.x, first.y));
            assert_eq!(hit.advance, 0);
            assert!(hit.next > 0. && hit.next <= FRAME);
        }
    }
}

fn writing_line(m: &mut Motion, x: f64, y: f64, t: f64) {
    m.note_typing(t);
    m.watch_text([x - 82., y - 154., x + 354., y + 37.], [x, y], t);
}

#[test]
fn writing_follows_the_caret_across_lines_without_returning_to_the_mouse() {
    for h in [32., 48., 96., 139., 192., 320.] {
        for commands in [false, true] {
            let mut m = Motion {
                commands,
                ..Default::default()
            };
            m.input(1, -915., 491., 0.);
            m.input(2, -915., 491., 0.008);
            m.sample(0.01, h, SCREEN);
            let mut caret = [-915., 491.];
            let mut previous = None;
            let mut changes = 0;
            for step in 1..=2700 {
                let t = step as f64 / 60.;
                if step == 1 || step % 10 == 0 {
                    let i = step / 10;
                    caret = [-915. + (i % 65) as f64 * 7., 491. - (i / 65) as f64 * 26.];
                    writing_line(&mut m, caret[0], caret[1], t);
                }
                let p = m.sample(t, h, SCREEN);
                assert_eq!([p.hot_x, p.hot_y], [-915., 491.]);
                assert_eq!(m.destination(), [-915., 491.]);
                let eye = m.sample.gaze.expect("typing gaze");
                assert!(((m.sample.body_x + eye[0]) * h - caret[0]).abs() < 1e-6);
                assert!((-(m.sample.body_y + eye[1]) * h - caret[1]).abs() < 1e-6);
                assert_eq!(p.pulse, 0.);
                assert_eq!(p.guide, 0.);
                assert!(!m.sample.clip.striking() && !m.sample.clip.napping());
                assert!(!matches!(
                    m.sample.clip,
                    Clip::Tug | Clip::Glance | Clip::Slide
                ));
                if t >= 3.2 {
                    assert_eq!(
                        p.hidden & 1,
                        0,
                        "h={h}, t={t}, caret={caret:?}, station={:?}",
                        m.station
                    );
                    assert!(iso::distance(m.walker.feet, [-915., -491.]) > h * 0.55);
                    assert_eq!(p.advance, 0, "h={h}, t={t}, caret={caret:?}");
                }
                if previous != m.station {
                    changes += 1;
                }
                previous = m.station;
            }
            assert!(changes <= 2, "Moved {changes} times at size {h}");
            let sleep = m.sample(68., h, SCREEN);
            assert!(sleep.next < 0. && sleep.hidden & 1 == 0);
            let feet = m.walker.feet;
            m.note_typing(95.);
            let wake = m.sample(95., h, SCREEN);
            assert_eq!(wake.clip, Clip::Wake as i32);
            assert_eq!(m.walker.feet, feet);
            m.reserve_text(None);
            m.sample(95.2, h, SCREEN);
            let resumed = m.sample(99., h, SCREEN);
            assert_eq!(m.sample.gaze.is_some(), commands);
            assert!(!m.sample.reading && resumed.hidden == 0);
            assert!(m.walker.distance < h * 0.17);
            assert!(!m.sample.clip.striking());
        }
    }
}

#[test]
fn writing_keeps_the_order_and_gaze_separate_and_turns_the_head() {
    let mut m = Motion {
        commands: true,
        ..Default::default()
    };
    m.input(5, -1250., 300., 0.);
    m.sample(0., 139., SCREEN);
    m.input(0, -1208., 188., 0.01);
    writing_line(&mut m, -555., 440., 0.02);
    m.sample(0.02, 139., SCREEN);
    for i in 1..=180 {
        m.sample(0.02 + i as f64 / 60., 139., SCREEN);
    }
    let feet = m.walker.feet;
    assert!(feet[0] < -555.);
    let mut eyes = [0.; 2];
    let mut head = [0.; 2];
    for (i, y) in [536., 340.].into_iter().enumerate() {
        let t = 3.1 + i as f64;
        writing_line(&mut m, -555., y, t);
        m.sample(t, 139., SCREEN);
        assert!(m.sample.gaze.unwrap()[0] > 0.);
        assert!(m.sample.target[0] < 0.);
        assert_eq!(m.walker.feet, feet);
        assert_eq!(m.hot, [-1208., 188.]);
        assert_eq!(m.destination(), [-1250., 300.]);
        let mut sample = m.sample;
        sample.age = 0.16;
        let pose = Rig::default().pose(sample, t);
        let h = 4 + HEAD * 12;
        let j = 4 + GAZE[0] * 12;
        head[i] = pose.motion[h + 6];
        eyes[i] = (0..3)
            .map(|k| {
                pose.motion[h + 4 * k + 1]
                    * (pose.motion[j + 4 * k + 3] - pose.motion[h + 4 * k + 3])
            })
            .sum::<f32>();
    }
    assert!(head[0] > head[1] + 0.08, "{head:?}");
    assert!(eyes[0] > eyes[1] + 0.001, "{eyes:?}");
}

#[test]
fn writing_station_fits_screen_corners_and_never_oscillates() {
    for h in [32., 48., 96., 139., 256., 320.] {
        for x in [-1438., -1320., -720., -55., -2.] {
            for y in [-190., -35., 300., 889.] {
                let mut m = Motion::default();
                m.input(5, x, y, 0.);
                m.sample(0., h, SCREEN);
                let l = (x - 82.).clamp(-1440., -436.);
                let b = if y < -40. { y - 37. } else { y - 154. };
                m.watch_text([l, b.min(y - 1.), l + 436., b + 191.], [x, y], 0.01);
                for i in 1..=300 {
                    let p = m.sample(i as f64 / 60., h, SCREEN);
                    if i >= 240 {
                        assert_eq!(p.hidden, 6, "h={h} x={x} y={y} station={:?}", m.station);
                        assert_eq!(p.advance, 0);
                    }
                }
            }
        }
    }
}

#[test]
fn writing_eyes_move_before_the_hood_and_late_keys_do_not_move_the_pointer() {
    // Freeze the authored breathing track to isolate the two IK responses.
    let mut rig = Rig::default();
    let mut reader = Sample {
        clip: Clip::Rest,
        age: 0.16,
        side: 1,
        actor: 1,
        target: [-1.6, -0.6],
        gaze: Some([3.8, 0.42]),
        reading: true,
        guided: true,
        ..Default::default()
    };
    let first = rig.pose(reader, 1.);
    reader.gaze = Some([0.72, 1.3]);
    let second = rig.pose(reader, 1.04);
    let settled = rig.pose(reader, 1.85);
    let head = 4 + HEAD * 12;
    let eye = 4 + GAZE[0] * 12;
    let local_y = |pose: Pose| {
        let v = pose.motion;
        (0..3)
            .map(|k| v[head + 4 * k + 1] * (v[eye + 4 * k + 3] - v[head + 4 * k + 3]))
            .sum::<f32>()
    };
    let turn = |p: Pose| p.motion[head + 6];
    let fraction = (turn(second) - turn(first)) / (turn(settled) - turn(first));
    assert!((0.20..0.55).contains(&fraction), "{fraction}");
    assert!(local_y(second) < local_y(first) - 0.003);
    assert!(
        (local_y(second) - local_y(first)).abs() > (local_y(settled) - local_y(first)).abs() * 0.72
    );

    let mut m = Motion::default();
    m.input(5, -310., 120., 0.);
    m.sample(0., 139., SCREEN);
    writing_line(&mut m, -460., 360., 1.);
    m.note_typing(9.);
    m.note_typing(2.);
    m.note_typing(f64::NAN);
    let p = m.sample(22., 139., SCREEN);
    assert_eq!(m.active, 9.);
    assert_eq!([p.hot_x, p.hot_y], [-310., 120.]);
    assert!(m.sample.reading && !m.sample.clip.napping());
}

#[test]
fn moving_out_of_sleep_pushes_up_before_running_and_keeps_hotspot_live() {
    for h in [32., 48., 139., 320.] {
        let mut m = Motion::default();
        m.input(5, -950., 380., 0.);
        let rest = m.sample(30., h, SCREEN);
        assert!(rest.next < 0.);
        let mut saw_step = false;
        let mut last_down = 1.;
        for i in 0..=50 {
            let t = 31. + i as f64 / 100.;
            let x = -410. + i as f64;
            m.input(0, x, 415., t);
            let p = m.sample(t, h, SCREEN);
            assert_eq!([p.hot_x, p.hot_y], [x, 415.]);
            if i == 0 {
                assert!((rest.x - p.x).hypot(rest.y - p.y) < 0.001);
            }
            if m.sample.clip == Clip::Wake {
                assert!(!saw_step);
                let down = Clip::Wake.recline(m.sample.age);
                assert!(down <= last_down + 1e-6);
                last_down = down;
            } else if m.sample.clip.moving() {
                assert!(i >= 25 && last_down < 0.02);
                saw_step = true;
            }
        }
        assert!(saw_step);
        // At 32 points the same screen trip spans over 18 body lengths.
        for i in 1..=600 {
            let frame = m.sample(31.5 + i as f64 / 60., h, SCREEN);
            if frame.advance == 0 {
                break;
            }
        }
        assert!(
            !m.walker.travel && m.walker.distance < h * 0.17,
            "height {h} distance {}",
            m.walker.distance
        );
    }
}

#[test]
fn an_interrupted_nap_recovers_from_the_current_tilt() {
    for n in 0..=100 {
        let mut m = Motion::default();
        m.input(5, -730., 334., 0.);
        m.sample(0., 139., SCREEN);
        let t = 20. + Clip::Sleep.duration() * (n as f64 / 100.);
        let a = m.sample(t, 139., SCREEN);
        let before = Clip::Sleep.recline(m.sample.age);
        m.input(5, -730., 334., t);
        let b = m.sample(t, 139., SCREEN);
        assert_eq!(m.sample.clip, Clip::Wake);
        assert!((before - Clip::Wake.recline(m.sample.age)).abs() < 1e-6);
        assert!((a.x - b.x).hypot(a.y - b.y) < 0.001);
    }
}

#[test]
fn ball_size_is_independent_of_character_height_and_input() {
    for diameter in [1., 8., 21., 48., 64., 320.] {
        let mut m = Motion::default();
        m.set_ball_diameter(diameter);
        m.input(5, -860.25, 441.75, 0.);
        let radius = diameter.clamp(8., 64.) * 0.5;
        let mut rig = Rig::default();
        for (i, h) in [32., 139., 320., 48., 96.].into_iter().enumerate() {
            let t = 5. * i as f64;
            for k in [0, 1, 2, 3, 4, 10, 11] {
                let t = t + 0.015 * k as f64;
                m.input(k, -860.25, 441.75, t);
                let p = m.sample(t, h, SCREEN);
                assert_eq!(p.radius, radius as f32);
                assert_eq!([p.hot_x, p.hot_y], [-860.25, 441.75]);
                assert!((m.sample.radius * h - radius).abs() < 1e-6);
                assert!(rig.pose(m.sample, t).motion.iter().all(|n| n.is_finite()));
            }
        }
        m.set_ball_diameter(0.);
        let auto = m.sample(38., 139., SCREEN);
        assert_eq!(auto.radius, marble::radius(139.) as f32);
    }
}

#[test]
fn spaced_wheel_ticks_keep_turning_without_pauses_or_a_backlog() {
    for direction in [4, 7] {
        for gap in [0.075, 0.12, 0.18, 0.23, 0.31, 0.425, 0.57, 0.644, 0.72] {
            let mut m = Motion::default();
            let mut tick = 0.;
            let mut phase = None;
            let mut last_input = 0.;
            for i in 0..=1800 {
                let t = i as f64 / 120.;
                if t + 1e-8 >= tick {
                    m.input(direction, -728., 314., t);
                    last_input = t;
                    tick += gap;
                }
                let p = m.sample(t, 132., SCREEN);
                assert_eq!((p.hot_x, p.hot_y), (-728., 314.));
                if t < 0.125 {
                    continue;
                }
                assert_eq!(m.sample.clip, Clip::Roll, "gap {gap} at {t}");
                assert_eq!(p.advance, 1, "gap {gap} at {t}");
                if let Some(last) = phase {
                    let step =
                        (m.sample.age - last + Clip::Roll.duration()) % Clip::Roll.duration();
                    assert!(
                        step > 0.002 && step < 0.02,
                        "phase jump or stall {step} at {t} gap {gap}"
                    );
                }
                phase = Some(m.sample.age);
            }
            assert!(m.tumble.deadline() - last_input < 2.21);
            m.sample(last_input + 2.21, 132., SCREEN);
            assert!(!m.sample.clip.rolling());
        }
    }
}

#[test]
fn marble_pulls_both_sleeves_into_a_scramble_and_keeps_the_hotspot() {
    for h in [32., 48., 96., 132., 192., 320.] {
        for hz in [25., 60., 120.] {
            let mut m = Motion::default();
            m.set_ball_diameter(19.);
            let mut rig = Rig::default();
            m.input(1, -850., 320., 0.);
            m.sample(0.06, h, SCREEN);
            let mut release = [0.; 2];
            let mut held = [0.; 2];
            let mut boot = None;
            let mut alternating = false;
            for step in 1..=hz as i32 {
                let t = step as f64 / hz;
                let x = -850. + (540. * t).min(0.86 * h);
                let y = 320. + (t - 0.60).max(0.) * h * 1.6;
                m.input(0, x, y, t);
                let out = m.sample(t, h, SCREEN);
                let pose = rig.pose(m.sample, t);
                assert_eq!((out.hot_x, out.hot_y), (x, y));
                assert_eq!((out.ball_x, out.ball_y), (0., 0.));
                assert_eq!(m.sample.clip, Clip::Hold);
                assert!(pose.motion.iter().all(|e| e.is_finite()));
                if t > 0.81 {
                    assert!(
                        m.sample.target[1] < iso::FLOOR - 0.05,
                        "moving up {h} {hz} {t}"
                    );
                    assert!(m.sample.pull > 0.67);
                    assert!(
                        m.sample.heading.cos() < -0.5,
                        "heading for {h} {hz} {t} was {}",
                        m.sample.heading
                    );
                    let height = pose.motion[4 + 14 * 12 + 7];
                    if let Some(a) = boot {
                        let shift: f32 = height - a;
                        alternating |= shift.abs() > 0.008;
                    } else {
                        boot = Some(height);
                    }
                }
                release = [x, y];
                held = [out.x, out.y];
            }
            assert!(alternating);
            assert!(m.tow.moving());
            m.input(2, release[0], release[1], 1.);
            let release_frame = m.sample(1., h, SCREEN);
            assert!((release_frame.x - held[0]).hypot(release_frame.y - held[1]) < 1e-6);
            m.sample(1.6, h, SCREEN);
            assert_ne!(m.sample.clip, Clip::Hold);
        }
    }
}

#[test]
fn drag_direction_and_tension_use_the_display_clock_not_event_count() {
    let drag = |burst: i32| {
        let mut m = Motion::default();
        m.input(1, -1000., 300., 0.);
        m.sample(0., 132., SCREEN);
        m.input(0, -990., 300., 0.1);
        m.sample(0.1, 132., SCREEN);
        for i in 1..=50 {
            for j in 1..=burst {
                let u = (i - 1) as f64 + j as f64 / burst as f64;
                m.input(0, -990. + 6. * u, 300., 0.1 + u / 60.);
            }
            m.sample(0.1 + i as f64 / 60., 132., SCREEN);
        }
        let s = m.sample;
        assert!(s.pull > 0.98 && s.target[0] > 0.21 && s.target[0] < 0.46);
        assert!(s.heading.sin() > 0.99);
        m.sample(2.4, 132., SCREEN);
        assert!(!m.tow.moving() && m.sample.target[0].abs() < 0.011);
        (s.target, s.heading, s.pull, s.dash)
    };
    assert_eq!(drag(1), drag(1000));
}

#[test]
fn writing_blinks_once_without_a_blank_frame_on_entry_and_reentry() {
    for h in [32., 48., 96., 113., 132., 192., 320.] {
        let mut m = Motion::default();
        m.input(5, -818., 150., 0.);
        m.sample(0., h, SCREEN);
        for n in 0..2 {
            let at = 0.1 + 3. * n as f64;
            let from = m.walker.feet;
            let mut saw_echo = false;
            let mut cuts = 0;
            let mut old = from;
            for step in 0..=115 {
                let t = at + step as f64 / 120.;
                if step % 4 == 0 {
                    writing_line(&mut m, -818. + step as f64 * 0.52, 150., t);
                }
                let p = m.sample(t, h, SCREEN);
                assert_eq!(p.hidden & 1, 0, "empty frame at {step} height {h}");
                assert!(p.opacity >= 0.16);
                assert_eq!(p.hidden & 4, if n == 0 { 4 } else { 0 });
                if step < 36 {
                    assert_eq!(m.sample.clip, Clip::Blink);
                    saw_echo |= p.echo > 0.4;
                }
                if iso::distance(old, m.walker.feet) > 0.01 {
                    cuts += 1;
                }
                old = m.walker.feet;
            }
            assert!(saw_echo);
            assert_eq!(cuts, 1);
            assert_ne!(from, m.walker.feet);
            assert_eq!(m.sample.clip, Clip::Rest);
            assert!(m.sample.reading && m.sample.gaze.is_some());
            m.reserve_text(None);
            m.input(0, -201., 500., at + 1.1);
            m.sample(at + 1.1, h, SCREEN);
            m.sample(at + 2.9, h, SCREEN);
        }
    }
}

#[test]
fn liquid_pointer_transitions_keep_the_same_hotspot_and_do_not_restart() {
    for h in [32., 48., 96., 113., 288., 320.] {
        for d in [8., 19., 64.] {
            let mut m = Motion::default();
            m.set_ball_diameter(d);
            m.input(5, -527.125, 372.875, 1.);
            m.sample(1., h, SCREEN);
            let mut old = [0.; 4];
            for (i, kind) in [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 0].into_iter().enumerate() {
                let t = 1.05 + i as f64 * 0.45;
                m.cursor_shape(kind, t);
                let initial = m.sample(t, h, SCREEN);
                assert_eq!(initial.form, old);
                let mut last = old;
                for j in 1..=48 {
                    let when = t + j as f64 / 120.;
                    m.cursor_shape(kind, when);
                    let p = m.sample(when, h, SCREEN);
                    assert_eq!((p.hot_x, p.hot_y), (-527.125, 372.875));
                    assert_eq!(p.radius * 2., d as f32);
                    for (a, b) in p.form.into_iter().zip(last) {
                        assert!(a.is_finite() && (a - b).abs() < 0.18);
                    }
                    last = p.form;
                }
                assert_ne!(last, old);
                assert!(!m.liquid.active());
                old = last;
            }
            assert_eq!(old, [0.; 4]);
        }
    }
}

#[test]
fn interrupted_liquid_motion_converges_then_leaves_the_sleeper_alone() {
    let mut m = Motion::default();
    m.input(5, -436., 319., 1.);
    m.sample(1., 113., SCREEN);
    assert_eq!(m.sample(25., 113., SCREEN).next, -1.);
    for i in 0..243 {
        let t = 25. + i as f64 / 160.;
        let old = m.sample(t, 113., SCREEN).form;
        m.cursor_shape((i % 10 + 1) as u8, t);
        let p = m.sample(t, 113., SCREEN);
        assert_eq!(p.form, old);
        assert_eq!(m.sample.clip, Clip::Sleep);
        assert!(p.next > 0. && p.next <= FRAME);
        assert!(1. - p.form[0] * p.form[0] - p.form[1] * p.form[1] > 0.5);
    }
    m.cursor_shape(255, 27.);
    let p = m.sample(27.5, 113., SCREEN);
    assert_eq!(p.form, [0.; 4]);
    assert_eq!(p.next, -1.);
    assert_eq!(p.advance, 0);
    assert_eq!(m.sample.clip, Clip::Sleep);
}

#[test]
fn separate_size_controls_keep_boot_and_wing_on_the_three_dimensional_shell() {
    for h in [32., 48., 64., 96., 113., 139., 192., 288., 320.] {
        for d in [8., 11., 18., 19., 24., 32., 48., 64.] {
            for x in [-650., -0.81 * h] {
                for button in [1, 3] {
                    let mut m = Motion::default();
                    let mut rig = Rig::default();
                    m.set_ball_diameter(d);
                    m.input(button, x, 250., 1.);
                    m.sample(1., h, SCREEN);
                    rig.pose(m.sample, 1.);
                    for t in if button == 1 {
                        [1.12, 1.14, 1.16]
                    } else {
                        [1.08, 1.09, 1.12]
                    } {
                        let p = m.sample(t, h, SCREEN);
                        let pose = rig.pose(m.sample, t);
                        let error = pose.shell_gap(m.sample, m.sample.performer(), button == 1) * h;
                        assert_eq!((p.hot_x, p.hot_y), (x, 250.));
                        assert!((p.radius as f64 - d * 0.5).abs() < 0.0001);
                        assert!(
                            error.abs() < 0.08,
                            "{h} / {d}, {x}, {button}, at {t} gap {error}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn replacement_keeps_the_ball_on_the_exact_click_even_during_play() {
    for size in [32., 48., 113., 139., 320.] {
        for diameter in [8., 19., 32., 64.] {
            let mut m = Motion::default();
            let mut companion = Motion::default();
            companion.set_ball_diameter(diameter);
            companion.input(5, -500.5, 330.25, 0.);
            m.anchor_marble = true;
            m.set_ball_diameter(diameter);
            m.input(5, -500.5, 330.25, 0.);
            let mut touched = false;
            for k in 0..225 {
                let t = k as f64 / 30.;
                let p = m.sample(t, size, SCREEN);
                let q = companion.sample(t, size, SCREEN);
                assert_eq!((p.clip, p.squash), (q.clip, q.squash));
                touched |= m.sample.clip == Clip::Tug && p.squash.abs() > 0.001;
                assert_eq!((p.hot_x, p.hot_y), (-500.5, 330.25));
                assert_eq!((p.ball_x, p.ball_y), (0., 0.));
            }
            // A ball that dominates the body is deliberately out of reach.
            if diameter <= size * 0.5 {
                assert!(touched, "missing tug for {size} / {diameter}");
            }
        }
    }
}
