//! Records of Livecanary itself stopping unexpectedly. They are kept on this PC only, in the
//! `crashes` folder of Livecanary's data folder, and are never sent anywhere. The user can put
//! them into one text file to hand to someone, if they choose to.

use crate::selfcheck::SelfCheck;
use crate::text::Text;
use chrono::{DateTime, Duration, Local, SecondsFormat};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The number of the record's shape.
pub const FORMAT: u32 = 1;
pub const FOLDER: &str = "crashes";
pub const EXPORT_FOLDER: &str = "exports";
/// How long a record is kept, and how many at most.
pub const KEEP_DAYS: i64 = 30;
pub const KEEP_RECORDS: usize = 50;

/// What Livecanary was doing when it stopped.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Starting,
    /// Reading the PC and the OBS files.
    Reading,
    /// Judging what was read with the rules.
    Judging,
    /// Saving its own files.
    Saving,
    /// Somewhere else; not known more exactly.
    #[default]
    Other,
}

impl Stage {
    pub fn title(self) -> Text {
        match self {
            Stage::Starting => Text::new("Stopped while starting", "起動の途中で止まりました"),
            Stage::Reading => Text::new("Stopped while reading this PC", "PCを読んでいる途中で止まりました"),
            Stage::Judging => Text::new("Stopped while judging what was read", "読んだ内容を判定している途中で止まりました"),
            Stage::Saving => Text::new("Stopped while saving its own files", "自分のファイルを保存している途中で止まりました"),
            Stage::Other => Text::new("Stopped unexpectedly", "予期せず止まりました"),
        }
    }
}

thread_local! {
    static STAGE: std::cell::Cell<Stage> = const { std::cell::Cell::new(Stage::Other) };
}

/// Notes what this thread is doing now, for the record written if it stops.
pub fn set_stage(stage: Stage) {
    STAGE.with(|s| s.set(stage));
}

pub fn stage() -> Stage {
    STAGE.with(|s| s.get())
}

/// From now on, when any part of the program stops unexpectedly (a panic), a record is written
/// into `<dir>/crashes` before anything else happens. Writing the record never stops anything:
/// if it cannot be written, the program carries on as it would have.
/// How long the same stop is not written again.
const REPEAT_QUIET: std::time::Duration = std::time::Duration::from_secs(600);

pub fn record_panics(dir: PathBuf, app_version: &'static str, home: Option<String>) {
    let previous = std::panic::take_hook();
    // The same stop again and again (a look that fails the same way every 5 seconds) is
    // written once every 10 minutes, not thousands of times a day.
    let last: std::sync::Mutex<Option<(String, std::time::Instant)>> = std::sync::Mutex::new(None);
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "no error text".to_string());
        let location = info.location().map(|l| format!("{}:{}", l.file(), l.line()));
        let key = format!("{message}\n{}", location.as_deref().unwrap_or(""));
        let repeated = {
            let mut last = last.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let repeated = last.as_ref().is_some_and(|(k, at)| *k == key && at.elapsed() < REPEAT_QUIET);
            if !repeated {
                *last = Some((key, std::time::Instant::now()));
            }
            repeated
        };
        if !repeated {
            let record = new_record(Local::now(), app_version, stage(), &message, location, home.as_deref());
            let _ = write(&dir, &record);
        }
        previous(info);
    }));
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CrashRecord {
    pub format: u32,
    /// Local time, RFC 3339.
    pub at: String,
    pub app_version: String,
    pub os: String,
    pub stage: Stage,
    /// The error text. It can hold folder names and device names from this PC.
    pub message: String,
    /// Where in Livecanary's source it stopped, as `file:line`.
    #[serde(default)]
    pub location: Option<String>,
}

/// The records that could be read, newest first, and how many files could not be read.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct CrashList {
    pub records: Vec<CrashRecord>,
    pub unreadable: usize,
}

/// The operating system and its version, as one line.
pub fn os_label() -> String {
    sysinfo::System::long_os_version().unwrap_or(std::env::consts::OS.to_string())
}

