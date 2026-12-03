//! Reads an OBS Studio log file. Nothing here talks to OBS; it only reads text OBS already wrote.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum LogEventKind {
    StreamStart,
    StreamStop,
    RecordStart,
    RecordStop,
    DeviceNotFound,
    DeviceInvalidated,
    AudioLagRestart,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LogEvent {
    /// Time of day as OBS wrote it, `HH:MM:SS`.
    pub time: String,
    pub kind: LogEventKind,
    pub detail: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct ObsLog {
    pub version: Option<String>,
    pub platform: Option<String>,
    pub running_as_admin: Option<bool>,
    pub modules: Vec<String>,
    pub video_devices: Vec<String>,
    pub audio_devices: Vec<String>,
    pub streaming: bool,
    pub recording: bool,
    pub max_audio_buffering_ms: Option<u32>,
    pub audio_lag_restarts: u32,
    pub record_files: Vec<String>,
    /// OBS wrote its shutdown lines, so this session ended on purpose.
    pub clean_exit: bool,
    pub events: Vec<LogEvent>,
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("built-in pattern"))
}

/// Splits `HH:MM:SS.mmm: message` into time and message. Lines without a timestamp return the
/// whole line as the message.
fn split_line(line: &str) -> (Option<&str>, &str) {
    static TS: OnceLock<Regex> = OnceLock::new();
    match re(&TS, r"^(\d{2}:\d{2}:\d{2})\.\d{3}: ?(.*)$").captures(line) {
        Some(c) => (Some(c.get(1).unwrap().as_str()), c.get(2).unwrap().as_str()),
        None => (None, line),
    }
}

fn push_unique(list: &mut Vec<String>, item: &str) {
    let item = item.trim();
    if !item.is_empty() && !list.iter().any(|x| x == item) {
        list.push(item.to_string());
    }
}

pub fn parse(text: &str) -> ObsLog {
    static VERSION: OnceLock<Regex> = OnceLock::new();
    static ADMIN: OnceLock<Regex> = OnceLock::new();
    static VIDEO: OnceLock<Regex> = OnceLock::new();
    static WASAPI: OnceLock<Regex> = OnceLock::new();
    static COREAUDIO: OnceLock<Regex> = OnceLock::new();
    static BUFFER: OnceLock<Regex> = OnceLock::new();
    static NOT_FOUND: OnceLock<Regex> = OnceLock::new();
    static INVALID: OnceLock<Regex> = OnceLock::new();
    static WRITING: OnceLock<Regex> = OnceLock::new();

    let mut log = ObsLog::default();
    let mut in_modules = false;

    for raw in text.lines() {
        let (time, msg) = split_line(raw.trim_end_matches('\r'));
        let time = time.unwrap_or("").to_string();
        let trimmed = msg.trim();

        if in_modules {
            if msg.starts_with(' ') || msg.starts_with('\t') {
                push_unique(&mut log.modules, trimmed);
                continue;
            }
            in_modules = false;
        }
        if trimmed == "Loaded Modules:" {
            in_modules = true;
            continue;
        }

        if log.version.is_none() {
            if let Some(c) = re(&VERSION, r"^OBS (\d+\.\d+(?:\.\d+)?)\S* \((.+)\)$").captures(trimmed) {
                log.version = Some(c[1].to_string());
                log.platform = Some(c[2].to_string());
                continue;
            }
        }
        if let Some(c) = re(&ADMIN, r"^Running as administrator: (true|false)$").captures(trimmed) {
            log.running_as_admin = Some(&c[1] == "true");
            continue;
        }
        if let Some(c) = re(&VIDEO, r"^video device: (.+)$").captures(trimmed) {
            push_unique(&mut log.video_devices, &c[1]);
            continue;
        }
        if let Some(c) = re(&WASAPI, r"^WASAPI: Device '(.+?)' (?:\[\d+ Hz\] )?initialized").captures(trimmed) {
            push_unique(&mut log.audio_devices, &c[1]);
            continue;
        }
        if let Some(c) = re(&COREAUDIO, r"^coreaudio: [Dd]evice '(.+?)' initialized").captures(trimmed) {
            push_unique(&mut log.audio_devices, &c[1]);
            continue;
        }
        if let Some(c) = re(&BUFFER, r"total audio buffering is now (\d+) milliseconds").captures(trimmed) {
            if let Ok(ms) = c[1].parse::<u32>() {
                log.max_audio_buffering_ms = Some(log.max_audio_buffering_ms.map_or(ms, |m| m.max(ms)));
            }
            continue;
        }
        if trimmed.contains("audio is lagging") && trimmed.contains("Restarting source audio") {
            log.audio_lag_restarts += 1;
            log.events.push(LogEvent { time, kind: LogEventKind::AudioLagRestart, detail: trimmed.to_string() });
            continue;
        }
        if let Some(c) = re(&NOT_FOUND, r"Device '(.+?)' not found").captures(trimmed) {
            log.events.push(LogEvent { time, kind: LogEventKind::DeviceNotFound, detail: c[1].to_string() });
            continue;
        }
        if let Some(c) = re(&INVALID, r"Device '(.+?)' invalidated").captures(trimmed) {
            log.events.push(LogEvent { time, kind: LogEventKind::DeviceInvalidated, detail: c[1].to_string() });
            continue;
        }
        if let Some(c) = re(&WRITING, r"Writing (?:replay buffer to )?file '(.+?)'").captures(trimmed) {
            push_unique(&mut log.record_files, &c[1]);
            continue;
        }
        if trimmed.starts_with("==== Streaming Start") {
            log.streaming = true;
            log.events.push(LogEvent { time, kind: LogEventKind::StreamStart, detail: String::new() });
        } else if trimmed.starts_with("==== Streaming Stop") {
            log.streaming = false;
            log.events.push(LogEvent { time, kind: LogEventKind::StreamStop, detail: String::new() });
        } else if trimmed.starts_with("==== Recording Start") {
            log.recording = true;
            log.events.push(LogEvent { time, kind: LogEventKind::RecordStart, detail: String::new() });
        } else if trimmed.starts_with("==== Recording Stop") {
            log.recording = false;
            log.events.push(LogEvent { time, kind: LogEventKind::RecordStop, detail: String::new() });
        } else if trimmed.starts_with("Number of memory leaks:") {
            log.clean_exit = true;
        }
    }
    if log.clean_exit {
        log.streaming = false;
        log.recording = false;
    }
    log
}

/// File extension of the newest recording this log mentions, lower case.
pub fn last_record_extension(log: &ObsLog) -> Option<String> {
    let file = log.record_files.last()?;
    let ext = file.rsplit('.').next()?;
    if ext.len() > 5 || ext.contains(['/', '\\']) {
        return None;
    }
    Some(ext.to_ascii_lowercase())
}
