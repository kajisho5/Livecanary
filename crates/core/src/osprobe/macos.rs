//! macOS facts. The parsers are plain functions so they can be tested on any system.

use crate::facts::Device;
#[cfg(target_os = "macos")]
use crate::facts::{Fact, FactSheet, Status};
use serde_json::Value;
use std::collections::BTreeMap;

/// Parses `pmset -g` output into setting name -> value.
pub fn parse_pmset(text: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let (Some(key), Some(value)) = (words.next(), words.next()) else { continue };
        if key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && value.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            map.insert(key.to_string(), value.to_string());
        }
    }
    map
}

fn walk(value: &Value, class: &str, out: &mut Vec<Device>) {
    match value {
        Value::Array(items) => items.iter().for_each(|v| walk(v, class, out)),
        Value::Object(map) => {
            if let Some(name) = map.get("_name").and_then(Value::as_str) {
                let text = |keys: &[&str]| {
                    keys.iter().find_map(|k| map.get(*k).and_then(Value::as_str)).unwrap_or("").to_string()
                };
                let location = text(&["location_id", "USBKeyLocationID"]);
                let serial = text(&["serial_num", "USBDeviceKeySerialNumber", "spcamera_unique-id", "coreaudio_device_id"]);
                // Entries that group devices rather than being one.
                let is_bus = name.contains("Bus")
                    || name.contains("Host Controller")
                    || name.contains("Root Hub")
                    || name == "coreaudio_device";
                if !is_bus {
                    out.push(Device {
                        id: format!("{class}:{name}:{location}{serial}"),
                        name: name.to_string(),
                        class: class.to_string(),
                        driver_version: Some(text(&["bcd_device", "USBDeviceKeyProductVersion"])).filter(|s| !s.is_empty()),
                        status: None,
                        used_by_obs: false,
                    });
                }
            }
            for (key, child) in map {
                if key == "_items" {
                    walk(child, class, out);
                }
            }
        }
        _ => {}
    }
}

/// Parses `system_profiler -json` output for the USB, camera and audio sections.
pub fn parse_system_profiler(json: &str) -> Result<Vec<Device>, String> {
    let value: Value = serde_json::from_str(json).map_err(|e| format!("system_profiler output was not valid JSON: {e}"))?;
    let Value::Object(sections) = value else { return Err("system_profiler output was not an object".to_string()) };
    let mut devices = Vec::new();
    for (section, items) in &sections {
        let class = match section.as_str() {
            "SPUSBDataType" | "SPUSBHostDataType" => "USB",
            "SPCameraDataType" => "Camera",
            "SPAudioDataType" => "Audio",
            _ => continue,
        };
        walk(items, class, &mut devices);
    }
    Ok(devices)
}

#[cfg(target_os = "macos")]
pub fn probe(sheet: &mut FactSheet, full: bool) {
    if full {
        probe_power(sheet);
    }
    probe_devices(sheet);
}

#[cfg(target_os = "macos")]
fn probe_power(sheet: &mut FactSheet) {
    match super::run("pmset", &["-g"]) {
        Ok(text) => {
            let settings = parse_pmset(&text);
            for key in ["sleep", "displaysleep", "disksleep", "powernap"] {
                match settings.get(key).and_then(|v| v.parse::<u32>().ok()) {
                    Some(v) => sheet.confirm(&format!("power.{key}"), v, "pmset -g (read-only)"),
                    None => sheet.unknown(&format!("power.{key}"), "pmset -g did not list this setting"),
                }
            }
        }
        Err(why) => sheet.unknown("power.sleep", &why),
    }
}

#[cfg(target_os = "macos")]
fn probe_devices(sheet: &mut FactSheet) {
    let mut devices = Vec::new();
    let mut read = Vec::new();
    let mut failed = Vec::new();
    for section in ["SPUSBDataType", "SPUSBHostDataType", "SPCameraDataType", "SPAudioDataType"] {
        match super::run("system_profiler", &[section, "-json"]).and_then(|t| parse_system_profiler(&t)) {
            Ok(found) => {
                read.push(section);
                devices.extend(found);
            }
            Err(why) => failed.push(format!("{section}: {why}")),
        }
    }
    devices.sort_by(|a, b| a.id.cmp(&b.id));
    devices.dedup_by(|a, b| a.id == b.id);
    sheet.devices = devices;
    // A list with a part missing is not the list: the cameras of a section that could not be read
    // would look as if they had dropped out.
    sheet.devices_status = Some(if !failed.is_empty() {
        Fact { value: Value::Null, status: Status::Unknown, how: format!("not every part of the list could be read: {}", failed.join("; ")) }
    } else {
        Fact { value: Value::Bool(true), status: Status::Confirmed, how: format!("system_profiler {} (read-only)", read.join(", ")) }
    });
}
