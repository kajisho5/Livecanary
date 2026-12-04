//! Compares a saved fact sheet (the baseline) with the current one: "what is different from
//! last night?". A change is not a fault by itself, so most changes are only information.

use crate::facts::{Device, FactSheet};
use crate::rules::Level;
use crate::text::Text;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Change {
    pub key: String,
    pub level: Level,
    pub title: Text,
    pub was: String,
    pub now: String,
}

/// Facts worth comparing, with the words to show. Facts that change all the time (is OBS
/// running, is it live) are left out on purpose.
const COMPARED: &[(&str, &str, &str)] = &[
    ("obs.version", "OBS version changed", "OBSのバージョンが変わりました"),
    ("obs.plugins", "OBS plugins changed", "OBSのプラグインが変わりました"),
    ("obs.recording_format", "Recording format changed", "録画の形式が変わりました"),
    ("obs.output_mode", "OBS output mode changed", "OBSの出力モードが変わりました"),
    ("obs.reconnect", "Automatic reconnect setting changed", "自動再接続の設定が変わりました"),
    ("os.version", "The operating system was updated", "OSが更新されました"),
    ("power.usb_selective_suspend_ac", "USB power saving setting changed", "USBの省電力の設定が変わりました"),
    ("os.communications_ducking", "Communications setting in Sound changed", "サウンドの「通信」の設定が変わりました"),
    ("power.sleep", "Sleep timer changed", "スリープまでの時間が変わりました"),
    ("power.displaysleep", "Display sleep timer changed", "画面が消えるまでの時間が変わりました"),
];

fn show(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => "—".to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(items)) => format!("{} items", items.len()),
        Some(other) => other.to_string(),
    }
}

fn list_diff(was: &Value, now: &Value) -> Option<(String, String)> {
    let (Value::Array(a), Value::Array(b)) = (was, now) else { return None };
    let names = |list: &[Value], other: &[Value]| {
        list.iter().filter(|v| !other.contains(v)).filter_map(Value::as_str).collect::<Vec<_>>().join(", ")
    };
    let removed = names(a, b);
    let added = names(b, a);
    Some((
        if removed.is_empty() { "—".to_string() } else { removed },
        if added.is_empty() { "—".to_string() } else { added },
    ))
}

fn same_device(a: &Device, b: &Device) -> bool {
    a.name == b.name && a.class == b.class
}

fn listed(sheet: &FactSheet) -> bool {
    sheet.devices_status.as_ref().is_some_and(|f| f.status == crate::facts::Status::Confirmed)
}

/// Pairs each baseline device with at most one current device: first the same device at the same
/// place (id), then the same name and class. Two identical devices (two "Orbit Cam S") are then
/// two pairs, and one of them missing is a device missing, not a device that moved.
fn pair_devices<'a>(was: &'a [Device], now: &'a [Device]) -> (Vec<(&'a Device, &'a Device)>, Vec<&'a Device>, Vec<&'a Device>) {
    let mut taken = vec![false; now.len()];
    let mut matched: Vec<Option<usize>> = vec![None; was.len()];
    for (i, old) in was.iter().enumerate() {
        if old.id.is_empty() {
            continue;
        }
        if let Some(j) = (0..now.len()).find(|&j| !taken[j] && now[j].id == old.id && same_device(&now[j], old)) {
            taken[j] = true;
            matched[i] = Some(j);
        }
    }
    for (i, old) in was.iter().enumerate() {
        if matched[i].is_some() {
            continue;
        }
        if let Some(j) = (0..now.len()).find(|&j| !taken[j] && same_device(&now[j], old)) {
            taken[j] = true;
            matched[i] = Some(j);
        }
    }
    let pairs = was.iter().zip(&matched).filter_map(|(old, m)| m.map(|j| (old, &now[j]))).collect();
    let removed = was.iter().zip(&matched).filter(|(_, m)| m.is_none()).map(|(old, _)| old).collect();
    let added = now.iter().zip(&taken).filter(|(_, t)| !**t).map(|(new, _)| new).collect();
    (pairs, removed, added)
}

/// How many things the baseline has that the current look could not read, so they were not
/// compared: facts confirmed in the baseline but not now, and the device list if it was listed
/// in the baseline but could not be listed now.
pub fn not_compared(baseline: &FactSheet, current: &FactSheet) -> usize {
    let facts = COMPARED.iter().filter(|(key, _, _)| baseline.get(key).is_some() && current.get(key).is_none()).count();
    let devices = usize::from(listed(baseline) && !listed(current));
    facts + devices + audio_not_compared(baseline, current)
}

