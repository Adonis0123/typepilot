//! One pending operation belongs to a single window and scene. A killed
//! Win32 timer may already be in the queue, so each arm has a fresh id.
use crate::ffi::*;
use pilot::{Area, Engine, Request, Target};
use std::{
    collections::{BTreeMap, BTreeSet},
    ptr,
    time::Instant,
};
use win_common::{WindowTarget, list_input_sources, today_iso};

const SETTLE_MS: u32 = 35;

enum Check {
    // A layout request is asynchronous. Apply a mode only after observing the requested source.
    Layout(Request),
    // An immediate IME read can reflect a transient value. The second read is read-only.
    Mode(Request),
    // Windows can propagate a previous mode after app or Chrome focus changes.
    Activation(Area, Target),
}

struct Pending {
    window: WindowTarget,
    check: Check,
    input: Option<u32>,
}

pub struct Switcher {
    hwnd: HWND,
    timer: usize,
    pending: Option<Pending>,
    start: Instant,
    pub sources: BTreeMap<String, String>,
    pub modes: BTreeSet<String>,
}

impl Switcher {
    pub fn new(hwnd: HWND) -> Self {
        let (sources, modes) = list_input_sources();
        Self {
            hwnd,
            timer: 1,
            pending: None,
            start: Instant::now(),
            sources,
            modes,
        }
    }

    pub fn refresh(&mut self) {
        let (sources, modes) = list_input_sources();
        if !sources.is_empty() {
            self.sources = sources;
            self.modes = modes;
        }
    }

    fn complete(&self, engine: &mut Engine, request: Request, accepted: bool, actual: Target) {
        engine.complete(
            request.epoch,
            accepted,
            actual,
            &today_iso(),
            self.start.elapsed(),
        );
    }

    fn take(&mut self) -> Option<Pending> {
        let p = self.pending.take()?;
        unsafe {
            KillTimer(self.hwnd, self.timer);
        }
        Some(p)
    }

    // A rapid departure or new user input ends the confirmation window.
    // Only a write whose first read matched is eligible for completion.
    pub fn cancel(&mut self, engine: &mut Engine) {
        if let Some(p) = self.take() {
            match p.check {
                Check::Mode(req) => self.complete(engine, req.clone(), true, req.target),
                Check::Layout(req) => engine.interrupted(req.epoch),
                Check::Activation(..) => {}
            }
        }
    }

    fn arm(
        &mut self,
        engine: &mut Engine,
        window: &WindowTarget,
        input: Option<u32>,
        check: Check,
    ) {
        self.timer = self.timer.wrapping_add(1).max(2);
        self.pending = Some(Pending {
            window: window.clone(),
            check,
            input,
        });
        if unsafe { SetTimer(self.hwnd, self.timer, SETTLE_MS, ptr::null()) } == 0 {
            self.confirm(engine, self.timer);
        }
    }

    pub fn leave(&mut self, engine: &mut Engine, window: &WindowTarget) {
        self.cancel(engine);
        let departure = window.read(&self.modes);
        engine.leave(departure, self.start.elapsed());
    }

    pub fn enter(&mut self, engine: &mut Engine, window: &WindowTarget, area: Area) {
        if engine.is_visiting(&window.app_id, area) || !window.is_current() {
            return;
        }
        self.cancel(engine);
        let input = last_input_time();
        let Some(current) = window.read(&self.modes) else {
            return;
        };
        if !self.sources.contains_key(&current.source) {
            self.refresh();
        }
        let Some(req) = engine.enter(&window.app_id, area, current.clone(), self.start.elapsed())
        else {
            if current.mode.is_some() && engine.current_preference() == Some(&current) {
                self.arm(engine, window, input, Check::Activation(area, current));
            }
            return;
        };
        if !self.sources.contains_key(&req.target.source) {
            self.refresh();
        }
        if !self.sources.contains_key(&req.target.source) {
            engine.unavailable(req.epoch);
        } else if current.source == req.target.source {
            self.set_mode(engine, window, input, req, current);
        } else if window.request_source(&req.target.source) {
            self.arm(engine, window, input, Check::Layout(req));
        } else if window.is_current() {
            self.complete(engine, req, false, current);
        } else {
            engine.invalidate();
        }
    }

    fn set_mode(
        &mut self,
        engine: &mut Engine,
        window: &WindowTarget,
        input: Option<u32>,
        req: Request,
        before: Target,
    ) {
        if before == req.target {
            self.complete(engine, req, true, before);
            return;
        }
        let ok = window.apply_mode(&req.target);
        if !window.is_current() {
            engine.invalidate();
            return;
        }
        let actual = window.read(&self.modes).unwrap_or(before);
        if ok && actual == req.target {
            self.arm(engine, window, input, Check::Mode(req));
        } else {
            self.complete(engine, req, false, actual);
        }
    }

    pub fn confirm(&mut self, engine: &mut Engine, id: usize) {
        if id != self.timer {
            return;
        }
        let Some(Pending {
            window,
            check,
            input,
        }) = self.take()
        else {
            return;
        };
        let unchanged = window.is_current() && input.is_some() && input == last_input_time();
        match check {
            Check::Mode(req) => {
                let actual = if unchanged {
                    window.read(&self.modes)
                } else {
                    Some(req.target.clone())
                };
                self.complete(
                    engine,
                    req.clone(),
                    actual.is_some(),
                    actual.unwrap_or(req.target),
                );
            }
            Check::Layout(req) => {
                if !unchanged {
                    engine.interrupted(req.epoch);
                    return;
                }
                let Some(actual) = window.read(&self.modes) else {
                    self.complete(engine, req, false, Target::from(""));
                    return;
                };
                if actual.source == req.target.source && input == last_input_time() {
                    self.set_mode(engine, &window, input, req, actual);
                } else {
                    self.complete(engine, req, false, actual);
                }
            }
            Check::Activation(area, expected) => {
                if unchanged
                    && engine.is_visiting(&window.app_id, area)
                    && engine.current_preference() == Some(&expected)
                    && let Some(current) = window.read(&self.modes)
                    && current.source == expected.source
                    && current != expected
                    && input == last_input_time()
                {
                    engine.invalidate();
                    if let Some(req) =
                        engine.enter(&window.app_id, area, current.clone(), self.start.elapsed())
                    {
                        self.set_mode(engine, &window, input, req, current);
                    }
                }
            }
        }
    }
}
