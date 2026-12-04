//! Runs only on Windows and macOS, against the real machine (GitHub's runners in the build
//! checks). Everything here only reads the operating system's own counts. It checks what the
//! portable tests cannot: that the real API gives the numbers for the graphs, how long one
//! reading takes, and (when the build checks ask for it) that the bytes counted match a download
//! of known size.
#![cfg(any(windows, target_os = "macos"))]

use livecanary_core::load::{moved, point_between};
use livecanary_core::osprobe::load::{LoadReader, MEMORY_APPROXIMATE};
use std::time::{Duration, Instant};

#[test]
fn the_real_numbers_are_read() {
    let mut reader = LoadReader::new();
    let first = reader.read();
    std::thread::sleep(Duration::from_secs(2));
    let second = reader.read();
    match &second.network {
        Ok(list) => println!("network interfaces read: {}", list.iter().map(|i| i.name.as_str()).collect::<Vec<_>>().join(", ")),
        Err(why) => println!("network: {why}"),
    }
    let (point, missing) = point_between(&first, &second);
    println!("point: {point:?}");
    println!("missing: {missing:?}");
    println!("memory approximate: {MEMORY_APPROXIMATE}");

    assert!(point.sending.is_some() && point.receiving.is_some(), "sending and receiving are read: {:?}", missing.network);
    assert!(point.cpu.is_some(), "CPU use is read: {:?}", missing.cpu);
    assert!(point.memory.is_some(), "memory use is read: {:?}", missing.memory);
    if cfg!(target_os = "macos") {
        assert_eq!(point.gpu, None, "macOS has no documented way to read GPU use, so none is shown");
    }
    // Windows: a machine without a GPU engine (such as a virtual one) may give no GPU value; it is
    // printed above with the reason, and not drawn.
}

#[test]
fn one_reading_takes_little_time() {
    let mut reader = LoadReader::new();
    let _ = reader.read();
    let rounds = 20u32;
    let start = Instant::now();
    for _ in 0..rounds {
        let _ = reader.read();
    }
    let each = start.elapsed() / rounds;
    println!("one reading took {each:?} on average over {rounds} readings");
    assert!(each < Duration::from_secs(1), "one reading every 5 seconds must not take seconds: {each:?}");
}

/// Downloads a file of known size and checks that the bytes received by the PC grew by about
/// that much: the totals are bytes, counted once. Runs only when LIVECANARY_REAL_DOWNLOAD is set
/// (the build checks set it), because it uses the network.
#[test]
fn received_bytes_match_a_download_of_known_size() {
    let Ok(url) = std::env::var("LIVECANARY_REAL_DOWNLOAD") else {
        println!("skipped: LIVECANARY_REAL_DOWNLOAD is not set");
        return;
    };
    let mut reader = LoadReader::new();
    let before = reader.read().network.expect("network totals before");
    let file = std::env::temp_dir().join("livecanary-download-check.bin");
    let status = std::process::Command::new("curl").args(["-sSfL", "-o"]).arg(&file).arg(&url).status().expect("curl runs");
    assert!(status.success(), "the download worked");
    let size = std::fs::metadata(&file).expect("the downloaded file").len();
    let _ = std::fs::remove_file(&file);
    let after = reader.read().network.expect("network totals after");
    let (_, received) = moved(&before, &after).expect("the totals moved forward");
    let ratio = received as f64 / size as f64;
    println!("downloaded {size} bytes; the PC counted {received} bytes received (x{ratio:.2})");
    assert!(size > 10_000_000, "the file is big enough to stand out from other traffic");
    // Other traffic and the headers add a little; counting every byte twice would give about 2.
    assert!((0.95..1.5).contains(&ratio), "received bytes are counted once: x{ratio:.2}");
}
