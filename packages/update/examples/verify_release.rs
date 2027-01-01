//! Verify staged release files with the exact public key and client parser.
use sovushka_update::{verify, verify_file, MANIFEST, SIGNATURE, TARGETS, VERSION};
use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("Pass the release directory"),
    );
    let list = std::fs::read(dir.join(MANIFEST)).expect("Read manifest");
    let sig = std::fs::read(dir.join(SIGNATURE)).expect("Read signature");
    for target in TARGETS {
        let expected = verify(VERSION, target, &list, &sig).expect("Verify signed manifest");
        let file = target.file(VERSION);
        verify_file(&dir.join(&file), &expected).expect("Verify staged file");
        println!("Verified {file} ({} bytes)", expected.bytes);
    }
}
