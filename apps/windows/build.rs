//! Bake the runtime textures once, on the build host. The executable never
//! opens an asset file or runs a decoder while the pointer is moving.
use std::{env, fs, io::Cursor, path::Path, process::Command};
use zune_jpeg::{zune_core::bytestream::ZCursor, JpegDecoder};

fn read(name: &str) -> Vec<u8> {
    let path = format!("../../art/runtime/{name}");
    println!("cargo:rerun-if-changed={path}");
    fs::read(path).unwrap()
}

fn bgra(name: &str, width: u32, height: u32) -> Vec<u8> {
    let data = if name == "airmail" {
        println!("cargo:rerun-if-changed=art/airmail.png");
        fs::read("art/airmail.png").unwrap()
    } else if name == "acting" {
        println!("cargo:rerun-if-changed=../../art/runtime/assets/acting.png");
        fs::read("../../art/runtime/assets/acting.png").unwrap()
    } else {
        read(&format!("{name}.png"))
    };
    let mut image = png::Decoder::new(Cursor::new(data)).read_info().unwrap();
    let mut bytes = vec![0; image.output_buffer_size().unwrap()];
    let info = image.next_frame(&mut bytes).unwrap();
    assert_eq!((info.width, info.height), (width, height));
    assert_eq!(info.color_type, png::ColorType::Rgba);
    assert_eq!(info.bit_depth, png::BitDepth::Eight);
    for p in bytes.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        let alpha = u16::from(p[3]);
        for v in &mut p[..3] {
            *v = ((u16::from(*v) * alpha + 127) / 255) as u8;
        }
    }
    bytes
}

// Source pixels are already premultiplied. Box filtering in this space
// preserves soft ground shadows at the smallest preview sizes.
fn preview_mips(mut pixels: Vec<u8>, mut edge: usize) -> Vec<u8> {
    let mut first = 0;
    while edge >= 96 {
        let next = pixels.len();
        for y in (0..edge).step_by(2) {
            for x in (0..edge).step_by(2) {
                for channel in 0..4 {
                    let i = first + 4 * (y * edge + x) + channel;
                    let j = i + edge * 4;
                    let sum = [pixels[i], pixels[i + 4], pixels[j], pixels[j + 4]]
                        .map(u16::from)
                        .iter()
                        .sum::<u16>();
                    pixels.push(((sum + 2) / 4) as u8);
                }
            }
        }
        edge /= 2;
        first = next;
    }
    pixels
}

fn texture() -> Vec<u8> {
    let jpeg = read("assets/small.jpg");
    let mut tex = JpegDecoder::new(ZCursor::new(jpeg)).decode().unwrap();
    assert_eq!(tex.len(), 1024 * 1024 * 3);
    let mut first = 0;
    for width in [1024, 512, 256, 128, 64] {
        let next = tex.len();
        for y in (0..width).step_by(2) {
            for x in (0..width).step_by(2) {
                for channel in 0..3 {
                    let i = first + 3 * (y * width + x) + channel;
                    let j = i + width * 3;
                    let sum = [tex[i], tex[i + 3], tex[j], tex[j + 3]]
                        .map(u16::from)
                        .iter()
                        .sum::<u16>();
                    tex.push(((sum + 2) / 4) as u8);
                }
            }
        }
        first = next;
    }
    tex
}

fn resources(out: &Path) {
    println!("cargo:rerun-if-env-changed=RC");
    println!("cargo:rerun-if-env-changed=WINDRES");
    println!("cargo:rerun-if-changed=desktop.rc");
    println!("cargo:rerun-if-changed=desktop.manifest");
    let icon_sizes = [16u8, 32, 48, 128];
    let mut ico = vec![0, 0, 1, 0, icon_sizes.len() as u8, 0];
    let mut pixels = Vec::new();
    for size in icon_sizes {
        let png = read(&format!("icons/{size}.png"));
        let start = 6 + 16 * icon_sizes.len() + pixels.len();
        ico.extend([size, size, 0, 0, 1, 0, 32, 0]);
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend((start as u32).to_le_bytes());
        pixels.extend(png);
    }
    ico.extend(pixels);
    fs::write(out.join("owl.ico"), ico).unwrap();
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let dest = out.join(if msvc { "desktop.res" } else { "desktop.o" });
    let status = if msvc {
        Command::new(env::var("RC").unwrap_or_else(|_| "rc.exe".into()))
            .args(["/nologo", "/i"])
            .arg(out)
            .arg("/fo")
            .arg(&dest)
            .arg("desktop.rc")
            .status()
    } else {
        Command::new(env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into()))
            .arg("-I")
            .arg(out)
            .args(["desktop.rc", "-O", "coff", "-o"])
            .arg(&dest)
            .status()
    };
    assert!(status.is_ok_and(|s| s.success()), "Use a Visual Studio Developer shell with the Windows SDK or install LLVM-MinGW and set WINDRES.");
    println!(
        "cargo:rustc-link-arg-bin=sovushka-windows={}",
        dest.display()
    );
    if msvc {
        println!("cargo:rustc-link-arg-bin=sovushka-windows=/MANIFEST:NO");
    }
}

fn main() {
    let out = env::var_os("OUT_DIR").unwrap();
    let out = Path::new(&out);
    fs::write(out.join("airmail.bgra"), bgra("airmail", 792, 1740)).unwrap();
    // The CPU-only offline atlas generator produces this very file. It
    // draws exclusively from the live rig. All ordinary builds require it.
    println!("cargo:rerun-if-env-changed=OWL_BAKE_ACTING");
    let baking = env::var_os("OWL_BAKE_ACTING").is_some()
        && env::var("TARGET") == env::var("HOST")
        && env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos");
    fs::write(
        out.join("acting.bgra"),
        if baking {
            Vec::new()
        } else {
            bgra("acting", 1728, 1728)
        },
    )
    .unwrap();
    for (name, edge) in [("perch", 768), ("ball", 216)] {
        let sprite = bgra(&format!("assets/{name}"), edge, edge);
        fs::write(
            out.join(format!("{name}.bgra")),
            preview_mips(sprite, edge as usize),
        )
        .unwrap();
    }
    fs::write(out.join("texture.rgb"), texture()).unwrap();
    for (name, width, height) in [
        ("effects", 768, 384),
        ("echo", 640, 320),
        ("96", 1416, 1860),
    ] {
        fs::write(
            out.join(format!("{name}.bgra")),
            bgra(&format!("assets/{name}"), width, height),
        )
        .unwrap();
    }
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
        resources(out);
        println!("cargo:rerun-if-changed=src/platform/startup.c");
        let obj = out.join("startup.obj");
        let status = if env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc" {
            Command::new("cl.exe")
                .args(["/nologo", "/O2", "/c", "/MD", "src/platform/startup.c"])
                .arg(format!("/Fo{}", obj.display()))
                .status()
        } else {
            Command::new("x86_64-w64-mingw32-gcc")
                .args(["-O2", "-c", "src/platform/startup.c", "-o"])
                .arg(&obj)
                .status()
        };
        assert!(
            status.is_ok_and(|s| s.success()),
            "The Windows SDK C compiler is required"
        );
        println!(
            "cargo:rustc-link-arg-bin=sovushka-windows={}",
            obj.display()
        );
        println!("cargo:rustc-link-lib=ole32");
        println!("cargo:rustc-link-lib=uuid");
    }
}
