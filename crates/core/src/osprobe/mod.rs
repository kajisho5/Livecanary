//! Reads facts from the operating system. Every command run here only reads.

use crate::facts::FactSheet;

pub mod macos;
pub mod windows;

/// Runs a command and returns its standard output as text. Never used with anything that writes.
#[allow(dead_code)]
pub(crate) fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let mut cmd = std::process::Command::new(program);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console window flashes on a streaming PC.
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().map_err(|e| format!("could not run {program}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{program} exited with {}", out.status));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn os_name() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

/// Adds operating-system facts and the device list to the sheet.
pub fn probe(sheet: &mut FactSheet) {
    match sysinfo::System::long_os_version() {
        Ok(v) => sheet.confirm("os.version", v, "asked the operating system"),
        Err(e) => sheet.unknown("os.version", &format!("the operating system did not report a version: {e}")),
    }
    #[cfg(windows)]
    windows::probe(sheet);
    #[cfg(target_os = "macos")]
    macos::probe(sheet);
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        sheet.devices_status = Some(crate::facts::Fact {
            value: serde_json::Value::Null,
            status: crate::facts::Status::Unknown,
            how: "device listing is only implemented for Windows and macOS".to_string(),
        });
    }
}
