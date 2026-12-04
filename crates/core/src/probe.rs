//! Takes one look at OBS and the PC and writes down the facts.

use crate::facts::FactSheet;
use crate::obsconfig;
use crate::obslog::{self, ObsLog};
use chrono::{DateTime, Local};
use serde_json::Value;
use std::path::Path;

/// Whether OBS is running, and when the earliest running OBS started (seconds since 1970), if
/// the system says.
fn obs_is_running() -> Result<(bool, Option<u64>), String> {
    let mut system = sysinfo::System::new().map_err(|e| format!("could not list running programs: {e}"))?;
    system.refresh_processes_specifics(sysinfo::ProcessesToUpdate::All, true, sysinfo::ProcessRefreshKind::nothing());
    let obs: Vec<u64> = system
        .processes()
        .values()
        .filter(|p| matches!(p.name().to_string_lossy().to_ascii_lowercase().as_str(), "obs64.exe" | "obs32.exe" | "obs.exe" | "obs"))
        .map(|p| p.start_time())
        .collect();
    Ok((!obs.is_empty(), obs.iter().copied().filter(|&t| t > 0).min()))
}

/// Whether the newest log in the OBS folder was last written before the running OBS started. Then
/// it is from an earlier session, and the running OBS writes its log somewhere else (a portable
/// OBS, or another settings folder).
pub fn log_older_than(dir: &Path, started: u64) -> bool {
    let modified = obsconfig::latest_log(dir)
        .and_then(|path| std::fs::metadata(path).and_then(|m| m.modified()).ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    // A minute of leeway for the time OBS takes to open its log.
    modified.is_some_and(|m| m.as_secs() + 60 < started)
}

/// Reads OBS's own files in `dir` into the sheet.
/// `obs_running` is `None` when the OBS process could not be looked for. Then whether a stream
/// or a recording is going on is not known either, whatever the log says.
pub fn probe_obs_files(sheet: &mut FactSheet, dir: &Path, obs_running: Option<bool>) -> Option<ObsLog> {
    let how_log = "read from the newest OBS log file";
    let log = obsconfig::latest_log(dir).and_then(|path| {
        let bytes = std::fs::read(&path).ok()?;
        sheet.confirm("obs.log_file", path.file_name()?.to_string_lossy().into_owned(), "newest file in the OBS logs folder");
        Some(obslog::parse(&String::from_utf8_lossy(&bytes)))
    });

    match &log {
        Some(log) => {
            match &log.version {
                Some(v) => sheet.confirm("obs.version", v.clone(), how_log),
                None => sheet.unknown("obs.version", "the OBS log has no version line"),
            }
            match log.running_as_admin {
                Some(b) => sheet.confirm("obs.running_as_admin", b, how_log),
                None => sheet.unknown("obs.running_as_admin", "the OBS log does not say (only Windows logs do)"),
            }
            sheet.confirm("obs.plugins", Value::from(log.modules.clone()), how_log);
            match obs_running {
                Some(running) => {
                    sheet.confirm("obs.streaming", running && log.streaming, "stream start and stop lines in the OBS log");
                    sheet.confirm("obs.recording", running && log.recording, "recording start and stop lines in the OBS log");
                }
                None => {
                    for key in ["obs.streaming", "obs.recording"] {
                        sheet.unknown(key, "whether OBS is running could not be read");
                    }
                }
            }
            sheet.confirm("obs.audio_lag_restarts", log.audio_lag_restarts, how_log);
            // OBS writes the dropped frames line when a stream output stops, and only if it dropped
            // some. A log in which no stream ended has none to report.
            let how = "the lines OBS writes when a stream output stops, in the OBS log";
            sheet.confirm("obs.stream_ended", log.last_stream_stop.is_some(), how);
            let dropped = log.last_stream_stop.as_ref().map_or(0, |stop| stop.dropped_frames);
            sheet.confirm("obs.stream_dropped_frames", dropped > 0, how);
            if let Some(stop) = log.last_stream_stop.as_ref().filter(|stop| stop.dropped_frames > 0) {
                sheet.confirm("obs.stream_dropped_frames_text", Value::from(vec![format!("{} ({}%)", stop.dropped_frames, stop.dropped_percent)]), how);
            }
            if let Some(ms) = log.max_audio_buffering_ms {
                sheet.confirm("obs.audio_buffering_max_ms", ms, how_log);
            }
        }
        None => {
            for key in ["obs.version", "obs.streaming", "obs.plugins", "obs.stream_dropped_frames"] {
                sheet.unknown(key, "no OBS log file was found");
            }
        }
    }

    let profile = obsconfig::profile_settings(dir);
    let from_log = log.as_ref().and_then(obslog::last_record_extension);
    match profile.as_ref().and_then(|p| p.recording_format.clone()) {
        Some(format) => sheet.confirm("obs.recording_format", format, "RecFormat in the current OBS profile"),
        None => match from_log {
            // Plain, fragmented and hybrid MP4 (and MOV) files all end the same way: the name does
            // not say which one OBS wrote.
            Some(ext) if matches!(ext.as_str(), "mp4" | "mov") => sheet.unknown(
                "obs.recording_format",
                &format!("not in the OBS profile, and a .{ext} file name does not say whether it is plain, fragmented or hybrid"),
            ),
            Some(ext) => sheet.confirm("obs.recording_format", ext, "file name of the newest recording in the OBS log"),
            None => sheet.unknown("obs.recording_format", "not in the OBS profile, and no recording in the newest log"),
        },
    }
    match profile.as_ref().and_then(|p| p.reconnect) {
        Some(b) => sheet.confirm("obs.reconnect", b, "Reconnect in the current OBS profile"),
        None => sheet.unknown("obs.reconnect", "not written in the current OBS profile"),
    }
    match profile.as_ref().and_then(|p| p.output_mode.clone()) {
        Some(mode) => sheet.confirm("obs.output_mode", mode, "Output Mode in the current OBS profile"),
        None => sheet.unknown("obs.output_mode", "not written in the current OBS profile"),
    }
    log
}

/// Marks the devices that the OBS log names as sources.
pub fn mark_used_devices(sheet: &mut FactSheet, log: &ObsLog) {
    let named: Vec<String> =
        log.video_devices.iter().chain(log.audio_devices.iter()).map(|n| n.to_ascii_lowercase()).collect();
    for device in &mut sheet.devices {
        let name = device.name.to_ascii_lowercase();
        device.used_by_obs = named.iter().any(|n| name.contains(n.as_str()) || n.contains(name.as_str()));
    }
}

/// How much to look at. Listing devices starts another program, so it is done less often than
/// reading the OBS log, and driver versions less often still.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Depth {
    /// OBS process and OBS files only. Device and system facts are carried over.
    Log,
    /// Also list devices. Driver versions and power settings are carried over.
    Devices,
    /// Everything.
    Full,
}

