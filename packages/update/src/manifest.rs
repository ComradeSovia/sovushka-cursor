use super::{Error, Result};
use aws_lc_rs::signature::{UnparsedPublicKey, ED25519};

pub(crate) const MAX_MANIFEST: usize = 4096;
const MAX_INSTALLER: u64 = 160 * 1024 * 1024;
const HEADER: &str = "Sovushka Cursor update 1";

/// A release can describe only these pre-defined packages. The release
/// producer cannot supply an arbitrary URL, file path or launch command.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Target {
    Mac = 1,
    Windows,
    Deb,
    Rpm,
    Arch,
    Portable,
}

pub const TARGETS: [Target; 6] = [
    Target::Mac,
    Target::Windows,
    Target::Deb,
    Target::Rpm,
    Target::Arch,
    Target::Portable,
];

impl Target {
    fn label(self) -> &'static str {
        match self {
            Self::Mac => "macos",
            Self::Windows => "windows",
            Self::Deb => "deb",
            Self::Rpm => "rpm",
            Self::Arch => "arch",
            Self::Portable => "portable",
        }
    }

    pub fn file(self, version: &str) -> String {
        match self {
            Self::Mac => "Sovushka-macOS.pkg".into(),
            Self::Windows => "Sovushka-Setup-x64.exe".into(),
            Self::Deb => format!("sovushka-cursor_{version}-1_amd64.deb"),
            Self::Rpm => format!("sovushka-cursor-{version}-1.x86_64.rpm"),
            Self::Arch => format!("sovushka-cursor-{version}-1-x86_64.pkg.tar.zst"),
            Self::Portable => "Sovushka-SteamOS-x86_64.tar.gz".into(),
        }
    }
}

pub fn parse(version: &str) -> Option<[u32; 3]> {
    let mut fields = version.split('.');
    let mut numbers = [0; 3];
    for number in &mut numbers {
        let field = fields.next()?;
        if field.is_empty()
            || (field.len() > 1 && field.starts_with('0'))
            || !field.bytes().all(|c| c.is_ascii_digit())
        {
            return None;
        }
        *number = field.parse().ok()?;
    }
    fields.next().is_none().then_some(numbers)
}

pub(crate) fn require_upgrade(version: &str, installed: &str) -> Result<()> {
    if parse(version).ok_or(Error::Version)? <= parse(installed).ok_or(Error::Version)? {
        return Err(Error::Version);
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub struct Package {
    pub bytes: u64,
    pub hash: [u8; 32],
}

fn hex32(text: &str) -> Result<[u8; 32]> {
    if text.len() != 64
        || !text
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    {
        return Err(Error::Manifest);
    }
    let mut result = [0; 32];
    for (i, byte) in result.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).map_err(|_| Error::Manifest)?;
    }
    Ok(result)
}

pub fn verify(version: &str, target: Target, data: &[u8], signature: &[u8]) -> Result<Package> {
    let key = hex32(include_str!("../release.pub").trim_end())?;
    signed_package(&key, version, target, data, signature)
}

pub(super) fn signed_package(
    key: &[u8; 32],
    version: &str,
    target: Target,
    data: &[u8],
    signature: &[u8],
) -> Result<Package> {
    if data.len() > MAX_MANIFEST || signature.len() != 64 {
        return Err(Error::Signature);
    }
    UnparsedPublicKey::new(&ED25519, key)
        .verify(data, signature)
        .map_err(|_| Error::Signature)?;
    let document = std::str::from_utf8(data).map_err(|_| Error::Manifest)?;
    let mut rows = document
        .strip_suffix('\n')
        .ok_or(Error::Manifest)?
        .split('\n');
    if rows.next() != Some(HEADER)
        || parse(version).is_none()
        || rows.next() != Some(&format!("version {version}"))
    {
        return Err(Error::Manifest);
    }
    let mut selected = None;
    for kind in TARGETS {
        let row = rows.next().ok_or(Error::Manifest)?;
        let mut parts = row.split(' ');
        if parts.next() != Some(kind.label()) {
            return Err(Error::Manifest);
        }
        let hash = hex32(parts.next().ok_or(Error::Manifest)?)?;
        let size = parts.next().ok_or(Error::Manifest)?;
        let bytes = size.parse::<u64>().map_err(|_| Error::Manifest)?;
        if size != bytes.to_string()
            || !(1_000_000..=MAX_INSTALLER).contains(&bytes)
            || parts.next() != Some(&kind.file(version))
            || parts.next().is_some()
        {
            return Err(Error::Manifest);
        }
        if kind == target {
            selected = Some(Package { bytes, hash });
        }
    }
    if rows.next().is_some() {
        return Err(Error::Manifest);
    }
    selected.ok_or(Error::Manifest)
}
