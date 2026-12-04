use chrono::{DateTime, Duration, Local, TimeZone};
use livecanary_core::facts::{Device, Fact, FactSheet, Status};
use livecanary_core::monitor::Monitor;
use livecanary_core::obslog::{self, LogEventKind};
use livecanary_core::osprobe::{macos, windows};
use livecanary_core::report::{self, RowStatus, State};
use livecanary_core::rules::{self, Level};
use livecanary_core::statusfile::{self, StatusLevel};
use livecanary_core::timeline::{self, EventKind};
use livecanary_core::{obsconfig, probe, snapshot};
use serde_json::{json, Value};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn noon() -> DateTime<Local> {
    Local.with_ymd_and_hms(2026, 12, 4, 12, 0, 0).unwrap()
}

fn listed(devices: Vec<Device>) -> Option<Fact> {
    let _ = devices;
    Some(Fact { value: Value::Bool(true), status: Status::Confirmed, how: "test".into() })
}

fn device(name: &str, class: &str, id: &str, used: bool) -> Device {
    Device { id: id.into(), name: name.into(), class: class.into(), driver_version: Some("1.0".into()), status: None, used_by_obs: used }
}

fn windows_sheet() -> FactSheet {
    let mut sheet = FactSheet::new("windows", "2026-12-04T12:00:00+09:00");
    sheet.confirm("obs.running", true, "test");
    sheet.confirm("obs.streaming", false, "test");
    sheet.confirm("obs.log_file", "x.txt", "test");
    sheet.confirm("obs.version", "33.0.1", "test");
    sheet.confirm("obs.audio_lag_restarts", 0, "test");
    sheet.confirm("power.usb_selective_suspend_present", true, "test");
    sheet.confirm("power.usb_selective_suspend_ac", 0, "test");
    sheet.confirm("power.usb_selective_suspend_hidden", false, "test");
    sheet.devices = vec![device("Delta Capture 4K", "Camera", "USB\\A1", true), device("Line (Nimbus Audio 8)", "AudioEndpoint", "SWD\\1", true)];
    sheet.devices_status = listed(vec![]);
    sheet
}

// ---- OBS log -------------------------------------------------------------------------------

#[test]
fn reads_an_obs_log() {
    let log = obslog::parse(&fixture("obs-windows.txt"));
    assert_eq!(log.version.as_deref(), Some("33.0.1"));
    assert_eq!(log.platform.as_deref(), Some("64-bit, windows"));
    assert_eq!(log.running_as_admin, Some(false));
    assert_eq!(log.modules, ["win-wasapi.dll", "win-dshow.dll", "obs-browser.dll", "example-third-party.dll"]);
    assert_eq!(log.video_devices, ["Delta Capture 4K"]);
    assert_eq!(log.audio_devices, ["Line (Nimbus Audio 8)"]);
    assert!(log.streaming && log.recording && !log.clean_exit);
    assert_eq!(log.max_audio_buffering_ms, Some(960));
    assert_eq!(log.audio_lag_restarts, 1);
    assert_eq!(obslog::last_record_extension(&log).as_deref(), Some("mp4"));
    let kinds: Vec<&LogEventKind> = log.events.iter().map(|e| &e.kind).collect();
    assert_eq!(kinds, [&LogEventKind::RecordStart, &LogEventKind::StreamStart, &LogEventKind::DeviceInvalidated, &LogEventKind::AudioLagRestart]);
    assert_eq!(log.events[2].time, "10:32:10");
    assert_eq!(log.events[2].detail, "Line (Nimbus Audio 8)");
}

#[test]
fn a_clean_exit_means_not_live() {
    let log = obslog::parse(&fixture("obs-windows-clean-exit.txt"));
    assert!(log.clean_exit && !log.streaming);
}

#[test]
fn an_empty_or_strange_log_gives_no_facts_and_no_panic() {
    assert_eq!(obslog::parse(""), obslog::ObsLog::default());
    let log = obslog::parse("garbage\n\u{0}\u{0}\n99:99:99.999: OBS (broken\n日本語の行\n");
    assert_eq!(log.version, None);
}

// ---- Windows and macOS readers ----------------------------------------------------------------

#[test]
fn a_power_setting_is_present_hidden_absent_or_unknown() {
    use windows::{judge_power_setting, PowerRead, PowerSetting};
    let read = |ac, attributes, listed| PowerRead { ac, dc: Ok(1), attributes, listed };

    assert_eq!(judge_power_setting(&read(Ok(1), 0, Ok(true))), PowerSetting::Present { ac: 1, dc: Some(1), hidden: false });
    // Hidden from Power Options: still read, and said to be hidden.
    assert_eq!(judge_power_setting(&read(Ok(1), 1, Ok(true))), PowerSetting::Present { ac: 1, dc: Some(1), hidden: true });
    assert_eq!(judge_power_setting(&read(Ok(0), 3, Err("no list".into()))), PowerSetting::Present { ac: 0, dc: Some(1), hidden: true });
    // No value and not in the plan's list: this PC has no such setting.
    assert_eq!(judge_power_setting(&read(Err(2), 0, Ok(false))), PowerSetting::NotListed);
    // No value, but listed, or the list itself failed: unknown, never "absent" and never "off".
    assert!(matches!(judge_power_setting(&read(Err(5), 0, Ok(true))), PowerSetting::Unknown(_)));
    assert!(matches!(judge_power_setting(&read(Err(5), 0, Err("error 5".into()))), PowerSetting::Unknown(_)));
}

fn usb_sheet(setting: &windows::PowerSetting) -> FactSheet {
    let mut sheet = judged_sheet();
    for key in ["power.usb_selective_suspend_present", "power.usb_selective_suspend_ac", "power.usb_selective_suspend_hidden"] {
        sheet.facts.remove(key);
    }
    windows::usb_suspend_facts(&mut sheet, setting);
    sheet
}

fn ids(findings: &[rules::Finding]) -> Vec<&str> {
    findings.iter().map(|f| f.rule_id.as_str()).collect()
}

#[test]
fn the_usb_rule_fits_a_pc_that_hides_or_lacks_the_setting() {
    use windows::PowerSetting;
    let all = rules::bundled();
    let today = noon().date_naive();

    let shown = usb_sheet(&PowerSetting::Present { ac: 1, dc: Some(1), hidden: false });
    assert_eq!(ids(&rules::evaluate(&all, &shown, today)), ["win-usb-selective-suspend"]);

    // Hidden: the same finding, with steps that do not need the hidden entry.
    let hidden = usb_sheet(&PowerSetting::Present { ac: 1, dc: Some(1), hidden: true });
    let findings = rules::evaluate(&all, &hidden, today);
    assert_eq!(ids(&findings), ["win-usb-selective-suspend-hidden"]);
    assert!(findings[0].fix.iter().any(|step| step.en.contains("powercfg /SETACVALUEINDEX SCHEME_CURRENT")));
    assert!(findings[0].fix.iter().all(|step| !step.en.contains("Expand USB settings")), "no step relies on the entry being shown");
    assert_eq!(findings[0].open, None);

    let off_and_hidden = usb_sheet(&PowerSetting::Present { ac: 0, dc: Some(0), hidden: true });
    assert!(rules::evaluate(&all, &off_and_hidden, today).is_empty());

    // The PC has no such setting: said as "does not apply", as information, and not as "unknown".
    let absent = usb_sheet(&PowerSetting::NotListed);
    let findings = rules::evaluate(&all, &absent, today);
    assert_eq!(ids(&findings), ["win-usb-selective-suspend-absent"]);
    assert_eq!(findings[0].level, Level::Info);
    assert!(rules::undecided(&all, &absent).is_empty());
    assert_eq!(status_for(&absent, &[]).level, StatusLevel::Clear);
    let report = report::build(&absent, &all, None, &[], noon());
    assert!(report.unknown.iter().all(|u| !u.key.starts_with("power.")));

    // Could not be read: no finding, and never "clear".
    let unknown = usb_sheet(&PowerSetting::Unknown("PowerGetActiveScheme error 5".into()));
    assert!(rules::evaluate(&all, &unknown, today).is_empty());
    assert_eq!(status_for(&unknown, &[]).level, StatusLevel::Unknown);
}

// ---- Audio settings (Windows) ----------------------------------------------------------------

/// An endpoint with this audio enhancements value, and exclusive mode turned off.
fn raw(name: &str, flow: &'static str, value: Result<windows::RawProperty, String>) -> windows::RawEndpoint {
    use windows::RawProperty::Number;
    windows::RawEndpoint { name: name.into(), flow, disable_sysfx: value, exclusive_allow: Ok(Number(0)), exclusive_priority: Ok(Number(0)) }
}

/// An endpoint with audio enhancements off and these stored exclusive mode values.
fn raw_exclusive(
    name: &str,
    flow: &'static str,
    allow: Result<windows::RawProperty, String>,
    priority: Result<windows::RawProperty, String>,
) -> windows::RawEndpoint {
    use windows::RawProperty::Number;
    windows::RawEndpoint { name: name.into(), flow, disable_sysfx: Ok(Number(1)), exclusive_allow: allow, exclusive_priority: priority }
}

/// A sheet whose audio endpoints were listed, with an OBS log that names two of them.
fn audio_sheet(endpoints: &[windows::RawEndpoint]) -> (FactSheet, obslog::ObsLog) {
    let mut sheet = judged_sheet();
    sheet.audio = endpoints.iter().map(windows::audio_endpoint).collect();
    sheet.audio_status = Some(Fact::confirmed(true, "test"));
    let log = obslog::ObsLog { audio_devices: vec!["Speakers (Nimbus Audio 8)".into(), "Line (Nimbus Audio 8)".into()], ..Default::default() };
    livecanary_core::audio::summarize(&mut sheet, Some(&log));
    (sheet, log)
}

