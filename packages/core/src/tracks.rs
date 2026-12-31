// The motion table uses row-major 3x4 skin matrices.
pub const JOINTS: usize = 36;
pub const HALF: usize = 698;
pub const FPS: f64 = 25.0;
pub const HEAD: usize = 4;
pub const GAZE: [usize; 2] = [17, 27];
pub const LASHES: [(usize, u32, [f32; 3]); 2] = [
    (28, 35, [0.003, -0.0008, -0.003]),
    (29, 41, [-0.003, -0.0008, -0.003]),
];
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[repr(usize)]
pub enum Clip {
    #[default]
    Rest,
    Watch,
    Hop,
    Glide,
    Land,
    Tap,
    Tilt,
    Hold,
    Flutter,
    Sleep,
    Wake,
    Run,
    Roll,
    Stumble,
    Kick,
    Curl,
    Rise,
    Shuffle,
    Preen,
    Peek,
    Stretch,
    Glance,
    Tug,
    Walk,
    Slide,
    Blink,
}
pub const TRACKS: [(usize, usize, bool); 26] = [
    (0, 48, true),
    (49, 38, false),
    (88, 24, true),
    (113, 26, true),
    (140, 9, false),
    (150, 9, false),
    (160, 22, false),
    (183, 25, true),
    (209, 11, false),
    (221, 56, false),
    (278, 22, false),
    (301, 24, true),
    (326, 16, true),
    (343, 30, false),
    (374, 12, false),
    (387, 7, false),
    (395, 10, false),
    (406, 36, false),
    (443, 44, false),
    (488, 34, false),
    (523, 45, false),
    (569, 40, false),
    (610, 42, false),
    (653, 24, true),
    (678, 10, false),
    (689, 8, false),
];
