use nsh_core::prelude::{blocking, run_on_main_thread};
use nsh_platform_windows::presenting_window;
use pilot::directory;
pub use pilot::panel_model::{
    AppChoices, Catalog, Command, PanelBackend, PanelModel as Model, Slot,
    WINDOWS_PANEL_PROFILE as PROFILE,
};
use std::{env, path::PathBuf, sync::OnceLock};
use tokio::sync::{mpsc, oneshot};

static WATCH_STARTED: OnceLock<()> = OnceLock::new();
static QUIT_STARTED: OnceLock<()> = OnceLock::new();

pub fn sibling_icon_path() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?;
    let dir = exe.parent()?;
    let candidate = dir.join("TypePilot.ico");
    candidate.is_file().then_some(candidate)
}

pub fn apply_window_icon() -> bool {
    if let Some(h) = presenting_window() {
        win_common::apply_app_window_icon(h.0 as isize);
    }
    win_common::apply_app_icon_to_process_windows() > 0
}

pub fn changes() -> Option<mpsc::Receiver<()>> {
    if WATCH_STARTED.set(()).is_err() {
        return None;
    }
    let dir = directory().ok()?;
    let (tx, rx) = mpsc::channel(1);
    win_common::watch_directory(dir, move || {
        let _ = tx.try_send(());
    });
    Some(rx)
}

pub fn quit_signal() -> Option<oneshot::Receiver<()>> {
    if QUIT_STARTED.set(()).is_err() {
        return None;
    }
    let (tx, rx) = oneshot::channel();
    win_common::wait_for_panel_quit(move || {
        let _ = tx.send(());
    });
    Some(rx)
}

pub fn applications() -> AppChoices {
    let (apps, icons) = win_common::resolve_app_catalog(PROFILE.picks);
    AppChoices { apps, icons }
}

struct WinBackend;

impl PanelBackend for WinBackend {
    fn catalog(&self, app_ids: &[&str]) -> Option<Catalog> {
        let (sources, mode_sources) = win_common::list_input_sources();
        let (apps, icons) = win_common::resolve_app_catalog(app_ids);
        let week = win_common::current_week_labels();
        let running = win_common::is_core_running();
        Some(Catalog {
            sources,
            mode_sources,
            apps,
            icons,
            week,
            running,
        })
    }

    fn pick_application(&self) -> Option<String> {
        let owner = presenting_window().map(|h| h.0 as isize).unwrap_or(0);
        win_common::pick_exe_dialog(owner)
    }

    fn open_permission_settings(&self) {
        win_common::open_typing_settings();
    }
}

pub async fn apply(cmd: Command) -> Model {
    let failure = || Model {
        issue: Some("读取失败，请重试"),
        ..Model::default()
    };
    let cmd = match cmd {
        Command::Add(v) if v.is_empty() => {
            match run_on_main_thread(|| WinBackend.pick_application()).await {
                Ok(Some(id)) => Command::Add(id),
                Ok(None) => Command::Refresh,
                Err(_) => return failure(),
            }
        }
        other => other,
    };
    blocking(move || {
        let starting = cmd == Command::Start;
        if starting {
            win_common::start_core();
        }
        let mut model = Model::apply_in(directory(), &PROFILE, &WinBackend, cmd);
        if starting && !model.catalog.running && model.issue.is_none() {
            model.issue = Some("自动切换启动失败。请重试，或重新安装 TypePilot。");
        }
        model
    })
    .await
    .unwrap_or_else(|_| failure())
}
