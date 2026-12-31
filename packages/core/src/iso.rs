//! A single orthographic camera for the entire desktop. X and Z project to
//! the two 30 degree diagonals. In the ground-aligned frame, right is
//! (X-Z)/sqrt(2) and forward is (X+Z)/sqrt(2). Y is height above the floor.
pub const SIN: f64 = 0.5773502691896258;
pub const COS: f64 = 0.816496580927726;
pub const PITCH: f64 = 0.6154797086703874;
pub const FLOOR: f64 = 0.5 * COS;

pub fn project([x, y, z]: [f64; 3]) -> [f64; 2] {
    [
        (x - z) * std::f64::consts::FRAC_1_SQRT_2,
        (x + z) * COS * 0.5 - y * COS,
    ]
}

pub fn unproject([sx, sy]: [f64; 2], height: f64) -> [f64; 3] {
    let v = (sy + COS * height) / SIN;
    [
        (v + sx) * std::f64::consts::FRAC_1_SQRT_2,
        height,
        (v - sx) * std::f64::consts::FRAC_1_SQRT_2,
    ]
}

/// A projected floor separation expressed in true ground distance.
pub fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot((a[1] - b[1]) / SIN)
}

/// The world centre is one radius up. The pixel beneath the centre is
/// therefore COS * radius lower than the system's actual click coordinate.
pub fn contact_y(y: f64, radius: f64) -> f64 {
    y + COS * radius
}

/// Plan the last step beside the sphere, with room for its volume.
pub fn stance(cursor: [f64; 2], h: f64, side: i8) -> [f64; 2] {
    stance_with_radius(cursor, h, side, super::marble::radius(h))
}

pub fn stance_with_radius(cursor: [f64; 2], h: f64, side: i8, radius: f64) -> [f64; 2] {
    // Independently sized marbles can be tiny beside the boots or taller
    // than the courier. Take a half step closer at either end of the range.
    let small = (0.064 * h - radius).max(0.);
    let large = (radius - 0.40 * h).max(0.);
    let x = 0.208 * h + 0.69 * radius - 1.7 * small - 0.27 * large;
    let z = 0.123 * h + 0.70 * radius - small - 0.20 * large;
    [
        cursor[0] - side as f64 * x,
        contact_y(cursor[1], radius) - SIN * z,
    ]
}
