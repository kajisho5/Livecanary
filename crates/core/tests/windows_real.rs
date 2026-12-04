//! Runs only on Windows, against the real machine (GitHub's Windows runner in the build
//! checks). Everything here only reads. It checks the things the portable tests cannot: what
//! the Windows API really returns for a setting that exists and for one that does not.
#![cfg(windows)]

use livecanary_core::osprobe::winapi;
use livecanary_core::osprobe::windows::{judge_power_setting, PowerSetting, SUB_USB, USB_SELECTIVE_SUSPEND};

/// Identifiers made up for this test. No power setting or subgroup has them.
const NO_SUCH_SETTING: &str = "0c0ffee0-1111-4222-8333-444455556666";
const NO_SUCH_SUBGROUP: &str = "0c0ffee0-aaaa-4bbb-8ccc-ddddeeeeffff";

#[test]
fn the_real_usb_setting_is_read_and_a_made_up_one_is_not_on_this_pc() {
    let real = winapi::read_power_setting(SUB_USB, USB_SELECTIVE_SUSPEND).expect("the active power plan can be read");
    println!("USB selective suspend, as Windows returned it: {real:?}");
    let judged = judge_power_setting(&real);
    println!("judged: {judged:?}");
    assert!(!matches!(judged, PowerSetting::Unknown(_)), "the setting is either read or not on this PC");
    if matches!(judged, PowerSetting::Present { .. }) {
        assert_eq!(real.listed, Ok(true), "a setting that was read is also in the plan's list");
    }

    // A setting that does not exist must come out as "not on this PC", never as a value.
    let made_up = winapi::read_power_setting(SUB_USB, NO_SUCH_SETTING).expect("the active power plan can be read");
    println!("a made-up setting in the USB subgroup: {made_up:?}");
    assert_eq!(judge_power_setting(&made_up), PowerSetting::NotListed);

    let made_up = winapi::read_power_setting(NO_SUCH_SUBGROUP, NO_SUCH_SETTING).expect("the active power plan can be read");
    println!("a made-up setting in a made-up subgroup: {made_up:?}");
    assert_eq!(judge_power_setting(&made_up), PowerSetting::NotListed);
}

#[test]
fn the_audio_endpoint_list_is_read_without_opening_a_device() {
    let endpoints = winapi::read_audio_endpoints().expect("the list of audio endpoints can be read, even when it is empty");
    println!("{} active audio endpoint(s)", endpoints.len());
    for endpoint in &endpoints {
        println!(
            "{} [{}]: enhancements {:?}, exclusive allow {:?}, exclusive priority {:?}",
            endpoint.name, endpoint.flow, endpoint.disable_sysfx, endpoint.exclusive_allow, endpoint.exclusive_priority
        );
    }
}

#[test]
fn the_communications_setting_is_read_or_has_no_value() {
    use livecanary_core::osprobe::windows::{ducking, DUCKING_KEY, DUCKING_VALUE};
    let raw = winapi::read_user_dword(DUCKING_KEY, DUCKING_VALUE);
    println!("UserDuckingPreference, as Windows returned it: {raw:?}");
    let fact = ducking(&raw);
    println!("judged: {fact:?}");
    assert!(raw.is_ok(), "a value that is there or not there can be read");

    // A value that does not exist is "no value", not an error.
    let missing = winapi::read_user_dword(DUCKING_KEY, "LivecanaryNoSuchValue");
    assert_eq!(missing, Ok(None));
}