#[test]
fn an_audio_setting_is_on_off_or_unknown_and_never_guessed() {
    use windows::RawProperty::{Empty, Number, Other};
    let state = |value| windows::audio_endpoint(&raw("Speakers (Nimbus Audio 8)", "playback", value)).enhancements;
    assert_eq!(state(Ok(Number(0))).get_str(), Some("on"));
    assert_eq!(state(Ok(Number(1))).get_str(), Some("off"));
    for unreadable in [Ok(Empty), Ok(Number(7)), Ok(Other(31)), Err("access denied".to_string())] {
        let fact = state(unreadable);
        assert_eq!(fact.status, Status::Unknown);
        assert_eq!(fact.get_str(), None);
        assert!(!fact.how.is_empty(), "the reason is kept");
    }
}

#[test]
fn enhancements_on_a_playback_device_obs_uses_is_found_and_named() {
    use windows::RawProperty::Number;
    let (sheet, _) = audio_sheet(&[
        raw("Speakers (Nimbus Audio 8)", "playback", Ok(Number(0))),
        raw("Line (Nimbus Audio 8)", "recording", Ok(Number(1))),
        raw("Headphones (Orbit Cam S)", "playback", Ok(Number(0))),
    ]);
    assert!(sheet.audio[0].used_by_obs && sheet.audio[1].used_by_obs && !sheet.audio[2].used_by_obs);
    let findings = rules::evaluate(&rules::bundled(), &sheet, noon().date_naive());
    let found = findings.iter().find(|f| f.rule_id == "win-audio-enhancements-on").expect("the rule fires");
    assert_eq!(found.level, Level::Warn);
    assert_eq!(found.names, ["Speakers (Nimbus Audio 8)"], "only the device OBS uses is named");
    assert_eq!(found.open.as_deref(), Some("windows-sound-settings"));
    assert_eq!(status_for(&sheet, &[]).level, StatusLevel::Look);
    // The status file carries the rule's fixed title, not the device.
    assert!(!serde_json::to_string(&status_for(&sheet, &[])).unwrap().contains("Nimbus"));
}

#[test]
fn an_audio_setting_that_could_not_be_read_is_unknown_never_clear() {
    use windows::RawProperty::{Empty, Number};
    let all = rules::bundled();
    let quiet = |sheet: &FactSheet| !ids(&rules::evaluate(&all, sheet, noon().date_naive())).contains(&"win-audio-enhancements-on");

    // Everything read, everything off: clear.
    let (sheet, _) = audio_sheet(&[raw("Speakers (Nimbus Audio 8)", "playback", Ok(Number(1))), raw("Line (Nimbus Audio 8)", "recording", Ok(Number(1)))]);
    assert_eq!(sheet.get_str("audio.enhancements_in_use"), Some("off"));
    assert!(quiet(&sheet));
    assert_eq!(status_for(&sheet, &[]).level, StatusLevel::Clear);

    // Windows holds no value for the device OBS plays through: unknown.
    let (sheet, _) = audio_sheet(&[raw("Speakers (Nimbus Audio 8)", "playback", Ok(Empty)), raw("Line (Nimbus Audio 8)", "recording", Ok(Number(1)))]);
    assert_eq!(sheet.get("audio.enhancements_in_use"), None);
    assert!(quiet(&sheet));
    assert_eq!(status_for(&sheet, &[]).level, StatusLevel::Unknown, "could not read is never clear");
    let report = report::build(&sheet, &all, None, &[], noon());
    let unknown = report.unknown.iter().find(|u| u.key == "audio.enhancements_in_use").expect("listed as not read");
    assert!(unknown.why.contains("Speakers (Nimbus Audio 8)"));

    // The read itself failed.
    let (sheet, _) = audio_sheet(&[raw("Speakers (Nimbus Audio 8)", "playback", Err("the property could not be read".into())), raw("Line (Nimbus Audio 8)", "recording", Ok(Number(1)))]);
    assert_eq!(status_for(&sheet, &[]).level, StatusLevel::Unknown);

    // OBS names a device Windows does not list as active.
    let (sheet, _) = audio_sheet(&[raw("Line (Nimbus Audio 8)", "recording", Ok(Number(1)))]);
    assert_eq!(sheet.get("audio.enhancements_in_use"), None);
    assert_eq!(status_for(&sheet, &[]).level, StatusLevel::Unknown);

    // The endpoint list could not be read at all, or there is no OBS log to say what OBS uses.
    let mut sheet = judged_sheet();
    sheet.audio_status = Some(Fact::not_known("COM could not be started"));
    livecanary_core::audio::summarize(&mut sheet, Some(&obslog::ObsLog::default()));
    assert_eq!(status_for(&sheet, &[]).level, StatusLevel::Unknown);
    let mut sheet = judged_sheet();
    sheet.audio_status = Some(Fact::confirmed(true, "test"));
    livecanary_core::audio::summarize(&mut sheet, None);
    assert_eq!(status_for(&sheet, &[]).level, StatusLevel::Unknown);

    // One device on and another unreadable: the finding is still made.
    let (sheet, _) = audio_sheet(&[raw("Speakers (Nimbus Audio 8)", "playback", Ok(Number(0))), raw("Line (Nimbus Audio 8)", "recording", Ok(Empty))]);
    assert!(!quiet(&sheet));

    // A recording device with enhancements on is read and compared, but there is no rule for it.
    let (sheet, _) = audio_sheet(&[raw("Speakers (Nimbus Audio 8)", "playback", Ok(Number(1))), raw("Line (Nimbus Audio 8)", "recording", Ok(Number(0)))]);
    assert!(quiet(&sheet));
}

// ---- Exclusive mode and the Communications setting (Windows) -------------------------------

#[test]
fn exclusive_mode_is_read_from_the_two_check_boxes_and_never_guessed() {
    use windows::RawProperty::{Empty, Number, Other};
    let state = |allow, priority| windows::exclusive_mode(&allow, &priority);
    // The values seen when the check boxes were changed in the Sound control panel.
    assert_eq!(state(Ok(Number(1)), Ok(Number(1))).get_str(), Some("priority"));
    assert_eq!(state(Ok(Number(1)), Ok(Number(0))).get_str(), Some("allowed"));
    assert_eq!(state(Ok(Number(0)), Ok(Number(0))).get_str(), Some("off"));
    // "Allow" cleared decides it, whatever "Priority" holds.
    assert_eq!(state(Ok(Number(0)), Ok(Empty)).get_str(), Some("off"));
    assert_eq!(state(Ok(Number(0)), Err("access denied".into())).get_str(), Some("off"));

    // Never changed: no value is stored, and Windows' default (allowed, with priority) is
    // assumed, and the reason says so.
    let default = state(Ok(Empty), Ok(Empty));
    assert_eq!(default.get_str(), Some("priority"));
    assert!(default.how.contains("never changed") && default.how.contains("default"), "{}", default.how);
    assert!(default.how.contains("Microsoft does not document"), "{}", default.how);
    assert_eq!(state(Ok(Empty), Ok(Number(0))).get_str(), Some("allowed"));
    let checked = state(Ok(Number(1)), Ok(Number(1)));
    assert!(!checked.how.contains("never changed"), "a stored value is not called a default: {}", checked.how);

    // Anything not seen in the check is unknown, never "off".
    for (allow, priority) in [
        (Ok(Number(2)), Ok(Number(1))),
        (Ok(Other(8)), Ok(Number(1))),
        (Err("the property could not be read".to_string()), Ok(Number(1))),
        (Ok(Number(1)), Ok(Number(5))),
        (Ok(Empty), Ok(Other(8))),
        (Ok(Number(1)), Err("the property could not be read".to_string())),
    ] {
        let fact = state(allow, priority);
        assert_eq!(fact.status, Status::Unknown);
        assert_eq!(fact.get_str(), None);
        assert!(!fact.how.is_empty(), "the reason is kept");
    }
}

#[test]
fn the_communications_setting_is_read_and_never_guessed() {
    let state = |raw: Result<Option<u32>, String>| windows::ducking(&raw);
    assert_eq!(state(Ok(Some(0))).get_str(), Some("mute"));
    assert_eq!(state(Ok(Some(1))).get_str(), Some("80%"));
    assert_eq!(state(Ok(Some(2))).get_str(), Some("50%"));
    assert_eq!(state(Ok(Some(3))).get_str(), Some("off"));
    let default = state(Ok(None));
    assert_eq!(default.get_str(), Some("80%"));
    assert!(default.how.contains("never changed") && default.how.contains("Microsoft does not document"), "{}", default.how);
    for unreadable in [Ok(Some(4)), Err("RegGetValueW error 5".to_string())] {
        let fact = state(unreadable);
        assert_eq!(fact.status, Status::Unknown);
        assert!(!fact.how.is_empty());
    }
}

