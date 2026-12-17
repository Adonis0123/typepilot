//! Shared data contract, decision state machine, storage, and panel view model.
//! Only the resident process mutates State.
mod engine;
pub mod panel_model;
mod store;
pub use engine::*;
pub use store::*;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

pub const MACOS_CHROME: &str = "com.google.Chrome";
pub const WINDOWS_CHROME: &str = "chrome.exe";
pub const CHROME: &str = MACOS_CHROME;
pub const RULES: &str = "rules.json";
pub const STATE: &str = "state.json";

pub fn valid_id(id: &str) -> bool {
    id != "-" && !id.trim().is_empty() && id.len() <= 512 && !id.chars().any(char::is_control)
}

pub(crate) fn valid_day(day: &str) -> bool {
    day.len() == 10
        && day.bytes().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}

pub fn supports_regions(app: &str) -> bool {
    app == MACOS_CHROME || app.eq_ignore_ascii_case(WINDOWS_CHROME)
}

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

impl Target {
    pub fn new(source: impl Into<String>, mode: Option<Mode>) -> Self {
        Self {
            source: source.into(),
            mode,
        }
    }

    pub fn valid_for_platform(&self, allow_mode: bool) -> bool {
        valid_id(&self.source) && (allow_mode || self.mode.is_none())
    }

    /// Encode into a single menu/FFI key. Control characters cannot appear in a
    /// valid source ID, so `\t` separates an optional mode unambiguously.
    pub fn to_key(&self) -> String {
        match self.mode {
            None => self.source.clone(),
            Some(Mode::Native) => format!("{}\tNative", self.source),
            Some(Mode::Latin) => format!("{}\tLatin", self.source),
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        if key.is_empty() || key == "-" {
            return None;
        }
        let (source, mode) = match key.split_once('\t') {
            None => (key, None),
            Some((s, "Native")) => (s, Some(Mode::Native)),
            Some((s, "Latin")) => (s, Some(Mode::Latin)),
            Some(_) => return None,
        };
        valid_id(source).then(|| Self::new(source, mode))
    }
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
    pub(crate) fn target_for(&self, area: Area) -> Option<&Target> {
        match area {
            Area::Address => self.address.as_ref(),
            Area::Page => self.page.as_ref(),
            Area::App | Area::Unknown => None,
        }
        .or(self.target.as_ref())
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
        !self.paused
            && self
                .apps
                .iter()
                .any(|(id, r)| supports_regions(id) && r.regions())
    }
    pub fn regions_for(&self, id: &str) -> bool {
        !self.paused && supports_regions(id) && self.apps.get(id).is_some_and(Rule::regions)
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
