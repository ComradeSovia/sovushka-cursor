fn main() {
    println!("cargo:rerun-if-changed=../update.h");
    println!("cargo:rerun-if-changed=src/mac.m");
    println!("cargo:rerun-if-changed=src/settings.h");
    println!("cargo:rerun-if-changed=src/behavior.h");
    println!("cargo:rerun-if-changed=src/scene.h");
    println!("cargo:rerun-if-changed=src/menu.h");
    println!("cargo:rerun-if-changed=src/gpu.h");
    println!("cargo:rerun-if-changed=src/writing.h");
    println!("cargo:rerun-if-changed=src/codex.h");
    println!("cargo:rerun-if-changed=src/cursor.h");
    println!("cargo:rerun-if-changed=src/arrow.h");
    println!("cargo:rerun-if-changed=src/decorations.h");
    println!("cargo:rerun-if-changed=src/rig_config.h");
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {
        // A universal build runs this script twice on the same host. Compile
        // the AppKit bridge for the Rust target, including when cross-building.
        println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
        let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
            "aarch64" => "arm64",
            "x86_64" => "x86_64",
            arch => panic!("unsupported macOS architecture: {arch}"),
        };
        let obj = format!("{}/mac.o", std::env::var("OUT_DIR").unwrap());
        assert!(std::process::Command::new("clang")
            .args(["-arch", arch, "-Werror=unguarded-availability"])
            .args(["-O2", "-fobjc-arc", "-Wall", "-c", "src/mac.m", "-o", &obj])
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-arg-bin=sovushka={obj}");
        // rustc links with -nodefaultlibs. AppKit's @available guards for
        // newer macOS releases need Clang's platform version helper on 12.
        let runtime = std::process::Command::new("clang")
            .arg("-print-file-name=libclang_rt.osx.a")
            .output()
            .expect("locate the macOS compiler runtime");
        let runtime = std::path::PathBuf::from(String::from_utf8(runtime.stdout).unwrap().trim());
        assert!(runtime.is_file(), "missing Clang runtime: {runtime:?}");
        println!("cargo:rustc-link-arg-bin=sovushka={}", runtime.display());
        for lib in [
            "Cocoa",
            "QuartzCore",
            "ImageIO",
            "CoreGraphics",
            "Metal",
            "Carbon",
            "ApplicationServices",
            "ServiceManagement",
            "CoreServices",
        ] {
            println!("cargo:rustc-link-lib=framework={lib}");
        }
    }
}