#[test]
fn exclusive_mode_on_a_device_obs_uses_is_found_and_named() {
    use windows::RawProperty::{Empty, Number};
    let found = |sheet: &FactSheet, id: &str| {
        rules::evaluate(&rules::bundled(), sheet, noon().date_naive()).into_iter().find(|f| f.rule_id == id)
    };

    // Never changed on the device OBS plays through: Windows' default, so priority.
    let (sheet, _) = audio_sheet(&[
        raw_exclusive("Speakers (Nimbus Audio 8)", "playback", Ok(Empty), Ok(Empty)),
        raw_exclusive("Line (Nimbus Audio 8)", "recording", Ok(Number(0)), Ok(Number(0))),
        raw_exclusive("Headphones (Orbit Cam S)", "playback", Ok(Number(1)), Ok(Number(1))),
    ]);
    let priority = found(&sheet, "win-audio-exclusive-priority").expect("the rule fires");
    assert_eq!(priority.level, Level::Warn);
    assert_eq!(priority.names, ["Speakers (Nimbus Audio 8)"], "only devices OBS uses are named");
    assert_eq!(priority.open.as_deref(), Some("windows-sound-control-panel"));
    assert!(found(&sheet, "win-audio-exclusive-allowed").is_none());
    assert_eq!(status_for(&sheet, &[]).level, StatusLevel::Look);
    assert!(!serde_json::to_string(&status_for(&sheet, &[])).unwrap().contains("Nimbus"));

    // A recording device counts too. Priority cleared: the other rule, with that device.
    let (sheet, _) = audio_sheet(&[
        raw_exclusive("Speakers (Nimbus Audio 8)", "playback", Ok(Number(1)), Ok(Number(1))),
        raw_exclusive("Line (Nimbus Audio 8)", "recording", Ok(Number(1)), Ok(Number(0))),
    ]);
    assert_eq!(found(&sheet, "win-audio-exclusive-priority").unwrap().names, ["Speakers (Nimbus Audio 8)"]);
    assert_eq!(found(&sheet, "win-audio-exclusive-allowed").unwrap().names, ["Line (Nimbus Audio 8)"]);

    // Both cleared on every device OBS uses: nothing to look at.
    let (sheet, _) = audio_sheet(&[
        raw_exclusive("Speakers (Nimbus Audio 8)", "playback", Ok(Number(0)), Ok(Number(0))),
        raw_exclusive("Line (Nimbus Audio 8)", "recording", Ok(Number(0)), Ok(Empty)),
        raw_exclusive("Headphones (Orbit Cam S)", "playback", Ok(Empty), Ok(Empty)),
    ]);
    assert_eq!(sheet.get_str("audio.exclusive_priority_in_use"), Some("off"));
    assert_eq!(sheet.get_str("audio.exclusive_allowed_in_use"), Some("off"));
    assert_eq!(status_for(&sheet, &[]).level, StatusLevel::Clear);
}

#[test]
fn an_exclusive_mode_setting_that_could_not_be_read_is_unknown_never_clear() {
    use windows::RawProperty::{Number, Other};
    let all = rules::bundled();
    let (sheet, _) = audio_sheet(&[
        raw_exclusive("Speakers (Nimbus Audio 8)", "playback", Ok(Other(8)), Ok(Number(1))),
        raw_exclusive("Line (Nimbus Audio 8)", "recording", Ok(Number(0)), Ok(Number(0))),
    ]);
    assert_eq!(sheet.get("audio.exclusive_priority_in_use"), None);
    assert_eq!(sheet.get("audio.exclusive_allowed_in_use"), None);
    assert!(rules::evaluate(&all, &sheet, noon().date_naive()).is_empty());
    assert_eq!(status_for(&sheet, &[]).level, StatusLevel::Unknown, "could not read is never clear");
    let report = report::build(&sheet, &all, None, &[], noon());
    let unknown = report.unknown.iter().find(|u| u.key == "audio.exclusive_priority_in_use").expect("listed as not read");
    assert!(unknown.why.contains("Speakers (Nimbus Audio 8)"));

    // One device with priority and another unreadable: the finding is still made.
    let (sheet, _) = audio_sheet(&[
        raw_exclusive("Speakers (Nimbus Audio 8)", "playback", Ok(Number(1)), Ok(Number(1))),
        raw_exclusive("Line (Nimbus Audio 8)", "recording", Err("access denied".into()), Ok(Number(1))),
    ]);
    assert!(ids(&rules::evaluate(&all, &sheet, noon().date_naive())).contains(&"win-audio-exclusive-priority"));

    // No OBS log, or the list could not be read: unknown.
    let mut sheet = judged_sheet();
    sheet.audio_status = Some(Fact::confirmed(true, "test"));
    livecanary_core::audio::summarize(&mut sheet, None);
    assert_eq!(sheet.get("audio.exclusive_priority_in_use"), None);
    assert_eq!(status_for(&sheet, &[]).level, StatusLevel::Unknown);
}

#[test]
fn the_communications_setting_is_judged_and_an_unknown_is_never_clear() {
    let all = rules::bundled();
    let with = |fact: Fact| {
        let mut sheet = judged_sheet();
        sheet.facts.insert("os.communications_ducking".into(), fact);
        sheet
    };
    for lowered in [Ok(Some(0)), Ok(Some(1)), Ok(Some(2)), Ok(None)] {
        let sheet = with(windows::ducking(&lowered));
        let findings = rules::evaluate(&all, &sheet, noon().date_naive());
        let found = findings.iter().find(|f| f.rule_id == "win-communications-ducking").expect("the rule fires");
        assert_eq!(found.level, Level::Warn);
        assert_eq!(found.open.as_deref(), Some("windows-sound-control-panel"));
    }
    let sheet = with(windows::ducking(&Ok(Some(3))));
    assert!(rules::evaluate(&all, &sheet, noon().date_naive()).is_empty());
    assert_eq!(status_for(&sheet, &[]).level, StatusLevel::Clear);
    let sheet = with(windows::ducking(&Err("RegGetValueW error 5".into())));
    assert!(rules::evaluate(&all, &sheet, noon().date_naive()).is_empty());
    assert_eq!(status_for(&sheet, &[]).level, StatusLevel::Unknown);
}

#[test]
fn exclusive_mode_and_the_communications_setting_show_up_as_changes() {
    use windows::RawProperty::{Empty, Number};
    let (mut base, _) = audio_sheet(&[
        raw_exclusive("Speakers (Nimbus Audio 8)", "playback", Ok(Number(0)), Ok(Number(0))),
        raw_exclusive("Headphones (Orbit Cam S)", "playback", Ok(Number(0)), Ok(Number(0))),
    ]);
    base.facts.insert("os.communications_ducking".into(), windows::ducking(&Ok(Some(3))));
    // After an update: turned back on, or the stored values removed (so the default again).
    let (mut now, _) = audio_sheet(&[
        raw_exclusive("Speakers (Nimbus Audio 8)", "playback", Ok(Empty), Ok(Empty)),
        raw_exclusive("Headphones (Orbit Cam S)", "playback", Ok(Number(1)), Ok(Number(0))),
    ]);
    now.facts.insert("os.communications_ducking".into(), windows::ducking(&Ok(None)));
    let changes = snapshot::diff(&base, &now);
    let speakers = changes.iter().find(|c| c.key == "audio.exclusive:playback:Speakers (Nimbus Audio 8)").unwrap();
    assert_eq!((speakers.was.as_str(), speakers.now.as_str(), speakers.level), ("off", "priority", Level::Warn));
    let headphones = changes.iter().find(|c| c.key == "audio.exclusive:playback:Headphones (Orbit Cam S)").unwrap();
    assert_eq!((headphones.now.as_str(), headphones.level), ("allowed", Level::Info), "not a device OBS uses");
    let ducking = changes.iter().find(|c| c.key == "os.communications_ducking").unwrap();
    assert_eq!((ducking.was.as_str(), ducking.now.as_str()), ("off", "80%"));

    // An unknown on either side is not a change.
    let (unread, _) = audio_sheet(&[
        raw_exclusive("Speakers (Nimbus Audio 8)", "playback", Err("access denied".into()), Ok(Number(0))),
        raw_exclusive("Headphones (Orbit Cam S)", "playback", Ok(Number(0)), Ok(Number(0))),
    ]);
    assert!(snapshot::diff(&base, &unread).iter().all(|c| !c.key.starts_with("audio.exclusive")));

    // A baseline saved by an older version has no exclusive mode part and still loads.
    let mut old = serde_json::to_value(&base).unwrap();
    for endpoint in old["audio"].as_array_mut().unwrap() {
        endpoint.as_object_mut().unwrap().remove("exclusive");
    }
    let old: FactSheet = serde_json::from_value(old).unwrap();
    assert_eq!(old.audio[0].exclusive.status, Status::Unknown);
    assert!(snapshot::diff(&old, &now).iter().all(|c| !c.key.starts_with("audio.exclusive")));
}

#[test]
fn enhancements_turned_back_on_show_up_as_a_change_since_the_baseline() {
    use windows::RawProperty::{Empty, Number};
    let (base, _) = audio_sheet(&[raw("Speakers (Nimbus Audio 8)", "playback", Ok(Number(1))), raw("Line (Nimbus Audio 8)", "recording", Ok(Number(1)))]);
    let (now, _) = audio_sheet(&[raw("Speakers (Nimbus Audio 8)", "playback", Ok(Number(0))), raw("Line (Nimbus Audio 8)", "recording", Ok(Number(0)))]);
    let changes = snapshot::diff(&base, &now);
    let speakers = changes.iter().find(|c| c.key == "audio.enhancements:playback:Speakers (Nimbus Audio 8)").unwrap();
    assert_eq!((speakers.was.as_str(), speakers.now.as_str(), speakers.level), ("off", "on", Level::Warn));
    let line = changes.iter().find(|c| c.key == "audio.enhancements:recording:Line (Nimbus Audio 8)").unwrap();
    assert_eq!(line.level, Level::Info);
    assert!(snapshot::diff(&now, &now).is_empty());

    // Unknown on either side is not a change.
    let (unread, _) = audio_sheet(&[raw("Speakers (Nimbus Audio 8)", "playback", Ok(Empty)), raw("Line (Nimbus Audio 8)", "recording", Ok(Number(1)))]);
    assert!(snapshot::diff(&base, &unread).is_empty());
    assert!(snapshot::diff(&unread, &base).is_empty());

    // A baseline saved by an older version has no audio part and still loads.
    let mut old = serde_json::to_value(&base).unwrap();
    old.as_object_mut().unwrap().remove("audio");
    old.as_object_mut().unwrap().remove("audio_status");
    let old: FactSheet = serde_json::from_value(old).unwrap();
    assert!(old.audio.is_empty() && old.audio_status.is_none());
    assert!(snapshot::diff(&old, &now).iter().all(|c| !c.key.starts_with("audio.")));
}

