pub(crate) mod model;

#[cfg(target_os = "macos")]
mod ui {
    use super::model::{Action, RETRY, StartupState, Status, UpdateState};
    use crate::{heading, visual::*};
    use nsh_core::prelude::*;
    use std::{rc::Rc, thread};
    use tokio::sync::oneshot;

    #[derive(Clone, Copy)]
    pub struct Settings {
        status: Signal<Option<Result<Rc<Status>, &'static str>>>,
        pending: Signal<Option<Action>>,
        stale: Signal<bool>,
        notice: Signal<Option<String>>,
    }

    impl Settings {
        pub fn new() -> Self {
            let settings = Self {
                status: signal(None),
                pending: signal(None),
                stale: signal(false),
                notice: signal(None),
            };
            effect(move || {
                if let Some(action) = settings.pending.get() {
                    spawn(async move {
                        if action == Action::StartCore
                            && let Ok(started) = run_on_main_thread(crate::model::start_core).await
                        {
                            let _ = started.await;
                        }
                        // Never block AppKit's UI thread on cross-process calls.
                        let (tx, rx) = oneshot::channel();
                        let _ =
                            thread::Builder::new()
                                .name("tp-settings".into())
                                .spawn(move || {
                                    let _ = tx.send(action.run());
                                });
                        let data = rx.await.unwrap_or(Err(RETRY)).map(Rc::new);
                        // Preserve an explicit action's notice across coalesced background reads.
                        let write_action = matches!(
                            action,
                            Action::Startup(_)
                                | Action::AutoCheck(_)
                                | Action::AutoDownload(_)
                                | Action::Check
                        );
                        match data {
                            Ok(status) => {
                                if action != Action::Read || status.notice.is_some() {
                                    settings.notice.set(status.notice.clone());
                                }
                                settings.status.set(Some(Ok(status)));
                            }
                            Err(_) if write_action => {
                                settings
                                    .notice
                                    .set(Some("未收到保存结果，已重新读取当前状态。".to_owned()));
                                settings.stale.set(true);
                            }
                            Err(err) => {
                                settings.status.set(Some(Err(err)));
                            }
                        }
                        settings.pending.set(None);
                    });
                }
            });
            // Coalesce refresh notifications that arrived while a request was in flight.
            effect(move || {
                if settings.stale.get() && settings.pending.get().is_none() {
                    settings.stale.set(false);
                    settings.pending.set(Some(Action::Read));
                }
            });
            settings
        }

        pub fn refresh(self) {
            if self.pending.get().is_none() {
                self.stale.set(false);
                self.pending.set(Some(Action::Read));
            } else {
                self.stale.set(true);
            }
        }

        pub fn core_running(self) -> Option<bool> {
            self.status.with(|state| {
                state
                    .as_ref()
                    .and_then(|res| res.as_ref().ok())
                    .map(|s| s.core_running)
            })
        }

        fn request(self, action: Action) {
            if self.pending.get().is_none() {
                self.stale.set(false);
                if action != Action::Read {
                    self.notice.set(None);
                }
                self.pending.set(Some(action));
            }
        }

        fn pill_button(self, title: &'static str, action_id: Action) -> View {
            action(title, move || self.request(action_id))
                .disabled(move || self.pending.get().is_some())
                .h(px(31.))
                .px(px(12.))
                .bg(PILL)
                .child(label(title, 13., TAG).font_weight(FontWeight::MEDIUM))
        }

        fn startup_row(self, status: Option<&Status>) -> View {
            let row_view = line(POWER).border_b_1().border_color(RULE);
            let Some(data) = status else {
                return row_view.child(description("开机自启", "正在读取…", SUB));
            };
            match data.startup {
                StartupState::On | StartupState::Off => {
                    let on = data.startup == StartupState::On;
                    row_view.child(view().flex_1().min_w(px(0.)).child(toggle(
                        "开机自启",
                        on,
                        move || self.pending.get().is_some(),
                        move |next| self.request(Action::Startup(next)),
                        description("开机自启", "登录后在后台运行，不打开设置窗口。", SUB),
                    )))
                }
                StartupState::RequiresApproval => row_view
                    .child(description(
                        "开机自启",
                        "需要在「系统设置 → 登录项」中允许 TypePilot。",
                        WARN,
                    ))
                    .child(self.pill_button("打开登录项设置", Action::OpenLoginItems)),
                StartupState::NeedsInstallation => row_view.child(description(
                    "开机自启",
                    "移到「应用程序」后再开启开机自启。",
                    WARN,
                )),
                StartupState::Unavailable => row_view
                    .child(description(
                        "开机自启",
                        "无法读取登录项状态，请在系统设置中查看。",
                        WARN,
                    ))
                    .child(self.pill_button("打开登录项设置", Action::OpenLoginItems)),
            }
        }

