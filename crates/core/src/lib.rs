//! Livecanary core: everything here only reads. The one connection is `release`, which asks
//! GitHub whether there is a newer version and sends nothing about the PC.
//!
//! The flow is always: probe (collect facts) -> judge (rules, changes, incidents) -> report.
//! A fact is either confirmed, with a note on how it was checked, or unknown. Unknown facts are
//! never guessed.

pub mod audio;
pub mod crash;
pub mod facts;
pub mod load;
pub mod monitor;
pub mod obsconfig;
pub mod obslog;
pub mod osprobe;
pub mod probe;
pub mod release;
pub mod report;
pub mod rules;
pub mod selfcheck;
pub mod snapshot;
pub mod statusfile;
pub mod store;
pub mod text;
pub mod timeline;
pub mod update;