#[test]
fn nothing_in_this_program_writes_a_setting() {
    // The Windows reader may only call functions that read. A name that sets or writes must
    // never appear in it.
    let source = std::fs::read_to_string(format!("{}/src/osprobe/winapi.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let code: String = source.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    for banned in ["PowerWrite", "PowerSet", "SetValue", "Commit", "STGM_WRITE", "STGM_READWRITE", "Activate", "RegSet", "RegCreate", "RegDelete"] {
        assert!(!code.contains(banned), "{banned} must not be used");
    }
}

#[test]
fn reads_the_windows_device_list() {
    let mut devices = windows::parse_pnp_devices(&fixture("pnp-devices.json")).unwrap();
    let names: Vec<&str> = devices.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["Delta Capture 4K", "Line (Nimbus Audio 8)", "Orbit Cam S"], "keyboards and nameless entries are left out");
    let versions = windows::parse_driver_versions(&fixture("pnp-drivers.json")).unwrap();
    windows::attach_driver_versions(&mut devices, &versions);
    assert_eq!(devices[0].driver_version.as_deref(), Some("1.2.3.4"));
    assert_eq!(devices[2].driver_version.as_deref(), Some("10.0.26100.1"), "ids match regardless of case");
    assert_eq!(devices[1].driver_version, None);

    // PowerShell prints a single object, not a list, when there is only one device.
    let one = windows::parse_pnp_devices(r#"{"FriendlyName":"Orbit Cam S","Class":"Camera","InstanceId":"X","Status":"OK"}"#).unwrap();
    assert_eq!(one.len(), 1);
    assert!(windows::parse_pnp_devices("").is_err(), "no output is a list that was not read");
    assert!(windows::parse_pnp_devices("not json").is_err());
}

#[test]
fn reads_macos_settings_and_devices() {
    let pm = macos::parse_pmset(&fixture("pmset.txt"));
    assert_eq!(pm.get("sleep").map(String::as_str), Some("1"));
    assert_eq!(pm.get("displaysleep").map(String::as_str), Some("10"));
    assert!(!pm.contains_key("hibernatefile"));
    let devices = macos::parse_system_profiler(&fixture("system-profiler.json")).unwrap();
    let names: Vec<&str> = devices.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(
        names,
        ["Nimbus Audio 8 Line", "Orbit Cam S", "Delta Capture 4K", "Example Hub", "Nimbus Audio 8"],
        "buses, grouping entries and displays are left out"
    );
    assert!(macos::parse_system_profiler("[]").is_err());
}

// ---- OBS files -----------------------------------------------------------------------------

#[test]
fn reads_obs_files_and_never_claims_what_it_did_not_read() {
    let dir = std::env::temp_dir().join(format!("livecanary-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("logs")).unwrap();
    std::fs::create_dir_all(dir.join("basic/profiles/Show")).unwrap();
    std::fs::write(dir.join("logs/2026-12-04 09-00-00.txt"), fixture("obs-windows.txt")).unwrap();
    std::fs::write(dir.join("user.ini"), "[Basic]\nProfile=Show\nProfileDir=Show\n").unwrap();
    std::fs::write(dir.join("basic/profiles/Show/basic.ini"), "\u{feff}[Output]\nMode=Advanced\n[AdvOut]\nRecFormat2=MP4\n").unwrap();

    let mut sheet = FactSheet::new("windows", "t");
    let log = probe::probe_obs_files(&mut sheet, &dir, Some(true)).unwrap();
    assert_eq!(sheet.get_str("obs.version"), Some("33.0.1"));
    assert_eq!(sheet.get_bool("obs.streaming"), Some(true));
    assert_eq!(sheet.get_str("obs.recording_format"), Some("mp4"));
    assert_eq!(sheet.get_str("obs.output_mode"), Some("Advanced"));
    assert_eq!(sheet.get("obs.reconnect"), None, "not in the file, so unknown rather than guessed");
    assert_eq!(sheet.facts["obs.reconnect"].status, Status::Unknown);

    sheet.devices = windows::parse_pnp_devices(&fixture("pnp-devices.json")).unwrap();
    probe::mark_used_devices(&mut sheet, &log);
    let used: Vec<&str> = sheet.devices.iter().filter(|d| d.used_by_obs).map(|d| d.name.as_str()).collect();
    assert_eq!(used, ["Delta Capture 4K", "Line (Nimbus Audio 8)"]);

    // OBS is not running: the log's "streaming" line is stale and must not count as live.
    let mut sheet = FactSheet::new("windows", "t");
    probe::probe_obs_files(&mut sheet, &dir, Some(false));
    assert_eq!(sheet.get_bool("obs.streaming"), Some(false));

    // Whether OBS runs could not be read: then whether it is live is not known either.
    let mut sheet = FactSheet::new("windows", "t");
    probe::probe_obs_files(&mut sheet, &dir, None);
    assert_eq!(sheet.facts["obs.streaming"].status, Status::Unknown);
    assert_eq!(sheet.facts["obs.recording"].status, Status::Unknown);

    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let mut sheet = FactSheet::new("windows", "t");
    assert!(probe::probe_obs_files(&mut sheet, &empty, Some(true)).is_none());
    assert_eq!(sheet.get("obs.version"), None);
    assert_eq!(obsconfig::latest_log(&empty), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn simple_output_mode_reads_its_own_section() {
    let ini = obsconfig::parse_ini("[Output]\nMode=Simple\nReconnect=false\n[SimpleOutput]\nRecFormat=mkv\n[AdvOut]\nRecFormat2=mp4\n");
    let s = obsconfig::profile_settings_from_ini(&ini);
    assert_eq!(s.recording_format.as_deref(), Some("mkv"));
    assert_eq!(s.reconnect, Some(false));
}

// ---- Rules ---------------------------------------------------------------------------------

#[test]
fn every_bundled_rule_has_sources_a_date_and_both_languages() {
    let all = rules::bundled();
    assert!(!all.is_empty());
    for rule in &all {
        assert_eq!(rules::validate(rule), Vec::<String>::new(), "rule {}", rule.id);
    }
    let mut ids: Vec<&str> = all.iter().map(|r| r.id.as_str()).collect();
    ids.dedup();
    assert_eq!(ids.len(), all.len(), "rule ids are unique");
}

#[test]
fn a_rule_file_cannot_carry_extra_fields() {
    let text = fixture("../../../../rules/obs-not-admin.json").replace("\"id\"", "\"run\": \"anything\", \"id\"");
    assert!(serde_json::from_str::<rules::Rule>(&text).is_err());
}

#[test]
fn rules_fire_only_on_confirmed_facts_for_the_right_system() {
    let all = rules::bundled();
    let today = noon().date_naive();
    let mut sheet = windows_sheet();
    assert!(rules::evaluate(&all, &sheet, today).is_empty());

    sheet.confirm("power.usb_selective_suspend_ac", 1, "test");
    let found = rules::evaluate(&all, &sheet, today);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].rule_id.as_str(), found[0].level, found[0].stale), ("win-usb-selective-suspend", Level::Warn, false));
    assert!(!found[0].fix.is_empty() && !found[0].sources.is_empty());

    sheet.unknown("power.usb_selective_suspend_ac", "powercfg failed");
    assert!(rules::evaluate(&all, &sheet, today).is_empty(), "an unknown fact never triggers a rule");

    let mut mac = FactSheet::new("macos", "t");
    mac.confirm("power.usb_selective_suspend_ac", 1, "test");
    mac.confirm("obs.recording_format", "mp4", "test");
    let found = rules::evaluate(&all, &mac, today);
    assert_eq!(found.iter().map(|f| f.rule_id.as_str()).collect::<Vec<_>>(), ["obs-recording-mp4"]);

    mac.confirm("obs.recording_format", "hybrid_mp4", "test");
    assert!(rules::evaluate(&all, &mac, today).is_empty(), "crash-safe MP4 variants are not flagged");
}

#[test]
fn an_old_rule_is_marked_stale_and_never_louder_than_a_caution() {
    let mut rule = rules::bundled().remove(0);
    rule.level = Level::Critical;
    rule.obs = Some(">=33.0.0, <34.0.0".into());
    let mut sheet = windows_sheet();
    sheet.confirm("power.usb_selective_suspend_ac", 1, "test");
    let fresh = rules::evaluate(&[rule.clone()], &sheet, noon().date_naive());
    assert_eq!((fresh[0].level, fresh[0].stale), (Level::Critical, false));
    let later = rules::evaluate(&[rule.clone()], &sheet, (noon() + Duration::days(400)).date_naive());
    assert_eq!((later[0].level, later[0].stale), (Level::Warn, true));

    sheet.confirm("obs.version", "34.0.0", "test");
    assert!(rules::evaluate(&[rule.clone()], &sheet, noon().date_naive()).is_empty(), "outside the OBS version range");
    sheet.unknown("obs.version", "no log");
    assert!(rules::evaluate(&[rule], &sheet, noon().date_naive()).is_empty(), "version unknown: a versioned rule stays quiet");
}

// ---- Changes since the baseline ----------------------------------------------------------------

#[test]
fn finds_what_changed_since_the_baseline() {
    let base = windows_sheet();
    assert!(snapshot::diff(&base, &base).is_empty());

    let mut now = windows_sheet();
    now.confirm("obs.version", "33.0.2", "test");
    now.confirm("power.usb_selective_suspend_ac", 1, "test");
    now.devices[0].id = "USB\\HUB\\A1".into();
    now.devices[0].driver_version = Some("2.0".into());
    now.devices.remove(1);
    now.devices.push(device("Orbit Cam S", "Camera", "USB\\B2", false));
    let changes = snapshot::diff(&base, &now);
    let keys: Vec<&str> = changes.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "device.removed:Line (Nimbus Audio 8)",
            "device.added:Orbit Cam S",
            "device.driver:Delta Capture 4K",
            "device.moved:Delta Capture 4K",
            "obs.version",
            "power.usb_selective_suspend_ac"
        ]
    );
    assert_eq!(changes[0].level, Level::Warn, "a device OBS was using is gone");
    assert!(changes[1..].iter().all(|c| c.level == Level::Info));
    assert_eq!((changes[4].was.as_str(), changes[4].now.as_str()), ("33.0.1", "33.0.2"));
}

