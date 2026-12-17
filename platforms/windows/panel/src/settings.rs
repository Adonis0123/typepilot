mod model;

use self::model::{Action, Issue, Preference, RETRY, Status};
use crate::{heading, visual::*};
use nsh_core::prelude::*;
use std::thread;
use tokio::sync::oneshot;

#[derive(Clone, Copy)]
pub struct Settings {
    status: Signal<Option<Result<Status, &'static str>>>,
    pending: Signal<Option<Action>>,
}

impl Settings {
    pub fn new() -> Self {
        let settings = Self {
            status: signal(None),
            pending: signal(None),
        };
        effect(move || {
            if let Some(action) = settings.pending.get() {
                // A manual update can close this panel. Never join a worker
                // waiting for the updater on the UI thread or during shutdown.
                let (tx, rx) = oneshot::channel();
                let _ = thread::Builder::new()
                    .name("tp-settings".into())
                    .spawn(move || {
                        let _ = tx.send(action.run());
                    });
                spawn(async move {
                    let data = rx.await.unwrap_or(Err(RETRY));
                    settings.status.set(Some(data));
                    settings.pending.set(None);
                });
            }
        });
        settings
    }

    pub fn refresh(self) {
        self.request(Action::Read);
    }

    fn request(self, action: Action) {
        if self.pending.get().is_none() {
            self.pending.set(Some(action));
        }
    }

    fn button(self, title: &'static str, action_id: Action) -> View {
        action(title, move || self.request(action_id))
            .disabled(move || self.pending.get().is_some())
            .h(px(32.))
            .px(px(12.))
            .bg(PILL)
            .child(label(title, 13., TAG).font_weight(FontWeight::MEDIUM))
    }

    fn setting(
        self,
        icon: &str,
        title: &'static str,
        hint: &'static str,
        value: Option<Preference>,
        change: fn(bool) -> Action,
    ) -> View {
        let line = line(icon).border_b_1().border_color(RULE);
        match value {
            Some(Ok(on)) => line.child(view().flex_1().child(toggle(
                title,
                on,
                move || self.pending.get().is_some(),
                move |next| self.request(change(next)),
                description(title, hint, SUB),
            ))),
            Some(Err(issue)) => {
                let (why, title_action, action) = issue.recovery();
                line.child(description(title, why, WARN))
                    .child(self.button(title_action, action))
            }
            None => line.child(description(title, "正在读取…", SUB)),
        }
    }

    fn version(self, can_check: bool) -> View {
        let pending = self.pending.get();
        let check = if pending == Some(Action::Check) {
            "正在检查…"
        } else {
            "检查更新"
        };
        line(INFO)
            .child(description(
                concat!("TypePilot ", env!("CARGO_PKG_VERSION")),
                "Windows 社区预览版",
                SUB,
            ))
            .child(
                action(check, move || self.request(Action::Check))
                    .disabled(move || pending.is_some() || !can_check)
                    .h(px(32.))
                    .w(px(96.))
                    .bg(FILL)
                    .hover(|s| s.opacity(0.9))
                    .child(label(check, 13., ON_FILL).font_weight(FontWeight::SEMIBOLD)),
            )
    }

    pub fn page(self) -> View {
        let mut page = view().flex_1().child(heading("设置", view()));
        let pending = self.pending.get();
        let status = self.status.get();
        let data = status.and_then(Result::ok);
        if let Some(Err(why)) = status {
            page = page.child(
                line(POWER)
                    .border_b_1()
                    .border_color(RULE)
                    .child(description("无法加载设置", why, WARN))
                    .child(self.button("重新读取", Action::Read)),
            );
        } else {
            page = page.child(self.setting(
                POWER,
                "开机自启",
                "登录 Windows 后在后台运行，不打开设置窗口。",
                data.map(|d| d.startup),
                Action::Startup,
            )).child(self.setting(
                AUTO,
                "自动更新",
                "后台启动或电脑唤醒时检查，每 24 小时最多一次。\n新版通过验证后自动安装并重启，保留你的设置。",
                data.map(|d| d.updates),
                Action::Updates,
            ));
        }
        let can_check = data.is_some_and(|d| d.updates != Err(Issue::MissingUpdater));
        page = page.child(self.version(can_check));
        let notice = match pending {
            Some(Action::Startup(_)) => Some("正在保存开机自启设置…"),
            Some(Action::Updates(true)) => Some("请在更新窗口中确认开启自动更新。"),
            Some(Action::Updates(false)) => Some("正在关闭自动更新…"),
            Some(Action::Check) => Some("请在更新窗口中查看进度。安装前会请你确认。"),
            Some(_) => None,
            None => data.and_then(|d| d.notice),
        };
        if let Some(note) = notice {
            page = page.child(
                text(note)
                    .text_size(px(12.))
                    .text_color(if pending.is_some() { SUB } else { WARN })
                    .number_of_lines(2u32),
            );
        }
        page.child(view().flex_1()).child(
            row()
                .border_t_1()
                .border_color(RULE)
                .h(px(42.))
                .justify_between()
                .child(row().gap(px(6.)).child(glyph(LOCK, 13., SUB)).child(label(
                    "检查更新不会上传输入内容",
                    12.,
                    SUB,
                )))
                .child(
                    action("GitHub 发布页", move || self.request(Action::Releases))
                        .disabled(move || self.pending.get().is_some())
                        .gap(px(4.))
                        .p(px(6.))
                        .child(label("GitHub 发布页", 12., SUB))
                        .child(glyph(EXTERNAL, 14., SUB)),
                ),
        )
    }
}

fn line(path: &str) -> View {
    row().gap(px(12.)).min_h(px(91.)).py(px(14.)).child(
        view()
            .w(px(34.))
            .h(px(34.))
            .flex_shrink_0()
            .rounded(px(10.))
            .bg(TINT)
            .items_center()
            .justify_center()
            .child(glyph(path, 20., ACCENT)),
    )
}

fn description(title: &str, hint: &str, color: AdaptiveColor) -> View {
    view()
        .flex_1()
        .min_w(px(0.))
        .gap(px(5.))
        .child(strong(title, 14.))
        .child(
            text(hint.to_owned())
                .text_size(px(12.))
                .text_color(color)
                .number_of_lines(3u32),
        )
}
