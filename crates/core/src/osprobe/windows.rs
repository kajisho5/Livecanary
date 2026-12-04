//! Windows facts. The parsers are plain functions so they can be tested on any system.

use crate::facts::{AudioEndpoint, Device, Fact, FactSheet};
#[cfg(windows)]
use crate::facts::Status;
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
    /// "Allow applications to take exclusive control of this device": property 3 of
    /// [`EXCLUSIVE_FMTID`]. Not documented by Microsoft (see there).
    pub exclusive_allow: Result<RawProperty, String>,
    /// "Give exclusive mode applications priority": property 4 of [`EXCLUSIVE_FMTID`].
    pub exclusive_priority: Result<RawProperty, String>,
}

/// Where Windows stores an endpoint's two exclusive mode check boxes, as property 3 ("Allow")
/// and property 4 ("Priority") of this format identifier. **Microsoft does not document this.**
/// It was found by changing each check box in the Sound control panel and comparing what
/// Windows stored before and after (`.github/verify/audio-settings.ps1` on the branch
/// `verify/audio-settings`, 2026-12-04, Windows Server 2022 and 2025): 1 when checked, 0 when
/// cleared, and no value at all on a device whose setting was never changed.
pub const EXCLUSIVE_FMTID: &str = "b3f8fa53-0004-438e-9003-51a46e139bfc";
pub const EXCLUSIVE_ALLOW_PID: u32 = 3;
pub const EXCLUSIVE_PRIORITY_PID: u32 = 4;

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
    AudioEndpoint {
        name: raw.name.clone(),
        flow: raw.flow.to_string(),
        enhancements,
        exclusive: exclusive_mode(&raw.exclusive_allow, &raw.exclusive_priority),
        used_by_obs: false,
    }
}

/// One exclusive mode check box: checked, cleared, or never changed (no value stored).
enum CheckBox {
    Checked,
    Cleared,
    NeverChanged,
}

fn check_box(raw: &Result<RawProperty, String>, which: &str) -> Result<CheckBox, String> {
    match raw {
        Ok(RawProperty::Number(1)) => Ok(CheckBox::Checked),
        Ok(RawProperty::Number(0)) => Ok(CheckBox::Cleared),
        Ok(RawProperty::Empty) => Ok(CheckBox::NeverChanged),
        Ok(RawProperty::Number(other)) => Err(format!("Windows stored a value for \"{which}\" that was not seen when the setting was changed ({other})")),
        Ok(RawProperty::Other(vt)) => Err(format!("Windows stored \"{which}\" as an unexpected type ({vt})")),
        Err(why) => Err(why.clone()),
    }
}

/// Turns the two stored check boxes into "off", "allowed" (exclusive use allowed, without
/// priority over the apps already using the device) or "priority" (allowed, and an exclusive
/// request takes the device even while other apps use it).
///
/// Where to read them is not documented by Microsoft ([`EXCLUSIVE_FMTID`]). A device whose
/// setting was never changed has no stored value; it is taken to have Windows' default, which
/// Microsoft documents as allowed, with priority
/// (https://learn.microsoft.com/windows/win32/coreaudio/exclusive-mode-streams). On the test
/// machines, the Sound control panel showed both boxes checked for such a device.
pub fn exclusive_mode(allow: &Result<RawProperty, String>, priority: &Result<RawProperty, String>) -> Fact {
    const WHERE: &str = "the endpoint's stored exclusive mode settings (properties 3 and 4 of {b3f8fa53-0004-438e-9003-51a46e139bfc}, read-only). Microsoft does not document where these are stored";
    const DEFAULT: &str = "no value is stored because the setting was never changed, so Windows' default is assumed";
    let allow = match check_box(allow, "Allow applications to take exclusive control of this device") {
        Ok(state) => state,
        Err(why) => return Fact::not_known(&why),
    };
    match allow {
        CheckBox::Cleared => return Fact::confirmed("off", &format!("\"Allow\" is cleared: {WHERE}")),
        CheckBox::Checked | CheckBox::NeverChanged => {}
    }
    let allow_note = if matches!(allow, CheckBox::NeverChanged) { format!(" (\"Allow\": {DEFAULT})") } else { String::new() };
    match check_box(priority, "Give exclusive mode applications priority") {
        Ok(CheckBox::Checked) => Fact::confirmed("priority", &format!("\"Allow\" and \"Priority\" are checked{allow_note}: {WHERE}")),
        Ok(CheckBox::NeverChanged) => {
            Fact::confirmed("priority", &format!("\"Allow\" and \"Priority\" are on{allow_note} (\"Priority\": {DEFAULT}): {WHERE}"))
        }
        Ok(CheckBox::Cleared) => Fact::confirmed("allowed", &format!("\"Allow\" is on{allow_note} and \"Priority\" is cleared: {WHERE}")),
        Err(why) => Fact::not_known(&why),
    }
}

