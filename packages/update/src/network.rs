//! Downloads are anonymous. No cookies, proxy credentials, referrers,
//! automatic redirects, executable URLs from metadata or URL logging.
use super::{Error, Result};
use std::{
    io::Read,
    time::{Duration, Instant},
};
use ureq::Agent;

const RELEASES: &str = "https://github.com/ComradeSovia/sovushka-cursor/releases/download";
const CDN: &str =
    "https://release-assets.githubusercontent.com/github-production-release-asset/1517877547/";

fn asset_redirect(value: &str) -> bool {
    if value.len() > 8192
        || !value
            .bytes()
            .all(|c| c.is_ascii_graphic() && c != b'\\' && c != b'#')
    {
        return false;
    }
    let Some(rest) = value.strip_prefix(CDN) else {
        return false;
    };
    let id = rest.split('?').next().unwrap_or_default();
    !id.is_empty() && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
}

pub(super) trait Source {
    fn open(&self, name: &str, max: u64) -> Result<Box<dyn Read>>;
}

pub(super) struct Github {
    agent: Agent,
    version: String,
    started: Instant,
}

impl Github {
    pub(super) fn new(version: &str) -> Self {
        let agent = Agent::config_builder()
            .proxy(None)
            .https_only(true)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .timeout_global(Some(Duration::from_secs(300)))
            .timeout_connect(Some(Duration::from_secs(12)))
            .timeout_recv_response(Some(Duration::from_secs(20)))
            .timeout_recv_body(Some(Duration::from_secs(240)))
            .user_agent("Sovushka Cursor")
            .build()
            .new_agent();
        Self {
            agent,
            version: version.into(),
            started: Instant::now(),
        }
    }
}

impl Source for Github {
    fn open(&self, name: &str, max: u64) -> Result<Box<dyn Read>> {
        let mut url = format!("{RELEASES}/v{}/{name}", self.version);
        for hop in 0..=1 {
            if self.started.elapsed() > Duration::from_secs(300) {
                return Err(Error::Network);
            }
            let response = self
                .agent
                .get(&url)
                .header("Accept-Encoding", "identity")
                .call()
                .map_err(|_| Error::Network)?;
            let headers = response.headers();
            match response.status().as_u16() {
                301 | 302 | 303 | 307 | 308 if hop == 0 => {
                    let next = headers
                        .get("location")
                        .and_then(|h| h.to_str().ok())
                        .filter(|s| asset_redirect(s))
                        .ok_or(Error::Network)?;
                    url = next.to_owned();
                }
                200 => {
                    if headers.contains_key("content-encoding")
                        || headers.get("content-length").is_some_and(|s| {
                            s.to_str()
                                .ok()
                                .and_then(|n| n.parse::<u64>().ok())
                                .is_none_or(|n| n > max)
                        })
                    {
                        return Err(Error::Size);
                    }
                    return Ok(Box::new(response.into_body().into_reader()));
                }
                _ => return Err(Error::Network),
            }
        }
        Err(Error::Network)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_single_project_asset_on_the_expected_https_origin() {
        let good = format!("{CDN}e0db0ad8-25d5-483e-812d-eebb75b66e00?sp=r&sig=signed%2Fvalue");
        assert!(asset_redirect(&good));
        for url in [
            good.replace("https:", "http:"),
            good.replace(".com/", ".com.example.org/"),
            good.replace(".com/", ".com@example.org/"),
            good.replace("1517877547", "88888"),
            good.replace("https://", "https://name@"),
            format!("{CDN}../other?sig=ok"),
            format!("{CDN}123\\other"),
            format!("{CDN}123%2Fother"),
            format!("{CDN}123\nok"),
            format!("{good}#ref"),
            "https://example.com/installer".into(),
        ] {
            assert!(!asset_redirect(&url));
        }
    }
}
