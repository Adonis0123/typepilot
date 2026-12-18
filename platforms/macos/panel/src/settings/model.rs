use serde::Deserialize;

#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Read,
    StartCore,
    Startup(bool),
    AutoCheck(bool),
    AutoDownload(bool),
    Check,
    OpenLoginItems,
    OpenAccessibility,
    Releases,
}

pub(super) const RETRY: &str = "无法读取设置，请重试。";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StartupState {
    On,
    Off,
    RequiresApproval,
    NeedsInstallation,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum UpdateChannel {
    Community,
    Preview,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum UpdateState {
    Ready,
    Preview,
    NeedsInstallation,
    Invalid,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct UpdateStatus {
    pub state: UpdateState,
    pub unavailable_reason: Option<String>,
    pub auto_check: bool,
    pub auto_download: bool,
    pub allows_auto_download: bool,
    pub can_check: bool,
    pub available: Option<String>,
    pub last_check: Option<String>,
    pub check_failed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Status {
    pub core_running: bool,
    pub version: String,
    pub channel: UpdateChannel,
    pub startup: StartupState,
    pub accessibility: bool,
    pub updates: UpdateStatus,
    pub notice: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawUpdates {
    #[serde(default)]
    state: String,
    #[serde(default)]
    unavailable_reason: Option<String>,
    #[serde(default)]
    auto_check: bool,
    #[serde(default)]
    auto_download: bool,
    #[serde(default)]
    allows_auto_download: bool,
    #[serde(default)]
    can_check: bool,
    #[serde(default)]
    available: Option<String>,
    #[serde(default)]
    last_check: Option<String>,
    #[serde(default)]
    check_failed: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawStatus {
    core_running: bool,
    #[serde(default)]
    version: String,
    #[serde(default)]
    channel: String,
    #[serde(default)]
    startup: String,
    #[serde(default)]
    accessibility: bool,
    #[serde(default)]
    updates: Option<RawUpdates>,
    #[serde(default)]
    notice: Option<String>,
}

impl Status {
    pub fn parse(raw: &str) -> Result<Self, &'static str> {
        let data: RawStatus = serde_json::from_str(raw).map_err(|_| RETRY)?;
        let version = if data.version.trim().is_empty() {
            env!("CARGO_PKG_VERSION").to_owned()
        } else {
            data.version
        };
        let channel = match data.channel.as_str() {
            "community" => UpdateChannel::Community,
            _ => UpdateChannel::Preview,
        };
        let startup = match data.startup.as_str() {
            "on" => StartupState::On,
            "off" => StartupState::Off,
            "requires_approval" => StartupState::RequiresApproval,
            "needs_installation" => StartupState::NeedsInstallation,
            _ => StartupState::Unavailable,
        };
        let updates = match data.updates {
            Some(u) => {
                let state = match u.state.as_str() {
                    "ready" => UpdateState::Ready,
                    "needs_installation" => UpdateState::NeedsInstallation,
                    "invalid" => UpdateState::Invalid,
                    _ => UpdateState::Preview,
                };
                UpdateStatus {
                    state,
                    unavailable_reason: u.unavailable_reason.filter(|s| !s.is_empty()),
                    auto_check: u.auto_check,
                    auto_download: u.auto_check && u.allows_auto_download && u.auto_download,
                    allows_auto_download: u.allows_auto_download,
                    can_check: state == UpdateState::Ready && u.can_check,
                    available: u.available.filter(|s| !s.is_empty()),
                    last_check: u.last_check.filter(|s| !s.is_empty()),
                    check_failed: u.check_failed,
                }
            }
            None => UpdateStatus {
                state: UpdateState::Preview,
                unavailable_reason: None,
                auto_check: false,
                auto_download: false,
                allows_auto_download: false,
                can_check: false,
                available: None,
                last_check: None,
                check_failed: false,
            },
        };
        Ok(Self {
            core_running: data.core_running,
            version,
            channel,
            startup,
            accessibility: data.accessibility,
            updates,
            notice: data.notice.filter(|s| !s.is_empty()),
        })
    }

    pub fn version_subtitle(&self) -> (String, bool) {
        let label = match self.channel {
            UpdateChannel::Community => "macOS 社区版",
            UpdateChannel::Preview => "macOS 本地预览版",
        };
        if !self.core_running {
            return (label.to_owned(), false);
        }
        if self.updates.state != UpdateState::Ready {
            return (label.to_owned(), false);
        }
        if self.updates.check_failed {
            return (format!("{label} · 上次检查失败，可手动重试"), true);
        }
        if let Some(date) = &self.updates.last_check {
            return (format!("{label} · 上次检查 {date}"), false);
        }
        (format!("{label} · 尚未检查更新"), false)
    }
}

#[cfg(target_os = "macos")]
mod native {
    use super::{Action, RETRY, Status};
    use std::ffi::{CStr, c_char};

    unsafe extern "C" {
        fn tp_settings(command: i32) -> *mut c_char;
        fn tp_free(value: *mut c_char);
    }

    impl Action {
        fn code(self) -> i32 {
            match self {
                Self::Read | Self::StartCore => 1,
                Self::Startup(false) => 2,
                Self::Startup(true) => 3,
                Self::AutoCheck(false) => 4,
                Self::AutoCheck(true) => 5,
                Self::AutoDownload(false) => 6,
                Self::AutoDownload(true) => 7,
                Self::Check => 8,
                Self::OpenLoginItems => 100,
                Self::OpenAccessibility => 101,
                Self::Releases => 102,
            }
        }

        pub fn run(self) -> Result<Status, &'static str> {
            let raw = unsafe {
                let result = tp_settings(self.code());
                if result.is_null() {
                    return Err(RETRY);
                }
                let text = CStr::from_ptr(result).to_str().ok().map(String::from);
                tp_free(result);
                text
            }
            .ok_or(RETRY)?;
            Status::parse(&raw)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ready_community_status_and_enforces_auto_download_gate() {
        let raw = r#"{
            "coreRunning": true,
            "version": "0.2.0",
            "channel": "community",
            "startup": "on",
            "accessibility": true,
            "updates": {
                "state": "ready",
                "autoCheck": false,
                "autoDownload": true,
                "allowsAutoDownload": true,
                "canCheck": true,
                "lastCheck": "2026/12/18 14:30",
                "checkFailed": false
            }
        }"#;
        let status = Status::parse(raw).unwrap();
        assert!(status.core_running);
        assert_eq!(status.version, "0.2.0");
        assert_eq!(status.channel, UpdateChannel::Community);
        assert_eq!(status.startup, StartupState::On);
        assert!(status.accessibility);
        assert_eq!(status.updates.state, UpdateState::Ready);
        assert!(!status.updates.auto_check);
        assert!(!status.updates.auto_download);
        assert!(status.updates.can_check);
        assert_eq!(
            status.version_subtitle(),
            ("macOS 社区版 · 上次检查 2026/12/18 14:30".to_owned(), false)
        );
    }

    #[test]
    fn parses_offline_and_approval_and_failure_states() {
        let offline =
            Status::parse(r#"{"coreRunning":false,"version":"","channel":"preview"}"#).unwrap();
        assert!(!offline.core_running);
        assert_eq!(offline.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(offline.channel, UpdateChannel::Preview);
        assert!(!offline.updates.can_check);
        assert_eq!(
            offline.version_subtitle(),
            ("macOS 本地预览版".to_owned(), false)
        );

        let failed = Status::parse(
            r#"{
                "coreRunning": true,
                "version": "0.1.0",
                "channel": "community",
                "startup": "requires_approval",
                "accessibility": false,
                "updates": {
                    "state": "ready",
                    "autoCheck": true,
                    "autoDownload": true,
                    "allowsAutoDownload": true,
                    "canCheck": true,
                    "available": "0.3.0",
                    "checkFailed": true
                },
                "notice": "测试提示"
            }"#,
        )
        .unwrap();
        assert_eq!(failed.startup, StartupState::RequiresApproval);
        assert!(!failed.accessibility);
        assert!(failed.updates.auto_download);
        assert_eq!(failed.updates.available.as_deref(), Some("0.3.0"));
        assert_eq!(failed.notice.as_deref(), Some("测试提示"));
        assert_eq!(
            failed.version_subtitle(),
            ("macOS 社区版 · 上次检查失败，可手动重试".to_owned(), true)
        );
    }

    #[test]
    fn rejects_invalid_json() {
        assert_eq!(Status::parse("not json"), Err(RETRY));
    }
}
