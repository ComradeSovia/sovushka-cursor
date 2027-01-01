use super::*;
use aws_lc_rs::{
    digest::{digest, SHA256},
    signature::{Ed25519KeyPair, KeyPair},
};
use std::{cell::RefCell, io::Cursor};

const NEXT: &str = "15.1.40";

struct Fixture {
    key: Ed25519KeyPair,
    manifest: String,
    signature: Vec<u8>,
    body: Vec<u8>,
    log: RefCell<Vec<String>>,
}

impl Fixture {
    fn new() -> Self {
        let key = Ed25519KeyPair::generate().unwrap();
        let body = vec![48; 1_000_005];
        let hash: String = digest(&SHA256, &body)
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let mut manifest = format!("Sovushka Cursor update 1\nversion {NEXT}\n");
        for (kind, label) in TARGETS
            .into_iter()
            .zip(["macos", "windows", "deb", "rpm", "arch", "portable"])
        {
            manifest.push_str(&format!(
                "{label} {hash} {} {}\n",
                body.len(),
                kind.file(NEXT)
            ));
        }
        let signature = key.sign(manifest.as_bytes()).as_ref().to_vec();
        Self {
            key,
            manifest,
            signature,
            body,
            log: RefCell::default(),
        }
    }

    fn fetch(&self, version: &str, target: Target, progress: &Progress) -> Result<Prepared> {
        let public = self.key.public_key().as_ref().try_into().unwrap();
        prepare(self, version, target, progress, |v, t, data, signature| {
            manifest::signed_package(public, v, t, data, signature)
        })
    }

    fn signed_change(&mut self, from: &str, to: &str) {
        self.manifest = self.manifest.replace(from, to);
        self.signature = self.key.sign(self.manifest.as_bytes()).as_ref().to_vec();
    }
}

impl Source for Fixture {
    fn open(&self, name: &str, _: u64) -> Result<Box<dyn Read>> {
        self.log.borrow_mut().push(name.to_owned());
        let bytes = match name {
            MANIFEST => self.manifest.as_bytes().to_vec(),
            SIGNATURE => self.signature.clone(),
            _ => self.body.clone(),
        };
        Ok(Box::new(Cursor::new(bytes)))
    }
}

#[test]
fn no_downgrades_or_malformed_versions() {
    for version in [
        VERSION,
        "0.0.0",
        "9.99.99?raw",
        "9.10.0-beta",
        "00.15.3",
        "1.2",
        "4294967296.3.4",
        "../9.9.9",
    ] {
        assert!(matches!(
            Job::start(version, Target::Mac),
            Err(Error::Version)
        ));
    }
    assert!(manifest::require_upgrade("0.11.0", "0.9.9").is_ok());
    assert_eq!(
        manifest::require_upgrade("0.10.9", "0.11.0"),
        Err(Error::Version)
    );
}

#[test]
fn signed_packages_are_staged_and_removed_on_cancel() {
    let source = Fixture::new();
    for target in TARGETS {
        let progress = Progress::default();
        let staged = source.fetch(NEXT, target, &progress).unwrap();
        let path = staged.path().to_owned();
        assert_eq!(
            path.file_name().unwrap().to_str().unwrap(),
            target.file(NEXT)
        );
        assert_eq!(std::fs::read(&path).unwrap(), source.body);
        assert_eq!(progress.percent.load(Ordering::Relaxed), 99);
        assert_eq!(
            &*source.log.borrow(),
            &[MANIFEST, SIGNATURE, &target.file(NEXT)]
        );
        source.log.borrow_mut().clear();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                path.parent()
                    .unwrap()
                    .metadata()
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o077,
                0
            );
        }
        drop(staged);
        assert!(!path.exists() && !path.parent().unwrap().exists());
    }
}

