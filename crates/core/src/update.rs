//! The decisions about updates, as rules that can be tested: when Livecanary may look for a
//! new version, what it may offer, and when it goes back to the previous version after an
//! update that does not start. See chapter 20 of `docs/design.ja.md`.
//!
//! **Not in use yet.** Nothing in the app calls this module, and nothing here uses the network
//! or changes a file. Looking for and installing an update needs signed releases, and the
//! signing key does not exist yet.

use chrono::{DateTime, Duration, Local};
use semver::Version;
use serde::{Deserialize, Serialize};

/// The least time between two automatic looks.
pub const LOOK_EVERY_HOURS: i64 = 24;
/// After this many starts in a row that did not get as far as running, Livecanary goes back.
pub const FAILED_STARTS_TO_GO_BACK: u32 = 2;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
        Look::Go if inputs.last_looked.is_some_and(|t| inputs.now - t < Duration::hours(LOOK_EVERY_HOURS)) => Look::Wait(Why::TooSoon),
        other => other,
    }
}

/// Whether Livecanary may look because the user pressed "Look now". The same as on its own,
/// except that the time since the last look does not matter.
pub fn may_look_now(inputs: &LookInputs) -> Look {
    may_connect(inputs)
}

/// Whether an update may be downloaded or installed. Checked again just before each step,
/// because a stream can start in between.
pub fn may_install(on_air: OnAir) -> bool {
    on_air == OnAir::No
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Offer {
    /// Nothing to tell the user.
    None,
    /// A newer version that Livecanary can install when the user presses the button.
    Install(Version),
    /// A newer major version. Livecanary tells the user and opens the release page; it never
    /// installs a major version itself.
    MajorOnly(Version),
}

/// What to offer when the newest published version is `latest`. A version that was installed
/// and then gone back from (`skipped`) is not offered again; later versions are.
pub fn offer(current: &Version, latest: &Version, skipped: &[Version]) -> Offer {
    if latest <= current || !latest.pre.is_empty() || skipped.contains(latest) {
        Offer::None
    } else if latest.major > current.major {
        Offer::MajorOnly(latest.clone())
    } else {
        Offer::Install(latest.clone())
    }
}

/// An update that has been installed and has not yet been seen running.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    /// The version that was installed.
    pub version: String,
    /// The version to go back to.
    pub previous: String,
    /// Starts of `version` so far that did not get as far as running.
    pub failed_starts: u32,
}

/// What Livecanary remembers about its last update (`boot.json`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct Boot {
    #[serde(default)]
    pub pending: Option<Pending>,
    /// Versions gone back from. Not offered again.
    #[serde(default)]
    pub skipped: Vec<String>,
    /// Set when going back itself failed, so that it is said once and not tried again.
    #[serde(default)]
    pub go_back_failed: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    Run,
    /// Put this version back, then start it.
    GoBack { from: String, to: String },
}

impl Boot {
    /// Just before the new version is put in place.
    pub fn installing(&mut self, version: &str, previous: &str) {
        self.pending = Some(Pending { version: version.to_string(), previous: previous.to_string(), failed_starts: 0 });
        self.go_back_failed = None;
    }

    /// The very first thing at start-up, before the window is made. `running` is the version
    /// of the program that is starting. The caller saves `self` before doing anything else.
    pub fn starting(&mut self, running: &str) -> Start {
        let Some(pending) = self.pending.as_mut() else { return Start::Run };
        if pending.version != running {
            // Another version is running (the user installed one by hand, or went back).
            self.pending = None;
            return Start::Run;
        }
        if pending.failed_starts >= FAILED_STARTS_TO_GO_BACK {
            let (from, to) = (pending.version.clone(), pending.previous.clone());
            self.pending = None;
            if !self.skipped.contains(&from) {
                self.skipped.push(from.clone());
            }
            return Start::GoBack { from, to };
        }
        // Counted as failed until `running_well` says otherwise.
        pending.failed_starts += 1;
        Start::Run
    }

    /// The window opened, the self-check passed and the first look finished.
    pub fn running_well(&mut self) {
        self.pending = None;
    }

    /// The user quit before Livecanary could tell whether it runs well. Not a failed start.
    pub fn user_quit(&mut self) {
        if let Some(pending) = self.pending.as_mut() {
            pending.failed_starts = pending.failed_starts.saturating_sub(1);
        }
    }

    /// Going back did not work. It is not tried again: Livecanary runs as it is and says so.
    pub fn going_back_failed(&mut self, why: &str) {
        self.go_back_failed = Some(why.to_string());
    }

