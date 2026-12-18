use pilot::directory;
pub use pilot::panel_model::{
    AppChoices, Catalog, Command, MACOS_PANEL_PROFILE as PROFILE, PanelBackend,
    PanelModel as Model, Slot,
};
use serde_json::{Value, json};
use std::{
    ffi::{CStr, CString, c_char},
    os::unix::ffi::OsStrExt,
    sync::OnceLock,
};
use tokio::sync::{mpsc, oneshot};

unsafe extern "C" {
    fn tp_watch_panel(directory: *const c_char);
    fn tp_start_core(
        callback: extern "C" fn(*mut std::ffi::c_void),
        context: *mut std::ffi::c_void,
    );
    fn tp_action(command: i32, json: *const c_char) -> *mut c_char;
    fn tp_free(value: *mut c_char);
}

static REFRESH: OnceLock<mpsc::Sender<()>> = OnceLock::new();

#[unsafe(no_mangle)]
pub extern "C" fn tp_refresh_panel() {
    if let Some(tx) = REFRESH.get() {
        let _ = tx.try_send(());
    }
}

pub fn changes() -> Option<mpsc::Receiver<()>> {
    let dir = directory().ok()?;
    let path = CString::new(dir.as_os_str().as_bytes()).ok()?;
    let (tx, rx) = mpsc::channel(1);
    REFRESH.set(tx).ok()?;
    unsafe { tp_watch_panel(path.as_ptr()) };
    Some(rx)
}

pub fn start_core() -> oneshot::Receiver<()> {
    extern "C" fn finished(context: *mut std::ffi::c_void) {
        // Both launch completion and the deadline converge on one main-queue callback.
        let tx = unsafe { Box::from_raw(context.cast::<oneshot::Sender<()>>()) };
        let _ = tx.send(());
    }
    let (tx, rx) = oneshot::channel::<()>();
    unsafe { tp_start_core(finished, Box::into_raw(Box::new(tx)).cast()) };
    rx
}

/// All calls run on AppKit's main thread. The returned string belongs to the caller.
fn native(command: i32, args: Value) -> Option<String> {
    let data = CString::new(args.to_string()).ok()?;
    unsafe {
        let result = tp_action(command, data.as_ptr());
        if result.is_null() {
            return None;
        }
        let value = CStr::from_ptr(result).to_str().ok().map(String::from);
        tp_free(result);
        value
    }
}

pub fn applications() -> Result<AppChoices, ()> {
    let raw = native(1, json!([])).ok_or(())?;
    serde_json::from_str(&raw).map_err(|_| ())
}

struct MacBackend;

impl PanelBackend for MacBackend {
    fn catalog(&self, app_ids: &[&str]) -> Option<Catalog> {
        let raw = native(0, json!(app_ids))?;
        serde_json::from_str(&raw).ok()
    }

    fn pick_application(&self) -> Option<String> {
        native(2, json!([]))
    }

    fn open_permission_settings(&self) {
        native(3, json!([]));
    }
}

pub fn apply(cmd: Command) -> Model {
    Model::apply_in(directory(), &PROFILE, &MacBackend, cmd)
}