/// The choice on the Communications tab of the Sound control panel: what Windows does to other
/// sounds when it detects communications activity.
///
/// Stored as `UserDuckingPreference` under `HKEY_CURRENT_USER\Software\Microsoft\Multimedia\Audio`.
/// **Microsoft does not document this.** Each choice was made in the Sound control panel and the
/// stored value compared (same check as [`EXCLUSIVE_FMTID`]): 0 mute all other sounds, 1 reduce
/// by 80%, 2 reduce by 50%, 3 do nothing, and no value for a user who never changed it. With no
/// value, Windows' default is assumed: reduce by 80%, which Microsoft documents
/// (https://learn.microsoft.com/windows/win32/coreaudio/stream-attenuation).
pub const DUCKING_KEY: &str = r"Software\Microsoft\Multimedia\Audio";
pub const DUCKING_VALUE: &str = "UserDuckingPreference";

/// `Ok(None)`: no value is stored.
pub fn ducking(raw: &Result<Option<u32>, String>) -> Fact {
    const WHERE: &str = "UserDuckingPreference in HKEY_CURRENT_USER\\Software\\Microsoft\\Multimedia\\Audio (read-only). Microsoft does not document where this is stored";
    match raw {
        Ok(Some(0)) => Fact::confirmed("mute", &format!("\"Mute all other sounds\": {WHERE}")),
        Ok(Some(1)) => Fact::confirmed("80%", &format!("\"Reduce the volume of other sounds by 80%\": {WHERE}")),
        Ok(Some(2)) => Fact::confirmed("50%", &format!("\"Reduce the volume of other sounds by 50%\": {WHERE}")),
        Ok(Some(3)) => Fact::confirmed("off", &format!("\"Do nothing\": {WHERE}")),
        Ok(None) => Fact::confirmed(
            "80%",
            &format!("no value is stored because the setting was never changed, so Windows' default (reduce the volume of other sounds by 80%) is assumed: {WHERE}"),
        ),
        Ok(Some(other)) => Fact::not_known(&format!("Windows stored a value that was not seen when the setting was changed ({other})")),
        Err(why) => Fact::not_known(why),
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
    // A PC always has a display and a network adapter: no output means the list was not read.
    if json.is_empty() {
        return Err("PowerShell listed no devices at all".to_string());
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

/// The route Windows prefers to the internet, whether a restart for updates is waiting, and the
/// unclean restarts of the last 7 days, read in one PowerShell run. Each part reports its own error,
/// so one that fails is "not known" and never "no".
///
/// - Routes: Get-NetRoute's default routes. Windows prefers the lowest sum of the route metric and
///   the interface metric (https://learn.microsoft.com/windows-server/networking/technologies/network-subsystem/net-sub-interface-metric).
///   The adapter's NdisPhysicalMedium says what it is: 9 is Native 802.11, 1 is Wireless LAN
///   (https://learn.microsoft.com/windows/win32/fwp/wmi/netadaptercimprov/msft-netadapter).
/// - Restart: RebootRequired of Microsoft.Update.SystemInfo
///   (https://learn.microsoft.com/windows/win32/api/wuapi/nn-wuapi-isysteminformation).
/// - Unclean restarts: event 41 of Microsoft-Windows-Kernel-Power in the System log
///   (https://learn.microsoft.com/troubleshoot/windows-client/performance/event-id-41-restart).
pub const PC_STATE_SCRIPT: &str = "$o = [ordered]@{}; \
try { $o.routes = @(Get-NetRoute | Where-Object { $_.DestinationPrefix -eq '0.0.0.0/0' -or $_.DestinationPrefix -eq '::/0' } | ForEach-Object { $a = Get-NetAdapter -InterfaceIndex $_.ifIndex -ErrorAction SilentlyContinue; [pscustomobject]@{ metric = [int64]$_.RouteMetric + [int64]$_.InterfaceMetric; adapter = $a.Name; medium = $a.NdisPhysicalMedium; up = ($a.Status -eq 'Up') } }) } catch { $o.routes_error = $_.Exception.Message }; \
try { $o.reboot = [bool](New-Object -ComObject Microsoft.Update.SystemInfo).RebootRequired } catch { $o.reboot_error = $_.Exception.Message }; \
try { $o.unclean = @(Get-WinEvent -FilterHashtable @{ LogName = 'System'; ProviderName = 'Microsoft-Windows-Kernel-Power'; Id = 41; StartTime = (Get-Date).AddDays(-7) } | ForEach-Object { $_.TimeCreated.ToString('yyyy-MM-dd HH:mm', [cultureinfo]::InvariantCulture) }) } catch { if ($_.FullyQualifiedErrorId -like 'NoMatchingEventsFound*') { $o.unclean = @() } else { $o.unclean_error = $_.Exception.Message } }; \
$o | ConvertTo-Json -Compress -Depth 4";

/// Reads the answer of [`PC_STATE_SCRIPT`] into facts.
pub fn pc_state_facts(sheet: &mut FactSheet, json: Result<String, String>) {
    let keys = [WIFI, RESTART_PENDING, UNCLEAN];
    let value = match json.and_then(|t| serde_json::from_str::<Value>(t.trim().trim_start_matches('\u{feff}')).map_err(|e| format!("the answer was not valid JSON: {e}"))) {
        Ok(v) => v,
        Err(why) => {
            for key in keys {
                sheet.facts.insert(key.to_string(), Fact::not_known(&why));
            }
            return;
        }
    };
    let error = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);

    // The preferred default route, and whether it goes through Wi-Fi.
    let how = "Get-NetRoute default routes (lowest route plus interface metric) and Get-NetAdapter NdisPhysicalMedium (read-only)";
    let wifi = match (error("routes_error"), value.get("routes").map(|v| as_list(v.clone()))) {
        (Some(why), _) => Err(why),
        (None, None) => Err("the answer had no routes".to_string()),
        (None, Some(routes)) => {
            let up: Vec<&Value> = routes.iter().filter(|r| r.get("up").and_then(Value::as_bool) == Some(true)).collect();
            let best = up.iter().filter_map(|r| r.get("metric").and_then(Value::as_i64)).min();
            match best {
                None => Err("no default route goes through an adapter that is up".to_string()),
                Some(best) => {
                    let chosen: Vec<&&Value> = up.iter().filter(|r| r.get("metric").and_then(Value::as_i64) == Some(best)).collect();
                    let kinds: Vec<Option<bool>> = chosen.iter().map(|r| r.get("medium").and_then(Value::as_u64).and_then(is_wifi_medium)).collect();
                    if kinds.iter().any(Option::is_none) {
                        Err("the kind of the adapter on the preferred route could not be read".to_string())
                    } else if kinds.iter().all(|k| *k == Some(true)) {
                        Ok((true, chosen.iter().filter_map(|r| r.get("adapter").and_then(Value::as_str)).map(str::to_string).collect::<Vec<_>>()))
                    } else if kinds.iter().all(|k| *k == Some(false)) {
                        Ok((false, vec![]))
                    } else {
                        Err("a Wi-Fi route and another route have the same metric".to_string())
                    }
                }
            }
        }
    };
    match wifi {
        Ok((is_wifi, adapters)) => {
            sheet.confirm(WIFI, is_wifi, how);
            if is_wifi {
                sheet.confirm(WIFI_ADAPTER, Value::from(adapters), how);
            }
        }
        Err(why) => sheet.unknown(WIFI, &why),
    }

    match (error("reboot_error"), value.get("reboot").and_then(Value::as_bool)) {
        (None, Some(b)) => sheet.confirm(RESTART_PENDING, b, "RebootRequired of Microsoft.Update.SystemInfo (read-only)"),
        (Some(why), _) => sheet.unknown(RESTART_PENDING, &why),
        (None, None) => sheet.unknown(RESTART_PENDING, "the answer had no restart value"),
    }

    let how = "event 41 of Microsoft-Windows-Kernel-Power in the System log, last 7 days (read-only)";
    match (error("unclean_error"), value.get("unclean").map(|v| as_list(v.clone()))) {
        (None, Some(times)) => {
            let times: Vec<String> = times.iter().filter_map(Value::as_str).map(str::to_string).collect();
            sheet.confirm(UNCLEAN, !times.is_empty(), how);
            if !times.is_empty() {
                sheet.confirm(UNCLEAN_TIMES, Value::from(times), how);
            }
        }
        (Some(why), _) => sheet.unknown(UNCLEAN, &why),
        (None, None) => sheet.unknown(UNCLEAN, "the answer had no event list"),
    }
}

/// Whether an adapter's NdisPhysicalMedium is Wi-Fi: Native 802.11 (9) and Wireless LAN (1) are;
/// Unspecified (0) and Other (19) do not say, so they are not known.
fn is_wifi_medium(medium: u64) -> Option<bool> {
    match medium {
        1 | 9 => Some(true),
        0 | 19 => None,
        _ => Some(false),
    }
}

pub const WIFI: &str = "network.default_route_wifi";
pub const WIFI_ADAPTER: &str = "network.default_route_adapter";
pub const RESTART_PENDING: &str = "os.update_restart_pending";
pub const UNCLEAN: &str = "os.unclean_restarts_7d";
pub const UNCLEAN_TIMES: &str = "os.unclean_restart_times";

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
        pc_state_facts(sheet, powershell(PC_STATE_SCRIPT));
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
    let raw = super::winapi::read_user_dword(DUCKING_KEY, DUCKING_VALUE);
    let fact = ducking(&raw);
    sheet.facts.insert(crate::audio::DUCKING.to_string(), fact);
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
