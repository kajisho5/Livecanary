//! Reads facts from the operating system. Every command run here only reads.

use crate::facts::FactSheet;

pub mod load;
pub mod macos;
pub mod windows;
#[cfg(windows)]
pub mod winapi;

/// The longest a command may take. A command that hangs (a broken WMI store, a busy Windows
/// Update service, a stuck system_profiler) is stopped, and what it would have read is unknown,
/// so one stuck program never stops Livecanary from looking again.
const COMMAND_LIMIT: std::time::Duration = std::time::Duration::from_secs(90);

/// Runs a command and returns its standard output as text. Never used with anything that writes.
#[allow(dead_code)]
pub(crate) fn run(program: &str, args: &[&str]) -> Result<String, String> {
    run_within(program, args, COMMAND_LIMIT)
}

pub(crate) fn run_within(program: &str, args: &[&str], limit: std::time::Duration) -> Result<String, String> {
    use std::io::Read;
    use std::process::Stdio;
    let mut cmd = std::process::Command::new(program);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console window flashes on a streaming PC.
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| format!("could not run {program}: {e}"))?;
    // Read the output on its own thread, so a full pipe never holds the command up.
    let mut stdout = child.stdout.take().ok_or_else(|| format!("could not read the output of {program}"))?;
    // The answer comes back over a channel: a program the command started can keep the output
    // open after the command has ended, and waiting for the end of the output would then never end.
    let (send, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = send.send(stdout.read_to_end(&mut bytes).map(|_| bytes));
    });
    let started = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < limit => std::thread::sleep(std::time::Duration::from_millis(50)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{program} did not finish within {} seconds and was stopped", limit.as_secs()));
            }
            Err(e) => return Err(format!("could not wait for {program}: {e}")),
        }
    };
    let rest = limit.saturating_sub(started.elapsed()).max(std::time::Duration::from_secs(1));
    let bytes = match answer.recv_timeout(rest) {
        Ok(read) => read.map_err(|e| format!("could not read the output of {program}: {e}"))?,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            return Err(format!("the output of {program} was still open after it ended, so it was not read"));
        }
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err(format!("could not read the output of {program}")),
    };
    if !status.success() {
        return Err(format!("{program} exited with {status}"));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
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

/// Adds operating-system facts and the device list to the sheet. With `full` off, the slower
/// reads (driver versions, power settings) are skipped and left for the caller to carry over.
pub fn probe(sheet: &mut FactSheet, full: bool) {
    match sysinfo::System::long_os_version() {
        Ok(v) => sheet.confirm("os.version", v, "asked the operating system"),
        Err(e) => sheet.unknown("os.version", &format!("the operating system did not report a version: {e}")),
    }
    #[cfg(windows)]
    windows::probe(sheet, full);
    #[cfg(target_os = "macos")]
    macos::probe(sheet, full);
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = full;
        sheet.devices_status = Some(crate::facts::Fact {
            value: serde_json::Value::Null,
            status: crate::facts::Status::Unknown,
            how: "device listing is only implemented for Windows and macOS".to_string(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::run_within;
    use std::time::Duration;

    #[cfg(unix)]
    #[test]
    fn output_kept_open_by_a_program_left_behind_does_not_hold_the_look() {
        let started = std::time::Instant::now();
        let result = run_within("sh", &["-c", "sleep 30 & echo started"], Duration::from_millis(300));
        assert!(result.unwrap_err().contains("still open"));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[test]
    fn a_command_that_hangs_is_stopped() {
        let started = std::time::Instant::now();
        let result = run_within("sleep", &["30"], Duration::from_millis(300));
        assert!(result.unwrap_err().contains("did not finish"));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[cfg(unix)]
    #[test]
    fn output_and_failure_are_reported() {
        assert_eq!(run_within("echo", &["Orbit Cam S"], Duration::from_secs(10)).unwrap(), "Orbit Cam S\n");
        assert!(run_within("false", &[], Duration::from_secs(10)).unwrap_err().contains("exited with"));
    }
}
