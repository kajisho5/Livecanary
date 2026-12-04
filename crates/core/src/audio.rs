//! Brings the audio endpoints Windows lists together with the ones the OBS log names, and
//! writes down, as plain facts, what the rules need. Nothing is assumed: an endpoint whose
//! setting could not be read makes the answer "unknown", never "off".

use crate::facts::{FactSheet, Status};
use crate::obslog::ObsLog;
use serde_json::Value;

pub const IN_USE: &str = "audio.enhancements_in_use";
pub const ON_DEVICES: &str = "audio.enhancements_on_devices";
/// Devices OBS uses on which an app can take exclusive control even while OBS uses them.
pub const EXCLUSIVE_PRIORITY_IN_USE: &str = "audio.exclusive_priority_in_use";
pub const EXCLUSIVE_PRIORITY_DEVICES: &str = "audio.exclusive_priority_devices";
/// Devices OBS uses on which exclusive control is allowed, without priority.
pub const EXCLUSIVE_ALLOWED_IN_USE: &str = "audio.exclusive_allowed_in_use";
pub const EXCLUSIVE_ALLOWED_DEVICES: &str = "audio.exclusive_allowed_devices";
/// The Communications setting of the Sound control panel: "mute", "80%" or "50%" (other sounds
/// are muted or reduced by that much), or "off" (do nothing). A setting of the user, not of a device, so it is kept with the other system
/// facts ("os.") and carried over between full looks.
pub const DUCKING: &str = "os.communications_ducking";

fn same_name(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// Marks the endpoints OBS uses and sets `audio.enhancements_in_use` ("on" or "off") for the
/// playback devices among them. Does nothing on a system where endpoints are not read.
pub fn summarize(sheet: &mut FactSheet, log: Option<&ObsLog>) {
    for key in [IN_USE, ON_DEVICES, EXCLUSIVE_PRIORITY_IN_USE, EXCLUSIVE_PRIORITY_DEVICES, EXCLUSIVE_ALLOWED_IN_USE, EXCLUSIVE_ALLOWED_DEVICES] {
        sheet.facts.remove(key);
    }
    let Some(status) = sheet.audio_status.clone() else { return };
    for endpoint in &mut sheet.audio {
        endpoint.used_by_obs = log.is_some_and(|l| l.audio_devices.iter().any(|n| same_name(n, &endpoint.name)));
    }
    let summaries = [IN_USE, EXCLUSIVE_PRIORITY_IN_USE, EXCLUSIVE_ALLOWED_IN_USE];
    if status.status != Status::Confirmed {
        for key in summaries {
            sheet.unknown(key, &format!("the audio devices could not be listed: {}", status.how));
        }
        return;
    }
    let Some(log) = log else {
        for key in summaries {
            sheet.unknown(key, "no OBS log was found, so the audio devices OBS uses are not known");
        }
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

    // Exclusive mode, for every device OBS uses: playback and recording alike.
    for (in_use, devices, state, what) in [
        (EXCLUSIVE_PRIORITY_IN_USE, EXCLUSIVE_PRIORITY_DEVICES, "priority", "exclusive mode with priority"),
        (EXCLUSIVE_ALLOWED_IN_USE, EXCLUSIVE_ALLOWED_DEVICES, "allowed", "exclusive mode without priority"),
    ] {
        let used = || sheet.audio.iter().filter(|e| e.used_by_obs);
        let found: Vec<Value> = used().filter(|e| e.exclusive.get_str() == Some(state)).map(|e| Value::from(e.name.clone())).collect();
        let unread: Vec<String> =
            used().filter(|e| e.exclusive.status != Status::Confirmed).map(|e| format!("{} ({})", e.name, e.exclusive.how)).collect();
        if !found.is_empty() {
            sheet.confirm(devices, Value::from(found), &format!("devices named in the OBS log that have {what}"));
            sheet.confirm(in_use, "on", &format!("{what} on the devices named in the OBS log"));
        } else if !unread.is_empty() {
            sheet.unknown(in_use, &format!("could not read the exclusive mode settings of: {}", unread.join("; ")));
        } else if !missing.is_empty() {
            sheet.unknown(in_use, &format!("OBS uses audio devices that Windows does not list as active: {}", missing.join(", ")));
        } else {
            sheet.confirm(in_use, "off", &format!("{what} on the devices named in the OBS log (none of them has it)"));
        }
    }
}
