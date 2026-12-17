//! Windows system bridge shared by the resident core, panel and installer.

pub mod icon_png;

#[cfg(windows)]
mod apps;
#[cfg(windows)]
mod ffi;
#[cfg(windows)]
mod ime;
#[cfg(any(windows, test))]
mod layout;
#[cfg(windows)]
pub mod paths;
#[cfg(windows)]
pub mod registry;
#[cfg(windows)]
pub mod updates;
#[cfg(windows)]
pub use layout::is_microsoft_pinyin;

pub const CORE_MUTEX_NAME: &str = "Local\\TypePilotCoreMutex";
pub const PANEL_QUIT_EVENT_NAME: &str = "Local\\TypePilotPanelQuit";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowTarget {
    pub top_hwnd: isize,
    pub focus_hwnd: isize,
    pub pid: u32,
    pub tid: u32,
    pub app_id: String,
    pub exe_path: String,
}

#[cfg(windows)]
pub use apps::{
    app_name, apply_app_icon_to_process_windows, apply_app_window_icon, current_week_labels,
    extract_exe_icon_data_uri, is_core_running, launch_sibling_exe, list_running_apps,
    open_releases, open_startup_settings, open_typing_settings, pick_exe_dialog,
    reset_panel_quit_event, resolve_app_catalog, signal_panel_quit, start_core, today_iso,
    wait_for_panel_quit, watch_directory,
};

#[cfg(windows)]
pub use ime::{
    exe_basename_lower, is_cjk_lang, list_input_sources, locale_display_name,
    query_process_exe_path, read_window_target, resolve_foreground_target, resolve_window_target,
    unwrap_focus_hwnd, window_class_name,
};

#[cfg(not(windows))]
mod non_windows {
    use crate::{WindowTarget, icon_png::week_labels_for_date};
    use pilot::Target;
    use std::{
        collections::{BTreeMap, BTreeSet},
        path::PathBuf,
    };

    pub fn list_input_sources() -> (BTreeMap<String, String>, BTreeSet<String>) {
        (BTreeMap::new(), BTreeSet::new())
    }
    pub fn resolve_foreground_target() -> Option<WindowTarget> {
        None
    }
    pub fn resolve_window_target(_top_hwnd: isize) -> Option<WindowTarget> {
        None
    }
    pub fn read_window_target(
        _focus_hwnd: isize,
        _mode_sources: &BTreeSet<String>,
    ) -> Option<Target> {
        None
    }
    pub fn is_core_running() -> bool {
        false
    }
    pub fn list_running_apps() -> (BTreeMap<String, String>, BTreeMap<String, String>) {
        (BTreeMap::new(), BTreeMap::new())
    }
    pub fn resolve_app_catalog(
        _ids: &[&str],
    ) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
        (BTreeMap::new(), BTreeMap::new())
    }
    pub fn pick_exe_dialog(_owner_hwnd: isize) -> Option<String> {
        None
    }
    pub fn current_week_labels() -> Vec<(String, String)> {
        week_labels_for_date(2026, 12, 17)
    }
    pub fn today_iso() -> String {
        "2026-12-17".to_owned()
    }
    pub fn watch_directory(_dir: PathBuf, _on_change: impl Fn() + Send + 'static) {}
    pub fn wait_for_panel_quit(_on_quit: impl FnOnce() + Send + 'static) {}
    pub fn reset_panel_quit_event() {}
    pub fn signal_panel_quit() {}
    pub fn launch_sibling_exe(_exe_name: &str, _args: &[&str]) -> bool {
        false
    }
    pub fn open_typing_settings() {}
    pub fn apply_app_window_icon(_hwnd: isize) {}
    pub fn apply_app_icon_to_process_windows() -> usize {
        0
    }
}

#[cfg(not(windows))]
pub use non_windows::*;
