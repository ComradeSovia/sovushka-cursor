//! Shared desktop behavior. Network clients request only the response headers
//! of the fixed release page. Never open a link from an unverified response.
pub const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION_MAJOR"),
    ".",
    env!("CARGO_PKG_VERSION_MINOR"),
    ".",
    env!("CARGO_PKG_VERSION_PATCH")
);
pub const LATEST: &str = "https://github.com/ComradeSovia/sovushka-cursor/releases/latest";
const TAG: &str = "https://github.com/ComradeSovia/sovushka-cursor/releases/tag/";

fn parse(version: &str) -> Option<[u32; 3]> {
    let mut components = version.split('.');
    let mut out = [0; 3];
    for n in &mut out {
        let field = components.next()?;
        if field.is_empty()
            || (field.len() > 1 && field.starts_with('0'))
            || !field.bytes().all(|c| c.is_ascii_digit())
        {
            return None;
        }
        *n = field.parse().ok()?;
    }
    components.next().is_none().then_some(out)
}

/// A successful check returns the tag and whether it is newer. Only stable,
/// numeric tags under this project's release path are accepted.
pub fn check(location: &str) -> Option<(&str, bool)> {
    let tag = location.strip_prefix(TAG)?;
    let version = tag.strip_prefix('v').unwrap_or(tag);
    Some((version, parse(version)? > parse(VERSION)?))
}

// A single monochrome silhouette for menu bars and notification areas.
// Render alpha at the platform's icon size, then let the shell choose ink.
pub fn owl_mask(side: usize) -> Vec<u8> {
    fn ink(x: f32, y: f32) -> bool {
        let x = (x - 9.).abs();
        let body = (x / 7.55).powi(2) + ((y - 9.5) / 7.3).powi(2) <= 1.;
        let ear = (1.1..7.5).contains(&y) && x < 7.65 && x > 8.65 - y * 1.62;
        let eye = ((x - 3.18) / 2.64).powi(2) + ((y - 8.12) / 2.92).powi(2);
        let pupil = (x - 2.96).powi(2) + (y - 8.28).powi(2) <= 1.23 * 1.23;
        let beak = (10.55..12.7).contains(&y) && x < (12.7 - y) * 0.62;
        (body || ear) && (eye > 1. || pupil) && !beak
    }
    assert!((8..=128).contains(&side));
    let unit = 18. / (side * 4) as f32;
    (0..side * side)
        .map(|pixel| {
            let hits = (0..16)
                .filter(|sample| {
                    let x = (pixel % side * 4 + sample % 4) as f32;
                    let y = (pixel / side * 4 + sample / 4) as f32;
                    ink((x + 0.5) * unit, (y + 0.5) * unit)
                })
                .count();
            ((hits * 255 + 8) / 16) as u8
        })
        .collect()
}

#[cfg(not(windows))]
mod bridge {
    use super::*;
    use std::ffi::{c_char, CStr};

    #[no_mangle]
    extern "C" fn sovia_release_url() -> *const c_char {
        static URL: std::sync::OnceLock<std::ffi::CString> = std::sync::OnceLock::new();
        URL.get_or_init(|| std::ffi::CString::new(LATEST).unwrap())
            .as_ptr()
    }

    // The caller supplies a terminated Location header and 33 writable bytes.
    #[no_mangle]
    unsafe extern "C" fn sovia_check_location(location: *const c_char, out: *mut u8) -> i32 {
        if location.is_null() || out.is_null() {
            return -1;
        }
        let Ok(location) = (unsafe { CStr::from_ptr(location) }).to_str() else {
            return -1;
        };
        let Some((version, newer)) = check(location) else {
            return -1;
        };
        unsafe {
            std::ptr::copy_nonoverlapping(version.as_ptr(), out, version.len());
            *out.add(version.len()) = 0;
        }
        i32::from(newer)
    }

    // The caller supplies side * side bytes of storage.
    #[no_mangle]
    unsafe extern "C" fn sovia_owl_mask(side: usize, out: *mut u8) {
        if !(8..=128).contains(&side) || out.is_null() {
            return;
        }
        let mask = owl_mask(side);
        unsafe { std::ptr::copy_nonoverlapping(mask.as_ptr(), out, mask.len()) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_is_exact_and_compared_numerically() {
        assert_eq!(parse("1.11.3"), Some([1, 11, 3]));
        assert!(parse("1.11.3") > parse("1.9.9"));
        assert_eq!(check(&format!("{TAG}v{VERSION}")), Some((VERSION, false)));
        assert_eq!(check(&format!("{TAG}0.0.0")), Some(("0.0.0", false)));
        assert_eq!(
            check(&format!("{TAG}v4294967295.4294967295.4294967295"))
                .unwrap()
                .0
                .len(),
            32
        );
        for bad in [
            "0.9",
            "2.0.0-pre",
            "1.0.0#ok",
            "1.0.0.exe",
            "01.2.3",
            "1.+2.3",
            "1.2.3/",
            "1.0.0?next=1",
            "4294967296.0.0",
        ] {
            assert!(check(&format!("{TAG}v{bad}")).is_none());
        }
        assert!(check("https://example.org/releases/tag/v9.0.0").is_none());
        assert!(check(&format!("{LATEST}/v9.0.0")).is_none());
    }

    #[test]
    fn menu_glyph_is_symmetric_and_has_clear_space() {
        for side in [16, 18, 20, 24, 32, 36, 48, 64] {
            let mask = owl_mask(side);
            assert!(mask.iter().filter(|&&a| a == 255).count() > side * side / 5);
            for row in mask.chunks_exact(side) {
                assert!(row.iter().eq(row.iter().rev()));
                assert_eq!(row[0], 0);
            }
        }
    }
}