/// Replaces the user's home folder in a text with `~`, so that the user name does not go into a
/// record just because a path was part of an error text.
pub fn hide_home(text: &str, home: Option<&str>) -> String {
    let Some(home) = home.map(|h| h.trim_end_matches(['/', '\\'])).filter(|h| h.len() > 3) else { return text.to_string() };
    // A Windows path (a drive letter or a backslash) may come with either separator and in any
    // letter case.
    let windows = home.contains('\\') || home.as_bytes().get(1) == Some(&b':');
    let fold = |c: char| if !windows { c } else if c == '/' { '\\' } else { c.to_ascii_lowercase() };
    let wanted: Vec<char> = home.chars().map(fold).collect();
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let here = chars.len() - i >= wanted.len() && chars[i..i + wanted.len()].iter().map(|&c| fold(c)).eq(wanted.iter().copied());
        if here {
            out.push('~');
            i += wanted.len();
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

pub fn new_record(now: DateTime<Local>, app_version: &str, stage: Stage, message: &str, location: Option<String>, home: Option<&str>) -> CrashRecord {
    CrashRecord {
        format: FORMAT,
        at: now.to_rfc3339_opts(SecondsFormat::Secs, false),
        app_version: app_version.to_string(),
        os: os_label(),
        stage,
        message: hide_home(message, home),
        location,
    }
}

fn file_stem(at: &str) -> String {
    at.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect()
}

/// Writes one record into `<dir>/crashes`. Returns the file it wrote.
pub fn write(dir: &Path, record: &CrashRecord) -> Result<PathBuf, String> {
    let folder = dir.join(FOLDER);
    std::fs::create_dir_all(&folder).map_err(|e| format!("could not make the crash folder: {e}"))?;
    let stem = file_stem(&record.at);
    let mut path = folder.join(format!("{stem}.json"));
    let mut n = 1;
    while path.exists() {
        n += 1;
        path = folder.join(format!("{stem}-{n}.json"));
    }
    let text = serde_json::to_string_pretty(record).map_err(|e| e.to_string())?;
    crate::store::write_whole(&path, text.as_bytes())?;
    Ok(path)
}

fn record_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir.join(FOLDER)) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    files.sort();
    files
}

fn read(path: &Path) -> Option<CrashRecord> {
    let text = std::fs::read_to_string(path).ok()?;
    let record: CrashRecord = serde_json::from_str(&text).ok()?;
    (record.format <= FORMAT).then_some(record)
}

pub fn list(dir: &Path) -> CrashList {
    let mut out = CrashList::default();
    for path in record_files(dir) {
        match read(&path) {
            Some(record) => out.records.push(record),
            None => out.unreadable += 1,
        }
    }
    out.records.sort_by_key(|r| std::cmp::Reverse(when(&r.at)));
    out
}

/// The moment a record was written. The text carries the local offset, so two records on either
/// side of a clock change do not sort right as text.
fn when(at: &str) -> Option<DateTime<chrono::FixedOffset>> {
    DateTime::parse_from_rfc3339(at).ok()
}

