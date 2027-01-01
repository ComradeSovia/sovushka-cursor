use super::{Error, Package, Progress, Result};
use aws_lc_rs::{
    digest::{Context, SHA256},
    rand::{SecureRandom, SystemRandom},
};
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

/// The file stays in a new private directory with a non-executable name
/// until the full signed size and digest match. Dropping it cancels handoff.
#[derive(Debug)]
pub struct Prepared {
    path: PathBuf,
    keep: bool,
}

impl Prepared {
    fn new() -> Result<Self> {
        let mut random = [0u8; 16];
        SystemRandom::new()
            .fill(&mut random)
            .map_err(|_| Error::Storage)?;
        let folder =
            std::env::temp_dir().join(format!("Sovushka-{:032x}", u128::from_le_bytes(random)));
        if !folder.is_absolute() {
            return Err(Error::Storage);
        }
        let builder = DirBuilder::new();
        #[cfg(unix)]
        let builder = {
            use std::os::unix::fs::DirBuilderExt;
            let mut private = builder;
            private.mode(0o700);
            private
        };
        builder.create(&folder).map_err(|_| Error::Storage)?;
        Ok(Self {
            path: folder.join("download.part"),
            keep: false,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn hand_off(mut self) {
        self.keep = true;
    }
}

impl Drop for Prepared {
    fn drop(&mut self) {
        if !self.keep {
            let removed = fs::remove_file(&self.path);
            #[cfg(windows)]
            if removed.is_ok() && !self.path.exists() {
                // Wine can store an ADS as a separate file. Remove a leftover
                // only after deleting the cancelled download itself.
                let _ = fs::remove_file(zone_file(&self.path));
            }
            #[cfg(not(windows))]
            let _ = removed;
            if let Some(dir) = self.path.parent() {
                let _ = fs::remove_dir(dir);
            }
        }
    }
}

#[cfg(windows)]
fn zone_file(path: &Path) -> std::ffi::OsString {
    let mut name = path.as_os_str().to_os_string();
    name.push(":Zone.Identifier");
    name
}

pub(super) fn stage(
    source: Box<dyn Read>,
    name: &str,
    expected: Package,
    progress: &Progress,
) -> Result<Prepared> {
    progress.check()?;
    receive(Prepared::new()?, source, name, expected, progress)
}

fn receive(
    mut prepared: Prepared,
    mut source: impl Read,
    name: &str,
    expected: Package,
    progress: &Progress,
) -> Result<Prepared> {
    let mut opts = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut out = opts
        .write(true)
        .create_new(true)
        .open(&prepared.path)
        .map_err(|_| Error::Storage)?;
    let mut received = 0u64;
    let mut buffer = vec![0u8; 64 * 1024];
    let mut context = Context::new(&SHA256);
    let start = Instant::now();
    loop {
        progress.check()?;
        if start.elapsed() > Duration::from_secs(300) {
            return Err(Error::Network);
        }
        let chunk = source.read(&mut buffer);
        // A user can cancel while a blocking read is in flight.
        progress.check()?;
        let n = chunk.map_err(|_| Error::Network)?;
        if n == 0 {
            break;
        }
        received += n as u64;
        if received > expected.bytes {
            return Err(Error::Size);
        }
        out.write_all(&buffer[..n]).map_err(|_| Error::Storage)?;
        context.update(&buffer[..n]);
        progress
            .percent
            .store((received * 99 / expected.bytes) as u8, Ordering::Relaxed);
    }
    if received != expected.bytes {
        return Err(Error::Size);
    }
    if context.finish().as_ref() != expected.hash {
        return Err(Error::Hash);
    }
    progress.check()?;
    out.sync_all().map_err(|_| Error::Storage)?;
    drop(out);
    verify_file(&prepared.path, &expected)?;
    progress.check()?;
    let final_path = prepared.path.with_file_name(name);
    fs::rename(&prepared.path, &final_path).map_err(|_| Error::Storage)?;
    prepared.path = final_path;
    #[cfg(windows)]
    {
        // Preserve Windows' Internet zone and normal shell safety prompts.
        fs::write(zone_file(&prepared.path), b"[ZoneTransfer]\r\nZoneId=3\r\n")
            .map_err(|_| Error::Storage)?;
    }
    progress.check()?;
    Ok(prepared)
}

/// Also used by the release verifier, which never launches an installer.
pub fn verify_file(path: &Path, expected: &Package) -> Result<()> {
    let mut file = File::open(path).map_err(|_| Error::Storage)?;
    let metadata = file.metadata().map_err(|_| Error::Storage)?;
    if !metadata.is_file() || metadata.len() != expected.bytes {
        return Err(Error::Size);
    }
    let mut context = Context::new(&SHA256);
    let mut buffer = [0; 64 * 1024];
    loop {
        let n = file.read(&mut buffer).map_err(|_| Error::Storage)?;
        if n == 0 {
            break;
        }
        context.update(&buffer[..n]);
    }
    if context.finish().as_ref() != expected.hash {
        return Err(Error::Hash);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    struct Interrupted<'a> {
        state: &'a Progress,
        cancel: bool,
        reads: usize,
    }

    impl Read for Interrupted<'_> {
        fn read(&mut self, data: &mut [u8]) -> io::Result<usize> {
            self.reads += 1;
            match self.reads {
                1 => {
                    data[..4096].fill(42);
                    Ok(4096)
                }
                2 if self.cancel => {
                    self.state.cancel.store(true, Ordering::Release);
                    Ok(0)
                }
                2 => Err(io::ErrorKind::ConnectionReset.into()),
                _ => panic!("read after cancellation or connection loss"),
            }
        }
    }

    #[test]
    fn interrupted_transfer_removes_partial_file_and_directory() {
        for cancel in [true, false] {
            let state = Progress::default();
            let download = Prepared::new().unwrap();
            let partial = download.path.clone();
            let directory = partial.parent().unwrap();
            let source = Interrupted {
                state: &state,
                cancel,
                reads: 0,
            };
            let expected = Package {
                bytes: 8192,
                hash: [0; 32],
            };
            let error = receive(download, source, "fixture.pkg", expected, &state).unwrap_err();
            assert_eq!(
                error,
                if cancel {
                    Error::Cancelled
                } else {
                    Error::Network
                }
            );
            assert_eq!(state.percent.load(Ordering::Acquire), 49);
            assert!(!partial.exists());
            assert!(!directory.exists());
        }
    }
}
