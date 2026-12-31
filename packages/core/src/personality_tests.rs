use super::*;
const FIELD: [f64; 4] = [-1600., -180., 0., 840.];
const AT: [f64; 2] = [-873., 314.];
const SIZE: f64 = 139.;
fn frame(m: &mut Motion, time: f64) -> Act {
    let p = m.sample(time, SIZE, FIELD);
    assert_eq!([p.hot_x, p.hot_y], m.hot);
    assert!(p.x.is_finite() && p.y.is_finite());
    m.sample.performance.act
}
fn event(m: &mut Motion, k: i32, dx: f64, t: f64) {
    m.input(k, AT[0] + dx, AT[1], t);
    frame(m, t);
}
fn start() -> Motion {
    let mut m = Motion::default();
    m.set_ball_diameter(19.);
    event(&mut m, 5, 0., 0.);
    m
}
fn kick(m: &mut Motion, t: f64) {
    event(m, 1, 0., t);
    assert_eq!(m.sample.clip, Clip::Kick);
    event(m, 2, 0., t + 0.036);
}
#[test]
fn menu_gate_recovers_on_a_missing_close_or_pointer_departure() {
    let mut m = start();
    let rect = Some([-919., 218., -681., 349.]);
    m.popup(true, rect, 0.1);
    assert!(m.popup_active(0.13));
    assert!(m.obstacle(0.13).is_some());
    assert!(!m.popup_active(19.2));
    assert!(m.obstacle(19.2).is_none());
    m.popup(true, rect, 19.3);
    event(&mut m, 0, 340., 19.6);
    assert!(!m.popup_active(19.6));
    m.popup(true, rect, 19.7);
    event(&mut m, 1, 0., 20.1);
    assert!(matches!(m.sample.clip, Clip::Slide | Clip::Kick));
    assert!(!m.popup_active(20.1));
}

#[test]
fn text_drags_protect_the_selection_but_file_drags_stay_playful() {
    let mut m = start();
    event(&mut m, 1, 0., 0.1);
    m.text_press();
    event(&mut m, 0, -184., 0.25);
    assert!(!m.drag && m.obstacle(0.25).is_some());
    event(&mut m, 2, -184., 0.26);
    assert!(!m.held && m.obstacle(0.26).is_some());
    event(&mut m, 0, -204., 0.29);
    assert!(m.obstacle(0.29).is_none());
    event(&mut m, 1, 0., 0.33);
    event(&mut m, 0, 183., 0.45);
    assert!(m.drag && m.obstacle(0.45).is_none());
}

#[test]
fn three_real_kicks_earn_one_wink_without_delaying_the_next_button() {
    let mut m = start();
    kick(&mut m, 0.1);
    kick(&mut m, 0.4);
    assert_eq!(frame(&mut m, 0.96), Act::None);
    kick(&mut m, 1.);
    assert_eq!(frame(&mut m, 1.52), Act::Proud);
    assert_eq!(frame(&mut m, 2.1), Act::Proud);
    let pose = Rig::default().pose(m.sample, 2.1);
    assert_eq!(pose.motion[1] as i32, 138);
    event(&mut m, 3, 0., 2.11);
    assert_eq!(m.sample.performance.act, Act::None);
    assert_eq!(m.sample.clip, Clip::Tap);
    assert_eq!(frame(&mut m, 2.75), Act::None);
    for t in [4., 5.6, 7.2] {
        kick(&mut m, t);
    }
    assert_eq!(frame(&mut m, 8.), Act::None);
}
#[test]
fn ordinary_clicks_in_separate_places_do_not_count_as_a_trick() {
    let mut m = start();
    kick(&mut m, 0.1);
    kick(&mut m, 0.36);
    // At a new destination the latest hover is already under the button.
    // The old kick position is the only useful distance reference here.
    for i in 1..=12 {
        event(&mut m, 0, i as f64 * 8., 0.4 + i as f64 * 0.04);
    }
    event(&mut m, 1, 96., 0.94);
    event(&mut m, 2, 96., 0.99);
    for i in 0..60 {
        assert_ne!(frame(&mut m, 1. + i as f64 * 0.04), Act::Proud);
    }
}