#[test]
fn signature_or_version_failure_never_requests_an_installer() {
    let mut source = Fixture::new();
    let progress = Progress::default();
    source.signature[0] ^= 0x80;
    assert_eq!(
        source.fetch(NEXT, Target::Deb, &progress).unwrap_err(),
        Error::Signature
    );
    source.signature[0] ^= 0x80;
    assert_eq!(
        source
            .fetch("15.1.41", Target::Arch, &progress)
            .unwrap_err(),
        Error::Manifest
    );
    source.manifest.push('!');
    assert_eq!(
        source.fetch(NEXT, Target::Mac, &progress).unwrap_err(),
        Error::Signature
    );
    assert_eq!(source.log.borrow().len(), 6);
    assert!(source
        .log
        .borrow()
        .iter()
        .all(|n| n == MANIFEST || n == SIGNATURE));
}

#[test]
fn signed_but_malformed_data_is_rejected() {
    for (from, to) in [
        ("Sovushka-macOS.pkg", "../../Sovushka-macOS.pkg"),
        ("windows ", "macos "),
        ("Sovushka-Setup-x64.exe", "Setup-other.exe"),
        ("Sovushka-SteamOS-x86_64.tar.gz", "https://example.org/run"),
        ("1000005", "0"),
        ("1000005", "200000000"),
        ("1000005", "01000005"),
        ("\n", "\r\n"),
        ("update 1", "update 2"),
    ] {
        let mut source = Fixture::new();
        source.signed_change(from, to);
        assert_eq!(
            source
                .fetch(NEXT, Target::Rpm, &Progress::default())
                .unwrap_err(),
            Error::Manifest
        );
        assert_eq!(source.log.borrow().len(), 2);
    }
}

#[test]
fn truncated_extra_corrupt_and_oversized_downloads_fail_closed() {
    let mut source = Fixture::new();
    let progress = Progress::default();
    source.body[101] ^= 1;
    assert_eq!(
        source.fetch(NEXT, Target::Portable, &progress).unwrap_err(),
        Error::Hash
    );
    source.body.pop();
    assert_eq!(
        source.fetch(NEXT, Target::Portable, &progress).unwrap_err(),
        Error::Size
    );
    source.body.extend([1, 2]);
    assert_eq!(
        source.fetch(NEXT, Target::Portable, &progress).unwrap_err(),
        Error::Size
    );
    source.signature.push(0);
    assert_eq!(
        source.fetch(NEXT, Target::Windows, &progress).unwrap_err(),
        Error::Size
    );
    source.manifest.push_str(&"A".repeat(4097));
    assert_eq!(
        source.fetch(NEXT, Target::Windows, &progress).unwrap_err(),
        Error::Size
    );
}

#[test]
fn cancellation_before_a_request_never_opens_the_network() {
    let source = Fixture::new();
    let progress = Progress::default();
    progress.cancel.store(true, Ordering::Release);
    assert_eq!(
        source.fetch(NEXT, Target::Mac, &progress).unwrap_err(),
        Error::Cancelled
    );
    assert!(source.log.borrow().is_empty());
}

#[test]
fn cancelling_after_verification_discards_the_queued_installer() {
    let source = Fixture::new();
    let progress = Arc::new(Progress::default());
    let file = source.fetch(NEXT, Target::Windows, &progress).unwrap();
    let path = file.path().to_owned();
    let (sender, result) = mpsc::channel();
    let job = Job {
        progress: progress.clone(),
        result,
    };
    sender.send(Ok(file)).unwrap();
    assert!(path.exists());
    drop(job);
    assert_eq!(progress.check(), Err(Error::Cancelled));
    assert!(!path.exists() && !path.parent().unwrap().exists());
}

#[test]
#[ignore = "Explicit release QA. Downloads the signed public release into temporary storage."]
fn published_artifacts_verify_without_executing_them() {
    for target in TARGETS {
        let staged = prepare(
            &Github::new(VERSION),
            VERSION,
            target,
            &Progress::default(),
            verify,
        )
        .unwrap();
        println!(
            "Verified {}",
            staged.path().file_name().unwrap().to_string_lossy()
        );
    }
}
