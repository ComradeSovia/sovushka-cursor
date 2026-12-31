fn main() {
    println!("cargo:rerun-if-changed=src/mac.m");
    println!("cargo:rerun-if-changed=src/settings.h");
    println!("cargo:rerun-if-changed=src/behavior.h");
    println!("cargo:rerun-if-changed=src/scene.h");
    println!("cargo:rerun-if-changed=src/airmail.h");
    println!("cargo:rerun-if-changed=src/gpu.h");
    println!("cargo:rerun-if-changed=src/writing.h");
    println!("cargo:rerun-if-changed=src/codex.h");
    println!("cargo:rerun-if-changed=src/cursor.h");
    println!("cargo:rerun-if-changed=src/arrow.h");
    println!("cargo:rerun-if-changed=src/decorations.h");
    println!("cargo:rerun-if-changed=src/rig_config.h");
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {
        let obj = format!("{}/mac.o", std::env::var("OUT_DIR").unwrap());
        assert!(std::process::Command::new("clang")
            .args(["-O2", "-fobjc-arc", "-Wall", "-c", "src/mac.m", "-o", &obj])
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-arg-bin=sovushka={obj}");
        for lib in [
            "Cocoa",
            "QuartzCore",
            "ImageIO",
            "CoreGraphics",
            "Metal",
            "Carbon",
            "ApplicationServices",
        ] {
            println!("cargo:rustc-link-lib=framework={lib}");
        }
    }
}
