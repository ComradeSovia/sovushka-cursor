//! Verified, explicitly requested updates for the desktop clients.
//! This crate never installs or launches anything. Only a native confirmation
//! handler may start a Job. Reminder checks remain separate, header-only calls.
#![forbid(unsafe_code)]
mod manifest;
mod network;
mod stage;

pub use manifest::{parse, verify, Package, Target, TARGETS};
use network::{Github, Source};
pub use stage::{verify_file, Prepared};
use std::{
    io::Read,
    sync::{
        atomic::{AtomicBool, AtomicU8, Ordering},
        mpsc::{self, TryRecvError},
        Arc,
    },
    thread,
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MANIFEST: &str = "Sovushka-update.txt";
pub const SIGNATURE: &str = "Sovushka-update.sig";
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[repr(i32)]
pub enum Error {
    Version = 1,
    Network,
    Signature,
    Manifest,
    Size,
    Hash,
    Storage,
    Cancelled,
    Worker,
}

impl Error {
    pub fn message(self) -> &'static str {
        match self {
            Self::Version => "Only a newer stable release can be installed.",
            Self::Network => {
                "The update could not be downloaded. Check your connection and try again."
            }
            Self::Signature | Self::Manifest => {
                "The update signature or release information could not be verified."
            }
            Self::Size | Self::Hash => "The download does not match the signed release.",
            Self::Storage => {
                "The update could not be saved. Check free disk space and permissions."
            }
            Self::Cancelled => "The update was cancelled.",
            Self::Worker => "The update could not be started.",
        }
    }
}

#[derive(Default)]
struct Progress {
    cancel: AtomicBool,
    percent: AtomicU8,
}

impl Progress {
    fn check(&self) -> Result<()> {
        if self.cancel.load(Ordering::Acquire) {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }
}

fn small(source: &dyn Source, name: &str, max: usize, progress: &Progress) -> Result<Vec<u8>> {
    progress.check()?;
    let mut buffer = Vec::new();
    source
        .open(name, max as u64)?
        .take(max as u64 + 1)
        .read_to_end(&mut buffer)
        .map_err(|_| Error::Network)?;
    if buffer.len() > max {
        return Err(Error::Size);
    }
    Ok(buffer)
}

fn prepare(
    source: &dyn Source,
    version: &str,
    target: Target,
    progress: &Progress,
    authenticate: impl FnOnce(&str, Target, &[u8], &[u8]) -> Result<Package>,
) -> Result<Prepared> {
    let list = small(source, MANIFEST, manifest::MAX_MANIFEST, progress)?;
    let signature = small(source, SIGNATURE, 64, progress)?;
    let package = authenticate(version, target, &list, &signature)?;
    progress.check()?;
    let name = target.file(version);
    let installer = source.open(&name, package.bytes)?;
    stage::stage(installer, &name, package, progress)
}

pub struct Job {
    progress: Arc<Progress>,
    result: mpsc::Receiver<Result<Prepared>>,
}

impl Job {
    /// Called only after the user approves the displayed version and package type.
    pub fn start(version: &str, target: Target) -> Result<Self> {
        manifest::require_upgrade(version, VERSION)?;
        let version = version.to_owned();
        let progress = Arc::new(Progress::default());
        let worker = Arc::clone(&progress);
        let (sender, result) = mpsc::channel();
        thread::Builder::new()
            .name("Sovushka update".into())
            .spawn(move || {
                let client = Github::new(&version);
                let output = prepare(&client, &version, target, &worker, verify);
                let _ = sender.send(output);
            })
            .map_err(|_| Error::Worker)?;
        Ok(Self { progress, result })
    }

    pub fn percent(&self) -> u8 {
        self.progress.percent.load(Ordering::Relaxed)
    }

    /// Take the result once. Dropping the job before handoff cancels the download.
    pub fn poll(&self) -> Option<Result<Prepared>> {
        match self.result.try_recv() {
            Ok(v) => Some(v),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(Error::Worker)),
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        self.progress.cancel.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests;
