//! The graphs of what the PC sends and how busy it is: the arithmetic, and that a value that
//! cannot be worked out honestly stays empty. Runs on any system.

use livecanary_core::load::{busiest_engine, busy_percent, moved, point_between, CpuTimes, Interface, Load, Reading, KEEP_POINTS};

fn iface(name: &str, sent: u64, received: u64) -> Interface {
    Interface { name: name.into(), sent, received }
}

fn reading(at_ms: u64, sent: u64, received: u64, idle: u64, total: u64) -> Reading {
    Reading {
        at_ms,
        time: format!("2026-12-04T11:{:02}:{:02}+09:00", (at_ms / 60_000) % 60, (at_ms / 1000) % 60),
        network: Ok(vec![iface("Ethernet#4", sent, received)]),
        cpu: Ok(CpuTimes { idle, total }),
        gpu: Ok(40.0),
        memory: Ok(58.0),
    }
}

#[test]
fn sending_and_receiving_are_the_bytes_moved_divided_by_the_time() {
    // 3,875,000 bytes in 5 seconds = 6.2 megabits per second.
    let (point, missing) = point_between(&reading(0, 1_000_000, 50_000, 0, 0), &reading(5_000, 4_875_000, 425_000, 300, 1000));
    assert!((point.sending.unwrap() - 6.2).abs() < 1e-9);
    assert!((point.receiving.unwrap() - 0.6).abs() < 1e-9);
    assert_eq!(point.cpu, Some(70.0));
    assert_eq!(point.gpu, Some(40.0));
    assert_eq!(point.memory, Some(58.0));
    assert_eq!(missing.network, None);
}

#[test]
fn the_bytes_of_every_interface_seen_in_both_readings_are_added() {
    let before = [iface("Ethernet#4", 100, 10), iface("Wi-Fi#7", 1000, 100)];
    let now = [iface("Ethernet#4", 600, 20), iface("Wi-Fi#7", 1500, 300), iface("New#9", 999_999, 999_999)];
    assert_eq!(moved(&before, &now), Ok((1000, 210)));
}

#[test]
fn a_total_that_went_backwards_gives_no_rate_and_is_not_taken_as_zero() {
    let before = [iface("Ethernet#4", 5000, 5000)];
    let now = [iface("Ethernet#4", 100, 6000)];
    assert!(moved(&before, &now).is_err());

    let (point, missing) = point_between(
        &Reading { network: Ok(before.to_vec()), ..reading(0, 0, 0, 0, 0) },
        &Reading { network: Ok(now.to_vec()), ..reading(5_000, 0, 0, 10, 100) },
    );
    assert_eq!(point.sending, None);
    assert_eq!(point.receiving, None);
    assert!(missing.network.unwrap().contains("went backwards"));
}

#[test]
fn no_interface_in_both_readings_gives_no_rate() {
    assert!(moved(&[iface("A#1", 1, 1)], &[iface("B#2", 5, 5)]).is_err());
}

#[test]
fn readings_too_far_apart_or_too_close_give_no_rate() {
    // The PC slept for a minute between two readings.
    let (point, missing) = point_between(&reading(0, 0, 0, 0, 0), &reading(65_000, 1_000_000, 0, 10, 100));
    assert_eq!(point.sending, None);
    assert_eq!(point.cpu, None);
    assert!(missing.network.unwrap().contains("apart"));
    // Percentages read as they are do not depend on the gap.
    assert_eq!(point.memory, Some(58.0));

    let (point, _) = point_between(&reading(0, 0, 0, 0, 0), &reading(300, 1_000, 0, 10, 100));
    assert_eq!(point.sending, None);
}