/// Removes records older than 30 days, and the oldest ones beyond 50. A file that cannot be
/// read is left alone.
pub fn prune(dir: &Path, now: DateTime<Local>) {
    let cutoff = now - Duration::days(KEEP_DAYS);
    let mut kept: Vec<(Option<DateTime<chrono::FixedOffset>>, PathBuf)> = Vec::new();
    for path in record_files(dir) {
        let Some(record) = read(&path) else { continue };
        let old = DateTime::parse_from_rfc3339(&record.at).is_ok_and(|t| t.with_timezone(&Local) < cutoff);
        if old {
            let _ = std::fs::remove_file(&path);
        } else {
            kept.push((when(&record.at), path));
        }
    }
    kept.sort();
    if kept.len() > KEEP_RECORDS {
        for (_, path) in &kept[..kept.len() - KEEP_RECORDS] {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// The newest record that the user has not been shown yet. `seen` is the time of the newest
/// record they have looked at.
pub fn unseen<'a>(list: &'a CrashList, seen: Option<&str>) -> Option<&'a CrashRecord> {
    list.records.first().filter(|r| seen.is_none_or(|s| when(&r.at) > when(s)))
}

/// Everything in one text, for the user to read and, if they choose, to hand to someone.
pub fn export_text(list: &CrashList, check: &SelfCheck, app_version: &str, now: DateTime<Local>) -> String {
    let mut out = String::new();
    out.push_str("Livecanary: crash records and self-check\n");
    out.push_str(&format!("Written: {}\n", now.to_rfc3339_opts(SecondsFormat::Secs, false)));
    out.push_str(&format!("Livecanary: {app_version}\n"));
    out.push_str(&format!("System: {}\n", os_label()));
    out.push_str("\nThis file was written on this PC and has not been sent anywhere.\n");
    out.push_str("The error texts can hold folder names and device names from this PC.\n");
    out.push_str("Read it before you give it to anyone.\n");

    out.push_str(&format!("\nSelf-check ({})\n", check.checked_at));
    for part in &check.parts {
        out.push_str(&format!("- {:?}: {:?}. {}\n", part.id, part.status, part.detail.en));
    }

    out.push_str(&format!("\nCrash records ({})\n", list.records.len()));
    if list.unreadable > 0 {
        out.push_str(&format!("{} record file(s) could not be read and are not listed.\n", list.unreadable));
    }
    for r in &list.records {
        out.push_str(&format!("\n{}\n", r.at));
        out.push_str(&format!("  {}\n", r.stage.title().en));
        out.push_str(&format!("  Livecanary {} on {}\n", r.app_version, r.os));
        out.push_str(&format!("  Error: {}\n", r.message));
        if let Some(location) = &r.location {
            out.push_str(&format!("  At: {location}\n"));
        }
    }
    out
}

/// Writes the export into `<dir>/exports` and returns the file.
pub fn export(dir: &Path, text: &str, now: DateTime<Local>) -> Result<PathBuf, String> {
    let folder = dir.join(EXPORT_FOLDER);
    std::fs::create_dir_all(&folder).map_err(|e| format!("could not make the export folder: {e}"))?;
    let path = folder.join(format!("livecanary-records-{}.txt", now.format("%Y%m%d-%H%M%S")));
    crate::store::write_whole(&path, text.as_bytes())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::testdir::TestDir;
    use chrono::TimeZone;

    fn at(day: u32, hour: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap()
    }

    fn record(now: DateTime<Local>, stage: Stage) -> CrashRecord {
        new_record(now, "0.5.0", stage, "index out of bounds", Some("src/main.rs:10".into()), None)
    }

    #[test]
    fn records_are_listed_newest_first() {
        let dir = TestDir::new("crash-list");
        write(&dir.0, &record(at(1, 9), Stage::Reading)).unwrap();
        write(&dir.0, &record(at(3, 21), Stage::Saving)).unwrap();
        let list = list(&dir.0);
        assert_eq!(list.unreadable, 0);
        assert_eq!(list.records.iter().map(|r| r.stage).collect::<Vec<_>>(), vec![Stage::Saving, Stage::Reading]);
    }

    #[test]
    fn two_records_in_the_same_second_are_both_kept() {
        let dir = TestDir::new("crash-same");
        let a = write(&dir.0, &record(at(1, 9), Stage::Reading)).unwrap();
        let b = write(&dir.0, &record(at(1, 9), Stage::Judging)).unwrap();
        assert_ne!(a, b);
        assert_eq!(list(&dir.0).records.len(), 2);
    }

    #[test]
    fn a_record_that_cannot_be_read_is_counted_not_hidden() {
        let dir = TestDir::new("crash-bad");
        write(&dir.0, &record(at(1, 9), Stage::Reading)).unwrap();
        std::fs::write(dir.0.join(FOLDER).join("broken.json"), "{").unwrap();
        let list = list(&dir.0);
        assert_eq!((list.records.len(), list.unreadable), (1, 1));
    }

    #[test]
    fn no_folder_means_no_records() {
        let dir = TestDir::new("crash-none");
        assert_eq!(list(&dir.0), CrashList::default());
        prune(&dir.0, at(4, 12));
    }

    #[test]
    fn old_records_are_removed_and_recent_ones_stay() {
        let dir = TestDir::new("crash-prune");
        let old = Local.with_ymd_and_hms(2026, 10, 1, 9, 0, 0).unwrap();
        write(&dir.0, &record(old, Stage::Reading)).unwrap();
        write(&dir.0, &record(at(3, 21), Stage::Saving)).unwrap();
        prune(&dir.0, at(4, 12));
        let list = list(&dir.0);
        assert_eq!(list.records.len(), 1);
        assert_eq!(list.records[0].stage, Stage::Saving);
    }

    #[test]
    fn only_the_newest_fifty_are_kept() {
        let dir = TestDir::new("crash-many");
        for minute in 0..55 {
            let when = Local.with_ymd_and_hms(2026, 12, 3, 10, minute, 0).unwrap();
            write(&dir.0, &record(when, Stage::Other)).unwrap();
        }
        prune(&dir.0, at(4, 12));
        let list = list(&dir.0);
        assert_eq!(list.records.len(), KEEP_RECORDS);
        assert!(list.records.last().unwrap().at.contains("T10:05:00"), "the five oldest are gone");
    }

    #[test]
    fn a_record_is_new_until_it_has_been_seen() {
        let dir = TestDir::new("crash-seen");
        write(&dir.0, &record(at(3, 21), Stage::Saving)).unwrap();
        let list = list(&dir.0);
        let newest = list.records[0].at.clone();
        assert!(unseen(&list, None).is_some());
        assert!(unseen(&list, Some(&newest)).is_none());
        assert!(unseen(&CrashList::default(), None).is_none());
    }

    #[test]
    fn the_home_folder_is_not_written_into_a_record() {
        let r = new_record(at(3, 21), "0.5.0", Stage::Saving, r"could not write C:\Users\sample-user\AppData\x.json", None, Some(r"C:\Users\sample-user"));
        assert_eq!(r.message, r"could not write ~\AppData\x.json");
        assert_eq!(hide_home("/Users/sample-user/Library/x", Some("/Users/sample-user/")), "~/Library/x");
        assert_eq!(hide_home("nothing to hide", None), "nothing to hide");
        assert_eq!(hide_home("a/b", Some("/")), "a/b", "a home folder that is too short to be one is ignored");
        assert_eq!(hide_home(r"at c:/users/SAMPLE-USER/x and C:\Users\sample-user\y", Some(r"C:\Users\sample-user")), r"at ~/x and ~\y");
        assert_eq!(hide_home("/Users/Sample-User/x", Some("/Users/sample-user")), "/Users/Sample-User/x", "other systems keep the letter case");
    }

    #[test]
    fn records_are_ordered_by_time_across_a_clock_change() {
        // 01:30 at +09:00 is before 01:10 at +08:00 (a later moment written with a smaller hour).
        let earlier = CrashRecord { at: "2026-11-01T01:30:00+09:00".into(), ..record(at(3, 21), Stage::Reading) };
        let later = CrashRecord { at: "2026-11-01T01:10:00+08:00".into(), ..record(at(3, 21), Stage::Reading) };
        let dir = TestDir::new("crash-order");
        write(&dir.0, &earlier).unwrap();
        write(&dir.0, &later).unwrap();
        let listed = list(&dir.0);
        assert_eq!(listed.records[0].at, later.at);
        assert!(unseen(&listed, Some(&earlier.at)).is_some(), "the later one is new");
    }

    #[test]
    fn the_export_holds_the_records_and_says_it_was_not_sent() {
        let dir = TestDir::new("crash-export");
        write(&dir.0, &record(at(3, 21), Stage::Reading)).unwrap();
        let check = crate::selfcheck::build(&crate::selfcheck::Inputs::healthy(6), at(4, 12));
        let text = export_text(&list(&dir.0), &check, "0.5.0", at(4, 12));
        assert!(text.contains("has not been sent anywhere"));
        assert!(text.contains("Stopped while reading this PC"));
        assert!(text.contains("index out of bounds"));
        assert!(text.contains("src/main.rs:10"));
        let path = export(&dir.0, &text, at(4, 12)).unwrap();
        assert!(path.starts_with(dir.0.join(EXPORT_FOLDER)));
        assert_eq!(std::fs::read_to_string(path).unwrap(), text);
    }
}