fn carry_over(sheet: &mut FactSheet, previous: &FactSheet, depth: Depth) {
    // System facts read on a full look only (Windows Update, power, the route to the internet)
    // are kept until the next full look, so a lighter look does not lose what it did not read.
    // A full look reads them all again: what it did not set (no unclean restart this week, no
    // Wi-Fi any more) is not taken from before.
    for (key, fact) in &previous.facts {
        let system = key.starts_with("os.") || key.starts_with("power.") || key.starts_with("network.");
        if depth != Depth::Full && system && !sheet.facts.contains_key(key) {
            sheet.facts.insert(key.clone(), fact.clone());
        }
    }
    if depth != Depth::Full {
        // Audio settings are read on a full look only.
        sheet.audio = previous.audio.clone();
        sheet.audio_status = previous.audio_status.clone();
    }
    if depth == Depth::Log {
        sheet.devices = previous.devices.clone();
        sheet.devices_status = previous.devices_status.clone();
    } else {
        for device in &mut sheet.devices {
            if device.driver_version.is_none() {
                device.driver_version =
                    previous.devices.iter().find(|d| d.id == device.id).and_then(|d| d.driver_version.clone());
            }
        }
    }
}

pub fn take(now: DateTime<Local>) -> (FactSheet, Option<ObsLog>) {
    take_with(now, Depth::Full, None)
}

/// Takes a look at the given depth. Without a previous sheet to carry facts over from, the look
/// is always a full one.
pub fn take_with(now: DateTime<Local>, depth: Depth, previous: Option<&FactSheet>) -> (FactSheet, Option<ObsLog>) {
    let depth = if previous.is_some() { depth } else { Depth::Full };
    let mut sheet = FactSheet::new(crate::osprobe::os_name(), &now.to_rfc3339_opts(chrono::SecondsFormat::Secs, false));
    let (running, started) = match obs_is_running() {
        Ok((running, started)) => {
            sheet.confirm("obs.running", running, "looked for the OBS process");
            (Some(running), started)
        }
        Err(why) => {
            sheet.unknown("obs.running", &why);
            (None, None)
        }
    };

    let log = match obsconfig::config_dir().filter(|d| d.is_dir()) {
        Some(dir) => {
            let log = probe_obs_files(&mut sheet, &dir, running);
            if running == Some(true) && started.is_some_and(|t| log_older_than(&dir, t)) {
                for key in ["obs.streaming", "obs.recording"] {
                    sheet.unknown(key, "the newest OBS log is older than the running OBS, so it is not this session's log");
                }
            }
            log
        }
        None => {
            for key in ["obs.version", "obs.streaming", "obs.plugins", "obs.recording_format"] {
                sheet.unknown(key, "the OBS settings folder was not found");
            }
            None
        }
    };

    if depth >= Depth::Devices {
        crate::osprobe::probe(&mut sheet, depth == Depth::Full);
    }
    if let Some(previous) = previous {
        carry_over(&mut sheet, previous, depth);
    }
    if let Some(log) = &log {
        mark_used_devices(&mut sheet, log);
    }
    crate::audio::summarize(&mut sheet, log.as_ref());
    (sheet, log)
}
