use super::{Rules, State, Target, WINDOWS_CHROME, valid_day, valid_id};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    App,
    Address,
    Page,
    Unknown,
}

#[derive(Debug)]
struct Visit {
    app: String,
    area: Area,
    baseline: Target,
    learn: bool,
    last_switch: Option<CompletedSwitch>,
}

#[derive(Debug)]
struct CompletedSwitch {
    before: Target,
    at: Duration,
    day: String,
}

#[derive(Debug)]
struct Pending {
    before: Target,
    target: Target,
}

/// Main-thread owned. The epoch also applies to delayed helper-window replies.
#[derive(Default)]
pub struct Engine {
    pub rules: Rules,
    pub state: State,
    visit: Option<Visit>,
    pending: Option<Pending>,
    epoch: u64,
    dirty: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub epoch: u64,
    pub target: Target,
}

impl Engine {
    pub fn new(rules: Rules, state: State) -> Self {
        Self {
            rules,
            state,
            ..Default::default()
        }
    }
    /// Only cancel platform work when this edit invalidates the active visit.
    pub fn replace_rules(&mut self, next: Rules) -> bool {
        let changed = self.rules.paused != next.paused
            || self.visit.as_ref().is_some_and(|v| {
                let app = self.rules.apps.get(&v.app);
                app != next.apps.get(&v.app)
                    || (app.and_then(|r| r.target_for(v.area)).is_none()
                        && self.rules.fixed != next.fixed)
            });
        if changed {
            self.invalidate();
        }
        self.rules = next;
        changed
    }

    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }
    pub fn invalidate(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.visit = None;
        self.pending = None;
    }

    /// Active input changes are evidence of corrections, never a reason to switch.
    pub fn observed(&mut self, current: &Target, now: Duration) {
        if self.pending.is_some() || !valid_id(&current.source) {
            return;
        }
        let Some(v) = self.visit.as_mut() else { return };
        if *current == v.baseline {
            return;
        }
        if let Some(switch) = v.last_switch.take()
            && now.saturating_sub(switch.at) <= Duration::from_secs(5)
            && *current == switch.before
            && valid_day(&switch.day)
        {
            let c = self.state.counts(&switch.day, &v.app);
            c.corrections = c.corrections.saturating_add(1);
            self.dirty = true;
        }
    }

    pub fn is_visiting(&self, app: &str, area: Area) -> bool {
        self.visit
            .as_ref()
            .is_some_and(|v| v.app == app && v.area == area)
    }

    pub fn current_preference(&self) -> Option<&Target> {
        let v = self.visit.as_ref()?;
        self.rules
            .apps
            .get(&v.app)
            .and_then(|r| r.target_for(v.area))
            .or(self.rules.fixed.as_ref())
            .or_else(|| self.state.remembered.get(&v.app))
    }

    /// End a visit even when the next window cannot supply an input state.
    pub fn leave(&mut self, departed: Option<Target>, now: Duration) {
        if let Some(dep) = departed.as_ref().filter(|t| valid_id(&t.source)) {
            self.observed(dep, now);
        }
        if let Some(v) = self.visit.take()
            && self.pending.is_none()
            && v.learn
            && let Some(dep) = departed.filter(|t| valid_id(&t.source))
            && v.baseline != dep
        {
            self.state.remembered.insert(v.app, dep);
            self.dirty = true;
        }
        self.invalidate();
    }

    /// Convenience wrapper for platforms with a single global input state (macOS default).
    pub fn enter(
        &mut self,
        app: &str,
        area: Area,
        current: Target,
        now: Duration,
    ) -> Option<Request> {
        let departed = current.clone();
        self.enter_with_departure(app, area, Some(departed), current, now)
    }

    /// Transition to a new scene when the departing window's state may differ from
    /// (or be unreadable compared with) the newly focused window's initial state.
    pub fn enter_with_departure(
        &mut self,
        app: &str,
        area: Area,
        departed: Option<Target>,
        entered: Target,
        now: Duration,
    ) -> Option<Request> {
        let area = if self.rules.regions_for(app) {
            area
        } else {
            Area::App
        };
        if self
            .visit
            .as_ref()
            .is_some_and(|v| v.app == app && (v.area == area || area == Area::Unknown))
        {
            return None;
        }
        // Address and web content share one Windows IME. Undo only our own
        // temporary change, never learn it or carry it across window visits.
        let restore = self
            .visit
            .as_ref()
            .filter(|v| {
                app == WINDOWS_CHROME
                    && area == Area::Page
                    && v.app == app
                    && v.area == Area::Address
                    && entered == v.baseline
                    && departed.as_ref() == Some(&v.baseline)
            })
            .and_then(|v| v.last_switch.as_ref())
            .map(|s| s.before.clone());
        self.leave(departed, now);
        let rule = self.rules.apps.get(app);
        if !valid_id(app)
            || !valid_id(&entered.source)
            || area == Area::Unknown
            || self.rules.paused
            || rule.is_some_and(|r| r.ignored)
        {
            return None;
        }
        let fixed = rule
            .and_then(|r| r.target_for(area))
            .or(self.rules.fixed.as_ref());
        self.visit = Some(Visit {
            app: app.into(),
            area,
            baseline: entered.clone(),
            learn: fixed.is_none(),
            last_switch: None,
        });
        let target = self.current_preference().or(restore.as_ref())?.clone();
        if target == entered {
            return None;
        }
        self.pending = Some(Pending {
            before: entered,
            target: target.clone(),
        });
        Some(Request {
            epoch: self.epoch,
            target,
        })
    }

    // No request reached the OS. The original baseline still distinguishes a
    // new manual choice from an unchanged, temporarily missing source.
    pub fn unavailable(&mut self, epoch: u64) {
        if self.epoch == epoch {
            self.pending = None;
        }
    }

    /// A posted OS request can still land after focus or user input changed.
    /// Keep the visit to respect a manual override, but don't learn from it.
    pub fn interrupted(&mut self, epoch: u64) {
        if self.epoch == epoch
            && self.pending.take().is_some()
            && let Some(v) = self.visit.as_mut()
        {
            v.learn = false;
        }
    }

    pub fn complete(
        &mut self,
        epoch: u64,
        accepted: bool,
        actual: Target,
        day: &str,
        now: Duration,
    ) {
        if self.epoch != epoch {
            return;
        }
        let (Some(p), Some(v)) = (self.pending.take(), self.visit.as_mut()) else {
            return;
        };
        let actual_valid = valid_id(&actual.source);
        let succeeded = accepted && actual_valid && actual == p.target;
        if succeeded {
            v.last_switch = Some(CompletedSwitch {
                before: p.before,
                at: now,
                day: day.into(),
            });
        } else {
            v.learn = false;
        }
        if valid_day(day) {
            let c = self.state.counts(day, &v.app);
            if succeeded {
                c.switches = c.switches.saturating_add(1);
            } else {
                c.failures = c.failures.saturating_add(1);
            }
            self.dirty = true;
        }
        if actual_valid {
            v.baseline = actual;
        }
    }
}
