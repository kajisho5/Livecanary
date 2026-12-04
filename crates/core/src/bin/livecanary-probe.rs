//! Prints what Livecanary can see on this machine, as JSON. Read-only.
//!
//! Usage: livecanary-probe [--pretty] [--require <fact>]... [--require-devices] [--require-audio-list]
//! `--require` makes the command fail unless that fact was confirmed, `--require-devices`
//! unless the device list could be read, and `--require-audio-list` unless the list of audio
//! endpoints could be read (all are used by the build checks).

use livecanary_core::{probe, report, rules};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pretty = args.iter().any(|a| a == "--pretty");
    let required: Vec<&String> =
        args.iter().enumerate().filter(|(i, _)| *i > 0 && args[i - 1] == "--require").map(|(_, a)| a).collect();

    let now = chrono::Local::now();
    let (sheet, _log) = probe::take(now);
    let report = report::build(&sheet, &rules::bundled(), None, &[], now);
    let out = serde_json::json!({ "facts": sheet, "report": report });
    let text = if pretty { serde_json::to_string_pretty(&out) } else { serde_json::to_string(&out) };
    println!("{}", text.expect("the report is plain data"));

    if args.iter().any(|a| a == "--require-devices") {
        let status = sheet.devices_status.as_ref();
        if !status.is_some_and(|f| f.status == livecanary_core::facts::Status::Confirmed) {
            eprintln!("the device list was not read: {}", status.map(|f| f.how.as_str()).unwrap_or("not probed"));
            std::process::exit(1);
        }
        eprintln!("device list read: {} device(s)", sheet.devices.len());
    }

    if args.iter().any(|a| a == "--require-audio-list") {
        let status = sheet.audio_status.as_ref();
        if !status.is_some_and(|f| f.status == livecanary_core::facts::Status::Confirmed) {
            eprintln!("the audio endpoint list was not read: {}", status.map(|f| f.how.as_str()).unwrap_or("not probed"));
            std::process::exit(1);
        }
        eprintln!("audio endpoint list read: {} endpoint(s)", sheet.audio.len());
    }

    let missing: Vec<&&String> = required.iter().filter(|key| sheet.get(key.as_str()).is_none()).collect();
    if !missing.is_empty() {
        for key in &missing {
            let why = sheet.facts.get(key.as_str()).map(|f| f.how.as_str()).unwrap_or("not probed on this system");
            eprintln!("required fact not confirmed: {key} ({why})");
        }
        std::process::exit(1);
    }
}