#[test]
fn an_unknown_is_not_a_change() {
    let base = windows_sheet();
    let mut now = windows_sheet();
    now.unknown("obs.version", "no log");
    now.devices.clear();
    now.devices_status = Some(Fact { value: Value::Null, status: Status::Unknown, how: "PowerShell failed".into() });
    assert!(snapshot::diff(&base, &now).is_empty(), "could not read the list: that is not 'every device vanished'");
}

#[test]
fn plugin_changes_name_the_plugins() {
    let mut base = windows_sheet();
    base.confirm("obs.plugins", json!(["a.dll", "b.dll"]), "test");
    let mut now = windows_sheet();
    now.confirm("obs.plugins", json!(["b.dll", "c.dll"]), "test");
    let changes = snapshot::diff(&base, &now);
    assert_eq!((changes[0].was.as_str(), changes[0].now.as_str()), ("a.dll", "c.dll"));
}

// ---- Watching and the timeline ---------------------------------------------------------------

#[test]
fn the_first_look_is_a_starting_point_not_an_event() {
    let mut monitor = Monitor::default();
    let mut sheet = windows_sheet();
    sheet.confirm("obs.streaming", true, "test");
    assert!(monitor.observe(&sheet, None, noon(), &[]).is_empty());
}

#[test]
fn a_device_that_drops_before_obs_stops_points_at_the_device() {
    let mut monitor = Monitor::default();
    let mut history = Vec::new();
    let mut sheet = windows_sheet();
    monitor.observe(&sheet, None, noon(), &history);

    sheet.confirm("obs.streaming", true, "test");
    history.extend(monitor.observe(&sheet, None, noon() + Duration::seconds(10), &history));
    assert_eq!(history.last().unwrap().kind, EventKind::StreamStarted);

    sheet.devices.remove(0);
    let events = monitor.observe(&sheet, None, noon() + Duration::seconds(20), &history);
    assert_eq!((events[0].kind.clone(), events[0].level), (EventKind::DeviceRemoved, Level::Critical));
    assert_eq!(events[0].device.as_deref(), Some("Delta Capture 4K"));
    history.extend(events);

    sheet.confirm("obs.running", false, "test");
    sheet.confirm("obs.streaming", false, "test");
    let events = monitor.observe(&sheet, None, noon() + Duration::seconds(30), &history);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, EventKind::ObsStoppedWhileLive);
    assert!(events[0].clue.as_ref().unwrap().en.contains("device dropped out shortly before"));
}

#[test]
fn obs_stopping_alone_points_at_obs_and_a_normal_stop_is_not_an_incident() {
    let mut monitor = Monitor::default();
    let mut sheet = windows_sheet();
    sheet.confirm("obs.streaming", true, "test");
    monitor.observe(&sheet, None, noon(), &[]);
    sheet.confirm("obs.running", false, "test");
    sheet.confirm("obs.streaming", false, "test");
    let events = monitor.observe(&sheet, None, noon() + Duration::seconds(5), &[]);
    assert_eq!(events[0].kind, EventKind::ObsStoppedWhileLive);
    assert!(events[0].clue.as_ref().unwrap().en.contains("OBS itself"));

    let mut monitor = Monitor::default();
    let mut sheet = windows_sheet();
    sheet.confirm("obs.streaming", true, "test");
    monitor.observe(&sheet, None, noon(), &[]);
    sheet.confirm("obs.streaming", false, "test");
    let events = monitor.observe(&sheet, None, noon() + Duration::seconds(5), &[]);
    assert_eq!((events[0].kind.clone(), events[0].level), (EventKind::StreamEnded, Level::Info));
    sheet.confirm("obs.running", false, "test");
    let events = monitor.observe(&sheet, None, noon() + Duration::seconds(9), &[]);
    assert_eq!((events[0].kind.clone(), events[0].level), (EventKind::ObsStopped, Level::Info));
}

#[test]
fn an_unreadable_device_list_does_not_look_like_every_device_dropping() {
    let mut monitor = Monitor::default();
    let mut sheet = windows_sheet();
    monitor.observe(&sheet, None, noon(), &[]);
    let saved = sheet.devices.clone();
    sheet.devices.clear();
    sheet.devices_status = Some(Fact { value: Value::Null, status: Status::Unknown, how: "failed".into() });
    assert!(monitor.observe(&sheet, None, noon() + Duration::seconds(5), &[]).is_empty());
    sheet.devices = saved;
    sheet.devices_status = listed(vec![]);
    assert!(monitor.observe(&sheet, None, noon() + Duration::seconds(10), &[]).is_empty(), "and no false 'connected' afterwards");
}

#[test]
fn new_log_lines_become_events_once() {
    let mut monitor = Monitor::default();
    let sheet = windows_sheet();
    let mut log = obslog::parse(&fixture("obs-windows-clean-exit.txt"));
    monitor.observe(&sheet, Some(&log), noon(), &[]);
    log.events.push(obslog::LogEvent { time: "12:00:01".into(), kind: LogEventKind::DeviceInvalidated, detail: "Line (Nimbus Audio 8)".into() });
    let events = monitor.observe(&sheet, Some(&log), noon() + Duration::seconds(5), &[]);
    assert_eq!(events.len(), 1);
    assert_eq!((events[0].kind.clone(), events[0].level), (EventKind::ObsLostDevice, Level::Warn));
    assert!(events[0].clue.as_ref().unwrap().en.contains("Could not tell"));
    assert!(monitor.observe(&sheet, Some(&log), noon() + Duration::seconds(10), &[]).is_empty());
}

#[test]
fn the_record_is_saved_loaded_and_trimmed() {
    let path = std::env::temp_dir().join(format!("livecanary-timeline-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    assert!(timeline::load(&path).unwrap().is_empty());
    let event = |at: DateTime<Local>| timeline::Event {
        at: at.to_rfc3339(),
        kind: EventKind::ObsStarted,
        level: Level::Info,
        text: livecanary_core::text::Text::new("OBS started", "OBSが起動しました"),
        device: None,
        clue: None,
    };
    let mut events = vec![event(noon() - Duration::days(40)), event(noon() - Duration::days(2)), event(noon())];
    timeline::prune(&mut events, noon());
    assert_eq!(events.len(), 2);
    timeline::save(&path, &events).unwrap();
    assert_eq!(timeline::load(&path).unwrap(), events);
    std::fs::write(&path, "{broken").unwrap();
    assert!(timeline::load(&path).is_err(), "a damaged record is reported, not silently replaced");
    std::fs::remove_file(&path).unwrap();
}

// ---- The report ----------------------------------------------------------------------------

fn row<'a>(report: &'a report::Report, id: &str) -> &'a report::Row {
    report.rows.iter().find(|r| r.id == id).unwrap()
}

#[test]
fn clear_is_only_said_where_something_was_checked() {
    let all = rules::bundled();
    let sheet = windows_sheet();
    let report = report::build(&sheet, &all, None, &[], noon());
    assert_eq!(report.state, State::Clear);
    assert_eq!(row(&report, "compat").status, RowStatus::NoData, "no compatibility rules exist yet, so never 'clear'");
    assert_eq!(row(&report, "settings").status, RowStatus::NoData, "some settings rules could not be judged");
    assert_eq!(row(&report, "changes").status, RowStatus::NoData);
    assert_eq!(report.devices[0].name, "Delta Capture 4K");
    assert_eq!(row(&judged(), "settings").status, RowStatus::Clear, "every rule judged and none found anything");
    assert_eq!(report.rules_date.as_deref(), Some("2026-12-04"));

    let mut bare = FactSheet::new("windows", "t");
    bare.confirm("obs.running", false, "test");
    bare.unknown("obs.version", "no log");
    let report = report::build(&bare, &all, None, &[], noon());
    assert_eq!(report.state, State::Waiting);
    assert_eq!(row(&report, "signs").status, RowStatus::NoData);
    assert_eq!(report.unknown[0].key, "obs.version");
}

