//! Windows facts. The parsers are plain functions so they can be tested on any system.

use crate::facts::Device;
#[cfg(windows)]
use crate::facts::{Fact, FactSheet, Status};
use serde_json::Value;
use std::collections::BTreeMap;

/// Power setting identifiers, as listed by `powercfg /aliases` and Microsoft's documentation.
pub const SUB_USB: &str = "2a737441-1930-4402-8d77-b2bebba308a3";
pub const USB_SELECTIVE_SUSPEND: &str = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226";

/// Finds the active scheme's identifier in `powercfg /getactivescheme` output.
pub fn parse_active_scheme(text: &str) -> Option<String> {
    text.split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_ascii_hexdigit() && c != '-'))
        .find(|w| w.len() == 36 && w.matches('-').count() == 4)
        .map(str::to_string)
}

/// Reads the plugged-in and on-battery values from `powercfg /query` output for one setting.
/// The labels are translated on non-English Windows, so this goes by position: the two `0x`
/// values at the end are plugged-in, then on-battery.
pub fn parse_power_indexes(text: &str) -> Option<(u32, u32)> {
    let values: Vec<u32> = text
        .lines()
        .filter_map(|l| l.rsplit_once("0x").map(|(_, hex)| hex.trim()))
        .filter_map(|hex| u32::from_str_radix(hex, 16).ok())
        .collect();
    match values.len() {
        n if n >= 2 => Some((values[n - 2], values[n - 1])),
        _ => None,
    }
}

fn as_list(value: Value) -> Vec<Value> {
    match value {
        Value::Array(items) => items,
        Value::Null => Vec::new(),
        other => vec![other],
    }
}

/// Device classes that matter for a streaming PC.
const CLASSES: &[&str] = &["Camera", "Image", "MEDIA", "AudioEndpoint", "Display", "Monitor", "Net"];

/// Parses `Get-PnpDevice ... | ConvertTo-Json` output.
pub fn parse_pnp_devices(json: &str) -> Result<Vec<Device>, String> {
    let json = json.trim().trim_start_matches('\u{feff}');
    if json.is_empty() {
        return Ok(Vec::new());
    }
    let value: Value = serde_json::from_str(json).map_err(|e| format!("device list was not valid JSON: {e}"))?;
    let mut devices = Vec::new();
    for item in as_list(value) {
        let text = |key: &str| item.get(key).and_then(Value::as_str).unwrap_or("").to_string();
        let class = text("Class");
        if !CLASSES.iter().any(|c| c.eq_ignore_ascii_case(&class)) {
            continue;
        }
        let name = text("FriendlyName");
        if name.is_empty() {
            continue;
        }
        devices.push(Device {
            id: text("InstanceId"),
            name,
            class,
            driver_version: None,
            status: Some(text("Status")).filter(|s| !s.is_empty()),
            used_by_obs: false,
        });
    }
    Ok(devices)
}

/// Parses `Get-CimInstance Win32_PnPSignedDriver ... | ConvertTo-Json` into device id -> version.
pub fn parse_driver_versions(json: &str) -> Result<BTreeMap<String, String>, String> {
    let json = json.trim().trim_start_matches('\u{feff}');
    if json.is_empty() {
        return Ok(BTreeMap::new());
    }
    let value: Value = serde_json::from_str(json).map_err(|e| format!("driver list was not valid JSON: {e}"))?;
    let mut map = BTreeMap::new();
    for item in as_list(value) {
        let id = item.get("DeviceID").and_then(Value::as_str).unwrap_or("");
        let version = item.get("DriverVersion").and_then(Value::as_str).unwrap_or("");
        if !id.is_empty() && !version.is_empty() {
            map.insert(id.to_ascii_uppercase(), version.to_string());
        }
    }
    Ok(map)
}

pub fn attach_driver_versions(devices: &mut [Device], versions: &BTreeMap<String, String>) {
    for device in devices {
        if let Some(v) = versions.get(&device.id.to_ascii_uppercase()) {
            device.driver_version = Some(v.clone());
        }
    }
}

#[cfg(windows)]
const PS_PREFIX: &str = "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $ErrorActionPreference = 'Stop'; ";

#[cfg(windows)]
fn powershell(script: &str) -> Result<String, String> {
    super::run("powershell.exe", &["-NoProfile", "-NonInteractive", "-Command", &format!("{PS_PREFIX}{script}")])
}

#[cfg(windows)]
pub fn probe(sheet: &mut FactSheet, full: bool) {
    if full {
        probe_power(sheet);
    }
    probe_devices(sheet, full);
}

#[cfg(windows)]
fn probe_power(sheet: &mut FactSheet) {
    // Power plan: is USB selective suspend on?
    let how = "powercfg /query (read-only)";
    let indexes = super::run("powercfg.exe", &["/getactivescheme"])
        .and_then(|t| parse_active_scheme(&t).ok_or_else(|| "no active power scheme id in powercfg output".to_string()))
        .and_then(|scheme| super::run("powercfg.exe", &["/query", &scheme, SUB_USB, USB_SELECTIVE_SUSPEND]))
        .and_then(|t| parse_power_indexes(&t).ok_or_else(|| "could not find the setting values in powercfg output".to_string()));
    match indexes {
        Ok((ac, dc)) => {
            sheet.confirm("power.usb_selective_suspend_ac", ac, how);
            sheet.confirm("power.usb_selective_suspend_dc", dc, how);
        }
        Err(why) => {
            sheet.unknown("power.usb_selective_suspend_ac", &why);
            sheet.unknown("power.usb_selective_suspend_dc", &why);
        }
    }
}

#[cfg(windows)]
fn probe_devices(sheet: &mut FactSheet, with_drivers: bool) {
    let listed = powershell(
        "Get-PnpDevice -PresentOnly | Select-Object FriendlyName,Class,InstanceId,Status | ConvertTo-Json -Compress",
    )
    .and_then(|t| parse_pnp_devices(&t));
    match listed {
        Ok(devices) if !with_drivers => {
            sheet.devices = devices;
            sheet.devices_status =
                Some(Fact { value: Value::Bool(true), status: Status::Confirmed, how: "Get-PnpDevice (read-only)".to_string() });
        }
        Ok(mut devices) => {
            let drivers = powershell(
                "Get-CimInstance Win32_PnPSignedDriver | Select-Object DeviceID,DriverVersion | ConvertTo-Json -Compress",
            )
            .and_then(|t| parse_driver_versions(&t));
            let how = match &drivers {
                Ok(versions) => {
                    attach_driver_versions(&mut devices, versions);
                    "Get-PnpDevice and Win32_PnPSignedDriver (read-only)".to_string()
                }
                Err(why) => format!("Get-PnpDevice (read-only); driver versions unknown: {why}"),
            };
            sheet.devices = devices;
            sheet.devices_status = Some(Fact { value: Value::Bool(true), status: Status::Confirmed, how });
        }
        Err(why) => {
            sheet.devices_status = Some(Fact { value: Value::Null, status: Status::Unknown, how: why });
        }
    }
}