#[test]
fn cpu_use_is_the_share_of_time_that_was_not_idle() {
    assert_eq!(busy_percent(&CpuTimes { idle: 100, total: 400 }, &CpuTimes { idle: 175, total: 500 }), Ok(25.0));
    // Nothing moved, or the totals went backwards: no answer, not 0% and not 100%.
    assert!(busy_percent(&CpuTimes { idle: 100, total: 400 }, &CpuTimes { idle: 100, total: 400 }).is_err());
    assert!(busy_percent(&CpuTimes { idle: 100, total: 400 }, &CpuTimes { idle: 90, total: 500 }).is_err());
    assert!(busy_percent(&CpuTimes { idle: 100, total: 400 }, &CpuTimes { idle: 300, total: 450 }).is_err());
}

#[test]
fn a_number_that_could_not_be_read_is_empty_with_the_reason() {
    let before = reading(0, 0, 0, 0, 0);
    let now = Reading { gpu: Err("macOS has no documented way to read GPU use".into()), memory: Ok(140.0), ..reading(5_000, 10, 10, 5, 10) };
    let (point, missing) = point_between(&before, &now);
    assert_eq!(point.gpu, None);
    assert_eq!(missing.gpu.as_deref(), Some("macOS has no documented way to read GPU use"));
    // A percentage outside 0–100 is not drawn.
    assert_eq!(point.memory, None);
    assert!(missing.memory.unwrap().contains("not a percentage"));
}

#[test]
fn a_failed_reading_before_gives_no_rate_now() {
    let before = Reading { network: Err("GetIfTable2 failed with 8".into()), cpu: Err("GetSystemTimes failed".into()), ..reading(0, 0, 0, 0, 0) };
    let (point, missing) = point_between(&before, &reading(5_000, 10, 10, 5, 10));
    assert_eq!(point.sending, None);
    assert_eq!(point.cpu, None);
    assert!(missing.network.unwrap().contains("previous"));
    assert!(missing.cpu.unwrap().contains("previous"));
}

#[test]
fn the_first_reading_adds_no_point_and_30_minutes_are_kept() {
    let mut load = Load::new(false);
    load.add(reading(0, 0, 0, 0, 0));
    assert!(load.view().points.is_empty());
    for i in 1..=(KEEP_POINTS as u64 + 20) {
        load.add(reading(i * 5_000, i * 1000, i * 100, i * 50, i * 100));
    }
    let view = load.view();
    assert_eq!(view.points.len(), KEEP_POINTS);
    assert_eq!(view.every_seconds, 5);
    assert!(!view.memory_approximate);
    // The newest point is the last one.
    let last = view.points.last().unwrap();
    assert_eq!(last.cpu, Some(50.0));
}

#[test]
fn the_reason_shown_is_the_one_from_the_newest_reading() {
    let mut load = Load::new(true);
    load.add(Reading { gpu: Err("the GPU counters need two readings; this was the first".into()), ..reading(0, 0, 0, 0, 0) });
    assert!(load.view().missing.gpu.is_some());
    load.add(reading(5_000, 10, 10, 5, 10));
    assert_eq!(load.view().missing.gpu, None);
    assert!(load.view().memory_approximate);
}

#[test]
fn gpu_use_is_the_busiest_engine_summed_over_processes_as_task_manager_shows_it() {
    let s = |name: &str, v: f64| (name.to_string(), v);
    let samples = [
        s("pid_1204_luid_0x00000000_0x0000D1F0_phys_0_eng_0_engtype_3D", 30.0),
        s("pid_5120_luid_0x00000000_0x0000D1F0_phys_0_eng_0_engtype_3D", 25.0),
        s("pid_5120_luid_0x00000000_0x0000D1F0_phys_0_eng_3_engtype_VideoEncode", 41.0),
        s("pid_88_luid_0x00000000_0x0000D1F0_phys_0_eng_1_engtype_Copy", 3.0),
    ];
    // The 3D engine has 30 + 25 = 55; that is the busiest.
    assert_eq!(busiest_engine(&samples), Ok(55.0));
    assert!(busiest_engine(&[]).is_err());
    assert!(busiest_engine(&[s("something else", 10.0)]).is_err());
    // Two processes can add up to a little over 100 for one moment; Task Manager shows 100.
    assert_eq!(busiest_engine(&[s("pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 70.0), s("pid_2_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 40.0)]), Ok(100.0));
}
