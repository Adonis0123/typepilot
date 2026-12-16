use pilot::{CHROME, RULES, Rules, STATE, State, Target, directory, edit, load};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    ffi::{CStr, CString, c_char},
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
extern "C" fn tp_refresh_panel() {
    if let Some(tx) = REFRESH.get() {
        let _ = tx.try_send(());
    }
}

pub fn changes() -> Option<mpsc::Receiver<()>> {
    let dir = directory().ok()?;
    let path = CString::new(dir.as_os_str().as_encoded_bytes()).ok()?;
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

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Catalog {
    pub sources: BTreeMap<String, String>,
    pub apps: BTreeMap<String, String>,
    pub icons: BTreeMap<String, String>,
    pub week: Vec<(String, String)>,
    pub running: bool,
}

#[derive(Debug, Default, Deserialize, PartialEq)]
pub struct AppChoices {
    pub apps: BTreeMap<String, String>,
    pub icons: BTreeMap<String, String>,
}

pub fn applications() -> Result<AppChoices, ()> {
    let raw = native(1, json!([])).ok_or(())?;
    serde_json::from_str(&raw).map_err(|_| ())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub catalog: Catalog,
    pub rules: Rules,
    pub state: State,
    pub state_unavailable: bool,
    pub pending_app: Option<String>,
    pub issue: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slot {
    App,
    Address,
    Page,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Start,
    Refresh,
    Pause,
    Global(String),
    Add(String),
    Seconds(String),
    Permission,
    Set(String, Slot, String),
}

pub const PICKS: [&str; 4] = [
    CHROME,
    "com.apple.Terminal",
    "com.microsoft.VSCode",
    "com.apple.TextEdit",
];

impl Model {
    pub fn app(&self, id: &str) -> String {
        self.catalog
            .apps
            .get(id)
            .cloned()
            .unwrap_or_else(|| id.to_string())
    }
    pub fn name(&self, t: &Target) -> String {
        self.catalog
            .sources
            .get(&t.source)
            .cloned()
            .unwrap_or_else(|| format!("已移除 · {}", t.source))
    }
    pub fn missing(&self, t: &Target) -> bool {
        !self.catalog.sources.contains_key(&t.source)
    }
    fn read(pending_app: Option<String>) -> Result<Self, &'static str> {
        let dir = directory().map_err(|_| "无法打开数据目录，请检查访问权限")?;
        let rules: Rules = load(&dir.join(RULES))
            .map_err(|_| "rules.json 无效，自动切换已暂停。请修复文件后重试")?;
        let state: Result<State, _> = load(&dir.join(STATE));
        let issue = state
            .is_err()
            .then_some("state.json 无法读取，统计和记忆暂不可用");
        let state = state.unwrap_or_default();
        let ids: Vec<_> = pending_app
            .iter()
            .map(String::as_str)
            .chain(PICKS)
            .chain(
                rules
                    .apps
                    .keys()
                    .chain(state.remembered.keys())
                    .map(String::as_str),
            )
            .collect();
        let raw = native(0, json!(ids)).ok_or("无法获取应用和输入源")?;
        let mut catalog: Catalog =
            serde_json::from_str(&raw).map_err(|_| "系统返回的输入源列表无效")?;
        if let Some(name) = catalog.sources.get_mut("com.apple.inputmethod.SCIM.ITABC") {
            *name = "简体拼音".into();
        }
        Ok(Self {
            catalog,
            rules,
            state,
            pending_app,
            state_unavailable: issue.is_some(),
            issue,
        })
    }

    pub fn apply(cmd: Command) -> Self {
        let pending = match &cmd {
            Command::Add(v) if v.is_empty() => native(2, json!([])),
            Command::Add(v) => Some(v.clone()),
            _ => None,
        };
        let invalid_app = pending.as_deref() == Some("");
        let mut model = match Self::read(pending.filter(|v| !v.is_empty())) {
            Ok(m) => m,
            Err(e) => {
                return Self {
                    issue: Some(e),
                    ..Self::default()
                };
            }
        };
        if invalid_app {
            model.issue = Some("无法识别这个应用，请选择其他应用");
            return model;
        }
        let Ok(dir) = directory() else {
            model.issue = Some("无法访问规则目录");
            return model;
        };
        if let Command::Global(ref value) | Command::Set(_, _, ref value) = cmd
            && !value.is_empty()
            && value != "-"
            && !model.catalog.sources.contains_key(value)
        {
            model.issue = Some("输入源已移除，请重新选择");
            return model;
        }
        let result = match cmd {
            Command::Start | Command::Refresh | Command::Add(..) => return model,
            Command::Permission => {
                native(3, json!([]));
                return model;
            }
            Command::Pause => edit(&dir, |r| r.paused = !r.paused),
            Command::Global(value) => edit(&dir, |r| {
                r.fixed = (!value.is_empty()).then(|| value.as_str().into())
            }),
            Command::Seconds(value) => {
                let Ok(seconds) = value.parse() else {
                    model.issue = Some("请选择有效的耗时");
                    return model;
                };
                edit(&dir, |r| r.seconds = seconds)
            }
            Command::Set(id, slot, value) => edit(&dir, |r| {
                let mut rule = r.apps.get(&id).cloned().unwrap_or_default();
                let t = (!value.is_empty() && value != "-").then(|| value.as_str().into());
                match slot {
                    Slot::App => {
                        rule.ignored = value == "-";
                        if !rule.ignored {
                            rule.target = t;
                        }
                    }
                    Slot::Address => rule.address = t,
                    Slot::Page => rule.page = t,
                }
                r.set_app(&id, rule);
            }),
        };
        match result {
            Ok(_) => Self::read(None).unwrap_or_else(|e| {
                model.issue = Some(e);
                model
            }),
            Err(_) => {
                model.issue = Some("保存失败。请检查 rules.json 或稍后重试");
                model
            }
        }
    }
}