#[test]
fn a_caution_turns_the_state_yellow_even_when_obs_is_closed() {
    let mut sheet = windows_sheet();
    sheet.confirm("obs.running", false, "test");
    sheet.confirm("power.usb_selective_suspend_ac", 1, "test");
    let report = report::build(&sheet, &rules::bundled(), None, &[], noon());
    assert_eq!(report.state, State::Check);
    assert_eq!(row(&report, "settings").findings[0].rule_id, "win-usb-selective-suspend");
}

#[test]
fn an_incident_is_red_while_it_lasts_then_yellow_for_the_day() {
    let all = rules::bundled();
    let mut monitor = Monitor::default();
    let mut sheet = windows_sheet();
    sheet.confirm("obs.streaming", true, "test");
    monitor.observe(&sheet, None, noon(), &[]);
    let lost = sheet.devices.remove(1);
    let mut events = monitor.observe(&sheet, None, noon() + Duration::seconds(5), &[]);

    let report = report::build(&sheet, &all, None, &events, noon() + Duration::seconds(6));
    assert_eq!(report.state, State::Alert);
    assert_eq!(row(&report, "incidents").status, RowStatus::Alert);

    sheet.devices.push(lost);
    events.extend(monitor.observe(&sheet, None, noon() + Duration::seconds(60), &events.clone()));
    let report = report::build(&sheet, &all, None, &events, noon() + Duration::seconds(61));
    assert_eq!(report.state, State::Check, "it came back: no longer 'right now', but still worth a look today");
    assert_eq!(row(&report, "incidents").events.len(), 1);

    let report = report::build(&sheet, &all, None, &events, noon() + Duration::days(1));
    assert_eq!(report.state, State::Clear, "yesterday's incident does not colour today");
}

#[test]
fn changes_that_are_only_information_do_not_turn_the_state_yellow() {
    let base = windows_sheet();
    let mut sheet = windows_sheet();
    sheet.confirm("obs.version", "33.0.2", "test");
    let report = report::build(&sheet, &rules::bundled(), Some(&base), &[], noon());
    assert_eq!((report.state, row(&report, "changes").status), (State::Clear, RowStatus::Clear));
    assert_eq!(row(&report, "changes").changes.len(), 1);

    sheet.devices.remove(0);
    let report = report::build(&sheet, &rules::bundled(), Some(&base), &[], noon());
    assert_eq!((report.state, row(&report, "changes").status), (State::Check, RowStatus::Check));
}

#[test]
fn audio_lag_in_the_log_is_an_early_sign() {
    let mut sheet = windows_sheet();
    sheet.confirm("obs.audio_lag_restarts", 2, "test");
    let report = report::build(&sheet, &rules::bundled(), None, &[], noon());
    assert_eq!((report.state, row(&report, "signs").status), (State::Check, RowStatus::Check));
}

fn judged() -> report::Report {
    let mut sheet = judged_sheet();
    sheet.confirm("obs.stream_ended", false, "test");
    report::build(&sheet, &rules::bundled(), None, &[], noon())
}

#[test]
fn a_rule_that_could_not_be_judged_is_never_shown_as_clear() {
    let all = rules::bundled();
    let mut sheet = judged_sheet();
    sheet.confirm("obs.stream_ended", false, "test");
    sheet.unknown("network.default_route_wifi", "test");
    let report = report::build(&sheet, &all, None, &[], noon());
    let settings = row(&report, "settings");
    assert_eq!(settings.status, RowStatus::NoData);
    let count = all.iter().filter(|r| r.pillar == rules::Pillar::Settings && r.os != "macos").count();
    assert_eq!(settings.summary.ja, format!("このPCに当てはまるルール {count} 件のうち 1 件は、必要なことを読み取れず、判断できませんでした"));

    // The same for the early signs: the unclean restarts could not be read.
    let mut sheet = judged_sheet();
    sheet.confirm("obs.stream_ended", true, "test");
    sheet.unknown("os.unclean_restarts_7d", "test");
    let report = report::build(&sheet, &all, None, &[], noon());
    assert_eq!(row(&report, "signs").status, RowStatus::NoData);
}

#[test]
fn what_the_baseline_has_but_cannot_be_read_now_is_not_called_the_same() {
    let base = windows_sheet();
    let mut sheet = windows_sheet();
    sheet.devices_status = Some(Fact { value: Value::Null, status: Status::Unknown, how: "test".into() });
    let report = report::build(&sheet, &rules::bundled(), Some(&base), &[], noon());
    let changes = row(&report, "changes");
    assert_eq!(changes.status, RowStatus::NoData);
    assert_eq!(changes.summary.ja, "基準にあるもののうち 1 件は今回読み取れなかったので比べていません");

    let mut sheet = windows_sheet();
    sheet.unknown("obs.version", "test");
    assert_eq!(snapshot::not_compared(&base, &sheet), 1);
    assert_eq!(snapshot::not_compared(&base, &windows_sheet()), 0);
}

#[test]
fn one_of_two_identical_devices_missing_is_a_device_missing() {
    let mut base = windows_sheet();
    base.devices = vec![device("Orbit Cam S", "Camera", "USB\\1", true), device("Orbit Cam S", "Camera", "USB\\2", true)];
    let mut now = base.clone();
    now.devices.remove(0);
    let changes = snapshot::diff(&base, &now);
    assert_eq!(changes.len(), 1, "{changes:?}");
    assert_eq!((changes[0].key.as_str(), changes[0].level), ("device.removed:Orbit Cam S", Level::Warn));

    // The monitor sees it drop out too, and come back.
    let mut monitor = Monitor::default();
    monitor.observe(&base, None, noon(), &[]);
    let events = monitor.observe(&now, None, noon() + Duration::seconds(5), &[]);
    assert_eq!(events.iter().map(|e| e.kind.clone()).collect::<Vec<_>>(), [EventKind::DeviceRemoved]);
    let events = monitor.observe(&base, None, noon() + Duration::seconds(10), &[]);
    assert_eq!(events.iter().map(|e| e.kind.clone()).collect::<Vec<_>>(), [EventKind::DeviceReturned]);
}

#[test]
fn a_look_that_cannot_read_the_process_list_is_not_obs_stopping() {
    let mut monitor = Monitor::default();
    let mut sheet = windows_sheet();
    sheet.confirm("obs.streaming", true, "test");
    monitor.observe(&sheet, None, noon(), &[]);
    sheet.unknown("obs.running", "test");
    sheet.unknown("obs.streaming", "test");
    assert!(monitor.observe(&sheet, None, noon() + Duration::seconds(5), &[]).is_empty());
    // It really stopped: that is seen on the next look that can read it.
    sheet.confirm("obs.running", false, "test");
    sheet.confirm("obs.streaming", false, "test");
    let events = monitor.observe(&sheet, None, noon() + Duration::seconds(10), &[]);
    assert_eq!(events[0].kind, EventKind::ObsStoppedWhileLive);
}

#[test]
fn reads_mac_audio_devices_with_their_sample_rate() {
    // The line OBS 30 to 32 write (plugins/mac-capture/mac-audio.c).
    let log = obslog::parse("12:00:00.000: coreaudio: Device 'Nimbus Audio 8' [48000 Hz] initialized\n");
    assert_eq!(log.audio_devices, ["Nimbus Audio 8"]);
}

// ---- Lighter looks ---------------------------------------------------------------------------

#[test]
fn a_lighter_look_keeps_what_the_last_full_look_found() {
    let mut previous = windows_sheet();
    previous.confirm("os.version", "Windows 11", "test");
    let (sheet, _) = probe::take_with(noon(), probe::Depth::Log, Some(&previous));
    assert_eq!(sheet.devices, previous.devices);
    assert_eq!(sheet.devices_status, previous.devices_status);
    assert_eq!(sheet.get("power.usb_selective_suspend_ac"), previous.get("power.usb_selective_suspend_ac"));
    assert_eq!(sheet.get_str("os.version"), Some("Windows 11"));
    previous.confirm("network.default_route_wifi", true, "test");
    let (sheet, _) = probe::take_with(noon(), probe::Depth::Devices, Some(&previous));
    assert_eq!(sheet.get_bool("network.default_route_wifi"), Some(true), "read on a full look only, so kept until the next one");
    assert!(sheet.facts.contains_key("obs.running"), "the OBS process is looked at every time");
}

// ---- The status file -----------------------------------------------------------------------

/// A Windows PC on which every bundled rule could be judged.
fn judged_sheet() -> FactSheet {
    let mut sheet = windows_sheet();
    sheet.confirm("obs.recording_format", "mkv", "test");
    sheet.confirm("obs.running_as_admin", true, "test");
    sheet.confirm("audio.enhancements_in_use", "off", "test");
    sheet.confirm("audio.exclusive_priority_in_use", "off", "test");
    sheet.confirm("audio.exclusive_allowed_in_use", "off", "test");
    sheet.confirm("os.communications_ducking", "off", "test");
    sheet.confirm("obs.stream_dropped_frames", false, "test");
    sheet.confirm("network.default_route_wifi", false, "test");
    sheet.confirm("os.update_restart_pending", false, "test");
    sheet.confirm("os.unclean_restarts_7d", false, "test");
    sheet
}

fn status_for(sheet: &FactSheet, events: &[timeline::Event]) -> statusfile::StatusFile {
    let all = rules::bundled();
    let report = report::build(sheet, &all, None, events, noon());
    statusfile::build(&report, sheet, &all, "9.9.9", noon() + Duration::seconds(2))
}