#[test]
fn a_long_press_breaks_a_streak_but_a_few_points_of_jitter_do_not() {
    let mut m = start();
    kick(&mut m, 0.1);
    kick(&mut m, 0.3);
    event(&mut m, 1, 0., 0.4);
    event(&mut m, 2, 0., 1.10);
    kick(&mut m, 1.20);
    assert_eq!(frame(&mut m, 1.77), Act::None);
    for (t, dx) in [(1.90, 2.), (2.18, -3.)] {
        event(&mut m, 0, dx, t - 0.03);
        event(&mut m, 1, dx, t);
        event(&mut m, 2, dx, t + 0.035);
    }
    assert_eq!(frame(&mut m, 2.85), Act::Proud);
}

#[test]
fn drag_is_distance_based_and_never_earns_a_kick() {
    for hz in [30, 60, 120, 1000] {
        for (dx, want) in [(23., Act::None), (448., Act::Whew)] {
            let mut m = start();
            kick(&mut m, 0.1);
            kick(&mut m, 0.3);
            event(&mut m, 1, 0., 0.51);
            for k in 1..=hz {
                let u = k as f64 / hz as f64;
                m.input(0, AT[0] + u * dx, AT[1], 0.51 + u);
                if k % (hz / 25).max(1) == 0 {
                    frame(&mut m, 0.51 + u);
                }
            }
            event(&mut m, 2, dx, 1.53);
            assert_eq!(frame(&mut m, 2.04), want);
            assert_eq!(frame(&mut m, 3.56), want);
            event(&mut m, 4, dx, 3.59);
            assert!(m.sample.clip.rolling());
            assert_eq!(m.sample.performance.act, Act::None);
        }
    }
}
#[test]
fn withdrawals_need_two_completed_visits_and_a_real_ball() {
    for hidden in [false, true] {
        let mut m = start();
        m.hide_marble = hidden;
        frame(&mut m, 0.24);
        for (i, (t, dx)) in [(0.36, 131.), (1.94, 0.)].into_iter().enumerate() {
            event(&mut m, 0, dx, t);
            let mut sprang = false;
            for k in 1..=35 {
                if frame(&mut m, t + k as f64 / 25.) == Act::Stalk {
                    sprang = true;
                }
            }
            assert_eq!(sprang, i == 1 && !hidden);
        }
    }
}
#[test]
fn behavior_switches_are_independent_and_disabling_forgets_half_a_combo() {
    for (reactions, stories) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut m = start();
        m.behavior(reactions, stories);
        assert_eq!(frame(&mut m, 5.3) == Act::Hello, stories);
        assert_eq!(frame(&mut m, 9.9) == Act::Letter, stories);
        for t in [10.2, 10.44, 10.71] {
            kick(&mut m, t);
        }
        assert_eq!(frame(&mut m, 11.6) == Act::Proud, reactions);
        event(&mut m, 4, 0., 11.63);
        assert!(m.sample.clip.rolling());
        assert_eq!(m.sample.performance.act, Act::None);
        let asleep = m.sample(40., SIZE, FIELD);
        assert_eq!(asleep.next, -1.);
        assert_eq!(m.sample.clip, Clip::Sleep);
    }

    let mut m = start();
    kick(&mut m, 0.2);
    kick(&mut m, 0.5);
    m.behavior(false, false);
    m.behavior(true, false);
    kick(&mut m, 0.7);
    assert_eq!(frame(&mut m, 1.4), Act::None);
}

