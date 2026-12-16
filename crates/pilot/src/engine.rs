use super::{CHROME, Rules, State, Target};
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
    correction: Option<(Target, Duration, String)>,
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
    // A preference edit for another app must not erase this visit's manual override.
    pub fn replace_rules(&mut self, next: Rules) {
        let changed = self.rules.paused != next.paused
            || self.visit.as_ref().is_some_and(|v| {
                let app = self.rules.apps.get(&v.app);
                app != next.apps.get(&v.app)
                    || (app.is_none_or(|r| r.target.is_none()) && self.rules.fixed != next.fixed)
            });
        if changed {
            self.invalidate();
        }
        self.rules = next;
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
        if self.pending.is_some() {
            return;
        }
        let Some(v) = self.visit.as_mut() else { return };
        if *current == v.baseline {
            return;
        }
        if let Some((before, at, day)) = v.correction.take()
            && now.saturating_sub(at) <= Duration::from_secs(5)
            && *current == before
        {
            let c = self.state.counts(&day, &v.app);
            c.corrections = c.corrections.saturating_add(1);
            self.dirty = true;
        }
    }

    pub fn enter(
        &mut self,
        app: &str,
        area: Area,
        current: Target,
        now: Duration,
    ) -> Option<Request> {
        let area = if app == CHROME && self.rules.regions() {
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
        self.observed(&current, now);
        if let Some(v) = self.visit.take()
            && self.pending.is_none()
            && v.learn
            && v.baseline != current
        {
            self.state.remembered.insert(v.app, current.clone());
            self.dirty = true;
        }
        self.invalidate();
        let rule = self.rules.apps.get(app);
        if app.is_empty()
            || area == Area::Unknown
            || self.rules.paused
            || rule.is_some_and(|r| r.ignored)
        {
            return None;
        }
        let fixed = rule
            .and_then(|r| match area {
                Area::Address => r.address.as_ref(),
                Area::Page => r.page.as_ref(),
                Area::App | Area::Unknown => None,
            })
            .or_else(|| rule.and_then(|r| r.target.as_ref()))
            .or(self.rules.fixed.as_ref());
        self.visit = Some(Visit {
            app: app.into(),
            area,
            baseline: current.clone(),
            learn: fixed.is_none(),
            correction: None,
        });
        let target = fixed.or_else(|| self.state.remembered.get(app))?;
        if *target == current {
            return None;
        }
        self.pending = Some(Pending {
            before: current,
            target: target.clone(),
        });
        Some(Request {
            epoch: self.epoch,
            target: target.clone(),
        })
    }

    // No request reached the OS. The original baseline still distinguishes a
    // new manual choice from an unchanged, temporarily missing source.
    pub fn unavailable(&mut self, epoch: u64) {
        if self.epoch == epoch {
            self.pending = None;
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
        let c = self.state.counts(day, &v.app);
        if accepted && actual == p.target {
            c.switches = c.switches.saturating_add(1);
            v.correction = Some((p.before, now, day.into()));
        } else {
            c.failures = c.failures.saturating_add(1);
            v.learn = false;
        }
        v.baseline = actual;
        self.dirty = true;
    }
}
