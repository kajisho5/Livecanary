//! Rules turn confirmed facts into findings. A rule is data only: it cannot run anything.
//! Every rule must name its sources and the date they were last checked.

use crate::facts::FactSheet;
use crate::text::Text;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Info,
    Warn,
    Critical,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Pillar {
    Compat,
    Settings,
    /// Shown in the "Early signs" row: something that went wrong recently and may again.
    Signs,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Eq,
    Ne,
    In,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Condition {
    pub fact: String,
    pub op: Op,
    pub value: Value,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub id: String,
    pub pillar: Pillar,
    /// "windows", "macos" or "any".
    pub os: String,
    /// OBS versions this applies to, in semver range form. Absent means any.
    #[serde(default)]
    pub obs: Option<String>,
    /// All conditions must hold. A condition on a fact that is not confirmed never holds.
    pub when: Vec<Condition>,
    pub level: Level,
    pub title: Text,
    pub message: Text,
    #[serde(default)]
    pub fix: Vec<Text>,
    /// Name of a settings screen the app may open for the user. The app keeps its own fixed list.
    #[serde(default)]
    pub open: Option<String>,
    /// A fact that holds a list of names (devices) this finding is about. Shown with it.
    #[serde(default)]
    pub names: Option<String>,
    pub sources: Vec<String>,
    /// Date the sources were last checked, `YYYY-MM-DD`.
    pub checked: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Finding {
    pub rule_id: String,
    pub pillar: Pillar,
    pub level: Level,
    pub title: Text,
    pub message: Text,
    pub fix: Vec<Text>,
    pub open: Option<String>,
    /// The devices this is about, when the rule names a fact that lists them.
    #[serde(default)]
    pub names: Vec<String>,
    pub sources: Vec<String>,
    pub checked: String,
    /// The rule's sources were checked more than a year ago and should be looked at again.
    pub stale: bool,
}

const BUNDLED: &[&str] = &[
    include_str!("../../../rules/win-usb-selective-suspend.json"),
    include_str!("../../../rules/win-usb-selective-suspend-hidden.json"),
    include_str!("../../../rules/win-usb-selective-suspend-absent.json"),
    include_str!("../../../rules/win-audio-enhancements-on.json"),
    include_str!("../../../rules/win-audio-exclusive-priority.json"),
    include_str!("../../../rules/win-audio-exclusive-allowed.json"),
    include_str!("../../../rules/win-communications-ducking.json"),
    include_str!("../../../rules/obs-recording-mp4.json"),
    include_str!("../../../rules/obs-not-admin.json"),
    include_str!("../../../rules/obs-stream-dropped-frames.json"),
    include_str!("../../../rules/win-wifi-default-route.json"),
    include_str!("../../../rules/win-update-restart-pending.json"),
    include_str!("../../../rules/win-unclean-restart.json"),
];

pub fn bundled() -> Vec<Rule> {
    BUNDLED.iter().map(|text| serde_json::from_str(text).expect("bundled rules are checked by tests")).collect()
}

/// Newest `checked` date among the rules.
pub fn rules_date(rules: &[Rule]) -> Option<String> {
    rules.iter().map(|r| r.checked.clone()).max()
}

/// Problems that make a rule unacceptable. Used by tests and by the rule check in CI.
pub fn validate(rule: &Rule) -> Vec<String> {
    let mut problems = Vec::new();
    if rule.sources.is_empty() || rule.sources.iter().any(|s| !s.starts_with("https://")) {
        problems.push("every rule needs at least one https source".to_string());
    }
    if chrono::NaiveDate::parse_from_str(&rule.checked, "%Y-%m-%d").is_err() {
        problems.push("checked must be a date like 2026-12-04".to_string());
    }
    if !matches!(rule.os.as_str(), "windows" | "macos" | "any") {
        problems.push("os must be windows, macos or any".to_string());
    }
    if let Some(range) = &rule.obs {
        if semver::VersionReq::parse(range).is_err() {
            problems.push("obs must be a version range like >=33.0.0, <34.0.0".to_string());
        }
    }
    if rule.when.is_empty() {
        problems.push("a rule needs at least one condition".to_string());
    }
    for text in [&rule.title, &rule.message].into_iter().chain(rule.fix.iter()) {
        if text.en.trim().is_empty() || text.ja.trim().is_empty() {
            problems.push("every text needs both en and ja".to_string());
            break;
        }
    }
    if rule.level == Level::Critical && rule.pillar == Pillar::Settings && rule.sources.len() < 2 {
        problems.push("a critical settings rule needs two sources".to_string());
    }
    problems
}

fn holds(cond: &Condition, sheet: &FactSheet) -> bool {
    let Some(actual) = sheet.get(&cond.fact) else { return false };
    match cond.op {
        Op::Eq => actual == &cond.value,
        Op::Ne => actual != &cond.value,
        Op::In => cond.value.as_array().is_some_and(|list| list.contains(actual)),
    }
}

fn obs_matches(range: &Option<String>, sheet: &FactSheet) -> bool {
    let Some(range) = range else { return true };
    let Ok(req) = semver::VersionReq::parse(range) else { return false };
    let Some(version) = sheet.get_str("obs.version") else { return false };
    let padded = if version.matches('.').count() == 1 { format!("{version}.0") } else { version.to_string() };
    semver::Version::parse(&padded).is_ok_and(|v| req.matches(&v))
}

/// The rules for this system that could not be judged: a fact they depend on was not confirmed,
/// and no confirmed fact already rules them out. Such a rule did not find anything, but it did
/// not clear anything either.
pub fn undecided(rules: &[Rule], sheet: &FactSheet) -> Vec<String> {
    let mut ids = Vec::new();
    for rule in rules {
        if rule.os != "any" && rule.os != sheet.os {
            continue;
        }
        let ruled_out = rule.when.iter().any(|c| sheet.get(&c.fact).is_some() && !holds(c, sheet))
            || (sheet.get_str("obs.version").is_some() && !obs_matches(&rule.obs, sheet));
        if ruled_out {
            continue;
        }
        let missing_fact = rule.when.iter().any(|c| sheet.get(&c.fact).is_none());
        let missing_version = rule.obs.is_some() && sheet.get_str("obs.version").is_none();
        if missing_fact || missing_version {
            ids.push(rule.id.clone());
        }
    }
    ids
}

pub fn evaluate(rules: &[Rule], sheet: &FactSheet, today: chrono::NaiveDate) -> Vec<Finding> {
    let mut findings = Vec::new();
    for rule in rules {
        if rule.os != "any" && rule.os != sheet.os {
            continue;
        }
        if !obs_matches(&rule.obs, sheet) || !rule.when.iter().all(|c| holds(c, sheet)) {
            continue;
        }
        let stale = chrono::NaiveDate::parse_from_str(&rule.checked, "%Y-%m-%d")
            .map(|d| (today - d).num_days() > 365)
            .unwrap_or(true);
        findings.push(Finding {
            rule_id: rule.id.clone(),
            pillar: rule.pillar,
            // A rule nobody has re-checked for a year is shown, but never louder than a caution.
            level: if stale { rule.level.min(Level::Warn) } else { rule.level },
            title: rule.title.clone(),
            message: rule.message.clone(),
            fix: rule.fix.clone(),
            open: rule.open.clone(),
            names: rule
                .names
                .as_ref()
                .and_then(|key| sheet.get(key))
                .and_then(Value::as_array)
                .map(|list| list.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default(),
            sources: rule.sources.clone(),
            checked: rule.checked.clone(),
            stale,
        });
    }
    findings.sort_by_key(|f| std::cmp::Reverse(f.level));
    findings
}
