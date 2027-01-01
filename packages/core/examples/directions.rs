//! Bake the runtime steering camera, head aim and two-link boot placement.
//! Serialize the same row-major poses that Metal consumes.
use sovushka::{Clip, Rig, Sample};
use std::f64::consts::FRAC_PI_4;
fn main() {
    for octant in 0..8 {
        let angle = octant as f64 * FRAC_PI_4;
        let sign = if (1..=4).contains(&octant) { 1 } else { -1 };
        let run = if matches!(octant, 2 | 6) { 6 } else { 4 };
        for (clip, count, fraction) in [
            (Clip::Hop, 3, 0.5),
            (Clip::Glide, 2, 1.),
            (Clip::Run, run, 1.),
        ] {
            for i in 0..count {
                let speed = match clip {
                    Clip::Hop => 0.75,
                    Clip::Run => 2.64,
                    _ => 5.,
                };
                let (x, y) = angle.sin_cos();
                let sample = Sample {
                    clip,
                    age: clip.duration() * fraction * (i as f64 + 0.27) / count as f64,
                    side: sign,
                    actor: sign,
                    guided: true,
                    heading: angle as f32,
                    target: [x * 1.52, 0.5 + y * 1.52],
                    velocity: [x * speed, y * speed],
                    ..Default::default()
                };
                let pose = Rig::default().pose(sample, 0.);
                println!(
                    "[{},{:?},{:?}]",
                    sample.atlas_index(),
                    pose.view,
                    pose.motion
                );
            }
        }
    }
}