#[test]
fn an_editor_or_popup_cancels_the_letter_and_cannot_move_the_real_hotspot() {
    for popup in [true, false] {
        let mut m = start();
        assert_eq!(frame(&mut m, 10.2), Act::Letter);
        let bounds = [-975., 210., -623., 355.];
        if popup {
            m.popup(true, Some(bounds), 10.21);
        } else {
            m.watch_text(bounds, [-791., 328.], 10.21);
        }
        for i in 1..=90 {
            let t = 10.21 + i as f64 / 35.;
            let output = m.sample(t, SIZE, FIELD);
            assert_eq!(m.sample.performance.act, Act::None);
            assert!(m.sample.reading);
            assert_eq!([output.hot_x, output.hot_y], AT);
        }
    }
}
#[test]
fn pounce_is_canceled_on_the_first_new_movement() {
    let mut m = start();
    frame(&mut m, 0.24);
    for (t, dx) in [(0.36, 131.), (1.94, 0.)] {
        event(&mut m, 0, dx, t);
        for i in 1..=35 {
            let now = t + i as f64 / 25.;
            if frame(&mut m, now) == Act::Stalk {
                event(&mut m, 0, 1., now + 0.001);
                for j in 1..=50 {
                    assert_ne!(frame(&mut m, now + j as f64 / 25.), Act::Stalk);
                }
                return;
            }
        }
    }
    panic!("Missed the pounce");
}
#[test]
fn runaway_letter_leaves_and_returns_to_the_same_mark_without_moving_the_ball() {
    let mut m = start();
    let mut x = Vec::new();
    for frac in [0.17, 0.45, 0.57, 0.64, 0.735, 0.84, 0.89] {
        let out = m.sample(9.16 + Act::Letter.duration() * frac, SIZE, FIELD);
        assert_eq!([out.hot_x, out.hot_y], AT);
        assert_eq!(m.sample.performance.act, Act::Letter);
        assert!((m.sample.body_x * SIZE - out.x - SIZE * 0.75).abs() < 0.01);
        assert!((m.sample.body_x * SIZE + m.sample.target[0] * SIZE - AT[0]).abs() < 0.01);
        x.push(out.x);
    }
    assert!((x[0] - x[3]).abs() > SIZE * 0.23);
    assert!((x[0] - x[6]).abs() < 0.05);
}
#[test]
fn sleep_is_quiescent_and_waking_can_be_interrupted() {
    let mut m = start();
    assert_eq!(frame(&mut m, 5.98), Act::Hello);
    assert_eq!(frame(&mut m, 10.64), Act::Letter);
    let p = Rig::default().pose(m.sample, 10.64);
    assert_ne!(p.motion[1] as i32 & 256, 0);
    for time in [22.25, 28., 300.] {
        let out = m.sample(time, SIZE, FIELD);
        assert!(out.next < 0. && out.advance == 0);
        assert_eq!(m.sample.performance.act, Act::None);
    }
    event(&mut m, 0, 1., 300.04);
    assert_eq!(m.sample.clip, Clip::Wake);
    assert_eq!(frame(&mut m, 301.32), Act::Grumble);
    let pos = m.hot;
    m.note_typing(301.33);
    m.watch_text([-916., 120., -478., 386.], [-774., 330.], 301.33);
    assert_eq!(frame(&mut m, 301.34), Act::None);
    assert_eq!(m.hot, pos);
    for k in 0..=510 {
        assert_eq!(frame(&mut m, 301.4 + k as f64 / 25.), Act::None);
    }
}
#[test]
fn all_native_poses_are_bounded_on_both_sides() {
    let mut cells = [false; 144];
    for side in [-1, 1] {
        for act in Act::ALL {
            let mut rig = Rig::default();
            let mut previous: Option<f32> = None;
            for i in 0..=240 {
                let age = i as f64 / 240. * act.duration();
                let performance = Performance { act, age };
                let sample = Sample {
                    actor: side,
                    side,
                    guided: true,
                    target: [0.246 * side as f64, 0.402],
                    radius: 0.069,
                    performance,
                    ..Default::default()
                };
                cells[performance.cell(side).unwrap()] = true;
                let pose = rig.pose(sample, age);
                assert!(pose.motion[2..]
                    .iter()
                    .all(|v| v.is_finite() && v.abs() < 2.));
                let mask = pose.motion[1] as u32;
                assert!(mask < 512 && !(mask & 4 != 0 && mask & 16 != 0));
                if let Some(last) = previous {
                    let head = pose.motion[4 + HEAD * 12 + 7];
                    assert!((head - last).abs() < 0.065, "{act:?} {age}");
                }
                previous = Some(pose.motion[4 + HEAD * 12 + 7]);
            }
        }
    }
    assert!(cells.iter().all(|v| *v));
}
#[test]
fn every_idle_story_yields_to_a_real_click_or_scroll() {
    for time in [5.15, 5.85, 9.3, 10.38, 11.06, 12.37] {
        for kind in [0, 1, 3, 4, 7, 10] {
            let mut m = start();
            assert_ne!(frame(&mut m, time), Act::None);
            event(&mut m, kind, 0.1, time + 0.001);
            assert_eq!(m.sample.performance.act, Act::None);
            assert_eq!(m.hot, [AT[0] + 0.1, AT[1]]);
        }
    }
}

