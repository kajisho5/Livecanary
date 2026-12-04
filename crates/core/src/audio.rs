//! Brings the audio endpoints Windows lists together with the ones the OBS log names, and
//! writes down, as plain facts, what the rules need. Nothing is assumed: an endpoint whose
//! setting could not be read makes the answer "unknown", never "off".

use crate::facts::{FactSheet, Status};
use crate::obslog::ObsLog;
use serde_json::Value;

pub const IN_USE: &str = "audio.enhancements_in_use";
pub const ON_DEVICES: &str = "audio.enhancements_on_devices";

fn same_name(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// Marks the endpoints OBS uses and sets `audio.enhancements_in_use` ("on" or "off") for the
/// playback devices among them. Does nothing on a system where endpoints are not read.
pub fn summarize(sheet: &mut FactSheet, log: Option<&ObsLog>) {
    sheet.facts.remove(IN_USE);
    sheet.facts.remove(ON_DEVICES);
    let Some(status) = sheet.audio_status.clone() else { return };
    for endpoint in &mut sheet.audio {
        endpoint.used_by_obs = log.is_some_and(|l| l.audio_devices.iter().any(|n| same_name(n, &endpoint.name)));
    }
    if status.status != Status::Confirmed {
        sheet.unknown(IN_USE, &format!("the audio devices could not be listed: {}", status.how));
        return;
    }
    let Some(log) = log else {
        sheet.unknown(IN_USE, "no OBS log was found, so the audio devices OBS uses are not known");
        return;
    };

    // Devices OBS names that Windows does not list as active cannot be judged.
    let missing: Vec<&str> =
        log.audio_devices.iter().filter(|n| !sheet.audio.iter().any(|e| same_name(n, &e.name))).map(String::as_str).collect();
    let playback = || sheet.audio.iter().filter(|e| e.used_by_obs && e.flow == "playback");
    let on: Vec<Value> = playback().filter(|e| e.enhancements.get_str() == Some("on")).map(|e| Value::from(e.name.clone())).collect();
    let unread: Vec<String> = playback()
        .filter(|e| e.enhancements.status != Status::Confirmed)
        .map(|e| format!("{} ({})", e.name, e.enhancements.how))
        .collect();

    if !on.is_empty() {
        sheet.confirm(ON_DEVICES, Value::from(on), "playback devices named in the OBS log whose audio enhancements are on");
        sheet.confirm(IN_USE, "on", "audio enhancements of the playback devices named in the OBS log");
    } else if !unread.is_empty() {
        sheet.unknown(IN_USE, &format!("could not read the audio enhancements setting of: {}", unread.join("; ")));
    } else if !missing.is_empty() {
        sheet.unknown(IN_USE, &format!("OBS uses audio devices that Windows does not list as active: {}", missing.join(", ")));
    } else {
        sheet.confirm(IN_USE, "off", "audio enhancements of the playback devices named in the OBS log (none of them has it on)");
    }
}
