//! Compares each new look at the system with the previous one and writes down what changed.

use crate::facts::FactSheet;
use crate::obslog::{LogEventKind, ObsLog};
use crate::rules::Level;
use crate::text::Text;
use crate::timeline::{clue_for, Event, EventKind};
use chrono::{DateTime, Duration, Local};
use serde::{Deserialize, Serialize};

/// Device classes whose loss matters during a show.
fn is_show_device(class: &str) -> bool {
    matches!(class.to_ascii_lowercase().as_str(), "camera" | "image" | "media" | "audioendpoint" | "audio" | "usb")
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Monitor {
    seen_once: bool,
    obs_running: bool,
    streaming: bool,
    devices: Vec<String>,
    devices_known: bool,
    log_file: Option<String>,
    log_events_seen: usize,
}

/// The names in `was` that `now` has fewer of, once for each one missing.
fn missing(was: &[String], now: &[String]) -> Vec<String> {
    let mut left: Vec<&String> = now.iter().collect();
    let mut gone = Vec::new();
    for name in was {
        match left.iter().position(|n| *n == name) {
            Some(i) => {
                left.remove(i);
            }
            None => gone.push(name.clone()),
        }
    }
    gone
}

impl Monitor {
    /// Returns the events that happened since the last call. The first call only records the
    /// starting point: what was already true before Livecanary started is not an event.
    pub fn observe(&mut self, sheet: &FactSheet, log: Option<&ObsLog>, now: DateTime<Local>, history: &[Event]) -> Vec<Event> {
        let at = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
        // A look that could not read these is not a change: OBS did not stop because the
        // process list could not be read once.
        let obs_running = sheet.get_bool("obs.running").unwrap_or(self.obs_running);
        let streaming = sheet.get_bool("obs.streaming").unwrap_or(self.streaming);
        let devices_known = sheet.devices_status.as_ref().is_some_and(|f| f.status == crate::facts::Status::Confirmed);
        let devices: Vec<String> =
            sheet.devices.iter().filter(|d| is_show_device(&d.class)).map(|d| d.name.clone()).collect();
        let log_file = sheet.get_str("obs.log_file").map(str::to_string);
        let log_events = log.map(|l| l.events.as_slice()).unwrap_or(&[]);

        let mut events: Vec<Event> = Vec::new();
        let push = |events: &mut Vec<Event>, kind: EventKind, level: Level, text: Text, device: Option<String>| {
            let mut earlier: Vec<Event> = history.to_vec();
            earlier.extend(events.iter().cloned());
            let clue = clue_for(&kind, now, &earlier);
            events.push(Event { at: at.clone(), kind, level, text, device, clue });
        };

        if self.seen_once {
            // Devices first, so a failure that follows can see them as "shortly before".
            if self.devices_known && devices_known {
                // Counted by name, so one of two identical devices dropping out is still seen.
                for name in missing(&self.devices, &devices) {
                    let level = if self.streaming || streaming { Level::Critical } else { Level::Warn };
                    push(&mut events, EventKind::DeviceRemoved, level,
                        Text::new(format!("{name} dropped out"), format!("{name} が切れました")), Some(name.clone()));
                }
                for name in missing(&devices, &self.devices) {
                    push(&mut events, EventKind::DeviceReturned, Level::Info,
                        Text::new(format!("{name} connected"), format!("{name} がつながりました")), Some(name.clone()));
                }
            }

            let new_log_events = if log.is_none() || log_file.is_none() {
                &[]
            } else if log_file == self.log_file { log_events.get(self.log_events_seen..).unwrap_or(&[]) } else { log_events };
            // The same trouble from the log again within 10 minutes is one event: a storm of
            // lines must not push 30 days of the timeline out.
            let recent = |events: &Vec<Event>, kind: &EventKind, device: Option<&str>| {
                history.iter().chain(events.iter()).any(|old| {
                    old.kind == *kind
                        && old.device.as_deref() == device
                        && DateTime::parse_from_rfc3339(&old.at).is_ok_and(|t| (now - t.with_timezone(&Local)).abs() < Duration::minutes(10))
                })
            };
            for e in new_log_events {
                let (kind, device) = match e.kind {
                    LogEventKind::DeviceNotFound | LogEventKind::DeviceInvalidated => (EventKind::ObsLostDevice, Some(e.detail.as_str())),
                    LogEventKind::AudioLagRestart => (EventKind::AudioLag, None),
                    _ => continue,
                };
                if recent(&events, &kind, device) {
                    continue;
                }
                match e.kind {
                    LogEventKind::DeviceNotFound | LogEventKind::DeviceInvalidated => push(&mut events, EventKind::ObsLostDevice,
                        if streaming { Level::Critical } else { Level::Warn },
                        Text::new(format!("OBS lost {}", e.detail), format!("OBSが {} を見失いました", e.detail)), Some(e.detail.clone())),
                    LogEventKind::AudioLagRestart => push(&mut events, EventKind::AudioLag, Level::Warn,
                        Text::new("Audio fell behind and OBS restarted the audio source", "音声が遅れ、OBSが音声ソースを再起動しました"), None),
                    _ => {}
                }
            }

            if obs_running && !self.obs_running {
                push(&mut events, EventKind::ObsStarted, Level::Info, Text::new("OBS started", "OBSが起動しました"), None);
            }
            if streaming && !self.streaming {
                push(&mut events, EventKind::StreamStarted, Level::Info, Text::new("Stream started", "配信が始まりました"), None);
            }
            if !obs_running && self.obs_running {
                if self.streaming {
                    push(&mut events, EventKind::ObsStoppedWhileLive, Level::Critical,
                        Text::new("OBS stopped while the stream was live", "配信中にOBSが止まりました"), None);
                } else {
                    push(&mut events, EventKind::ObsStopped, Level::Info, Text::new("OBS closed", "OBSが終了しました"), None);
                }
            } else if !streaming && self.streaming {
                push(&mut events, EventKind::StreamEnded, Level::Info, Text::new("Stream ended", "配信が終わりました"), None);
            }
        }

        self.seen_once = true;
        self.obs_running = obs_running;
        self.streaming = streaming;
        if devices_known {
            self.devices = devices;
        }
        self.devices_known = devices_known;
        // A look that could not read the log keeps the place: otherwise the next look that reads
        // it would take every line of the log as new.
        if log.is_some() && log_file.is_some() {
            self.log_events_seen = log_events.len();
            self.log_file = log_file;
        }
        events
    }
}
