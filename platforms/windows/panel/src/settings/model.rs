use std::io;
use win_common::{
    registry::{Installation, Startup},
    updates::{self, Request},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Read,
    Startup(bool),
    Updates(bool),
    Check,
    System,
    Releases,
}

const REPAIR: &str = "未找到完整安装。请重新运行 TypePilot 安装包。";
pub(super) const RETRY: &str = "无法读取设置，请重试。";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Issue {
    SystemBlocked,
    SystemUnknown,
    Conflict,
    MissingUpdater,
    InvalidMarker,
    Unreadable,
}

impl Issue {
    pub fn recovery(self) -> (&'static str, &'static str, Action) {
        match self {
            Self::SystemBlocked => (
                "Windows 已禁用自启。请在启动应用中开启 TypePilot。",
                "打开启动设置",
                Action::System,
            ),
            Self::SystemUnknown => (
                "无法确认启动状态，请在 Windows 中查看。",
                "打开启动设置",
                Action::System,
            ),
            Self::Conflict => (
                "同名启动项指向其他程序，已保留原设置。",
                "重新读取",
                Action::Read,
            ),
            Self::MissingUpdater => (
                "缺少更新程序。请重新运行 TypePilot 安装包。",
                "下载页",
                Action::Releases,
            ),
            Self::InvalidMarker => (
                "自动更新配置已损坏。重置后可重新开启。",
                "重置为关闭",
                Action::Updates(false),
            ),
            Self::Unreadable => (RETRY, "重新读取", Action::Read),
        }
    }
}

pub(super) type Preference = Result<bool, Issue>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Status {
    pub startup: Preference,
    pub updates: Preference,
    pub notice: Option<&'static str>,
}

impl Status {
    fn read() -> Result<Self, &'static str> {
        let install = Installation::current().map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => REPAIR,
            _ => RETRY,
        })?;
        let startup = match install.startup() {
            Ok(Startup::On) => Ok(true),
            Ok(Startup::Off) => Ok(false),
            Ok(Startup::Blocked) => Err(Issue::SystemBlocked),
            Ok(Startup::Unknown) => Err(Issue::SystemUnknown),
            Ok(Startup::Conflict) => Err(Issue::Conflict),
            Err(_) => Err(Issue::Unreadable),
        };
        let updates = if install.updater_available() {
            updates::configured().map_err(|e| match e.kind() {
                io::ErrorKind::InvalidData => Issue::InvalidMarker,
                _ => Issue::Unreadable,
            })
        } else {
            Err(Issue::MissingUpdater)
        };
        Ok(Self {
            startup,
            updates,
            notice: None,
        })
    }
}

impl Action {
    fn perform(self) -> Result<(), &'static str> {
        let request = match self {
            Self::Read => return Ok(()),
            Self::Startup(on) => {
                return Installation::current()
                    .and_then(|i| i.set_startup(on))
                    .map_err(|_| "无法修改开机自启。请检查启动项后重试。");
            }
            Self::Updates(on) => Request::SetEnabled(on),
            Self::Check => Request::Check,
            Self::System => {
                return win_common::open_startup_settings()
                    .then_some(())
                    .ok_or("请打开 Windows 设置 → 应用 → 启动。");
            }
            Self::Releases => {
                return win_common::open_releases()
                    .then_some(())
                    .ok_or("无法打开 GitHub 发布页，请检查默认浏览器。");
            }
        };
        let install = Installation::current().map_err(|_| REPAIR)?;
        if !install.updater_available() {
            return Err(REPAIR);
        }
        request.run_interactive().map_err(|e| match e.kind() {
            io::ErrorKind::TimedOut => "更新窗口仍在等待。请先处理该窗口。",
            io::ErrorKind::NotFound => REPAIR,
            _ => "更新未完成，请重试。",
        })
    }

    pub fn run(self) -> Result<Status, &'static str> {
        let result = self.perform();
        // Canceling the updater also exits successfully. Only report settings
        // read back from Windows and the updater after the action finishes.
        let mut status = Status::read()?;
        status.notice = result.err();
        Ok(status)
    }
}