#[test]
fn the_status_file_has_format_1_and_exactly_the_documented_fields() {
    let mut sheet = judged_sheet();
    sheet.confirm("power.usb_selective_suspend_ac", 1, "test");
    let status = status_for(&sheet, &[]);
    assert_eq!(statusfile::FORMAT, 1);
    assert_eq!(status.level, StatusLevel::Look);

    let value = serde_json::to_value(&status).unwrap();
    let object = value.as_object().unwrap();
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["app_version", "checked_at", "findings", "format", "level", "written_at"]);
    assert_eq!(value["format"], json!(1));
    assert_eq!(value["app_version"], json!("9.9.9"));
    assert_eq!(value["checked_at"], json!("2026-12-04T12:00:00+09:00"), "the time of the look, not of the write");
    assert_eq!(DateTime::parse_from_rfc3339(value["written_at"].as_str().unwrap()).unwrap(), noon() + Duration::seconds(2));
    assert_eq!(value["level"], json!("look"));

    let findings = value["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    let mut keys: Vec<&str> = findings[0].as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["id", "level", "text"]);
    assert_eq!(findings[0]["id"], json!("win-usb-selective-suspend"));
    assert_eq!(findings[0]["level"], json!("look"));
    assert_eq!(findings[0]["text"]["en"], json!("USB power saving is on"));
    assert_eq!(findings[0]["text"]["ja"], json!("USBの省電力が有効です"));

    // Rule results only: nothing about the devices on this PC gets into the file.
    let text = serde_json::to_string(&status).unwrap();
    assert!(!text.contains("Delta Capture") && !text.contains("Nimbus") && !text.contains("USB\\\\A1"));
}

#[test]
fn the_status_level_is_unknown_when_a_rule_could_not_be_judged() {
    assert_eq!(status_for(&judged_sheet(), &[]).level, StatusLevel::Clear);

    // The power setting could not be read: nothing was found, but nothing was cleared either.
    let mut sheet = judged_sheet();
    sheet.unknown("power.usb_selective_suspend_ac", "powercfg exited with 1");
    let status = status_for(&sheet, &[]);
    assert_eq!(status.level, StatusLevel::Unknown);
    assert!(status.findings.is_empty());

    // Nothing could be read at all.
    let bare = FactSheet::new("windows", "2026-12-04T12:00:00+09:00");
    assert_eq!(status_for(&bare, &[]).level, StatusLevel::Unknown);

    // A finding is still reported when something else is unknown.
    let mut sheet = judged_sheet();
    sheet.unknown("obs.running_as_admin", "the OBS log does not say");
    sheet.confirm("power.usb_selective_suspend_ac", 1, "test");
    assert_eq!(status_for(&sheet, &[]).level, StatusLevel::Look);

    // A rule for another system, or one a confirmed fact already rules out, is not "unknown".
    let mut mac = FactSheet::new("macos", "2026-12-04T12:00:00+09:00");
    mac.confirm("obs.recording_format", "mkv", "test");
    mac.confirm("obs.stream_dropped_frames", false, "test");
    assert_eq!(status_for(&mac, &[]).level, StatusLevel::Clear);
}

#[test]
fn an_incident_right_now_makes_the_status_an_alert() {
    let mut sheet = judged_sheet();
    sheet.confirm("obs.running", false, "test");
    let stopped = timeline::Event {
        at: (noon() - Duration::minutes(1)).to_rfc3339(),
        kind: EventKind::ObsStoppedWhileLive,
        level: Level::Critical,
        text: livecanary_core::text::Text::new("OBS stopped while live", "配信中にOBSが止まりました"),
        device: None,
        clue: None,
    };
    let status = status_for(&sheet, &[stopped]);
    assert_eq!(status.level, StatusLevel::Alert);
    assert!(status.findings.is_empty(), "findings are rule results only");
}

