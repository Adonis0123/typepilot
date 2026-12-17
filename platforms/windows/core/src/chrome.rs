//! A foreground-only WinEvent hook watches one Chrome process. UIA never
//! blocks the resident window or subscribes to focus changes on the desktop.
use crate::{
    ffi::*,
    uia::{Automation, RegionCache},
};
use pilot::Area;
use std::{
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};
use win_common::{WindowTarget, window_class_name};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Window {
    top: HWND,
    pid: u32,
}
impl Window {
    fn current(self) -> bool {
        let mut owner = 0;
        unsafe {
            GetForegroundWindow() == self.top
                && GetWindowThreadProcessId(self.top, &mut owner) != 0
                && owner == self.pid
        }
    }

    fn web_child(self, hwnd: HWND) -> bool {
        let mut pid = 0;
        hwnd != 0
            && hwnd != self.top
            && unsafe {
                IsChild(self.top, hwnd) != 0 && GetWindowThreadProcessId(hwnd, &mut pid) != 0
            }
            && pid == self.pid
            && window_class_name(hwnd) == "Chrome_RenderWidgetHostHWND"
    }
}

struct Query {
    window: Window,
    event: Option<HWND>,
    version: u64,
    since: Instant,
    input: Option<u32>,
}

enum Message {
    Query(Query),
    Clear,
}
struct Worker {
    tx: Sender<Message>,
    results: Receiver<(Query, Area)>,
}

impl Worker {
    fn spawn(notify: HWND) -> Option<Self> {
        let (tx, rx) = mpsc::channel();
        let (reports, results) = mpsc::channel();
        thread::Builder::new()
            .name("tp-chrome-uia".into())
            .spawn(move || {
                let mut client = None;
                let mut cache = RegionCache::default();
                'worker: while let Ok(message) = rx.recv() {
                    let Message::Query(mut q) = message else {
                        cache = RegionCache::default();
                        continue;
                    };
                    if q.event.is_some() {
                        // Coalesce one burst without extending the deadline for every event.
                        let deadline = Instant::now() + Duration::from_millis(6);
                        while let Ok(m) =
                            rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
                        {
                            match m {
                                Message::Clear => {
                                    cache = RegionCache::default();
                                    continue 'worker;
                                }
                                Message::Query(new) => {
                                    q = new;
                                    if q.event.is_none() || Instant::now() >= deadline {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    if !q.window.current() {
                        continue;
                    }
                    let area = if q.event.is_some_and(|h| q.window.web_child(h)) {
                        Some(Area::Page)
                    } else {
                        if client.is_none() {
                            client = Automation::new();
                        }
                        client
                            .as_ref()
                            .and_then(|ui| ui.focused(q.window.top, q.window.pid, &mut cache))
                    };
                    if let Some(area) = area
                        && q.window.current()
                    {
                        if reports.send((q, area)).is_err() {
                            break;
                        }
                        unsafe {
                            PostMessageW(notify, WM_APP_CHROME_AREA, 0, 0);
                        }
                    }
                }
            })
            .ok()?;
        Some(Self { tx, results })
    }
}

pub struct ChromeRegionWatcher {
    notify: HWND,
    worker: Option<Worker>,
    window: Option<Window>,
    hook: HWINEVENTHOOK,
    version: u64,
}

impl ChromeRegionWatcher {
    pub fn new(notify: HWND) -> Self {
        Self {
            notify,
            worker: None,
            window: None,
            hook: 0,
            version: 0,
        }
    }

    pub fn enter(&mut self, target: &WindowTarget, callback: WinEventProc) {
        let window = Window {
            top: target.top_hwnd,
            pid: target.pid,
        };
        if self.window != Some(window) {
            self.leave_chrome();
        }
        self.window = Some(window);
        if self.hook == 0 {
            self.hook = unsafe {
                SetWinEventHook(
                    EVENT_OBJECT_FOCUS,
                    EVENT_OBJECT_FOCUS,
                    0,
                    callback,
                    window.pid,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            };
        }
        self.query(window, None);
    }

    pub fn focus(&mut self, hook: HWINEVENTHOOK, hwnd: HWND) {
        if let Some(w) = self.window
            && hook != 0
            && self.hook == hook
            && w.current()
            && (hwnd == w.top || unsafe { IsChild(w.top, hwnd) != 0 })
        {
            self.query(w, Some(hwnd));
        }
    }

    fn query(&mut self, window: Window, event: Option<HWND>) {
        self.version = self.version.wrapping_add(1);
        if self.worker.is_none() {
            self.worker = Worker::spawn(self.notify);
        }
        let query = Query {
            window,
            event,
            version: self.version,
            since: Instant::now(),
            input: last_input_time(),
        };
        if let Some(w) = &self.worker
            && w.tx.send(Message::Query(query)).is_err()
        {
            self.worker = None;
        }
    }

    pub fn take_area(&self) -> Option<Area> {
        let (q, area) = self.worker.as_ref()?.results.try_iter().last()?;
        if self.version != q.version || self.window != Some(q.window) || !q.window.current() {
            return None;
        }
        // A late provider must not undo a user's input while the query was in flight.
        if q.since.elapsed() > Duration::from_millis(50)
            && (q.input.is_none() || q.input != last_input_time())
        {
            return None;
        }
        Some(area)
    }

    pub fn leave_chrome(&mut self) {
        if self.window.take().is_none() {
            return;
        }
        self.version = self.version.wrapping_add(1);
        if self.hook != 0 {
            unsafe {
                UnhookWinEvent(self.hook);
            }
            self.hook = 0;
        }
        if let Some(w) = &self.worker {
            let _ = w.tx.send(Message::Clear);
        }
    }

    pub fn shutdown(&mut self) {
        self.leave_chrome();
        self.worker = None;
    }
}
