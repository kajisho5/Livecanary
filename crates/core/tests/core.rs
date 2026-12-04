use chrono::{DateTime, Duration, Local, TimeZone};
use livecanary_core::facts::{Device, Fact, FactSheet, Status};
use livecanary_core::monitor::Monitor;
use livecanary_core::obslog::{self, LogEventKind};
use livecanary_core::osprobe::{macos, windows};
use livecanary_core::report::{self, RowStatus, State};
use livecanary_core::rules::{self, Level};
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
    sheet.confirm("power.usb_selective_suspend_ac", 0, "test");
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
fn reads_power_settings_in_any_language() {
    assert_eq!(windows::parse_power_indexes(&fixture("powercfg-query-en.txt")), Some((1, 1)));
    assert_eq!(windows::parse_power_indexes(&fixture("powercfg-query-ja.txt")), Some((0, 1)));
    assert_eq!(windows::parse_power_indexes("An error occurred."), None);
    assert_eq!(
        windows::parse_active_scheme("電源設定の GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (バランス)").as_deref(),
        Some("381b4222-f694-41f0-9685-ff5bb260df2e")
    );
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
    assert!(windows::parse_pnp_devices("").unwrap().is_empty());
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
    let log = probe::probe_obs_files(&mut sheet, &dir, true).unwrap();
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
    probe::probe_obs_files(&mut sheet, &dir, false);
    assert_eq!(sheet.get_bool("obs.streaming"), Some(false));

    let empty = dir.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let mut sheet = FactSheet::new("windows", "t");
    assert!(probe::probe_obs_files(&mut sheet, &empty, true).is_none());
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
    assert_eq!(row(&report, "settings").status, RowStatus::Clear);
    assert_eq!(row(&report, "changes").status, RowStatus::NoData);
    assert_eq!(report.devices[0].name, "Delta Capture 4K");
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
    assert!(sheet.facts.contains_key("obs.running"), "the OBS process is looked at every time");
}