        fn accessibility_row(self, status: Option<&Status>, regions_enabled: bool) -> View {
            let row_view = line(SHIELD).border_b_1().border_color(RULE);
            let Some(data) = status else {
                return row_view.child(description("辅助功能权限", "正在读取…", SUB));
            };
            let (badge, hint, color) = if data.accessibility {
                (
                    row()
                        .h(px(20.))
                        .px(px(7.))
                        .gap(px(4.))
                        .rounded(px(6.))
                        .bg(TINT)
                        .flex_shrink_0()
                        .child(glyph(CHECK, 11., ACCENT))
                        .child(label("已授权", 11., TAG).font_weight(FontWeight::MEDIUM)),
                    "Chrome 地址栏和网页分区规则可正常工作。",
                    SUB,
                )
            } else {
                let (hint, color) = if regions_enabled {
                    ("已设置 Chrome 分区规则，请授予权限后生效。", WARN)
                } else {
                    ("仅在需要分别设置 Chrome 地址栏和网页时才需开启。", SUB)
                };
                (
                    row()
                        .h(px(20.))
                        .px(px(7.))
                        .rounded(px(6.))
                        .bg(PILL)
                        .flex_shrink_0()
                        .child(
                            label("未授权", 11., if regions_enabled { WARN } else { SUB })
                                .font_weight(FontWeight::MEDIUM),
                        ),
                    hint,
                    color,
                )
            };
            let info = view()
                .flex_1()
                .min_w(px(0.))
                .gap(px(4.))
                .child(
                    row()
                        .gap(px(8.))
                        .child(strong("辅助功能权限", 14.))
                        .child(badge),
                )
                .child(
                    text(hint)
                        .text_size(px(12.))
                        .text_color(color)
                        .number_of_lines(3u32),
                );
            row_view
                .child(info)
                .child(self.pill_button("打开系统设置", Action::OpenAccessibility))
        }

        fn update_rows(self, status: Option<&Status>) -> View {
            let Some(data) = status else {
                return view().child(
                    line(AUTO)
                        .border_b_1()
                        .border_color(RULE)
                        .child(description("自动更新", "正在读取…", SUB)),
                );
            };
            let updates = &data.updates;
            match updates.state {
                UpdateState::Ready => {
                    let checks_on = updates.auto_check;
                    let downloads_on = updates.auto_download;
                    let downloads_allowed = checks_on && updates.allows_auto_download;
                    let download_hint = if !updates.allows_auto_download {
                        "当前渠道不允许自动下载。"
                    } else if !checks_on {
                        "开启「每天检查更新」后可启用。"
                    } else {
                        "在后台下载已验证的新版，退出 TypePilot 时安装。"
                    };
                    view()
                        .child(line(AUTO).border_b_1().border_color(RULE).child(
                            view().flex_1().min_w(px(0.)).child(toggle(
                                "每天检查更新",
                                checks_on,
                                move || self.pending.get().is_some(),
                                move |next| self.request(Action::AutoCheck(next)),
                                description("每天检查更新", "每天自动检查一次新版本。", SUB),
                            )),
                        ))
                        .child(line(DOWNLOAD).border_b_1().border_color(RULE).child(
                            view().flex_1().min_w(px(0.)).child(toggle(
                                "自动下载，退出时安装",
                                downloads_on,
                                move || self.pending.get().is_some() || !downloads_allowed,
                                move |next| self.request(Action::AutoDownload(next)),
                                description("自动下载，退出时安装", download_hint, SUB),
                            )),
                        ))
                }
                UpdateState::Preview => view().child(
                    line(AUTO)
                        .border_b_1()
                        .border_color(RULE)
                        .child(description(
                            "自动更新",
                            "本地预览版不包含自动更新，可前往 GitHub 发布页下载社区版。",
                            SUB,
                        ))
                        .child(self.pill_button("下载页", Action::Releases)),
                ),
                UpdateState::NeedsInstallation => view().child(
                    line(AUTO)
                        .border_b_1()
                        .border_color(RULE)
                        .child(description(
                            "自动更新",
                            updates
                                .unavailable_reason
                                .as_deref()
                                .unwrap_or("移到「应用程序」后再检查更新。"),
                            WARN,
                        )),
                ),
                UpdateState::Invalid => view().child(
                    line(AUTO)
                        .border_b_1()
                        .border_color(RULE)
                        .child(description(
                            "自动更新",
                            updates
                                .unavailable_reason
                                .as_deref()
                                .unwrap_or("更新配置无效，请重新安装 TypePilot。"),
                            WARN,
                        ))
                        .child(self.pill_button("下载页", Action::Releases)),
                ),
            }
        }

