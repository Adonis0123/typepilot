use pilot::{Area, Engine, RULES, Rules, STATE, State, Target, directory, edit, load, lock, save};
use std::{
    ffi::{CStr, CString, c_char},
    io,
    path::PathBuf,
    ptr,
    time::Instant,
};

unsafe extern "C" {
    fn tp_should_refuse_duplicate_instance() -> bool;
    fn tp_run(pilot: *mut std::ffi::c_void, directory: *const c_char, first: bool);
}

// AppKit owns callback ordering on the main thread. No Rust reference survives
// a native call that can spin a nested run loop (notably CFMessagePort).
struct Resident {
    engine: Engine,
    dir: PathBuf,
    start: Instant,
    rules_ok: bool,
    state_ok: bool,
    save_failed: bool,
    reply: Option<CString>,
}

fn string(ptr: *const c_char) -> String {
    // Each caller supplies an NSString's UTF8String for the duration of the callback.
    if ptr.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .unwrap_or_default()
        .to_owned()
}

impl Resident {
    fn update(&mut self, rules: io::Result<Rules>) -> bool {
        let ok = rules.is_ok();
        let rules = rules.unwrap_or_else(|_| Rules {
            paused: true,
            ..Rules::default()
        });
        if self.rules_ok == ok && rules == self.engine.rules {
            return false;
        }
        self.rules_ok = ok;
        self.engine.replace_rules(rules);
        true
    }
    fn text(&mut self, value: String) -> *const c_char {
        self.reply = CString::new(value).ok();
        self.reply.as_ref().map_or(ptr::null(), |s| s.as_ptr())
    }
}

#[unsafe(no_mangle)]
extern "C" fn tp_flags(p: &Resident) -> u32 {
    let r = &p.engine.rules;
    u32::from(r.paused)
        | (u32::from(r.regions()) << 1)
        | (u32::from(!p.rules_ok) << 2)
        | (u32::from(!p.state_ok || p.save_failed) << 3)
}

#[unsafe(no_mangle)]
extern "C" fn tp_reload(p: &mut Resident) -> bool {
    p.update(load(&p.dir.join(RULES)))
}

#[unsafe(no_mangle)]
extern "C" fn tp_recover_state(p: &mut Resident) -> bool {
    if p.state_ok {
        return false;
    }
    let Ok(state) = load(&p.dir.join(STATE)) else {
        return false;
    };
    p.engine.invalidate();
    p.engine.state = state;
    p.engine.take_dirty();
    p.state_ok = true;
    true
}

#[unsafe(no_mangle)]
extern "C" fn tp_setting(p: &mut Resident, app: *const c_char) -> *const c_char {
    let value = p.engine.rules.apps.get(&string(app)).map_or("", |r| {
        if r.ignored {
            "-"
        } else {
            r.target.as_ref().map_or("", |t| &t.source)
        }
    });
    p.text(value.to_owned())
}

#[unsafe(no_mangle)]
extern "C" fn tp_edit(p: &mut Resident, app: *const c_char, source: *const c_char) -> bool {
    let (id, source) = (string(app), string(source));
    let result = edit(&p.dir, |rules| {
        if id.is_empty() {
            rules.paused = !rules.paused;
            return;
        }
        let mut r = rules.apps.get(&id).cloned().unwrap_or_default();
        r.ignored = source == "-";
        if !r.ignored {
            r.target = (!source.is_empty()).then(|| source.as_str().into());
        }
        rules.set_app(&id, r);
    });
    if result.is_err() {
        return false;
    }
    p.update(result);
    true
}

#[unsafe(no_mangle)]
extern "C" fn tp_cancel(p: &mut Resident) {
    p.engine.invalidate()
}

#[unsafe(no_mangle)]
extern "C" fn tp_enter(
    p: &mut Resident,
    app: *const c_char,
    area: u32,
    current: *const c_char,
    epoch: &mut u64,
) -> *const c_char {
    let current = string(current);
    if current.is_empty() {
        p.engine.invalidate();
        return ptr::null();
    }
    let region = match area {
        1 => Area::Address,
        2 => Area::Page,
        3 => Area::Unknown,
        _ => Area::App,
    };
    let request = p.engine.enter(
        &string(app),
        region,
        Target {
            source: current,
            mode: None,
        },
        p.start.elapsed(),
    );
    if let Some(r) = request {
        *epoch = r.epoch;
        return p.text(r.target.source);
    }
    ptr::null()
}
#[unsafe(no_mangle)]
extern "C" fn tp_observed(p: &mut Resident, current: *const c_char) {
    let s = string(current);
    if !s.is_empty() {
        p.engine.observed(
            &Target {
                source: s,
                mode: None,
            },
            p.start.elapsed(),
        );
    }
}
#[unsafe(no_mangle)]
extern "C" fn tp_unavailable(p: &mut Resident, epoch: u64) {
    p.engine.unavailable(epoch);
}

#[unsafe(no_mangle)]
extern "C" fn tp_complete(
    p: &mut Resident,
    epoch: u64,
    ok: bool,
    current: *const c_char,
    day: *const c_char,
) {
    p.engine.complete(
        epoch,
        ok,
        Target {
            source: string(current),
            mode: None,
        },
        &string(day),
        p.start.elapsed(),
    );
}

struct Snapshot(PathBuf, State);

#[unsafe(no_mangle)]
extern "C" fn tp_dirty(p: &mut Resident) -> bool {
    p.state_ok && p.engine.take_dirty()
}

#[unsafe(no_mangle)]
extern "C" fn tp_snapshot(p: &Resident) -> *mut Snapshot {
    Box::into_raw(Box::new(Snapshot(
        p.dir.join(STATE),
        p.engine.state.clone(),
    )))
}

#[unsafe(no_mangle)]
extern "C" fn tp_write(snapshot: *mut Snapshot) -> bool {
    // The serial disk queue takes ownership exactly once.
    let snapshot = unsafe { Box::from_raw(snapshot) };
    save(&snapshot.0, &snapshot.1).is_ok()
}
#[unsafe(no_mangle)]
extern "C" fn tp_written(p: &mut Resident, ok: bool) {
    p.save_failed = !ok;
}

fn main() -> io::Result<()> {
    if unsafe { tp_should_refuse_duplicate_instance() } {
        return Ok(());
    }
    let dir = directory()?;
    // Launch Services may not have registered a simultaneous launch yet.
    let _guard = match lock(&dir.join("core.lock")) {
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
        result => result?,
    };
    let state = load(&dir.join(STATE));
    let first = !dir.join(RULES).exists() && !dir.join("started").exists();
    let mut pilot = Resident {
        dir,
        engine: Engine::default(),
        start: Instant::now(),
        rules_ok: false,
        state_ok: state.is_ok(),
        save_failed: false,
        reply: None,
    };
    pilot.engine.state = state.unwrap_or_default();
    tp_reload(&mut pilot);
    let path = CString::new(pilot.dir.as_os_str().as_encoded_bytes())?;
    let _ = std::fs::File::create_new(pilot.dir.join("started"));
    unsafe { tp_run(std::ptr::from_mut(&mut pilot).cast(), path.as_ptr(), first) };
    Ok(())
}
