//! The decisions about updates, as rules that can be tested: when Livecanary may ask GitHub for
//! a new version, and what it then tells the user. See chapter 22 of `docs/design.ja.md`.
//!
//! Livecanary only tells the user that a version is out and opens its release page. It never
//! downloads or installs anything, so there is no signing key and nothing to go back from.

use chrono::{DateTime, Duration, Local};
use crate::facts::FactSheet;
use semver::Version;
use serde::{Deserialize, Serialize};

/// The least time between two automatic looks.
pub const LOOK_EVERY_HOURS: i64 = 24;

/// Whether the user has allowed looking for new versions. Until they are asked and say yes,
/// Livecanary never connects.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Consent {
    #[default]
    NotAsked,
    Allowed,
    Off,
}

/// Whether a stream is live or being recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnAir {
    Yes,
    No,
    /// Not read yet, or could not be read. Never treated as "not on air".
    Unknown,
}

/// Whether a stream is live or being recorded, from what was read. When OBS runs and its log
/// could not say, the answer is "not known", which never counts as "not on air".
pub fn on_air(sheet: &FactSheet) -> OnAir {
    match sheet.get_bool("obs.running") {
        None => OnAir::Unknown,
        Some(false) => OnAir::No,
        Some(true) => match (sheet.get_bool("obs.streaming"), sheet.get_bool("obs.recording")) {
            (Some(true), _) | (_, Some(true)) => OnAir::Yes,
            (Some(false), Some(false)) => OnAir::No,
            _ => OnAir::Unknown,
        },
    }
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    NotAllowed,
    OnAir,
    OnAirNotKnown,
    /// The settings in use came from a copy, so the user's last choice is not known for sure.
    SettingsFromCopy,
    TooSoon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Go,
    Wait(Why),
}

#[derive(Clone, Copy, Debug)]
pub struct LookInputs {
    pub consent: Consent,
    pub on_air: OnAir,
    pub settings_from_copy: bool,
    pub last_looked: Option<DateTime<Local>>,
    pub now: DateTime<Local>,
}

fn may_connect(inputs: &LookInputs) -> Look {
    if inputs.consent != Consent::Allowed {
        return Look::Wait(Why::NotAllowed);
    }
    if inputs.settings_from_copy {
        return Look::Wait(Why::SettingsFromCopy);
    }
    match inputs.on_air {
        OnAir::Yes => Look::Wait(Why::OnAir),
        OnAir::Unknown => Look::Wait(Why::OnAirNotKnown),
        OnAir::No => Look::Go,
    }
}

/// Whether Livecanary may look for a new version on its own, now.
pub fn may_look(inputs: &LookInputs) -> Look {
    match may_connect(inputs) {
        // A last look more than a day ahead means the clock was wrong then: waiting for it
        // would stop the looking for as long as the clock was ahead.
        Look::Go if inputs.last_looked.is_some_and(|t| (inputs.now - t).abs() < Duration::hours(LOOK_EVERY_HOURS)) => Look::Wait(Why::TooSoon),
        other => other,
    }
}

