//! The current result in a small file with a fixed shape (`status.json`), so that another
//! program on the same PC can read it. It holds rule results only: no device details, no PC
//! name, no user name, no stream key. The shape is described in `docs/status-file.md`.

use crate::facts::FactSheet;
use crate::report::{Report, RowStatus};
use crate::rules::{self, Level, Rule};
use crate::text::Text;
use crate::timeline::{Event, EventKind};
use chrono::{DateTime, Local, SecondsFormat};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The number of this shape. Raise it whenever a field is removed, renamed or changes meaning.
pub const FORMAT: u32 = 1;
pub const FILE_NAME: &str = "status.json";
const TEMP_NAME: &str = "status.json.tmp";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StatusLevel {
    /// Every rule for this PC could be judged, and nothing needs a look.
    Clear,
    /// Something to check before going live.
    Look,
    /// A problem right now.
    Alert,
    /// Nothing was found, but something could not be read, so "clear" cannot be said.
    Unknown,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FindingLevel {
    Info,
    Look,
    Alert,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StatusFinding {
    /// The rule's `id`.
    pub id: String,
    pub level: FindingLevel,
    /// The rule's title: one short sentence in each language.
    pub text: Text,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StatusFile {
    pub format: u32,
    pub app_version: String,
    /// When this file was written. Local time, RFC 3339.
    pub written_at: String,
    /// When the PC was last looked at. Local time, RFC 3339.
    pub checked_at: String,
    pub level: StatusLevel,
    pub findings: Vec<StatusFinding>,
}

/// Shapes the current result. `report` must have been built from `sheet` with `rules`.
pub fn build(report: &Report, sheet: &FactSheet, rules: &[Rule], app_version: &str, now: DateTime<Local>) -> StatusFile {
    let findings: Vec<StatusFinding> = report
        .rows
        .iter()
        .flat_map(|row| row.findings.iter())
        .map(|f| StatusFinding {
            id: f.rule_id.clone(),
            level: match f.level {
                Level::Info => FindingLevel::Info,
                Level::Warn => FindingLevel::Look,
                Level::Critical => FindingLevel::Alert,
            },
            text: f.title.clone(),
        })
        .collect();

    let level = if report.rows.iter().any(|r| r.status == RowStatus::Alert) {
        StatusLevel::Alert
    } else if report.rows.iter().any(|r| r.status == RowStatus::Check) {
        StatusLevel::Look
    } else if !rules::undecided(rules, sheet).is_empty() {
        // A rule that could not be judged is not a rule that found nothing.
        StatusLevel::Unknown
    } else {
        StatusLevel::Clear
    };

    StatusFile {
        format: FORMAT,
        app_version: app_version.to_string(),
        written_at: now.to_rfc3339_opts(SecondsFormat::Secs, false),
        checked_at: report.generated_at.clone(),
        level,
        findings,
    }
}

/// The file to write when Livecanary's own look at the PC keeps failing: the result is not
/// known, and an earlier "clear" must not stay in place.
pub fn unknown(app_version: &str, checked_at: &str, now: DateTime<Local>) -> StatusFile {
    StatusFile {
        format: FORMAT,
        app_version: app_version.to_string(),
        written_at: now.to_rfc3339_opts(SecondsFormat::Secs, false),
        checked_at: checked_at.to_string(),
        level: StatusLevel::Unknown,
        findings: Vec::new(),
    }
}

/// Writes the file into `dir`: first under another name, then moved into place, so a reader
/// never sees a half-written file.
pub fn write(dir: &Path, status: &StatusFile) -> Result<(), String> {
    let text = serde_json::to_string_pretty(status).map_err(|e| format!("could not put {FILE_NAME} into words: {e}"))?;
    let tmp = dir.join(TEMP_NAME);
    std::fs::write(&tmp, text).map_err(|e| format!("could not write {FILE_NAME}: {e}"))?;
    std::fs::rename(&tmp, dir.join(FILE_NAME)).map_err(|e| format!("could not put {FILE_NAME} in place: {e}"))
}

/// Remembers whether the last write worked, so that a failure is written into the record once
/// and not on every look.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WriteLog {
    failing: Option<String>,
}

impl WriteLog {
    /// Takes the outcome of a write. Returns an event for the record when writing starts to
    /// fail, or fails for a new reason. A failure never stops the caller.
    pub fn note(&mut self, outcome: Result<(), String>, now: DateTime<Local>) -> Option<Event> {
        match outcome {
            Ok(()) => {
                self.failing = None;
                None
            }
            Err(why) if self.failing.as_deref() == Some(why.as_str()) => None,
            Err(why) => {
                self.failing = Some(why.clone());
                Some(Event {
                    at: now.to_rfc3339_opts(SecondsFormat::Secs, false),
                    kind: EventKind::StatusFileNotWritten,
                    level: Level::Info,
                    text: Text::new(
                        format!("The status file for other programs was not written ({why})"),
                        format!("ほかのソフト向けの結果ファイルを書けませんでした（{why}）"),
                    ),
                    device: None,
                    clue: None,
                })
            }
        }
    }

    /// The reason the last write failed, if it did.
    pub fn failing(&self) -> Option<&str> {
        self.failing.as_deref()
    }
}
