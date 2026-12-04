use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Read from the system and understood.
    Confirmed,
    /// We tried and could not read it, or could not understand what we read.
    Unknown,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Fact {
    pub value: Value,
    pub status: Status,
    /// How this was checked, or why it could not be.
    pub how: String,
}

impl Fact {
    pub fn confirmed(value: impl Into<Value>, how: &str) -> Fact {
        Fact { value: value.into(), status: Status::Confirmed, how: how.to_string() }
    }

    pub fn not_known(why: &str) -> Fact {
        Fact { value: Value::Null, status: Status::Unknown, how: why.to_string() }
    }

    /// The text value, only if it was confirmed.
    pub fn get_str(&self) -> Option<&str> {
        if self.status == Status::Confirmed { self.value.as_str() } else { None }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Device {
    /// Identifier the operating system gives the device. It can change when the device moves to
    /// another port.
    pub id: String,
    pub name: String,
    pub class: String,
    pub driver_version: Option<String>,
    pub status: Option<String>,
    /// True when the current OBS log names this device as a source.
    pub used_by_obs: bool,
}

/// One audio endpoint as Windows lists it in Sound settings ("Speakers (Nimbus Audio 8)").
/// Only its name and its settings are read. The device itself is never opened.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct AudioEndpoint {
    pub name: String,
    /// "playback" or "recording".
    pub flow: String,
    /// Audio enhancements: "on" or "off" when confirmed, otherwise unknown with the reason.
    pub enhancements: Fact,
    /// Exclusive mode: "off", "allowed" (without priority) or "priority" when confirmed,
    /// otherwise unknown with the reason. Absent in sheets saved by older versions.
    #[serde(default = "not_read_by_this_version")]
    pub exclusive: Fact,
    /// True when the current OBS log names this endpoint.
    pub used_by_obs: bool,
}

fn not_read_by_this_version() -> Fact {
    Fact::not_known("not read by the version of Livecanary that saved this")
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct FactSheet {
    pub taken_at: String,
    pub os: String,
    pub facts: BTreeMap<String, Fact>,
    pub devices: Vec<Device>,
    /// Whether the device list itself could be read.
    pub devices_status: Option<Fact>,
    /// Audio endpoints and their settings (Windows). Absent in sheets saved by older versions.
    #[serde(default)]
    pub audio: Vec<AudioEndpoint>,
    /// Whether the list of audio endpoints could be read. `None` when it was not looked at.
    #[serde(default)]
    pub audio_status: Option<Fact>,
}

impl FactSheet {
    pub fn new(os: &str, taken_at: &str) -> Self {
        FactSheet { taken_at: taken_at.to_string(), os: os.to_string(), ..Default::default() }
    }

    pub fn confirm(&mut self, key: &str, value: impl Into<Value>, how: &str) {
        self.facts.insert(
            key.to_string(),
            Fact { value: value.into(), status: Status::Confirmed, how: how.to_string() },
        );
    }

    pub fn unknown(&mut self, key: &str, why: &str) {
        self.facts.insert(
            key.to_string(),
            Fact { value: Value::Null, status: Status::Unknown, how: why.to_string() },
        );
    }

    /// The value of a fact, only if it was confirmed.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.facts.get(key).filter(|f| f.status == Status::Confirmed).map(|f| &f.value)
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(Value::as_bool)
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Value::as_str)
    }
}
