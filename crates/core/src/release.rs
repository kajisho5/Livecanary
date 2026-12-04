//! Asking GitHub whether there is a newer version, and reading the answer. Chapter 22 of
//! `docs/design.ja.md`.
//!
//! This is Livecanary's only connection. It asks one fixed address, sends nothing about the PC
//! (the request carries only `User-Agent: Livecanary`, without the version), and downloads no
//! update: the user installs a new version by hand from the release page.

use crate::update::{offer, Offer};
use chrono::{DateTime, Local};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// The one address Livecanary asks. GitHub answers with the newest release that is neither a
/// draft nor a pre-release (https://docs.github.com/en/rest/releases/releases).
pub const LATEST_URL: &str = "https://api.github.com/repos/kajisho5/Livecanary/releases/latest";
/// A release page must start with this, or it is not opened.
pub const PAGE_PREFIX: &str = "https://github.com/kajisho5/Livecanary/releases/";
/// GitHub's REST API needs a User-Agent
/// (https://docs.github.com/en/rest/using-the-rest-api/getting-started-with-the-rest-api).
/// It does not carry the version, so that nothing about this PC is told.
pub const USER_AGENT: &str = "Livecanary";
/// How long one question may take before it counts as failed.
pub const TIMEOUT: Duration = Duration::from_secs(20);

/// Which installer fits this PC.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Os {
    Windows,
    Macos,
    Other,
}

impl Os {
    pub fn this() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Macos
        } else {
            Os::Other
        }
    }

    /// The ends of the names of the installers built for this system (see the build workflow), in
    /// the order to look for them. The Mac app is one for Apple silicon and Intel from 0.9.0
    /// (`_universal.dmg`); up to 0.8.1 it was for Apple silicon only (`_aarch64.dmg`).
    fn installer_suffixes(self) -> &'static [&'static str] {
        match self {
            Os::Windows => &["_x64-setup.exe"],
            Os::Macos => &["_universal.dmg", "_aarch64.dmg"],
            Os::Other => &[],
        }
    }
}

/// The newest published version, as GitHub described it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// The day it was published, on this PC's calendar (YYYY-MM-DD).
    pub published: String,
    /// The release page. Always starts with [`PAGE_PREFIX`].
    pub page: String,
    /// The installer for this PC, if the release has one.
    pub file: Option<String>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

#[derive(Deserialize)]
struct Answer {
    tag_name: String,
    published_at: Option<String>,
    html_url: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

/// Reads GitHub's answer for the latest release. Anything that does not have the expected shape
/// is an error, never "nothing newer".
pub fn parse_latest(body: &str, os: Os) -> Result<Release, String> {
    let answer: Answer = serde_json::from_str(body).map_err(|e| format!("GitHub's answer could not be read: {e}"))?;
    let tag = answer.tag_name.strip_prefix('v').unwrap_or(&answer.tag_name);
    let version = Version::parse(tag).map_err(|e| format!("the release name {:?} is not a version: {e}", answer.tag_name))?;
    if !version.pre.is_empty() {
        return Err(format!("the latest release {version} is marked as a test version"));
    }
    if !answer.html_url.starts_with(PAGE_PREFIX) || answer.html_url.contains(char::is_whitespace) {
        return Err(format!("the release page {:?} is not on Livecanary's GitHub", answer.html_url));
    }
    let published = answer.published_at.as_deref().ok_or("the release has no publication date")?;
    let published = DateTime::parse_from_rfc3339(published).map_err(|e| format!("the publication date {published:?} could not be read: {e}"))?;
    let file = os.installer_suffixes().iter().find_map(|suffix| answer.assets.iter().find(|a| a.name.ends_with(suffix)).map(|a| a.name.clone()));
    Ok(Release {
        version: version.to_string(),
        published: published.with_timezone(&Local).format("%Y-%m-%d").to_string(),
        page: answer.html_url,
        file,
    })
}

/// What one question to GitHub found.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Found {
    /// The newest published version (it may be the one already running).
    Latest { release: Release },
    /// GitHub has no release that is neither a draft nor a pre-release yet.
    NonePublished,
    /// GitHub answered, but said that this network has asked too often. GitHub allows 60
    /// questions an hour per IP address without logging in, and PCs that share one address
    /// share the limit (https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api).
    Limited { why: String },
    /// The question did not get an answer that could be read.
    Failed { why: String },
}