#[test]
fn the_status_file_is_replaced_whole_and_a_failed_write_stops_nothing() {
    let dir = std::env::temp_dir().join(format!("livecanary-status-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut log = statusfile::WriteLog::default();

    // Written, then written again over the first one. No temporary file is left behind.
    let first = status_for(&judged_sheet(), &[]);
    assert!(log.note(statusfile::write(&dir, &first), noon()).is_none());
    let mut sheet = judged_sheet();
    sheet.confirm("power.usb_selective_suspend_ac", 1, "test");
    let second = status_for(&sheet, &[]);
    assert!(log.note(statusfile::write(&dir, &second), noon()).is_none());
    let read: statusfile::StatusFile = serde_json::from_str(&std::fs::read_to_string(dir.join("status.json")).unwrap()).unwrap();
    assert_eq!(read, second);
    let names: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(names, ["status.json"]);

    // The folder is gone: writing fails. The failure comes back as a value, the reason goes
    // into the record once, and the next look carries on.
    std::fs::remove_dir_all(&dir).unwrap();
    let outcome = statusfile::write(&dir, &second);
    assert!(outcome.is_err());
    let event = log.note(outcome, noon()).expect("the first failure is written into the record");
    assert_eq!(event.kind, EventKind::StatusFileNotWritten);
    assert_eq!(event.level, Level::Info);
    assert!(event.text.en.contains("could not write status.json"));
    assert!(log.failing().is_some());
    assert!(log.note(statusfile::write(&dir, &second), noon()).is_none(), "the same failure is not recorded on every look");

    // Something is in the way of the file itself: a different reason, recorded once more.
    std::fs::create_dir_all(dir.join("status.json")).unwrap();
    let event = log.note(statusfile::write(&dir, &second), noon()).expect("a new reason is recorded");
    assert!(event.text.en.contains("could not put status.json in place"));

    // Once it works again, the failure is forgotten.
    std::fs::remove_dir_all(dir.join("status.json")).unwrap();
    assert!(log.note(statusfile::write(&dir, &second), noon()).is_none());
    assert!(log.failing().is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

// ---- Dropped frames, the route to the internet, restarts ---------------------------------------

#[test]
fn dropped_frames_are_read_from_the_last_stream_that_stopped() {
    // The lines as libobs/obs-output.c writes them. OBS writes the dropped frames line only when
    // it dropped some.
    let log = obslog::parse(
        "12:00:00.000: Output 'adv_stream': stopping\n\
         12:00:00.000: Output 'adv_stream': Total frames output: 9880 (10000 attempted)\n\
         12:00:00.000: Output 'adv_stream': Number of dropped frames due to insufficient bandwidth/connection stalls: 120 (1.2%)\n\
         12:05:00.000: Output 'adv_file_output': stopping\n",
    );
    let stop = log.last_stream_stop.expect("a stream stopped");
    assert_eq!((stop.output.as_str(), stop.dropped_frames, stop.dropped_percent), ("adv_stream", 120, 1.2));

    // A later stream that dropped nothing is the one that counts.
    let log = obslog::parse(
        "12:00:00.000: Output 'simple_stream': stopping\n\
         12:00:00.000: Output 'simple_stream': Number of dropped frames due to insufficient bandwidth/connection stalls: 7 (0.1%)\n\
         13:00:00.000: Output 'simple_stream': stopping\n\
         13:00:00.000: Output 'simple_stream': Total frames output: 5000\n",
    );
    assert_eq!(log.last_stream_stop.unwrap().dropped_frames, 0);

    // A recording is not a stream.
    let log = obslog::parse("12:00:00.000: Output 'simple_file_output': stopping\n");
    assert_eq!(log.last_stream_stop, None);
}

#[test]
fn dropped_frames_show_in_the_early_signs_row() {
    let all = rules::bundled();
    let mut sheet = judged_sheet();
    sheet.confirm("obs.log_file", "2026-12-04 12-00-00.txt", "test");
    sheet.confirm("obs.audio_lag_restarts", 0, "test");
    sheet.confirm("obs.stream_ended", true, "test");
    sheet.confirm("obs.stream_dropped_frames", true, "test");
    sheet.confirm("obs.stream_dropped_frames_text", json!(["120 (1.2%)"]), "test");
    let report = report::build(&sheet, &all, None, &[], noon());
    let signs = report.rows.iter().find(|r| r.id == "signs").unwrap();
    assert_eq!(signs.status, RowStatus::Check);
    assert_eq!(signs.findings[0].rule_id, "obs-stream-dropped-frames");
    assert_eq!(signs.findings[0].names, ["120 (1.2%)"]);
    assert_eq!(signs.summary.en, "OBS dropped frames in the last stream");

    // Nothing dropped: clear, and the summary says what was looked at.
    sheet.confirm("obs.stream_dropped_frames", false, "test");
    let report = report::build(&sheet, &all, None, &[], noon());
    let signs = report.rows.iter().find(|r| r.id == "signs").unwrap();
    assert_eq!(signs.status, RowStatus::Clear);
    assert_eq!(signs.summary.en, "No audio lag or dropped frames in the OBS log");

    // The settings row counts the settings rules only.
    let settings = report.rows.iter().find(|r| r.id == "settings").unwrap();
    let count = all.iter().filter(|r| r.pillar == rules::Pillar::Settings && r.os != "macos").count();
    assert_eq!(settings.summary.en, format!("Nothing found by the {count} rules that apply here"));
}

fn pc_state(json: Value) -> FactSheet {
    let mut sheet = FactSheet::new("windows", "2026-12-04T12:00:00+09:00");
    windows::pc_state_facts(&mut sheet, Ok(json.to_string()));
    sheet
}

#[test]
fn the_preferred_route_decides_wifi_and_a_tie_is_not_guessed() {
    let wired = json!({"adapter": "Ethernet", "medium": 14, "up": true});
    let wifi = json!({"adapter": "Wi-Fi", "medium": 9, "up": true});
    let with = |route: &Value, metric: i64| {
        let mut r = route.clone();
        r["metric"] = json!(metric);
        r
    };
    let base = json!({"reboot": false, "unclean": []});

    // Wired has the lower metric: not Wi-Fi.
    let mut answer = base.clone();
    answer["routes"] = json!([with(&wired, 25), with(&wifi, 55)]);
    let sheet = pc_state(answer);
    assert_eq!(sheet.get_bool("network.default_route_wifi"), Some(false));

    // Only Wi-Fi: named.
    let mut answer = base.clone();
    answer["routes"] = json!(with(&wifi, 55));
    let sheet = pc_state(answer);
    assert_eq!(sheet.get_bool("network.default_route_wifi"), Some(true));
    assert_eq!(sheet.get("network.default_route_adapter"), Some(&json!(["Wi-Fi"])));
    assert!(ids(&rules::evaluate(&rules::bundled(), &sheet, noon().date_naive())).contains(&"win-wifi-default-route"));

    // A cable that is unplugged does not count.
    let mut down = with(&wired, 25);
    down["up"] = json!(false);
    let mut answer = base.clone();
    answer["routes"] = json!([down, with(&wifi, 55)]);
    assert_eq!(pc_state(answer).get_bool("network.default_route_wifi"), Some(true));

    // The same metric on Wi-Fi and on a cable, an adapter of unknown kind, no route, or an
    // error: not known.
    let mut nameless = with(&wifi, 55);
    nameless["medium"] = Value::Null;
    let mut unspecified = with(&wired, 25);
    unspecified["medium"] = json!(0);
    for routes in [json!([with(&wired, 30), with(&wifi, 30)]), json!([nameless]), json!([unspecified]), json!([])] {
        let mut answer = base.clone();
        answer["routes"] = routes;
        let sheet = pc_state(answer);
        assert_eq!(sheet.get("network.default_route_wifi"), None);
        assert_eq!(sheet.facts["network.default_route_wifi"].status, Status::Unknown);
    }
    let mut answer = base.clone();
    answer["routes_error"] = json!("Access is denied.");
    assert_eq!(pc_state(answer).facts["network.default_route_wifi"].how, "Access is denied.");
}

#[test]
fn a_waiting_restart_and_unclean_restarts_are_read_and_errors_stay_unknown() {
    let sheet = pc_state(json!({"routes": [], "reboot": true, "unclean": ["2026-12-03 22:14"]}));
    assert_eq!(sheet.get_bool("os.update_restart_pending"), Some(true));
    assert_eq!(sheet.get_bool("os.unclean_restarts_7d"), Some(true));
    assert_eq!(sheet.get("os.unclean_restart_times"), Some(&json!(["2026-12-03 22:14"])));
    let found = rules::evaluate(&rules::bundled(), &sheet, noon().date_naive());
    assert!(ids(&found).contains(&"win-update-restart-pending"));
    let unclean = found.iter().find(|f| f.rule_id == "win-unclean-restart").unwrap();
    assert_eq!(unclean.pillar, rules::Pillar::Signs);
    assert_eq!(unclean.names, ["2026-12-03 22:14"]);

    let sheet = pc_state(json!({"routes": [], "reboot": false, "unclean": []}));
    assert_eq!(sheet.get_bool("os.update_restart_pending"), Some(false));
    assert_eq!(sheet.get_bool("os.unclean_restarts_7d"), Some(false));

    let sheet = pc_state(json!({"routes": [], "reboot_error": "COM class not registered", "unclean_error": "Access is denied."}));
    assert_eq!(sheet.facts["os.update_restart_pending"].status, Status::Unknown);
    assert_eq!(sheet.facts["os.unclean_restarts_7d"].status, Status::Unknown);

    // PowerShell did not answer at all: every part is unknown, with the reason.
    let mut sheet = FactSheet::new("windows", "2026-12-04T12:00:00+09:00");
    windows::pc_state_facts(&mut sheet, Err("powershell.exe exited with 1".into()));
    for key in ["network.default_route_wifi", "os.update_restart_pending", "os.unclean_restarts_7d"] {
        assert_eq!(sheet.facts[key].how, "powershell.exe exited with 1");
    }
}

// ---- Found in the review after 1.0.2 -------------------------------------------------------

fn lost_device_log(times: usize) -> obslog::ObsLog {
    let event = obslog::LogEvent { time: "12:00:00".into(), kind: LogEventKind::DeviceNotFound, detail: "Orbit Cam S".into() };
    obslog::ObsLog { events: vec![event; times], ..Default::default() }
}

#[test]
fn a_look_that_could_not_read_the_log_does_not_bring_old_lines_back() {
    let mut monitor = Monitor::default();
    let mut sheet = windows_sheet();
    sheet.confirm("obs.log_file", "2026-12-04 09-00-00.txt", "test");
    let log = lost_device_log(1);
    monitor.observe(&sheet, Some(&log), noon(), &[]);

    // The log could not be read once: no log and no file name.
    let mut unread = windows_sheet();
    unread.unknown("obs.log_file", "could not be read");
    assert!(monitor.observe(&unread, None, noon() + Duration::seconds(5), &[]).is_empty());

    // Read again: the line seen before is not new.
    assert!(monitor.observe(&sheet, Some(&log), noon() + Duration::seconds(10), &[]).is_empty());
}

#[test]
fn a_storm_of_the_same_log_line_is_one_event() {
    let mut monitor = Monitor::default();
    let mut sheet = windows_sheet();
    sheet.confirm("obs.log_file", "2026-12-04 09-00-00.txt", "test");
    monitor.observe(&sheet, Some(&lost_device_log(0)), noon(), &[]);
    let mut history = monitor.observe(&sheet, Some(&lost_device_log(500)), noon() + Duration::seconds(5), &[]);
    assert_eq!(history.len(), 1);
    history.extend(monitor.observe(&sheet, Some(&lost_device_log(900)), noon() + Duration::minutes(5), &history));
    assert_eq!(history.len(), 1, "again within 10 minutes: the same event");
    history.extend(monitor.observe(&sheet, Some(&lost_device_log(901)), noon() + Duration::minutes(20), &history));
    assert_eq!(history.len(), 2, "after 10 minutes it is recorded again");
}

#[test]
fn a_full_look_does_not_keep_system_facts_it_no_longer_finds() {
    let mut previous = windows_sheet();
    previous.confirm("network.default_route_wifi", true, "test");
    previous.confirm("os.unclean_restart_times", json!(["2026-12-01 03:00"]), "test");
    let (sheet, _) = probe::take_with(noon(), probe::Depth::Full, Some(&previous));
    // On a real Windows machine the full look reads these again and may set them itself; what it
    // sets is its own reading, never the fact from before.
    for key in ["os.unclean_restart_times", "network.default_route_wifi"] {
        assert!(sheet.facts.get(key).is_none_or(|f| f.how != "test"), "{key} was carried over");
    }
}

#[test]
fn a_log_older_than_the_running_obs_is_not_this_session() {
    let dir = std::env::temp_dir().join(format!("livecanary-test-old-log-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("logs")).unwrap();
    let path = dir.join("logs/2026-11-01 09-00-00.txt");
    std::fs::write(&path, "old").unwrap();
    let written = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    std::fs::File::options().write(true).open(&path).unwrap().set_modified(written).unwrap();
    let written = written.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    assert!(probe::log_older_than(&dir, written + 600), "OBS started 10 minutes after the log was last written");
    assert!(!probe::log_older_than(&dir, written + 30), "within the minute OBS takes to open its log");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_recording_named_mp4_does_not_say_which_mp4() {
    let dir = std::env::temp_dir().join(format!("livecanary-test-mp4-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("logs")).unwrap();
    std::fs::write(dir.join("logs/2026-12-04 09-00-00.txt"), "12:00:00.000: ==== Recording Start ===============================================\n12:00:00.000: [ffmpeg muxer: 'adv_file_output'] Writing file 'C:/Videos/show.mp4'...\n").unwrap();
    let mut sheet = FactSheet::new("windows", "t");
    probe::probe_obs_files(&mut sheet, &dir, Some(true));
    assert_eq!(sheet.facts["obs.recording_format"].status, Status::Unknown);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn audio_settings_that_could_not_be_read_now_are_not_called_the_same() {
    use livecanary_core::facts::AudioEndpoint;
    let endpoint = |enhancements: Fact| AudioEndpoint {
        name: "Speakers (Nimbus Audio 8)".into(),
        flow: "playback".into(),
        enhancements,
        exclusive: Fact::confirmed("off", "test"),
        used_by_obs: true,
    };
    let mut baseline = windows_sheet();
    baseline.audio = vec![endpoint(Fact::confirmed("off", "test"))];
    baseline.audio_status = Some(Fact::confirmed(true, "test"));

    let mut now = baseline.clone();
    now.audio = vec![endpoint(Fact::not_known("could not be read"))];
    assert_eq!(snapshot::not_compared(&baseline, &now), 1);

    let mut now = baseline.clone();
    now.audio.clear();
    now.audio_status = Some(Fact::not_known("COM could not be started"));
    assert_eq!(snapshot::not_compared(&baseline, &now), 2);
    assert_eq!(snapshot::not_compared(&baseline, &baseline), 0);
}