/// Whether Livecanary may look because the user pressed "Look now". The same as on its own,
/// except that the time since the last look does not matter.
pub fn may_look_now(inputs: &LookInputs) -> Look {
    may_connect(inputs)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Offer {
    /// Nothing to tell the user.
    None,
    /// A newer version in the same major version.
    Newer(Version),
    /// A newer major version. The user is asked to read the release notes before installing it.
    MajorNewer(Version),
}

/// What to tell the user when the newest published version is `latest`.
pub fn offer(current: &Version, latest: &Version) -> Offer {
    if latest <= current || !latest.pre.is_empty() {
        Offer::None
    } else if latest.major > current.major {
        Offer::MajorNewer(latest.clone())
    } else {
        Offer::Newer(latest.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn now() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 4, 12, 0, 0).unwrap()
    }

    fn inputs() -> LookInputs {
        LookInputs { consent: Consent::Allowed, on_air: OnAir::No, settings_from_copy: false, last_looked: None, now: now() }
    }

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn nothing_is_asked_until_the_user_has_allowed_it() {
        assert_eq!(Consent::default(), Consent::NotAsked);
        for consent in [Consent::NotAsked, Consent::Off] {
            let i = LookInputs { consent, ..inputs() };
            assert_eq!(may_look(&i), Look::Wait(Why::NotAllowed));
            assert_eq!(may_look_now(&i), Look::Wait(Why::NotAllowed));
        }
        assert_eq!(may_look(&inputs()), Look::Go);
    }

    #[test]
    fn a_last_look_far_ahead_of_the_clock_does_not_stop_the_looking() {
        let ahead = |hours| LookInputs { last_looked: Some(now() + Duration::hours(hours)), ..inputs() };
        assert_eq!(may_look(&ahead(2)), Look::Wait(Why::TooSoon));
        assert_eq!(may_look(&ahead(24 * 30)), Look::Go);
        let behind = LookInputs { last_looked: Some(now() - Duration::hours(2)), ..inputs() };
        assert_eq!(may_look(&behind), Look::Wait(Why::TooSoon));
    }

    #[test]
    fn never_while_live_and_never_when_that_is_not_known() {
        assert_eq!(may_look(&LookInputs { on_air: OnAir::Yes, ..inputs() }), Look::Wait(Why::OnAir));
        assert_eq!(may_look(&LookInputs { on_air: OnAir::Unknown, ..inputs() }), Look::Wait(Why::OnAirNotKnown));
        assert_eq!(may_look_now(&LookInputs { on_air: OnAir::Yes, ..inputs() }), Look::Wait(Why::OnAir));
    }

    #[test]
    fn not_while_the_settings_come_from_a_copy() {
        assert_eq!(may_look(&LookInputs { settings_from_copy: true, ..inputs() }), Look::Wait(Why::SettingsFromCopy));
    }

    #[test]
    fn once_a_day_on_its_own_but_the_button_does_not_wait() {
        let recent = LookInputs { last_looked: Some(now() - Duration::hours(23)), ..inputs() };
        assert_eq!(may_look(&recent), Look::Wait(Why::TooSoon));
        assert_eq!(may_look_now(&recent), Look::Go);
        let old = LookInputs { last_looked: Some(now() - Duration::hours(24)), ..inputs() };
        assert_eq!(may_look(&old), Look::Go);
    }

    #[test]
    fn only_a_newer_version_is_offered() {
        assert_eq!(offer(&v("0.5.0"), &v("0.5.0")), Offer::None);
        assert_eq!(offer(&v("0.5.0"), &v("0.4.0")), Offer::None);
        assert_eq!(offer(&v("0.5.0"), &v("0.6.0")), Offer::Newer(v("0.6.0")));
        assert_eq!(offer(&v("0.5.0"), &v("0.6.0-beta.1")), Offer::None, "never a pre-release");
    }

    #[test]
    fn a_major_version_is_told_apart() {
        assert_eq!(offer(&v("0.9.3"), &v("1.0.0")), Offer::MajorNewer(v("1.0.0")));
        assert_eq!(offer(&v("1.2.0"), &v("1.3.0")), Offer::Newer(v("1.3.0")));
    }

    fn sheet(facts: &[(&str, Option<bool>)]) -> FactSheet {
        let mut sheet = FactSheet::new("test", "2026-12-04T12:00:00+09:00");
        for (key, value) in facts {
            match value {
                Some(b) => sheet.confirm(key, *b, "test"),
                None => sheet.unknown(key, "test"),
            }
        }
        sheet
    }

    #[test]
    fn on_air_is_known_only_from_what_was_read() {
        assert_eq!(on_air(&sheet(&[("obs.running", Some(false))])), OnAir::No);
        assert_eq!(on_air(&sheet(&[])), OnAir::Unknown, "OBS not read");
        let running = |s: Option<bool>, r: Option<bool>| on_air(&sheet(&[("obs.running", Some(true)), ("obs.streaming", s), ("obs.recording", r)]));
        assert_eq!(running(Some(false), Some(false)), OnAir::No);
        assert_eq!(running(Some(true), Some(false)), OnAir::Yes);
        assert_eq!(running(Some(false), Some(true)), OnAir::Yes);
        assert_eq!(running(None, None), OnAir::Unknown, "no OBS log");
        assert_eq!(running(Some(false), None), OnAir::Unknown);
    }
}
