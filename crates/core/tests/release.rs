//! Reading GitHub's answer about the latest release, and what the window is told. Runs on any
//! system and uses no network.

use livecanary_core::release::{outcome, parse_latest, Found, Looked, Os, Outcome, Release};
use semver::Version;

fn answer(tag: &str, page: &str) -> String {
    format!(
        r#"{{"tag_name":"{tag}","name":"Livecanary {tag}","prerelease":false,"draft":false,
        "published_at":"2026-12-10T03:20:00Z","html_url":"{page}","body":"What changed",
        "assets":[{{"name":"Livecanary_0.8.0_aarch64.dmg"}},{{"name":"Livecanary_0.8.0_x64-setup.exe"}}]}}"#
    )
}

const PAGE: &str = "https://github.com/kajisho5/Livecanary/releases/tag/v0.8.0";

#[test]
fn the_version_the_page_and_the_installer_for_this_pc_are_read() {
    let release = parse_latest(&answer("v0.8.0", PAGE), Os::Windows).unwrap();
    assert_eq!(release.version, "0.8.0");
    assert_eq!(release.page, PAGE);
    assert_eq!(release.file.as_deref(), Some("Livecanary_0.8.0_x64-setup.exe"));
    assert_eq!(release.published.len(), 10, "a day, YYYY-MM-DD: {}", release.published);
    assert_eq!(parse_latest(&answer("v0.8.0", PAGE), Os::Macos).unwrap().file.as_deref(), Some("Livecanary_0.8.0_aarch64.dmg"));
    assert_eq!(parse_latest(&answer("v0.8.0", PAGE), Os::Other).unwrap().file, None);
    // A tag without the "v" is read too.
    assert_eq!(parse_latest(&answer("0.8.0", PAGE), Os::Windows).unwrap().version, "0.8.0");
}

#[test]
fn the_mac_app_for_both_kinds_of_mac_is_taken_before_the_one_for_apple_silicon_only() {
    let both = r#"{"tag_name":"v0.9.0","published_at":"2026-12-10T03:20:00Z","html_url":"https://github.com/kajisho5/Livecanary/releases/tag/v0.9.0",
        "assets":[{"name":"Livecanary_0.9.0_x64-setup.exe"},{"name":"Livecanary_0.9.0_aarch64.dmg"},{"name":"Livecanary_0.9.0_universal.dmg"}]}"#;
    assert_eq!(parse_latest(both, Os::Macos).unwrap().file.as_deref(), Some("Livecanary_0.9.0_universal.dmg"));
    assert_eq!(parse_latest(both, Os::Windows).unwrap().file.as_deref(), Some("Livecanary_0.9.0_x64-setup.exe"));
}

#[test]
fn a_page_anywhere_else_is_refused() {
    for page in ["https://example.com/kajisho5/Livecanary/releases/tag/v0.8.0", "http://github.com/kajisho5/Livecanary/releases/tag/v0.8.0", "https://github.com/someone/Livecanary/releases/tag/v0.8.0", "https://github.com/kajisho5/Livecanary/releases/ x"] {
        assert!(parse_latest(&answer("v0.8.0", page), Os::Windows).is_err(), "{page}");
    }
}

#[test]
fn an_answer_of_the_wrong_shape_is_an_error_and_never_nothing_newer() {
    assert!(parse_latest("not json", Os::Windows).is_err());
    assert!(parse_latest("{}", Os::Windows).is_err());
    assert!(parse_latest(&answer("latest", PAGE), Os::Windows).is_err());
    assert!(parse_latest(&answer("v0.9.0-beta.1", PAGE), Os::Windows).is_err(), "a test version is not offered");
    let no_date = answer("v0.8.0", PAGE).replace(r#""published_at":"2026-12-10T03:20:00Z""#, r#""published_at":null"#);
    assert!(parse_latest(&no_date, Os::Windows).is_err());
}

fn looked(found: Found) -> Looked {
    Looked { at: "2026-12-11T11:02:00+09:00".into(), found }
}

fn latest(version: &str) -> Found {
    Found::Latest { release: Release { version: version.into(), published: "2026-12-10".into(), page: PAGE.into(), file: None } }
}

#[test]
fn what_the_window_is_told_depends_on_the_version_running_now() {
    let v = |t: &str| Version::parse(t).unwrap();
    assert_eq!(outcome(None, &v("0.8.0")), Outcome::NotYet);
    assert!(matches!(outcome(Some(&looked(latest("0.8.0"))), &v("0.7.0")), Outcome::Newer { major: false, .. }));
    // After the user installed it, the same answer means nothing newer.
    assert_eq!(outcome(Some(&looked(latest("0.8.0"))), &v("0.8.0")), Outcome::UpToDate);
    assert!(matches!(outcome(Some(&looked(latest("1.0.0"))), &v("0.8.0")), Outcome::Newer { major: true, .. }));
    assert_eq!(outcome(Some(&looked(Found::NonePublished)), &v("0.8.0")), Outcome::NonePublished);
    // GitHub's limit is shown as a failed question with its reason, never as nothing newer.
    let limited = Found::Limited { why: "GitHub's limit of questions for this network was reached (HTTP 403)".into() };
    assert!(matches!(outcome(Some(&looked(limited)), &v("0.8.0")), Outcome::Failed { .. }));
    assert_eq!(outcome(Some(&looked(Found::Failed { why: "could not reach GitHub".into() })), &v("0.8.0")), Outcome::Failed { why: "could not reach GitHub".into() });
}

#[test]
fn the_last_question_survives_being_saved() {
    let before = looked(latest("0.8.0"));
    let text = serde_json::to_string(&before).unwrap();
    assert_eq!(serde_json::from_str::<Looked>(&text).unwrap(), before);
    assert!(before.at_time().is_some());
}
