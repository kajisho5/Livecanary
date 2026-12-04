//! Reads through the Windows API. Every call here only reads: no `Set`, no `Write`, and an audio
//! endpoint is never activated (no stream is opened), only its stored properties are read.
//!
//! The calls and where Microsoft documents them:
//! - `PowerGetActiveScheme`, `PowerReadACValueIndex`, `PowerReadDCValueIndex`,
//!   `PowerReadSettingAttributes`, `PowerEnumerate`:
//!   https://learn.microsoft.com/windows/win32/api/powrprof/
//! - `IMMDeviceEnumerator::EnumAudioEndpoints`, `IMMDevice::OpenPropertyStore` with `STGM_READ`:
//!   https://learn.microsoft.com/windows/win32/coreaudio/device-properties
//! - `PKEY_AudioEndpoint_Disable_SysFx`:
//!   https://learn.microsoft.com/windows/win32/coreaudio/pkey-audioendpoint-disable-sysfx
//! - `RegGetValueW` with `RRF_RT_REG_DWORD` (reads one value; no key is opened for writing):
//!   https://learn.microsoft.com/windows/win32/api/winreg/nf-winreg-reggetvaluew
//!
//! The calls are documented. Two things read through them are not: the property keys of the
//! exclusive mode settings and the registry value of the Communications setting. See
//! `EXCLUSIVE_FMTID` and `DUCKING_KEY` in `windows.rs` for how they were found.

use super::windows::{PowerRead, RawEndpoint, RawProperty, EXCLUSIVE_ALLOW_PID, EXCLUSIVE_FMTID, EXCLUSIVE_PRIORITY_PID};
use windows::core::GUID;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::core::HSTRING;
use windows::Win32::Foundation::{LocalFree, ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS, HLOCAL, PROPERTYKEY};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::Media::Audio::{
    eCapture, eRender, EDataFlow, IMMDeviceEnumerator, MMDeviceEnumerator, PKEY_AudioEndpoint_Disable_SysFx, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PROPVARIANT};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ};
use windows::Win32::System::Power::{
    PowerEnumerate, PowerGetActiveScheme, PowerReadACValueIndex, PowerReadDCValueIndex, PowerReadSettingAttributes, ACCESS_INDIVIDUAL_SETTING,
    ACCESS_SUBGROUP, POWER_DATA_ACCESSOR,
};
use windows::Win32::System::Variant::{VT_EMPTY, VT_LPWSTR, VT_UI4};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;

fn guid(text: &str) -> Result<GUID, String> {
    GUID::try_from(text).map_err(|e| format!("{text} is not an identifier: {e}"))
}

fn active_scheme() -> Result<GUID, String> {
    let mut pointer: *mut GUID = std::ptr::null_mut();
    // SAFETY: the function writes one pointer, which is copied and then freed as documented.
    unsafe {
        let code = PowerGetActiveScheme(None, &mut pointer);
        if code != ERROR_SUCCESS || pointer.is_null() {
            return Err(format!("the active power plan could not be read (PowerGetActiveScheme error {})", code.0));
        }
        let scheme = *pointer;
        // The return value only says whether the memory was freed; there is nothing to act on.
        let _ = LocalFree(Some(HLOCAL(pointer.cast())));
        Ok(scheme)
    }
}

/// Lists the identifiers under a power plan (its subgroups, or the settings of one subgroup).
fn enumerate(scheme: &GUID, subgroup: Option<&GUID>, what: POWER_DATA_ACCESSOR) -> Result<Vec<GUID>, String> {
    let mut found = Vec::new();
    for index in 0..10_000u32 {
        let mut item = GUID::zeroed();
        let mut size = std::mem::size_of::<GUID>() as u32;
        // SAFETY: the buffer is one GUID and `size` says so.
        let code = unsafe {
            PowerEnumerate(
                None,
                Some(scheme),
                subgroup.map(|g| g as *const GUID),
                what,
                index,
                Some((&mut item as *mut GUID).cast()),
                &mut size,
            )
        };
        if code == ERROR_SUCCESS {
            found.push(item);
        } else if code == ERROR_NO_MORE_ITEMS {
            return Ok(found);
        } else {
            return Err(format!("PowerEnumerate stopped with error {} after {} item(s)", code.0, found.len()));
        }
    }
    Err("PowerEnumerate did not end".to_string())
}

/// Reads one power setting of the active power plan. Hidden settings are read like any other.
pub fn read_power_setting(subgroup: &str, setting: &str) -> Result<PowerRead, String> {
    let subgroup = guid(subgroup)?;
    let setting = guid(setting)?;
    let scheme = active_scheme()?;

    let mut ac = 0u32;
    let mut dc = 0u32;
    // SAFETY: every pointer is to a live local value.
    let (ac_code, dc_code, attributes) = unsafe {
        (
            PowerReadACValueIndex(None, Some(&scheme), Some(&subgroup), Some(&setting), &mut ac).0,
            PowerReadDCValueIndex(None, Some(&scheme), Some(&subgroup), Some(&setting), &mut dc),
            PowerReadSettingAttributes(Some(&subgroup), Some(&setting)),
        )
    };

    let listed = enumerate(&scheme, None, ACCESS_SUBGROUP).and_then(|subgroups| {
        if !subgroups.contains(&subgroup) {
            return Ok(false);
        }
        enumerate(&scheme, Some(&subgroup), ACCESS_INDIVIDUAL_SETTING).map(|settings| settings.contains(&setting))
    });

    Ok(PowerRead {
        ac: if ac_code == 0 { Ok(ac) } else { Err(ac_code) },
        dc: if dc_code == 0 { Ok(dc) } else { Err(dc_code) },
        attributes,
        listed,
    })
}