        fn version_row(self, status: Option<&Status>) -> View {
            let pending = self.pending.get();
            let title = status.map_or_else(
                || concat!("TypePilot ", env!("CARGO_PKG_VERSION")).to_owned(),
                |d| format!("TypePilot {}", d.version),
            );
            let (subtitle, is_warn) =
                status.map_or_else(|| ("正在读取…".to_owned(), false), Status::version_subtitle);
            let can_check = status.is_some_and(|d| d.core_running && d.updates.can_check);
            let checking = pending == Some(Action::Check)
                || status.is_some_and(|d| {
                    d.core_running && d.updates.state == UpdateState::Ready && !d.updates.can_check
                });
            let button_label = if checking {
                "正在检查…".to_owned()
            } else if let Some(ver) = status.and_then(|d| d.updates.available.as_deref()) {
                format!("更新至 {ver}")
            } else {
                "检查更新".to_owned()
            };
            line(INFO)
                .child(description(
                    &title,
                    &subtitle,
                    if is_warn { WARN } else { SUB },
                ))
                .child(
                    action(button_label.clone(), move || self.request(Action::Check))
                        .disabled(move || pending.is_some() || !can_check)
                        .h(px(31.))
                        .min_w(px(90.))
                        .px(px(12.))
                        .bg(FILL)
                        .hover(|s| s.opacity(0.89))
                        .child(label(button_label, 13., ON_FILL).font_weight(FontWeight::SEMIBOLD)),
                )
        }

        pub fn page(self, regions_enabled: bool) -> View {
            let pending = self.pending.get();
            let status = self.status.get();
            let data = status
                .as_ref()
                .and_then(|res| res.as_ref().ok())
                .map(Rc::as_ref);
            let mut body = view().px(px(2.)).pb(px(12.));

            if let Some(Err(why)) = status {
                body = body.child(
                    line(POWER)
                        .border_b_1()
                        .border_color(RULE)
                        .child(description("无法加载设置", why, WARN))
                        .child(self.pill_button("重新读取", Action::Read)),
                );
            } else if let Some(d) = data.filter(|d| !d.core_running) {
                body = body
                    .child(
                        line(POWER)
                            .border_b_1()
                            .border_color(RULE)
                            .child(description(
                                "核心未运行",
                                "启动后可管理开机自启、辅助功能权限与更新。",
                                WARN,
                            ))
                            .child(self.pill_button("启动", Action::StartCore)),
                    )
                    .child(self.version_row(Some(d)));
            } else {
                body = body
                    .child(self.startup_row(data))
                    .child(self.accessibility_row(data, regions_enabled))
                    .child(self.update_rows(data))
                    .child(self.version_row(data));
            }

            let notice = match pending {
                Some(Action::StartCore) => Some(("正在启动主程序…".to_owned(), SUB)),
                Some(Action::Startup(_)) => Some(("正在保存开机自启设置…".to_owned(), SUB)),
                Some(Action::AutoCheck(_) | Action::AutoDownload(_)) => {
                    Some(("正在保存更新设置…".to_owned(), SUB))
                }
                Some(Action::Check) => Some(("正在打开更新窗口…".to_owned(), SUB)),
                _ => self.notice.get().map(|note| (note, WARN)),
            };
            if let Some((note, color)) = notice {
                body = body.child(
                    text(note)
                        .text_size(px(12.))
                        .text_color(color)
                        .number_of_lines(3u32)
                        .pt(px(6.)),
                );
            }

            let footer = row()
                .border_t_1()
                .border_color(RULE)
                .h(px(42.))
                .justify_between()
                .child(row().gap(px(6.)).child(glyph(LOCK, 13., SUB)).child(label(
                    "检查更新不会上传输入内容",
                    11.5,
                    SUB,
                )))
                .child(
                    action("GitHub 发布页", move || self.request(Action::Releases))
                        .disabled(move || self.pending.get().is_some())
                        .gap(px(4.))
                        .h(px(27.))
                        .px(px(6.))
                        .child(label("GitHub 发布页", 12., SUB))
                        .child(glyph(EXTERNAL, 13., SUB)),
                );

            view()
                .flex_1()
                .child(heading("设置", view()))
                .child(scroll().flex_1().child(body))
                .child(footer)
        }
    }

    fn line(path: &str) -> View {
        row().gap(px(12.)).min_h(px(66.)).py(px(12.)).child(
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
            .gap(px(4.))
            .child(strong(title, 14.))
            .child(
                text(hint.to_owned())
                    .text_size(px(12.))
                    .text_color(color)
                    .number_of_lines(3u32),
            )
    }
}

#[cfg(target_os = "macos")]
pub use ui::Settings;
