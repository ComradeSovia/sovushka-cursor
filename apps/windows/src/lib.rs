//! Model, scheduler and rendering are shared by the Windows application, the
//! unattended check and the off-screen preview. They own no desktop handles.
#![forbid(unsafe_code)]
mod ball;
mod image;
mod mesh;
pub mod settings;
mod stage;
mod timeline;

/// Render a visible, premultiplied cursor with the same lacquer material
/// and centered hotspot as the normal translucent overlay.
#[cfg(feature = "cursor-lab")]
pub fn cursor_image(edge: usize, diameter: f32) -> Image {
    let edge = edge.clamp(16, 256);
    let mut image = Image::default();
    image.begin(edge);
    let mut depth = vec![0.; edge * edge];
    let pose = sovushka::Output {
        spin: [0., 0., 0., 1.],
        ..Default::default()
    };
    ball::draw(
        &mut image,
        &mut depth,
        &pose,
        diameter.clamp(8., edge as f32 * 0.78) * 0.5,
    );
    image
}

pub use image::Image;
pub use stage::{Frame, Layer, Stage, LAYERS};
pub use timeline::{Controller, Display, Event, Options, Point, Tick};