/// A property value, copied out so that the original can be freed.
enum Copied {
    Empty,
    Number(u32),
    Text(String),
    Other(u16),
}

fn read_property(store: &IPropertyStore, key: &PROPERTYKEY) -> Result<Copied, String> {
    // SAFETY: the union member that is read is the one the type tag names.
    unsafe {
        let mut value: PROPVARIANT = store.GetValue(key).map_err(|e| format!("the property could not be read: {e}"))?;
        let inner = &value.Anonymous.Anonymous;
        let copied = if inner.vt == VT_EMPTY {
            Ok(Copied::Empty)
        } else if inner.vt == VT_UI4 {
            Ok(Copied::Number(inner.Anonymous.ulVal))
        } else if inner.vt == VT_LPWSTR {
            inner.Anonymous.pwszVal.to_string().map(Copied::Text).map_err(|e| format!("the property is not readable text: {e}"))
        } else {
            Ok(Copied::Other(inner.vt.0))
        };
        PropVariantClear(&mut value).map_err(|e| format!("a property value could not be released: {e}"))?;
        copied
    }
}

fn endpoints(enumerator: &IMMDeviceEnumerator, flow: EDataFlow, label: &'static str, into: &mut Vec<RawEndpoint>) -> Result<(), String> {
    let exclusive = guid(EXCLUSIVE_FMTID)?;
    // SAFETY: plain COM calls on objects this function owns. `OpenPropertyStore` is asked for
    // read access only, and the endpoint is never activated.
    unsafe {
        let list = enumerator
            .EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)
            .map_err(|e| format!("the {label} devices could not be listed: {e}"))?;
        let count = list.GetCount().map_err(|e| format!("the {label} devices could not be counted: {e}"))?;
        for index in 0..count {
            let store = list
                .Item(index)
                .and_then(|device| device.OpenPropertyStore(STGM_READ))
                .map_err(|e| format!("the properties of a {label} device could not be opened for reading: {e}"))?;
            let name = match read_property(&store, &PKEY_Device_FriendlyName)? {
                Copied::Text(name) => name,
                _ => return Err(format!("a {label} device has no readable name")),
            };
            let raw = |key: &PROPERTYKEY| {
                read_property(&store, key).map(|value| match value {
                    Copied::Empty => RawProperty::Empty,
                    Copied::Number(n) => RawProperty::Number(n),
                    Copied::Text(_) => RawProperty::Other(VT_LPWSTR.0),
                    Copied::Other(vt) => RawProperty::Other(vt),
                })
            };
            let disable_sysfx = raw(&PKEY_AudioEndpoint_Disable_SysFx);
            let exclusive_allow = raw(&PROPERTYKEY { fmtid: exclusive, pid: EXCLUSIVE_ALLOW_PID });
            let exclusive_priority = raw(&PROPERTYKEY { fmtid: exclusive, pid: EXCLUSIVE_PRIORITY_PID });
            into.push(RawEndpoint { name, flow: label, disable_sysfx, exclusive_allow, exclusive_priority });
        }
    }
    Ok(())
}

/// Lists the active playback and recording endpoints with their stored settings.
pub fn read_audio_endpoints() -> Result<Vec<RawEndpoint>, String> {
    // COM is set up on a thread of its own, so the caller's thread is left as it was.
    let reader = std::thread::spawn(|| {
        // SAFETY: COM is initialised and released on this thread only, and every COM object
        // is dropped inside `list` before it is released.
        unsafe {
            let started = CoInitializeEx(None, COINIT_MULTITHREADED);
            if started.is_err() {
                return Err(format!("COM could not be started: {}", started.message()));
            }
            let list = || -> Result<Vec<RawEndpoint>, String> {
                let enumerator: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| format!("the audio device list is not available: {e}"))?;
                let mut found = Vec::new();
                endpoints(&enumerator, eRender, "playback", &mut found)?;
                endpoints(&enumerator, eCapture, "recording", &mut found)?;
                Ok(found)
            };
            let result = list();
            CoUninitialize();
            result
        }
    });
    reader.join().map_err(|_| "the audio reader stopped unexpectedly".to_string())?
}

/// Reads one `REG_DWORD` value under `HKEY_CURRENT_USER`. `Ok(None)` when the key or the value
/// does not exist. Any other failure, a value of another type included, is an error.
pub fn read_user_dword(key: &str, value: &str) -> Result<Option<u32>, String> {
    let mut data = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: the buffer is one u32 and `size` says so. `RegGetValueW` opens the key for
    // reading only and closes it again.
    let code = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(value),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut data as *mut u32).cast()),
            Some(&mut size),
        )
    };
    if code == ERROR_SUCCESS {
        Ok(Some(data))
    } else if code == ERROR_FILE_NOT_FOUND {
        Ok(None)
    } else {
        Err(format!("HKEY_CURRENT_USER\\{key}\\{value} could not be read (RegGetValueW error {})", code.0))
    }
}
