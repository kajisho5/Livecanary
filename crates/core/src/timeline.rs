//! The record of what happened and when. Kept on this PC only.

use crate::rules::Level;
use crate::text::Text;
use chrono::{DateTime, Duration, Local};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    ObsStarted,
    ObsStopped,
    ObsStoppedWhileLive,
    StreamStarted,
    StreamEnded,
    DeviceRemoved,
    DeviceReturned,
    ObsLostDevice,
    AudioLag,
    /// Livecanary could not write its own `status.json`.
    StatusFileNotWritten,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Event {
    /// Local time, RFC 3339.
    pub at: String,
    pub kind: EventKind,
    pub level: Level,
    pub text: Text,
    /// Device this is about, if any.
    #[serde(default)]
    pub device: Option<String>,
    /// What the order of events suggests about where the trouble started. A clue, not a verdict.
    #[serde(default)]
    pub clue: Option<Text>,
}

/// How long the record is kept.
pub const KEEP_DAYS: i64 = 30;
const KEEP_EVENTS: usize = 2000;

pub fn parse_at(event: &Event) -> Option<DateTime<Local>> {
    DateTime::parse_from_rfc3339(&event.at).ok().map(|t| t.with_timezone(&Local))
}

pub fn prune(events: &mut Vec<Event>, now: DateTime<Local>) {
    let cutoff = now - Duration::days(KEEP_DAYS);
    events.retain(|e| parse_at(e).is_some_and(|t| t >= cutoff));
    if events.len() > KEEP_EVENTS {
        let extra = events.len() - KEEP_EVENTS;
        events.drain(..extra);
    }
}

pub fn load(path: &Path) -> Result<Vec<Event>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("the saved record could not be read: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("the saved record could not be opened: {e}")),
    }
}

pub fn save(path: &Path, events: &[Event]) -> Result<(), String> {
    let text = serde_json::to_string(events).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("could not write the record: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("could not save the record: {e}"))
}

/// Looks at what else happened shortly before a failure and says which side went first.
/// Returns nothing when the order of events does not point anywhere.
pub fn clue_for(kind: &EventKind, at: DateTime<Local>, earlier: &[Event]) -> Option<Text> {
    let window = Duration::seconds(90);
    let recent = |wanted: &EventKind| {
        earlier.iter().rev().any(|e| &e.kind == wanted && parse_at(e).is_some_and(|t| at - t <= window && t <= at))
    };
    match kind {
        EventKind::ObsStoppedWhileLive => {
            if recent(&EventKind::DeviceRemoved) || recent(&EventKind::ObsLostDevice) {
                Some(Text::new(
                    "A device dropped out shortly before OBS stopped. The device, its cable or its port may have come first.",
                    "OBSが止まる直前に機材が切れています。機材・ケーブル・差し込み口の側が先だった可能性があります。",
                ))
            } else {
                Some(Text::new(
                    "Devices were still connected when OBS stopped. OBS itself (including plugins) is the more likely side.",
                    "OBSが止まった時点で機材はつながったままでした。OBSの側（プラグインを含む）の可能性が高いです。",
                ))
            }
        }
        EventKind::ObsLostDevice => {
            if recent(&EventKind::DeviceRemoved) {
                Some(Text::new(
                    "The operating system lost the device first, then OBS. The device, its cable or its port is the more likely side.",
                    "先にOSが機材を見失い、その後OBSも見失っています。機材・ケーブル・差し込み口の側の可能性が高いです。",
                ))
            } else {
                Some(Text::new(
                    "OBS lost the device while the operating system still listed it. Could not tell which side started it.",
                    "OSは機材を認識したままで、OBSだけが機材を見失いました。どちらが原因かは切り分けできませんでした。",
                ))
            }
        }
        _ => None,
    }
}
