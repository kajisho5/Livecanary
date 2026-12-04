//! How Livecanary keeps its own files (settings, baseline, timeline).
//!
//! Writing: the new content goes to another name first, is flushed to the disk, and is then
//! moved into place, so a file is never half-written. Just before that, the file being replaced
//! is copied to `<name>.good` if it can still be read: the last content known to be good.
//!
//! Reading: if the file cannot be read, the copy is used. A damaged file is never deleted; it is
//! renamed to `<name>.damaged`. A file written by a newer Livecanary is kept as
//! `<name>.format-<n>` and is neither read nor overwritten.
//!
//! Every file carries the number of its shape: `{"format": 1, "data": ...}`. Files written
//! before 0.5.0 have no number and are read as they are.

use chrono::{DateTime, Local, SecondsFormat};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};

/// What was found when a file was read. Shown in the self-check; never hidden.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FileState {
    /// Read without a problem.
    Ok,
    /// Nothing has been saved yet.
    Missing,
    /// The file could not be read, so the copy is in use.
    UsedCopy { why: String, copy_saved_at: Option<String> },
    /// Neither the file nor a copy could be read.
    Damaged { why: String },
    /// Written by a newer Livecanary. `used_copy` says whether an older copy is in use.
    Newer { format: u32, used_copy: bool, copy_saved_at: Option<String> },
}

impl FileState {
    pub fn is_trouble(&self) -> bool {
        !matches!(self, FileState::Ok | FileState::Missing)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loaded<T> {
    pub value: Option<T>,
    pub state: FileState,
}

#[derive(Serialize)]
struct EnvelopeOut<'a, T> {
    format: u32,
    data: &'a T,
}

enum ReadError {
    Missing,
    Newer(u32),
    Bad(String),
    /// The file is there but could not be opened now (locked by another program, no permission).
    /// It may be fine, so it is never set aside or written over for this.
    Unopened(String),
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(suffix);
    path.with_file_name(name)
}

pub fn copy_path(path: &Path) -> PathBuf {
    with_suffix(path, ".good")
}

pub fn damaged_path(path: &Path) -> PathBuf {
    with_suffix(path, ".damaged")
}

/// `name` if nothing is there yet, otherwise `name.2`, `name.3` and so on: a file set aside
/// earlier is never replaced by a later one (renaming onto a file replaces it on Windows).
fn unused(name: PathBuf) -> PathBuf {
    if !name.exists() {
        return name;
    }
    (2u32..)
        .map(|n| with_suffix(&name, &format!(".{n}")))
        .find(|candidate| !candidate.exists())
        .unwrap_or(name)
}

pub fn newer_path(path: &Path, format: u32) -> PathBuf {
    with_suffix(path, &format!(".format-{format}"))
}

fn temp_path(path: &Path) -> PathBuf {
    with_suffix(path, ".tmp")
}

/// Splits a file's text into the number of its shape and its content. A file without a number
/// was written before the number existed and counts as shape 0.
fn open_envelope(text: &str) -> Result<(u32, Value), String> {
    let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if let Value::Object(map) = &value {
        if map.len() == 2 && map.contains_key("data") {
            if let Some(format) = map.get("format").and_then(Value::as_u64) {
                let format = u32::try_from(format).map_err(|_| "the format number is too large".to_string())?;
                return Ok((format, map["data"].clone()));
            }
        }
    }
    Ok((0, value))
}

fn read_one<T: DeserializeOwned>(path: &Path, format: u32) -> Result<T, ReadError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(ReadError::Missing),
        Err(e) => return Err(ReadError::Unopened(format!("could not be opened: {e}"))),
    };
    let (found, data) = open_envelope(&text).map_err(|e| ReadError::Bad(format!("is not valid: {e}")))?;
    if found > format {
        return Err(ReadError::Newer(found));
    }
    serde_json::from_value(data).map_err(|e| ReadError::Bad(format!("is not valid: {e}")))
}

fn saved_at(path: &Path) -> Option<String> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    Some(DateTime::<Local>::from(modified).to_rfc3339_opts(SecondsFormat::Secs, false))
}

