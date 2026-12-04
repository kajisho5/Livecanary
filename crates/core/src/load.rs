//! How busy the PC is: what it sends and receives, and how much of the CPU, the GPU and the
//! memory is in use. Read from the operating system every few seconds and kept for 30 minutes,
//! in memory only. Nothing is measured by sending anything: the operating system's own counts
//! are read.
//!
//! The operating system gives running totals (bytes sent so far, CPU time so far). A rate needs
//! two readings, so every point is made from a reading and the one before it. A value that
//! cannot be worked out honestly (the first reading, a gap, a total that went backwards) is
//! left empty, never guessed and never drawn as zero.

use serde::Serialize;
use std::collections::VecDeque;

/// How often the app reads. The same as the app's look at the PC.
pub const EVERY_SECONDS: u32 = 5;
/// 30 minutes of readings, and the one that starts them.
pub const KEEP_POINTS: usize = 361;
/// Two readings further apart than this (the PC slept, the app was busy) give no rate.
const MAX_GAP_MS: u64 = 30_000;
/// Two readings closer than this give no rate: the division would be too rough.
const MIN_GAP_MS: u64 = 1_000;

/// The running totals of one network interface, as the operating system gives them.
#[derive(Clone, Debug, PartialEq)]
pub struct Interface {
    pub name: String,
    pub sent: u64,
    pub received: u64,
}

/// CPU time so far, in the operating system's own units. `total` includes `idle`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CpuTimes {
    pub idle: u64,
    pub total: u64,
}

/// One reading. Each part is either what the operating system gave or why it could not be read.
#[derive(Clone, Debug)]
pub struct Reading {
    /// A clock that only goes forward, in milliseconds. Used for the time between readings.
    pub at_ms: u64,
    /// Local time, RFC 3339, for the time axis on screen.
    pub time: String,
    pub network: Result<Vec<Interface>, String>,
    pub cpu: Result<CpuTimes, String>,
    /// Percent, already a rate (the operating system works it out between two of its readings).
    pub gpu: Result<f64, String>,
    /// Percent of physical memory in use.
    pub memory: Result<f64, String>,
}

/// One point on the graphs. An empty value means "not known for this moment".
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Point {
    pub at: String,
    /// Megabits per second.
    pub sending: Option<f64>,
    pub receiving: Option<f64>,
    /// Percent.
    pub cpu: Option<f64>,
    pub gpu: Option<f64>,
    pub memory: Option<f64>,
}

/// Why a number is missing now, or how it is read. Shown under the graph.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Notes {
    pub network: Option<String>,
    pub cpu: Option<String>,
    pub gpu: Option<String>,
    pub memory: Option<String>,
}

/// What the window gets.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct LoadView {
    pub every_seconds: u32,
    pub points: Vec<Point>,
    /// Why the newest value of each number is missing, if it is.
    pub missing: Notes,
    /// True where the memory value is worked out from parts the OS gives, not given as a
    /// percentage by the OS itself (macOS). The window then says "about".
    pub memory_approximate: bool,
}

#[derive(Debug, Default)]
pub struct Load {
    points: VecDeque<Point>,
    last: Option<Reading>,
    missing: Notes,
    memory_approximate: bool,
}

impl Load {
    pub fn new(memory_approximate: bool) -> Self {
        Load { memory_approximate, ..Load::default() }
    }

    /// Adds a reading. The first reading only starts the totals and adds no point.
    pub fn add(&mut self, reading: Reading) {
        if let Some(last) = &self.last {
            let (point, missing) = point_between(last, &reading);
            self.points.push_back(point);
            while self.points.len() > KEEP_POINTS {
                self.points.pop_front();
            }
            self.missing = missing;
        } else {
            self.missing = Notes {
                network: reading.network.as_ref().err().cloned(),
                cpu: reading.cpu.as_ref().err().cloned(),
                gpu: reading.gpu.as_ref().err().cloned(),
                memory: reading.memory.as_ref().err().cloned(),
            };
        }
        self.last = Some(reading);
    }

    pub fn view(&self) -> LoadView {
        LoadView {
            every_seconds: EVERY_SECONDS,
            points: self.points.iter().cloned().collect(),
            missing: self.missing.clone(),
            memory_approximate: self.memory_approximate,
        }
    }
}

