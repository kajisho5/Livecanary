//! Puts facts, findings, changes and events together into what the window shows.

use crate::facts::{Device, FactSheet, Status};
use crate::rules::{self, Finding, Level, Pillar, Rule};
use crate::snapshot::{self, Change};
use crate::text::Text;
use crate::timeline::{parse_at, Event, EventKind};
use chrono::{DateTime, Duration, Local};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RowStatus {
    Clear,
    Check,
    Alert,
    /// Nothing to judge with. Never shown as "clear".
    NoData,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Clear,
    Check,
    Alert,
    Waiting,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub status: RowStatus,
    pub summary: Text,
    pub findings: Vec<Finding>,
    pub changes: Vec<Change>,
    pub events: Vec<Event>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct UnknownFact {
    pub key: String,
    pub why: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Report {
    pub state: State,
    pub generated_at: String,
    pub os: String,
    pub obs_running: bool,
    /// False when the running programs could not be read: `obs_running` is then not a finding.
    pub obs_running_known: bool,
    pub obs_version: Option<String>,
    pub live: bool,
    /// False when whether a stream is live could not be read: `live` is then not a finding.
    pub live_known: bool,
    pub recording: bool,
    pub rows: Vec<Row>,
    /// Devices the OBS log names as sources, then the rest.
    pub devices: Vec<Device>,
    /// Facts that could not be read. Shown so that "clear" is never mistaken for "checked".
    pub unknown: Vec<UnknownFact>,
    pub rules_date: Option<String>,
    pub baseline_at: Option<String>,
}

/// A critical event still counts as "right now" for this long.
const ACTIVE_MINUTES: i64 = 15;

fn still_active(event: &Event, later: &[Event], sheet: &FactSheet, now: DateTime<Local>) -> bool {
    let Some(at) = parse_at(event) else { return false };
    if event.level != Level::Critical || now - at > Duration::minutes(ACTIVE_MINUTES) {
        return false;
    }
    match event.kind {
        // Over once the device is back.
        EventKind::DeviceRemoved | EventKind::ObsLostDevice => !later.iter().any(|e| {
            e.kind == EventKind::DeviceReturned && e.device == event.device && parse_at(e).is_some_and(|t| t >= at)
        }),
        // Over once OBS is running again.
        EventKind::ObsStoppedWhileLive => !sheet.get_bool("obs.running").unwrap_or(false),
        _ => true,
    }
}

pub fn build(sheet: &FactSheet, rules: &[Rule], baseline: Option<&FactSheet>, events: &[Event], now: DateTime<Local>) -> Report {
    let findings = rules::evaluate(rules, sheet, now.date_naive());
    let has_log = sheet.get("obs.log_file").is_some();
    let applicable = rules.iter().filter(|r| r.pillar == Pillar::Settings && (r.os == "any" || r.os == sheet.os)).count();
    let mut rows = Vec::new();

    // 01 Devices and drivers
    let compat: Vec<Finding> = findings.iter().filter(|f| f.pillar == Pillar::Compat).cloned().collect();
    let used = sheet.devices.iter().filter(|d| d.used_by_obs).count();
    let (status, summary) = match compat.iter().map(|f| f.level).max() {
        Some(Level::Critical) => (RowStatus::Alert, Text::new("A known problem applies to this setup", "この構成に当てはまる既知の問題があります")),
        Some(Level::Warn) => (RowStatus::Check, Text::new("Something to check for this setup", "この構成には確認が必要な点があります")),
        // The devices themselves are listed under this line in the window (design chapter 26).
        _ if used > 0 => (RowStatus::NoData, Text::new("No rule covers these devices yet", "この機材に当てはまるルールはまだありません")),
        _ if has_log => (RowStatus::NoData, Text::new("The OBS log names no devices yet", "OBSのログに、まだ機材の名前がありません")),
        _ => (RowStatus::NoData, Text::new("No OBS log to read yet", "読めるOBSのログがまだありません")),
    };
    rows.push(Row { id: "compat".into(), status, summary, findings: compat, changes: vec![], events: vec![] });

    // 02 Settings
    let settings: Vec<Finding> = findings.iter().filter(|f| f.pillar == Pillar::Settings).cloned().collect();
    // A rule that could not be judged is not a rule that found nothing: then the row is not "clear".
    let undecided = rules::undecided(rules, sheet);
    let pillar_undecided = |pillar: Pillar| {
        rules.iter().filter(|r| r.pillar == pillar && undecided.contains(&r.id)).count()
    };
    let settings_undecided = pillar_undecided(Pillar::Settings);
    let (status, summary) = match settings.iter().map(|f| f.level).max() {
        Some(Level::Critical) => (RowStatus::Alert, settings[0].title.clone()),
        Some(Level::Warn) => (RowStatus::Check, settings[0].title.clone()),
        _ if settings_undecided > 0 => (
            RowStatus::NoData,
            Text::new(
                format!("{settings_undecided} of the {applicable} rules that apply here could not be judged: what they need could not be read"),
                format!("このPCに当てはまるルール {applicable} 件のうち {settings_undecided} 件は、必要なことを読み取れず、判断できませんでした"),
            ),
        ),
        _ => (
            RowStatus::Clear,
            Text::new(
                format!("Nothing found by the {applicable} rules that apply here"),
                format!("このPCに当てはまるルール {applicable} 件では、何も見つかりませんでした"),
            ),
        ),
    };
    rows.push(Row { id: "settings".into(), status, summary, findings: settings, changes: vec![], events: vec![] });

    // 03 Early signs
    let signs: Vec<Finding> = findings.iter().filter(|f| f.pillar == Pillar::Signs).cloned().collect();
    let lag = sheet.get("obs.audio_lag_restarts").and_then(|v| v.as_u64()).unwrap_or(0);
    let stream_ended = sheet.get_bool("obs.stream_ended") == Some(true);
    let (status, summary) = if lag > 0 {
        (
            RowStatus::Check,
            Text::new(
                format!("Audio fell behind {lag} time(s) in this OBS session"),
                format!("このOBSの起動中に、音声の遅れが {lag} 回ありました"),
            ),
        )
    } else if let Some(first) = signs.iter().find(|f| f.level != Level::Info) {
        (RowStatus::Check, first.title.clone())
    } else if !has_log {
        (RowStatus::NoData, Text::new("No OBS log to read yet", "読めるOBSのログがまだありません"))
    } else if pillar_undecided(Pillar::Signs) > 0 {
        let n = pillar_undecided(Pillar::Signs);
        (
            RowStatus::NoData,
            Text::new(
                format!("No audio lag in the OBS log. {n} early sign rule(s) could not be judged: what they need could not be read"),
                format!("OBSのログに音声の遅れはありません。予兆のルール {n} 件は必要なことを読み取れず、判断できませんでした"),
            ),
        )
    } else if stream_ended {
        (RowStatus::Clear, Text::new("No audio lag or dropped frames in the OBS log", "OBSのログに、音声の遅れも落ちたフレームもありません"))
    } else {
        (
            RowStatus::Clear,
            Text::new(
                "No audio lag in the OBS log, and no stream has ended in it yet",
                "OBSのログに音声の遅れはありません。終わった配信は、まだログにありません",
            ),
        )
    };
    rows.push(Row { id: "signs".into(), status, summary, findings: signs, changes: vec![], events: vec![] });

    // 04 Incidents today
    let today = now.date_naive();
    let todays: Vec<Event> = events
        .iter()
        .filter(|e| e.level >= Level::Warn && parse_at(e).is_some_and(|t| t.date_naive() == today))
        .cloned()
        .collect();
    let active: Vec<&Event> = events.iter().enumerate().filter(|(i, e)| still_active(e, &events[*i..], sheet, now)).map(|(_, e)| e).collect();
    let (status, summary) = if let Some(e) = active.last() {
        (RowStatus::Alert, e.text.clone())
    } else if todays.is_empty() {
        (RowStatus::Clear, Text::new("Nothing has dropped out", "切断や停止はありません"))
    } else {
        (
            RowStatus::Check,
            Text::new(format!("{} today, none right now", todays.len()), format!("今日は {} 件ありました。今は起きていません", todays.len())),
        )
    };
    rows.push(Row { id: "incidents".into(), status, summary, findings: vec![], changes: vec![], events: todays });

    // 05 Changes since the saved baseline
    let (status, summary, changes) = match baseline {
        None => (RowStatus::NoData, Text::new("No baseline saved yet", "比べる基準がまだ保存されていません"), vec![]),
        Some(base) => {
            let changes = snapshot::diff(base, sheet);
            // What the baseline has but this look could not read was not compared: never "same".
            let unread = snapshot::not_compared(base, sheet);
            if unread > 0 && !changes.iter().any(|c| c.level >= Level::Warn) {
                (
                    RowStatus::NoData,
                    Text::new(
                        format!("{unread} thing(s) in your baseline could not be read now, so they were not compared"),
                        format!("基準にあるもののうち {unread} 件は今回読み取れなかったので比べていません"),
                    ),
                    changes,
                )
            } else if changes.is_empty() {
                (RowStatus::Clear, Text::new("Same as your saved baseline", "保存した基準から変わっていません"), changes)
            } else if changes.iter().any(|c| c.level >= Level::Warn) {
                (
                    RowStatus::Check,
                    Text::new(format!("{} thing(s) differ from your baseline", changes.len()), format!("基準と違う点が {} 件あります", changes.len())),
                    changes,
                )
            } else {
                (
                    RowStatus::Clear,
                    Text::new(format!("{} change(s), information only", changes.len()), format!("違いが {} 件あります（情報のみ）", changes.len())),
                    changes,
                )
            }
        }
    };
    rows.push(Row { id: "changes".into(), status, summary, findings: vec![], changes, events: vec![] });

    let obs_running = sheet.get_bool("obs.running").unwrap_or(false);
    let state = if rows.iter().any(|r| r.status == RowStatus::Alert) {
        State::Alert
    } else if rows.iter().any(|r| r.status == RowStatus::Check) {
        State::Check
    } else if !obs_running {
        State::Waiting
    } else {
        State::Clear
    };

    let mut devices = sheet.devices.clone();
    devices.sort_by(|a, b| b.used_by_obs.cmp(&a.used_by_obs).then(a.name.cmp(&b.name)));

    let mut unknown: Vec<UnknownFact> = sheet
        .facts
        .iter()
        .filter(|(_, f)| f.status == Status::Unknown)
        .map(|(k, f)| UnknownFact { key: k.clone(), why: f.how.clone() })
        .collect();
    if let Some(f) = sheet.devices_status.as_ref().filter(|f| f.status == Status::Unknown) {
        unknown.push(UnknownFact { key: "devices".into(), why: f.how.clone() });
    }

    Report {
        state,
        generated_at: sheet.taken_at.clone(),
        os: sheet.os.clone(),
        obs_running,
        obs_running_known: sheet.get_bool("obs.running").is_some(),
        obs_version: sheet.get_str("obs.version").map(str::to_string),
        live: sheet.get_bool("obs.streaming").unwrap_or(false),
        live_known: sheet.get_bool("obs.streaming").is_some(),
        recording: sheet.get_bool("obs.recording").unwrap_or(false),
        rows,
        devices,
        unknown,
        rules_date: rules::rules_date(rules),
        baseline_at: baseline.map(|b| b.taken_at.clone()),
    }
}
