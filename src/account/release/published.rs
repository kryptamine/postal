use std::{error::Error, fmt::Write, time::Duration};

use aws_lc_rs::digest::{SHA256, digest};
use chrono::{DateTime, TimeDelta, Utc};

use crate::account::release::{failure::Failure, version::Version};

/// The archive of this build's target, as `make dist` names it, and the
/// directory inside it that holds the binary.
pub const ARCHIVE: &str = concat!("postal-", env!("POSTAL_TARGET"));

const ARCHIVE_LIMIT: u64 = 256 * 1024 * 1024;

/// mise takes no younger release by default, and a Homebrew formula
/// follows a release only after a while.
const SETTLED: TimeDelta = TimeDelta::hours(24);

/// The latest release, read from where `latest` redirects: unlike GitHub's
/// API, the page has no rate limit.
pub fn latest() -> Result<Version, Box<dyn Error>> {
    let url = format!("{}/latest", base());
    let response = agent(Duration::from_secs(30), 0)
        .get(&url)
        .call()
        .map_err(|error| unfetched(&url, &error))?;
    let tag = response
        .headers()
        .get("location")
        .and_then(|location| location.to_str().ok())
        .and_then(|location| location.rsplit_once("/tag/v"))
        .map(|(_, tag)| tag)
        .ok_or_else(|| format!("{url} names no release"))?;
    Ok(tag.parse()?)
}

/// Whether a package manager can be expected to have release `version`.
pub fn settled(version: Version) -> Result<bool, Box<dyn Error>> {
    let url = format!("{}.sha256", archive_url(version));
    let response = agent(Duration::from_secs(30), 10)
        .get(&url)
        .call()
        .map_err(|error| unfetched(&url, &error))?;
    let date = response
        .headers()
        .get("last-modified")
        .and_then(|date| date.to_str().ok())
        .ok_or_else(|| format!("{url} has no date"))?;
    Ok(Utc::now().signed_duration_since(DateTime::parse_from_rfc2822(date)?) >= SETTLED)
}

/// This target's archive of release `version`, checked against its sha256.
pub fn archive(version: Version) -> Result<Vec<u8>, Failure> {
    let agent = agent(Duration::from_secs(300), 10);
    let url = archive_url(version);
    let archive = match agent.get(&url).call() {
        Err(ureq::Error::StatusCode(404)) => {
            return Err(Failure::Missed(format!(
                "release {version} has no {ARCHIVE}; build from source"
            )));
        }
        response => response
            .map_err(|error| unfetched(&url, &error))?
            .body_mut()
            .with_config()
            .limit(ARCHIVE_LIMIT)
            .read_to_vec()
            .map_err(Failure::missed)?,
    };

    let sums = format!("{url}.sha256");
    let checksum = agent
        .get(&sums)
        .call()
        .map_err(|error| unfetched(&sums, &error))?
        .body_mut()
        .read_to_string()
        .map_err(Failure::missed)?;
    let expected = checksum.split_whitespace().next().unwrap_or_default();
    if hex(digest(&SHA256, &archive).as_ref()) != expected.to_ascii_lowercase() {
        return Err(Failure::Refused(format!("{url} does not match its sha256")));
    }

    Ok(archive)
}

fn archive_url(version: Version) -> String {
    format!("{}/download/v{version}/{ARCHIVE}.tar.gz", base())
}

/// Test seam: `POSTAL_RELEASES_URL` stands in for GitHub's releases page.
fn base() -> String {
    std::env::var("POSTAL_RELEASES_URL")
        .unwrap_or_else(|_unset| "https://github.com/kryptamine/postal/releases".to_owned())
}

fn agent(timeout: Duration, redirects: u32) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .max_redirects(redirects)
        .https_only(base().starts_with("https://"))
        .build()
        .into()
}

fn unfetched(url: &str, error: &ureq::Error) -> Failure {
    Failure::Missed(format!("fetching {url} failed: {error}"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").ok();
        text
    })
}