/// The point for the time between two readings, and why any value of it is missing.
pub fn point_between(before: &Reading, now: &Reading) -> (Point, Notes) {
    let mut missing = Notes::default();
    let gap_ms = now.at_ms.saturating_sub(before.at_ms);
    let gap_ok = (MIN_GAP_MS..=MAX_GAP_MS).contains(&gap_ms);
    let seconds = gap_ms as f64 / 1000.0;

    let (sending, receiving) = match (&before.network, &now.network) {
        (_, Err(why)) => {
            missing.network = Some(why.clone());
            (None, None)
        }
        (Err(_), Ok(_)) => {
            missing.network = Some("the previous reading of the network failed".into());
            (None, None)
        }
        (Ok(a), Ok(b)) if gap_ok => match moved(a, b) {
            Ok((sent, received)) => (Some(megabits(sent, seconds)), Some(megabits(received, seconds))),
            Err(why) => {
                missing.network = Some(why);
                (None, None)
            }
        },
        _ => {
            missing.network = Some(gap_note(gap_ms));
            (None, None)
        }
    };

    let cpu = match (&before.cpu, &now.cpu) {
        (_, Err(why)) => {
            missing.cpu = Some(why.clone());
            None
        }
        (Err(_), Ok(_)) => {
            missing.cpu = Some("the previous reading of the CPU failed".into());
            None
        }
        (Ok(a), Ok(b)) if gap_ok => match busy_percent(a, b) {
            Ok(p) => Some(p),
            Err(why) => {
                missing.cpu = Some(why);
                None
            }
        },
        _ => {
            missing.cpu = Some(gap_note(gap_ms));
            None
        }
    };

    let gpu = percent(&now.gpu, &mut missing.gpu);
    let memory = percent(&now.memory, &mut missing.memory);

    (Point { at: now.time.clone(), sending, receiving, cpu, gpu, memory }, missing)
}

fn gap_note(gap_ms: u64) -> String {
    format!("the two readings were {:.1} seconds apart, too far apart or too close to give a rate", gap_ms as f64 / 1000.0)
}

fn megabits(bytes: u64, seconds: f64) -> f64 {
    bytes as f64 * 8.0 / seconds / 1_000_000.0
}

/// Bytes sent and received between two readings, summed over the interfaces seen in both.
/// A total that went backwards (the interface was reset) gives no answer: the bytes in
/// between are not known.
pub fn moved(before: &[Interface], now: &[Interface]) -> Result<(u64, u64), String> {
    let mut sent = 0u64;
    let mut received = 0u64;
    let mut common = 0usize;
    for b in now {
        let Some(a) = before.iter().find(|a| a.name == b.name) else { continue };
        if b.sent < a.sent || b.received < a.received {
            return Err(format!("the running total of {} went backwards (the interface was probably reset)", b.name));
        }
        sent += b.sent - a.sent;
        received += b.received - a.received;
        common += 1;
    }
    if common == 0 {
        return Err("no network interface was seen in both readings".into());
    }
    Ok((sent, received))
}

/// The share of CPU time that was not idle between two readings.
pub fn busy_percent(before: &CpuTimes, now: &CpuTimes) -> Result<f64, String> {
    if now.total < before.total || now.idle < before.idle {
        return Err("the CPU time totals went backwards".into());
    }
    let total = now.total - before.total;
    let idle = now.idle - before.idle;
    if total == 0 || idle > total {
        return Err("the CPU time totals did not move in a way that gives a share".into());
    }
    Ok((1.0 - idle as f64 / total as f64) * 100.0)
}

fn percent(value: &Result<f64, String>, missing: &mut Option<String>) -> Option<f64> {
    match value {
        Ok(v) if v.is_finite() && (0.0..=100.0).contains(v) => Some(*v),
        Ok(v) => {
            *missing = Some(format!("the operating system gave {v}, which is not a percentage"));
            None
        }
        Err(why) => {
            *missing = Some(why.clone());
            None
        }
    }
}

/// The GPU's use as Windows Task Manager shows it: the busiest engine. Each value is one
/// process on one engine; the engine is named by the instance name without the process part
/// (`pid_<n>_luid_<a>_<b>_phys_<n>_eng_<n>_engtype_<type>`).
pub fn busiest_engine(samples: &[(String, f64)]) -> Result<f64, String> {
    let mut engines: Vec<(&str, f64)> = Vec::new();
    for (name, value) in samples {
        let Some(start) = name.find("luid_") else { continue };
        let engine = &name[start..];
        let engine = engine.find("_engtype").map_or(engine, |end| &engine[..end]);
        match engines.iter_mut().find(|(e, _)| *e == engine) {
            Some((_, sum)) => *sum += value,
            None => engines.push((engine, *value)),
        }
    }
    let busiest = engines.iter().map(|(_, v)| *v).fold(None, |m: Option<f64>, v| Some(m.map_or(v, |m| m.max(v))));
    match busiest {
        Some(v) => Ok(v.clamp(0.0, 100.0)),
        None => Err("Windows listed no GPU engine".into()),
    }
}
