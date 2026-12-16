//! Shared data contract. Only the resident process mutates State.
mod engine;
mod store;
pub use engine::*;
pub use store::*;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub const CHROME: &str = "com.google.Chrome";
pub const RULES: &str = "rules.json";
pub const STATE: &str = "state.json";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Native,
    Latin,
}

impl From<&str> for Target {
    fn from(source: &str) -> Self {
        Self {
            source: source.into(),
            mode: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rule {
    pub ignored: bool,
    pub target: Option<Target>,
    pub address: Option<Target>,
    pub page: Option<Target>,
}
impl Rule {
    pub fn regions(&self) -> bool {
        !self.ignored && (self.address.is_some() || self.page.is_some())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rules {
    pub paused: bool,
    pub fixed: Option<Target>,
    pub seconds: f64,
    pub apps: HashMap<String, Rule>,
}
impl Default for Rules {
    fn default() -> Self {
        Self {
            paused: false,
            fixed: None,
            seconds: 1.6,
            apps: HashMap::new(),
        }
    }
}
impl Rules {
    pub fn regions(&self) -> bool {
        !self.paused && self.apps.get(CHROME).is_some_and(Rule::regions)
    }
    pub fn set_app(&mut self, id: &str, rule: Rule) {
        if rule == Rule::default() {
            self.apps.remove(id);
        } else {
            self.apps.insert(id.to_owned(), rule);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Counts {
    pub switches: u64,
    pub corrections: u64,
    pub failures: u64,
}
impl Counts {
    pub fn estimate(self, seconds: f64) -> f64 {
        self.switches.saturating_sub(self.corrections) as f64 * seconds
    }
    pub fn combine(&mut self, other: &Self) {
        self.switches = self.switches.saturating_add(other.switches);
        self.corrections = self.corrections.saturating_add(other.corrections);
        self.failures = self.failures.saturating_add(other.failures);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct State {
    pub remembered: HashMap<String, Target>,
    pub days: BTreeMap<String, HashMap<String, Counts>>,
}
impl State {
    pub fn totals(&self, day: Option<&str>) -> Counts {
        let mut sum = Counts::default();
        for (date, apps) in &self.days {
            if day.is_none_or(|d| d == date) {
                for c in apps.values() {
                    sum.combine(c);
                }
            }
        }
        sum
    }
    fn counts(&mut self, day: &str, app: &str) -> &mut Counts {
        self.days
            .entry(day.into())
            .or_default()
            .entry(app.into())
            .or_default()
    }
}