/// Reads a file. `format` is the newest shape this version understands.
pub fn load<T: DeserializeOwned>(path: &Path, format: u32) -> Loaded<T> {
    let (why, newer) = match read_one::<T>(path, format) {
        Ok(value) => return Loaded { value: Some(value), state: FileState::Ok },
        Err(ReadError::Missing) => return Loaded { value: None, state: FileState::Missing },
        Err(ReadError::Bad(why)) => (why, None),
        Err(ReadError::Newer(found)) => (String::new(), Some(found)),
        Err(ReadError::Unopened(why)) => {
            // Left where it is: the copy is used for now, and the file is read again next start.
            let copy = copy_path(path);
            let from_copy = read_one::<T>(&copy, format).ok();
            let state = match from_copy {
                Some(_) => FileState::UsedCopy { why, copy_saved_at: saved_at(&copy) },
                None => FileState::Damaged { why },
            };
            return Loaded { value: from_copy, state };
        }
    };

    // Move the unreadable file out of the way, under a name that says what it is. If it cannot
    // be moved it stays where it is: the next save then fails and says so, rather than
    // overwriting it.
    let aside = unused(match newer {
        Some(found) => newer_path(path, found),
        None => damaged_path(path),
    });
    let moved = std::fs::rename(path, &aside);
    let why = match moved {
        Ok(()) => why,
        Err(e) => format!("{why} (and it could not be set aside: {e})"),
    };

    let copy = copy_path(path);
    let from_copy = read_one::<T>(&copy, format).ok();
    let copy_saved_at = if from_copy.is_some() { saved_at(&copy) } else { None };
    let state = match (newer, from_copy.is_some()) {
        (Some(found), used_copy) => FileState::Newer { format: found, used_copy, copy_saved_at },
        (None, true) => FileState::UsedCopy { why, copy_saved_at },
        (None, false) => FileState::Damaged { why },
    };
    Loaded { value: from_copy, state }
}

/// Writes bytes to `path` without ever leaving a half-written file there.
pub fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = temp_path(path);
    let mut file = std::fs::File::create(&tmp).map_err(|e| format!("could not write {name}: {e}"))?;
    file.write_all(bytes).map_err(|e| format!("could not write {name}: {e}"))?;
    file.sync_all().map_err(|e| format!("could not write {name} to the disk: {e}"))?;
    drop(file);
    std::fs::rename(&tmp, path).map_err(|e| format!("could not put {name} in place: {e}"))
}

/// Saves a file. The content it replaces is first kept as the copy, if it can still be read.
pub fn save<T: Serialize + DeserializeOwned>(path: &Path, format: u32, value: &T) -> Result<(), String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match read_one::<T>(path, format) {
        Ok(_) => {
            let bytes = std::fs::read(path).map_err(|e| format!("could not copy {name}: {e}"))?;
            write_whole(&copy_path(path), &bytes)?;
        }
        Err(ReadError::Missing) => {}
        // Never write over a file that this version cannot read.
        Err(ReadError::Newer(found)) => {
            return Err(format!("{name} was written by a newer Livecanary (format {found}) and was not replaced"));
        }
        Err(ReadError::Bad(_)) => {
            std::fs::rename(path, unused(damaged_path(path))).map_err(|e| format!("{name} is damaged and could not be set aside: {e}"))?;
        }
        Err(ReadError::Unopened(why)) => return Err(format!("{name} {why}, so it was not replaced")),
    }
    let text = serde_json::to_string_pretty(&EnvelopeOut { format, data: value }).map_err(|e| format!("could not put {name} into words: {e}"))?;
    write_whole(path, text.as_bytes())
}

/// Checks that files can be written in `dir`, by writing a small file and removing it.
pub fn can_write(dir: &Path) -> Result<(), String> {
    let probe = dir.join(".write-test");
    write_whole(&probe, b"ok")?;
    std::fs::remove_file(&probe).map_err(|e| format!("could not remove the test file: {e}"))
}