    /// The user chose to go back to the previous version by hand.
    pub fn went_back_by_hand(&mut self, from: &str) {
        self.pending = None;
        if !self.skipped.iter().any(|v| v == from) {
            self.skipped.push(from.to_string());
        }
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
    fn never_while_live_and_never_when_that_is_not_known() {
        assert_eq!(may_look(&LookInputs { on_air: OnAir::Yes, ..inputs() }), Look::Wait(Why::OnAir));
        assert_eq!(may_look(&LookInputs { on_air: OnAir::Unknown, ..inputs() }), Look::Wait(Why::OnAirNotKnown));
        assert_eq!(may_look_now(&LookInputs { on_air: OnAir::Yes, ..inputs() }), Look::Wait(Why::OnAir));
        assert!(may_install(OnAir::No));
        assert!(!may_install(OnAir::Yes));
        assert!(!may_install(OnAir::Unknown));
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
        assert_eq!(offer(&v("0.5.0"), &v("0.5.0"), &[]), Offer::None);
        assert_eq!(offer(&v("0.5.0"), &v("0.4.0"), &[]), Offer::None);
        assert_eq!(offer(&v("0.5.0"), &v("0.6.0"), &[]), Offer::Install(v("0.6.0")));
        assert_eq!(offer(&v("0.5.0"), &v("0.6.0-beta.1"), &[]), Offer::None, "never a pre-release");
    }

    #[test]
    fn a_major_version_is_told_but_never_installed() {
        assert_eq!(offer(&v("0.9.3"), &v("1.0.0"), &[]), Offer::MajorOnly(v("1.0.0")));
        assert_eq!(offer(&v("1.2.0"), &v("1.3.0"), &[]), Offer::Install(v("1.3.0")));
    }

    #[test]
    fn a_version_gone_back_from_is_not_offered_again_but_later_ones_are() {
        let skipped = [v("0.6.0")];
        assert_eq!(offer(&v("0.5.0"), &v("0.6.0"), &skipped), Offer::None);
        assert_eq!(offer(&v("0.5.0"), &v("0.6.1"), &skipped), Offer::Install(v("0.6.1")));
    }

    #[test]
    fn an_update_that_runs_well_is_forgotten() {
        let mut boot = Boot::default();
        boot.installing("0.6.0", "0.5.0");
        assert_eq!(boot.starting("0.6.0"), Start::Run);
        boot.running_well();
        assert_eq!(boot, Boot::default());
        assert_eq!(boot.starting("0.6.0"), Start::Run);
    }

    #[test]
    fn two_failed_starts_and_the_third_goes_back() {
        let mut boot = Boot::default();
        boot.installing("0.6.0", "0.5.0");
        assert_eq!(boot.starting("0.6.0"), Start::Run);
        assert_eq!(boot.starting("0.6.0"), Start::Run);
        assert_eq!(boot.starting("0.6.0"), Start::GoBack { from: "0.6.0".into(), to: "0.5.0".into() });
        assert_eq!(boot.skipped, vec!["0.6.0".to_string()]);
        // The previous version then starts as usual, and nothing is pending.
        assert_eq!(boot.starting("0.5.0"), Start::Run);
        assert_eq!(boot.pending, None);
    }

    #[test]
    fn quitting_before_it_could_tell_is_not_a_failed_start() {
        let mut boot = Boot::default();
        boot.installing("0.6.0", "0.5.0");
        for _ in 0..5 {
            assert_eq!(boot.starting("0.6.0"), Start::Run);
            boot.user_quit();
        }
        assert_eq!(boot.pending.as_ref().unwrap().failed_starts, 0);
    }

    #[test]
    fn a_failed_go_back_is_not_tried_again() {
        let mut boot = Boot::default();
        boot.installing("0.6.0", "0.5.0");
        boot.starting("0.6.0");
        boot.starting("0.6.0");
        assert!(matches!(boot.starting("0.6.0"), Start::GoBack { .. }));
        boot.going_back_failed("the kept installer is missing");
        assert_eq!(boot.starting("0.6.0"), Start::Run, "it runs as it is");
        assert_eq!(boot.starting("0.6.0"), Start::Run);
        assert_eq!(boot.go_back_failed.as_deref(), Some("the kept installer is missing"));
    }

    #[test]
    fn another_version_running_clears_what_was_pending() {
        let mut boot = Boot::default();
        boot.installing("0.6.0", "0.5.0");
        assert_eq!(boot.starting("0.7.0"), Start::Run);
        assert_eq!(boot.pending, None);
    }

    #[test]
    fn going_back_by_hand_skips_that_version() {
        let mut boot = Boot::default();
        boot.went_back_by_hand("0.5.0");
        boot.went_back_by_hand("0.5.0");
        assert_eq!(boot.skipped, vec!["0.5.0".to_string()]);
    }

    #[test]
    fn what_is_remembered_survives_being_saved() {
        let mut boot = Boot::default();
        boot.installing("0.6.0", "0.5.0");
        boot.starting("0.6.0");
        let text = serde_json::to_string(&boot).unwrap();
        assert_eq!(serde_json::from_str::<Boot>(&text).unwrap(), boot);
        assert_eq!(serde_json::from_str::<Boot>("{}").unwrap(), Boot::default());
    }
}