#[test]
fn sleep_holds_a_nearby_marble_and_releases_without_warping_its_hotspot() {
    for x in [-873., -136.] {
        for (height, diameter, hug) in [
            (48., 14., true),
            (139., 19., true),
            (320., 8., true),
            (48., 64., false),
        ] {
            let mut m = Motion::default();
            m.set_ball_diameter(diameter);
            let x = if height == 320. || x == -873. {
                -873.
            } else {
                -height * 0.91
            };
            m.input(5, x, 323., 0.);
            m.sample(0., height, FIELD);
            let before = m.sample(23., height, FIELD);
            let mut r = Rig::default();
            let a = r.pose(m.sample, 23.);
            assert_eq!(m.sample.cuddle.is_some(), hug);
            assert!(before.next < 0. && a.motion[1] as i32 & 512 != 0);
            m.input(0, x - 128., 340., 23.1);
            let next = m.sample(23.1, height, FIELD);
            let b = r.pose(m.sample, 23.1);
            assert_eq!([next.hot_x, next.hot_y], [x - 128., 340.]);
            assert!((before.x - next.x).abs() + (before.y - next.y).abs() < 0.0001);
            for (p, q) in a.motion.iter().zip(b.motion) {
                assert!((*p - q).abs() < 0.0001);
            }
        }
    }
}

#[test]
fn spring_motion_settles_without_a_timer_or_residual_jolt_after_suspend() {
    let mut m = start();
    let mut r = Rig::default();
    let mut peak = [0f32; 4];
    let mut base = Rig::default();
    for i in 0..180 {
        let t = i as f64 / 60.;
        event(&mut m, 0, 180. * (t * 4.).sin(), t);
        let live = r.pose(m.sample, t);
        let reference = base.pose(
            Sample {
                secondary: false,
                ..m.sample
            },
            t,
        );
        peak[0] = peak[0].max(live.motion[3].abs());
        for (k, j) in [5, 15, 16].into_iter().enumerate() {
            let slot = 4 + j * 12 + 1;
            peak[k + 1] = peak[k + 1].max((live.motion[slot] - reference.motion[slot]).abs());
        }
    }
    assert!(peak.iter().all(|v| *v > 0.003), "{peak:?}");
    assert!(peak[0] < 0.028);
    let out = m.sample(75., SIZE, FIELD);
    assert_eq!(r.pose(m.sample, 75.).motion[3], 0.);
    assert_eq!((out.advance, out.next), (0, -1.));
}
#[test]
fn a_squeeze_rebounds_only_at_impact_and_never_uses_an_old_target() {
    let mut m = start();
    event(&mut m, 1, 0., 0.2);
    let impact = m.sample(0.342, SIZE, FIELD);
    assert!(impact.squash > 0.22);
    assert!(m.sample(0.417, SIZE, FIELD).squash < 0.);
    assert_eq!(m.sample(0.60, SIZE, FIELD).squash, 0.);
    event(&mut m, 4, 0., 0.602);
    assert_eq!(m.sample(0.674, SIZE, FIELD).squash, 0.);
}