#[cfg(test)]
pub(crate) mod testdir {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    /// A new empty folder for one test, removed when dropped.
    pub struct TestDir(pub PathBuf);

    impl TestDir {
        pub fn new(name: &str) -> TestDir {
            let n = NEXT.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir().join(format!("livecanary-test-{}-{name}-{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("a test folder");
            TestDir(dir)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testdir::TestDir;
    use super::*;

    #[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
    struct Thing {
        name: String,
        count: u32,
    }

    fn thing(count: u32) -> Thing {
        Thing { name: "Delta Capture 4K".into(), count }
    }

    #[test]
    fn a_saved_file_is_read_back_and_carries_its_format() {
        let dir = TestDir::new("roundtrip");
        let path = dir.0.join("thing.json");
        save(&path, 1, &thing(1)).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"format\": 1"));
        assert_eq!(load::<Thing>(&path, 1), Loaded { value: Some(thing(1)), state: FileState::Ok });
        assert!(!temp_path(&path).exists(), "the temporary file is gone after a save");
    }

    #[test]
    fn nothing_saved_yet_is_not_a_problem() {
        let dir = TestDir::new("missing");
        let loaded = load::<Thing>(&dir.0.join("thing.json"), 1);
        assert_eq!(loaded, Loaded { value: None, state: FileState::Missing });
        assert!(!loaded.state.is_trouble());
    }

    #[test]
    fn a_file_from_before_the_format_number_is_still_read() {
        let dir = TestDir::new("legacy");
        let path = dir.0.join("thing.json");
        std::fs::write(&path, r#"{"name":"Delta Capture 4K","count":7}"#).unwrap();
        assert_eq!(load::<Thing>(&path, 1).value, Some(thing(7)));
        // A list, as the timeline was saved before.
        let list = dir.0.join("list.json");
        std::fs::write(&list, "[1,2,3]").unwrap();
        assert_eq!(load::<Vec<u32>>(&list, 1).value, Some(vec![1, 2, 3]));
    }

    #[test]
    fn the_second_save_keeps_the_first_as_the_copy() {
        let dir = TestDir::new("copy");
        let path = dir.0.join("thing.json");
        save(&path, 1, &thing(1)).unwrap();
        assert!(!copy_path(&path).exists());
        save(&path, 1, &thing(2)).unwrap();
        assert_eq!(load::<Thing>(&copy_path(&path), 1).value, Some(thing(1)));
        assert_eq!(load::<Thing>(&path, 1).value, Some(thing(2)));
    }

    #[test]
    fn a_file_that_cannot_be_opened_now_is_left_where_it_is() {
        // A folder in the file's place cannot be opened as a file, like a file another program holds.
        let dir = TestDir::new("unopened");
        let path = dir.0.join("thing.json");
        save(&path, 1, &thing(1)).unwrap();
        save(&path, 1, &thing(2)).unwrap();
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        let loaded = load::<Thing>(&path, 1);
        assert_eq!(loaded.value, Some(thing(1)), "the copy is used for now");
        assert!(matches!(loaded.state, FileState::UsedCopy { .. }));
        assert!(path.is_dir() && !damaged_path(&path).exists(), "nothing was set aside");
        assert!(save(&path, 1, &thing(3)).is_err(), "and it is not written over");
    }

    #[test]
    fn a_second_damaged_file_does_not_replace_the_first() {
        let dir = TestDir::new("damaged-twice");
        let path = dir.0.join("thing.json");
        for broken in ["first", "second"] {
            std::fs::write(&path, broken).unwrap();
            load::<Thing>(&path, 1);
        }
        assert_eq!(std::fs::read_to_string(damaged_path(&path)).unwrap(), "first");
        assert_eq!(std::fs::read_to_string(with_suffix(&damaged_path(&path), ".2")).unwrap(), "second");
    }

    #[test]
    fn a_damaged_file_falls_back_to_the_copy_and_is_kept() {
        for broken in ["", "{\"format\": 1, \"data\": {\"name\": \"Delta", "{\"format\":1,\"data\":{\"name\":3}}"] {
            let dir = TestDir::new("damaged");
            let path = dir.0.join("thing.json");
            save(&path, 1, &thing(1)).unwrap();
            save(&path, 1, &thing(2)).unwrap();
            std::fs::write(&path, broken).unwrap();

            let loaded = load::<Thing>(&path, 1);
            assert_eq!(loaded.value, Some(thing(1)), "the copy is used for {broken:?}");
            assert!(matches!(&loaded.state, FileState::UsedCopy { copy_saved_at: Some(_), .. }), "{:?}", loaded.state);
            assert_eq!(std::fs::read_to_string(damaged_path(&path)).unwrap(), broken, "the damaged file is kept");
            assert!(!path.exists());
        }
    }

    #[test]
    fn a_damaged_file_with_no_copy_is_reported_and_kept() {
        let dir = TestDir::new("nocopy");
        let path = dir.0.join("thing.json");
        std::fs::write(&path, "not json").unwrap();
        let loaded = load::<Thing>(&path, 1);
        assert_eq!(loaded.value, None);
        assert!(matches!(loaded.state, FileState::Damaged { .. }));
        assert!(damaged_path(&path).exists());
    }

    #[test]
    fn a_damaged_copy_is_not_used() {
        let dir = TestDir::new("badcopy");
        let path = dir.0.join("thing.json");
        std::fs::write(&path, "not json").unwrap();
        std::fs::write(copy_path(&path), "also not json").unwrap();
        let loaded = load::<Thing>(&path, 1);
        assert_eq!(loaded.value, None);
        assert!(matches!(loaded.state, FileState::Damaged { .. }));
    }

    #[test]
    fn a_write_that_stopped_half_way_leaves_the_file_as_it_was() {
        let dir = TestDir::new("halfway");
        let path = dir.0.join("thing.json");
        save(&path, 1, &thing(1)).unwrap();
        // What is left when a write stops before the move: only the temporary file.
        std::fs::write(temp_path(&path), "{\"format\": 1, \"da").unwrap();
        assert_eq!(load::<Thing>(&path, 1), Loaded { value: Some(thing(1)), state: FileState::Ok });
        save(&path, 1, &thing(2)).unwrap();
        assert_eq!(load::<Thing>(&path, 1).value, Some(thing(2)));
    }

    #[test]
    fn a_file_from_a_newer_version_is_kept_and_never_overwritten() {
        let dir = TestDir::new("newer");
        let path = dir.0.join("thing.json");
        save(&path, 1, &thing(1)).unwrap();
        save(&path, 1, &thing(2)).unwrap();
        let newer = r#"{"format": 2, "data": {"name": "Delta Capture 4K", "count": 9, "extra": true}}"#;
        std::fs::write(&path, newer).unwrap();

        // Saving over it is refused.
        assert!(save(&path, 1, &thing(3)).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), newer);

        let loaded = load::<Thing>(&path, 1);
        assert_eq!(loaded.value, Some(thing(1)), "the older copy is used");
        assert!(matches!(loaded.state, FileState::Newer { format: 2, used_copy: true, .. }));
        assert_eq!(std::fs::read_to_string(newer_path(&path, 2)).unwrap(), newer, "the newer file is kept");
    }

    #[test]
    fn saving_over_a_damaged_file_keeps_the_damaged_one() {
        let dir = TestDir::new("saveover");
        let path = dir.0.join("thing.json");
        std::fs::write(&path, "not json").unwrap();
        save(&path, 1, &thing(1)).unwrap();
        assert_eq!(std::fs::read_to_string(damaged_path(&path)).unwrap(), "not json");
        assert!(!copy_path(&path).exists(), "a damaged file never becomes the copy");
        assert_eq!(load::<Thing>(&path, 1).value, Some(thing(1)));
    }

    #[test]
    fn a_folder_that_can_be_written_passes_and_one_that_is_missing_does_not() {
        let dir = TestDir::new("writable");
        assert!(can_write(&dir.0).is_ok());
        assert!(!dir.0.join(".write-test").exists());
        assert!(can_write(&dir.0.join("not-there")).is_err());
    }
}
