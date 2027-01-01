//! Small, synchronous ABI for the Linux front end. One controller per scene.
//! Pixel storage stays in the renderer until the next call on that scene.
#![forbid(unsafe_op_in_unsafe_fn)]

#[path = "../../desktop.rs"]
mod services;

use desktop::{Controller, Display, Event, Options, Stage, LAYERS};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Style {
    height: u16,
    diameter: u16,
    ball: bool,
    effects: bool,
    commands: bool,
    baked: bool,
    reactions: bool,
    stories: bool,
}

impl From<Style> for Options {
    fn from(style: Style) -> Self {
        Self {
            height: style.height,
            diameter: style.diameter,
            ball: style.ball,
            effects: style.effects,
            commands: style.commands,
            baked: style.baked,
            writing: false,
            reactions: style.reactions,
            stories: style.stories,
            ..Default::default()
        }
        .normalized()
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Area {
    bounds: [i32; 4],
    dpi: u32,
    hz: u32,
}

impl From<Area> for Display {
    fn from(area: Area) -> Display {
        Display {
            bounds: area.bounds,
            dpi: area.dpi.clamp(96, 384),
            hz: area.hz.clamp(24, 144),
        }
    }
}

pub struct Scene {
    controller: Controller,
    stage: Stage,
}

#[repr(C)]
pub struct Layer {
    pixels: *const u32,
    revision: u64,
    x: i32,
    y: i32,
    side: u32,
    opacity: u32,
}

#[repr(C)]
pub struct Frame {
    layers: [Layer; LAYERS],
    next: f64,
}

#[no_mangle]
pub extern "C" fn owl_create(style: Style, area: Area, x: i32, y: i32, time: f64) -> Box<Scene> {
    Box::new(Scene {
        controller: Controller::new(style.into(), area.into(), [x, y], time),
        stage: Stage::new(style.baked),
    })
}

#[no_mangle]
pub extern "C" fn owl_destroy(_: Box<Scene>) {}

#[no_mangle]
pub extern "C" fn owl_style(scene: &mut Scene, style: Style, time: f64) {
    scene.controller.configure(style.into(), time);
}

#[no_mangle]
pub extern "C" fn owl_input(scene: &mut Scene, area: Area, kind: i32, x: i32, y: i32, time: f64) {
    scene.controller.event(
        Event {
            kind,
            point: [x, y],
            time,
        },
        area.into(),
    );
}

#[no_mangle]
pub extern "C" fn owl_due(scene: &Scene) -> f64 {
    scene.controller.deadline().unwrap_or(-1.)
}

#[no_mangle]
pub extern "C" fn owl_draw(scene: &mut Scene, time: f64) -> Frame {
    let tick = scene.controller.tick(time);
    let frame = scene.stage.draw(&tick);
    let layers = std::array::from_fn(|i| {
        let l = &frame.layers[i];
        Layer {
            pixels: l.image.pixels.as_ptr(),
            revision: l.revision,
            x: l.at[0],
            y: l.at[1],
            side: l.image.edge as u32,
            opacity: l.opacity.into(),
        }
    });
    Frame {
        layers,
        next: scene.controller.deadline().unwrap_or(-1.),
    }
}

#[no_mangle]
pub extern "C" fn owl_icon(size: &mut usize) -> *const u8 {
    let icon = include_bytes!("../../../art/runtime/icons/128.png");
    *size = icon.len();
    icon.as_ptr()
}

#[cfg(test)]
mod tests {
    use super::*;
    const DECK: Area = Area {
        bounds: [0, 0, 1280, 800],
        dpi: 96,
        hz: 60,
    };
    const STYLE: Style = Style {
        height: 96,
        diameter: 24,
        ball: true,
        effects: true,
        commands: false,
        baked: false,
        reactions: true,
        stories: true,
    };

    #[test]
    fn c_layout_and_scene_lifetime() {
        assert_eq!(size_of::<Style>(), 10);
        assert_eq!(size_of::<Area>(), 24);
        assert_eq!(size_of::<Frame>(), 136);
        let mut count = 0;
        assert!(!owl_icon(&mut count).is_null() && count > 1000);
        let mut s = owl_create(STYLE, DECK, 640, 500, 0.);
        let initial = owl_draw(&mut s, 0.);
        assert!(initial.layers[1].opacity > 0 && initial.layers[3].opacity > 0);
        owl_style(
            &mut s,
            Style {
                baked: true,
                ball: false,
                ..STYLE
            },
            0.1,
        );
        let baked = owl_draw(&mut s, 0.1);
        assert!(baked.layers[1].opacity > 0 && baked.layers[3].opacity == 0);
        owl_destroy(s);
    }

    #[test]
    fn follows_across_outputs_then_sleeps_and_wakes() {
        let other = Area {
            bounds: [-1920, 0, 0, 1080],
            dpi: 144,
            hz: 90,
        };
        let mut s = owl_create(STYLE, DECK, 620, 480, 0.);
        owl_draw(&mut s, 0.);
        for (i, kind) in [0, 1, 2, 3, 10, 11, 4, 7].into_iter().enumerate() {
            let t = (i + 1) as f64 * 0.2;
            owl_input(&mut s, other, kind, -700, 500, t);
            owl_draw(&mut s, t);
        }
        let mut f = owl_draw(&mut s, 1.8);
        for _ in 0..4000 {
            if f.next < 0. {
                break;
            }
            f = owl_draw(&mut s, f.next);
        }
        assert!(f.next < 0.);
        assert!((-1920..0).contains(&f.layers[1].x));
        owl_input(&mut s, DECK, 0, 120, 400, 180.);
        assert!(owl_draw(&mut s, 180.).next >= 180.);
    }
}