/// Audio settings confirmed in the baseline that cannot be compared now: all of them when the
/// audio devices could not be read now, otherwise each one that the same device does not give now.
/// A device that is gone is a device change, not a setting that was not read.
fn audio_not_compared(baseline: &FactSheet, current: &FactSheet) -> usize {
    let read = |sheet: &FactSheet| sheet.audio_status.as_ref().is_some_and(|f| f.status == crate::facts::Status::Confirmed);
    let settings = |e: &crate::facts::AudioEndpoint| [e.enhancements.get_str().is_some(), e.exclusive.get_str().is_some()];
    if !read(baseline) {
        return 0;
    }
    if !read(current) {
        return baseline.audio.iter().map(|e| settings(e).iter().filter(|&&b| b).count()).sum();
    }
    baseline
        .audio
        .iter()
        .filter_map(|old| current.audio.iter().find(|e| e.name == old.name && e.flow == old.flow).map(|new| (old, new)))
        .map(|(old, new)| settings(old).iter().zip(settings(new)).filter(|(was, now)| **was && !*now).count())
        .sum()
}

pub fn diff(baseline: &FactSheet, current: &FactSheet) -> Vec<Change> {
    let mut changes = Vec::new();

    for (key, en, ja) in COMPARED {
        // Only compare what was confirmed both times. An unknown is not a change.
        let (Some(was), Some(now)) = (baseline.get(key), current.get(key)) else { continue };
        if was == now {
            continue;
        }
        let (was_text, now_text) = list_diff(was, now).unwrap_or_else(|| (show(Some(was)), show(Some(now))));
        changes.push(Change { key: key.to_string(), level: Level::Info, title: Text::new(*en, *ja), was: was_text, now: now_text });
    }

    if listed(baseline) && listed(current) {
        let (pairs, removed, added) = pair_devices(&baseline.devices, &current.devices);
        for old in removed {
            changes.push(Change {
                key: format!("device.removed:{}", old.name),
                // A device OBS was using is gone: that needs a look before going live.
                level: if old.used_by_obs { Level::Warn } else { Level::Info },
                title: Text::new(format!("{} is no longer connected", old.name), format!("{} がつながっていません", old.name)),
                was: "connected".to_string(),
                now: "not found".to_string(),
            });
        }
        for (old, new) in pairs {
            if !old.id.is_empty() && !new.id.is_empty() && old.id != new.id {
                changes.push(Change {
                    key: format!("device.moved:{}", old.name),
                    level: Level::Info,
                    title: Text::new(
                        format!("{} is connected differently (another port or hub)", old.name),
                        format!("{} のつなぎ方が変わりました（別の差し込み口やハブ）", old.name),
                    ),
                    was: old.id.clone(),
                    now: new.id.clone(),
                });
            }
            if old.driver_version.is_some() && new.driver_version.is_some() && old.driver_version != new.driver_version {
                changes.push(Change {
                    key: format!("device.driver:{}", old.name),
                    level: Level::Info,
                    title: Text::new(format!("{} driver changed", old.name), format!("{} のドライバーが変わりました", old.name)),
                    was: old.driver_version.clone().unwrap_or_default(),
                    now: new.driver_version.clone().unwrap_or_default(),
                });
            }
        }
        for new in added {
            changes.push(Change {
                key: format!("device.added:{}", new.name),
                level: Level::Info,
                title: Text::new(format!("{} is new", new.name), format!("{} が新しくつながっています", new.name)),
                was: "not found".to_string(),
                now: "connected".to_string(),
            });
        }
    }

    // Audio settings, device by device. Only what was confirmed both times is compared.
    for old in &baseline.audio {
        let Some(new) = current.audio.iter().find(|e| e.name == old.name && e.flow == old.flow) else { continue };
        let (Some(was), Some(now)) = (old.enhancements.get_str(), new.enhancements.get_str()) else { continue };
        if was == now {
            continue;
        }
        changes.push(Change {
            key: format!("audio.enhancements:{}:{}", old.flow, old.name),
            // Turned on for a playback device OBS uses: that is what the rule looks for.
            level: if now == "on" && new.used_by_obs && new.flow == "playback" { Level::Warn } else { Level::Info },
            title: Text::new(
                format!("Audio enhancements setting changed for {}", old.name),
                format!("{} のオーディオ拡張機能の設定が変わりました", old.name),
            ),
            was: was.to_string(),
            now: now.to_string(),
        });
    }

    // Exclusive mode, device by device. Windows updates have been reported to turn settings
    // like this back on, so a change shows up here even when no rule fires.
    for old in &baseline.audio {
        let Some(new) = current.audio.iter().find(|e| e.name == old.name && e.flow == old.flow) else { continue };
        let (Some(was), Some(now)) = (old.exclusive.get_str(), new.exclusive.get_str()) else { continue };
        if was == now {
            continue;
        }
        changes.push(Change {
            key: format!("audio.exclusive:{}:{}", old.flow, old.name),
            // Allowed again on a device OBS uses: that is what the rules look for.
            level: if now != "off" && new.used_by_obs { Level::Warn } else { Level::Info },
            title: Text::new(
                format!("Exclusive mode setting changed for {}", old.name),
                format!("{} の排他モードの設定が変わりました", old.name),
            ),
            was: was.to_string(),
            now: now.to_string(),
        });
    }

    changes.sort_by(|a, b| b.level.cmp(&a.level).then(a.key.cmp(&b.key)));
    changes
}
