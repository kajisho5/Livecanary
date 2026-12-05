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

/// Remembers that the window was kept down while OBS was open, so that it comes up once when
/// OBS is closed: what got worse during the stream is then seen after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeldBack {
    held: bool,
}

impl HeldBack {
    /// After a look: whether the window comes up now. `worse` is whether the state got worse
    /// with this look, `may_show` what [`may_pop_up`] said.
    pub fn after_look(&mut self, sheet: &FactSheet, worse: bool, may_show: bool) -> bool {
        let obs_closed = sheet.get_bool("obs.running") == Some(false);
        if worse && !may_show {
            self.held = true;
            return false;
        }
        if worse || (self.held && obs_closed) {
            self.held = false;
            return true;
        }
        false
    }

    /// The user opened the window, or it was open already: what was held back has been seen.
    pub fn seen(&mut self) {
        self.held = false;
    }

    /// The window was to come up but could not be shown: keep it for the next time.
    pub fn not_shown(&mut self) {
        self.held = true;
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
    /// OBS is open and the user chose to keep quiet while it is: a stream from a plugin does not
    /// show in OBS's log.
    ObsOpen,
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
    /// Whether OBS is running, if that could be read.
    pub obs_open: Option<bool>,
    /// The user's setting: nothing on screen and no asking while OBS is open.
    pub quiet_while_obs_open: bool,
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
        OnAir::No if inputs.quiet_while_obs_open && inputs.obs_open != Some(false) => Look::Wait(Why::ObsOpen),
        OnAir::No => Look::Go,
    }
}

/// Whether the window may come up by itself after a look. While a stream may be live nothing
/// appears, unless the user asked to see alerts then. A stream from a plugin does not show in
/// OBS's log, so the user can also keep the window down for as long as OBS is open.
pub fn may_pop_up(sheet: &FactSheet, alert: bool, alerts_while_live: bool, quiet_while_obs_open: bool) -> bool {
    let obs_closed = sheet.get_bool("obs.running") == Some(false);
    let idle = obs_closed || (!quiet_while_obs_open && sheet.get_bool("obs.streaming") == Some(false));
    idle || (alert && alerts_while_live)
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
        LookInputs {
            consent: Consent::Allowed,
            on_air: OnAir::No,
            settings_from_copy: false,
            obs_open: Some(false),
            quiet_while_obs_open: true,
            last_looked: None,
            now: now(),
        }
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
    fn not_while_obs_is_open_when_the_user_keeps_quiet_then() {
        let open = LookInputs { obs_open: Some(true), ..inputs() };
        assert_eq!(may_look(&open), Look::Wait(Why::ObsOpen));
        assert_eq!(may_look_now(&open), Look::Wait(Why::ObsOpen));
        assert_eq!(may_look(&LookInputs { obs_open: None, ..inputs() }), Look::Wait(Why::ObsOpen));
        assert_eq!(may_look(&LookInputs { quiet_while_obs_open: false, ..open }), Look::Go);
        assert_eq!(may_look(&inputs()), Look::Go, "OBS closed");
    }

    #[test]
    fn the_window_stays_down_while_obs_is_open_when_the_user_keeps_quiet_then() {
        let open_idle = sheet(&[("obs.running", Some(true)), ("obs.streaming", Some(false))]);
        let closed = sheet(&[("obs.running", Some(false))]);
        let live = sheet(&[("obs.running", Some(true)), ("obs.streaming", Some(true))]);
        let unread = sheet(&[("obs.running", None)]);
        assert!(may_pop_up(&open_idle, false, false, false));
        assert!(!may_pop_up(&open_idle, false, false, true));
        assert!(may_pop_up(&closed, false, false, true));
        assert!(!may_pop_up(&live, false, false, false));
        assert!(!may_pop_up(&unread, false, false, false));
        assert!(may_pop_up(&live, true, true, true), "alerts the user asked to see while live");
        assert!(!may_pop_up(&live, false, true, true), "only alerts");
    }

    #[test]
    fn what_was_held_back_while_obs_was_open_comes_up_once_when_it_closes() {
        let open = sheet(&[("obs.running", Some(true)), ("obs.streaming", Some(false))]);
        let unread = sheet(&[("obs.running", None)]);
        let closed = sheet(&[("obs.running", Some(false))]);
        let mut held = HeldBack::default();
        assert!(!held.after_look(&open, true, false), "kept down while OBS is open");
        assert!(!held.after_look(&open, false, true));
        assert!(!held.after_look(&unread, false, false), "not while it is not known that OBS closed");
        assert!(held.after_look(&closed, false, true), "comes up when OBS closes");
        assert!(!held.after_look(&closed, false, true), "once");
    }

    #[test]
    fn nothing_comes_up_when_obs_closes_if_nothing_was_held_back_or_it_was_seen() {
        let open = sheet(&[("obs.running", Some(true))]);
        let closed = sheet(&[("obs.running", Some(false))]);
        let mut held = HeldBack::default();
        assert!(!held.after_look(&closed, false, true));
        assert!(!held.after_look(&open, true, false));
        held.seen();
        assert!(!held.after_look(&closed, false, true), "the user opened the window meanwhile");
        assert!(!held.after_look(&open, true, false));
        assert!(held.after_look(&closed, false, true));
        held.not_shown();
        assert!(held.after_look(&closed, false, true), "comes up at the next look if it could not be shown");
        assert!(held.after_look(&closed, true, true), "getting worse with OBS closed comes up as before");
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
