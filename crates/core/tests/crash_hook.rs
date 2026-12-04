// The panic hook is set for the whole process, so it is tested in a test program of its own.

use livecanary_core::crash::{self, Stage};

#[test]
fn a_part_that_stops_leaves_a_record_and_the_rest_carries_on() {
    let dir = std::env::temp_dir().join(format!("livecanary-hook-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let home = dir.join("home").join("sample-user");

    crash::record_panics(dir.clone(), "0.0.0-test", Some(home.to_string_lossy().into_owned()));

    // A look that stops part-way, three times, as the app's loop would see it: twice the same
    // way, then another way.
    let mut failures = 0;
    for file in ["obs.log", "obs.log", "basic.ini"] {
        let home = home.clone();
        let outcome = std::thread::spawn(move || {
            crash::set_stage(Stage::Reading);
            std::panic::catch_unwind(move || {
                panic!("could not read {}", home.join(file).display());
            })
            .is_err()
        })
        .join();
        if outcome.unwrap_or(true) {
            failures += 1;
        }
    }
    assert_eq!(failures, 3);

    let list = crash::list(&dir);
    assert_eq!(list.unreadable, 0);
    assert_eq!(list.records.len(), 2, "the same stop again within 10 minutes is not written again");
    let record = &list.records[0];
    assert_eq!(record.stage, Stage::Reading);
    assert_eq!(record.app_version, "0.0.0-test");
    assert!(record.location.as_deref().is_some_and(|l| l.contains("crash_hook.rs")));
    assert!(record.message.starts_with("could not read ~"), "{}", record.message);
    assert!(!record.message.contains("sample-user"), "the home folder is not in the record");

    // The stage is kept per thread: this thread never set one.
    assert_eq!(crash::stage(), Stage::Other);

    let _ = std::fs::remove_dir_all(&dir);
}
