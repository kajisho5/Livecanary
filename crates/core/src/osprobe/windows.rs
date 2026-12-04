//! Windows facts. The parsers are plain functions so they can be tested on any system.

use crate::facts::{AudioEndpoint, Device, Fact};
#[cfg(windows)]
use crate::facts::{FactSheet, Status};
use serde_json::Value;
use std::collections::BTreeMap;

/// Power setting identifiers, as listed by `powercfg /aliases` and Microsoft's documentation
/// (https://learn.microsoft.com/troubleshoot/microsoftteams/teams-rooms-and-devices/usb-selective-suspend-status-unhealthy).
pub const SUB_USB: &str = "2a737441-1930-4402-8d77-b2bebba308a3";
pub const USB_SELECTIVE_SUSPEND: &str = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226";

/// What Windows returned for one power setting, before any judgement.
#[derive(Clone, Debug, PartialEq)]
pub struct PowerRead {
    /// The value while plugged in (`PowerReadACValueIndex`), or the error code.
    pub ac: Result<u32, u32>,
    /// The value on battery (`PowerReadDCValueIndex`), or the error code.
    pub dc: Result<u32, u32>,
    /// `PowerReadSettingAttributes`. Bit 1 (`POWER_ATTRIBUTE_HIDE`) means Power Options does
    /// not show the setting.
    pub attributes: u32,
    /// Whether `PowerEnumerate` lists the setting in the active power plan.
    pub listed: Result<bool, String>,
}

pub const POWER_ATTRIBUTE_HIDE: u32 = 1;

#[derive(Clone, Debug, PartialEq)]
pub enum PowerSetting {
    /// The setting exists and was read. `hidden`: Power Options does not show it.
    Present { ac: u32, dc: Option<u32>, hidden: bool },
    /// Windows does not list this setting in the power plan of this PC.
    NotListed,
    Unknown(String),
}

/// A setting is only called "not on this PC" when its value could not be read *and* the
/// plan's own list ended without it. Anything less certain stays unknown.
pub fn judge_power_setting(read: &PowerRead) -> PowerSetting {
    match (&read.ac, &read.listed) {
        (Ok(ac), _) => PowerSetting::Present { ac: *ac, dc: read.dc.ok(), hidden: read.attributes & POWER_ATTRIBUTE_HIDE != 0 },
        (Err(_), Ok(false)) => PowerSetting::NotListed,
        (Err(code), Ok(true)) => PowerSetting::Unknown(format!("Windows lists the setting but did not give its value (error {code})")),
        (Err(code), Err(why)) => PowerSetting::Unknown(format!("the value could not be read (error {code}), and neither could the list of settings: {why}")),
    }
}

/// Writes what was learned about USB selective suspend into the sheet.
pub fn usb_suspend_facts(sheet: &mut crate::facts::FactSheet, setting: &PowerSetting) {
    let keys = ["power.usb_selective_suspend_present", "power.usb_selective_suspend_ac", "power.usb_selective_suspend_dc", "power.usb_selective_suspend_hidden"];
    match setting {
        PowerSetting::Present { ac, dc, hidden } => {
            let how = "PowerReadACValueIndex and PowerReadDCValueIndex (read-only)";
            sheet.confirm(keys[0], true, how);
            sheet.confirm(keys[1], *ac, how);
            match dc {
                Some(dc) => sheet.confirm(keys[2], *dc, how),
                None => sheet.unknown(keys[2], "Windows did not give the on-battery value"),
            }
            sheet.confirm(keys[3], *hidden, "PowerReadSettingAttributes (read-only): is the setting hidden from Power Options?");
        }
        PowerSetting::NotListed => {
            // Not "off" and not "unknown": this PC has no such setting.
            sheet.confirm(keys[0], false, "PowerEnumerate (read-only) does not list this setting in the active power plan");
        }
        PowerSetting::Unknown(why) => {
            for key in keys {
                sheet.unknown(key, why);
            }
        }
    }
}

/// What Windows returned for one property of an audio endpoint.
#[derive(Clone, Debug, PartialEq)]
pub enum RawProperty {
    /// The property store has no value for it (`VT_EMPTY`).
    Empty,
    /// A `VT_UI4` number.
    Number(u32),
    /// Some other type; the number is the type code.
    Other(u16),
}

#[derive(Clone, Debug, PartialEq)]
pub struct RawEndpoint {
    pub name: String,
    /// "playback" or "recording".
    pub flow: &'static str,
    /// `PKEY_AudioEndpoint_Disable_SysFx`.
    pub disable_sysfx: Result<RawProperty, String>,
}

/// Values of `PKEY_AudioEndpoint_Disable_SysFx`, as Microsoft documents them.
pub const ENDPOINT_SYSFX_ENABLED: u32 = 0;
pub const ENDPOINT_SYSFX_DISABLED: u32 = 1;

/// Turns the raw property into "on", "off" or unknown. Microsoft documents two values and
/// nothing else, so anything else, including "no value stored", is unknown and never "off".
pub fn audio_endpoint(raw: &RawEndpoint) -> AudioEndpoint {
    let how = "PKEY_AudioEndpoint_Disable_SysFx in the endpoint's property store (read-only)";
    let enhancements = match &raw.disable_sysfx {
        Ok(RawProperty::Number(ENDPOINT_SYSFX_ENABLED)) => Fact::confirmed("on", how),
        Ok(RawProperty::Number(ENDPOINT_SYSFX_DISABLED)) => Fact::confirmed("off", how),
        Ok(RawProperty::Number(other)) => Fact::not_known(&format!("Windows gave a value Microsoft does not document ({other})")),
        Ok(RawProperty::Empty) => Fact::not_known(
            "Windows has no stored value for this device (PKEY_AudioEndpoint_Disable_SysFx is empty). Microsoft does not document what that means, so it is not read as on or off",
        ),
        Ok(RawProperty::Other(vt)) => Fact::not_known(&format!("Windows gave a value of an unexpected type ({vt})")),
        Err(why) => Fact::not_known(why),
    };
    AudioEndpoint { name: raw.name.clone(), flow: raw.flow.to_string(), enhancements, used_by_obs: false }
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
        probe_audio(sheet);
    }
    probe_devices(sheet, full);
}

#[cfg(windows)]
fn probe_power(sheet: &mut FactSheet) {
    // Power plan: is USB selective suspend on? Read through the power API, so it does not
    // matter whether Power Options shows the setting.
    let setting = match super::winapi::read_power_setting(SUB_USB, USB_SELECTIVE_SUSPEND) {
        Ok(read) => judge_power_setting(&read),
        Err(why) => PowerSetting::Unknown(why),
    };
    usb_suspend_facts(sheet, &setting);
}

#[cfg(windows)]
fn probe_audio(sheet: &mut FactSheet) {
    match super::winapi::read_audio_endpoints() {
        Ok(raw) => {
            sheet.audio = raw.iter().map(audio_endpoint).collect();
            sheet.audio_status = Some(Fact::confirmed(true, "IMMDeviceEnumerator::EnumAudioEndpoints, active endpoints (read-only)"));
        }
        Err(why) => {
            sheet.audio = Vec::new();
            sheet.audio_status = Some(Fact::not_known(&why));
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