/// The last question, kept in `updates.json` so that Livecanary asks at most once a day, also
/// across restarts.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Looked {
    /// When it was asked (RFC 3339, this PC's time).
    pub at: String,
    pub found: Found,
}

impl Looked {
    pub fn at_time(&self) -> Option<DateTime<Local>> {
        DateTime::parse_from_rfc3339(&self.at).ok().map(|t| t.with_timezone(&Local))
    }
}

/// What the window shows about the last question.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Outcome {
    /// Never asked.
    NotYet,
    /// Nothing newer than the version running.
    UpToDate,
    /// A newer version. `major` is true when its major version is higher: the window then asks
    /// the user to read the release notes first.
    Newer { release: Release, major: bool },
    NonePublished,
    Failed { why: String },
}

/// What to show, given the last question and the version running now. Worked out each time,
/// because the user may have installed the new version since.
pub fn outcome(last: Option<&Looked>, current: &Version) -> Outcome {
    let Some(last) = last else { return Outcome::NotYet };
    match &last.found {
        Found::NonePublished => Outcome::NonePublished,
        Found::Failed { why } | Found::Limited { why } => Outcome::Failed { why: why.clone() },
        Found::Latest { release } => match Version::parse(&release.version) {
            Err(e) => Outcome::Failed { why: format!("the kept version {:?} could not be read: {e}", release.version) },
            Ok(latest) => match offer(current, &latest) {
                Offer::None => Outcome::UpToDate,
                Offer::Newer(_) => Outcome::Newer { release: release.clone(), major: false },
                Offer::MajorNewer(_) => Outcome::Newer { release: release.clone(), major: true },
            },
        },
    }
}

/// Asks GitHub once, and reads the answer. Blocks for at most [`TIMEOUT`]; call it away from
/// anything that must not wait.
pub fn ask(os: Os) -> Found {
    // The system's own TLS (SChannel on Windows, Security on macOS) and its certificates, as
    // a browser on this PC would use.
    let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .user_agent(USER_AGENT)
        .tls_config(tls)
        // Every answer is read here, also an error, so that GitHub's limit can be told apart.
        .http_status_as_error(false)
        .build()
        .into();
    let answer = agent.get(LATEST_URL).header("Accept", "application/vnd.github+json").header("X-GitHub-Api-Version", "2022-11-28").call();
    let mut response = match answer {
        Ok(response) => response,
        Err(e) => return Found::Failed { why: format!("could not reach GitHub: {e}") },
    };
    let code = response.status().as_u16();
    let header = |name: &str| response.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
    match code {
        200 => match response.body_mut().with_config().limit(1024 * 1024).read_to_string() {
            Ok(body) => match parse_latest(&body, os) {
                Ok(release) => Found::Latest { release },
                Err(why) => Found::Failed { why },
            },
            Err(e) => Found::Failed { why: format!("GitHub's answer could not be read: {e}") },
        },
        // GitHub answers 404 while every release is a draft or a pre-release.
        404 => Found::NonePublished,
        // GitHub's limit: 403 or 429 with no questions remaining, or with a time to wait.
        403 | 429 if header("x-ratelimit-remaining").as_deref() == Some("0") || header("retry-after").is_some() => {
            Found::Limited { why: format!("GitHub's limit of questions for this network was reached (HTTP {code}); asking again tomorrow") }
        }
        _ => Found::Failed { why: format!("GitHub answered HTTP {code}") },
    }
}
