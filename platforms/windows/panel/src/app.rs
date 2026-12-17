use crate::{
    model::{self, Command, Model, PROFILE, Slot},
    picker, stats,
    visual::*,
};
use nsh_base::{popover, switch};
use nsh_core::{element::desktop, prelude::*};
use nsh_platform_windows as platform;
use pilot::{Mode, Target, supports_regions};
use std::rc::Rc;

#[derive(Clone, Copy)]
pub(crate) struct Controls {
    pub(crate) cmd: Signal<Option<Command>>,
    pub(crate) picking: Signal<bool>,
}

impl Controls {
    pub(crate) fn busy(self) -> bool {
        self.cmd.get().is_some()
    }

    pub(crate) fn send(self, cmd: Command) {
        if !self.busy() {
            self.cmd.set(Some(cmd));
        }
    }
}

fn sidebar(model: Option<&Model>, ui: Controls, stats: Signal<bool>) -> View {
    let tab = |title: &str, path: &str, is_stats: bool| {
        let active = is_stats == stats.get();
        action(title, move || stats.set(is_stats))
            .h(px(36.))
            .px(px(12.))
            .gap(px(11.))
            .justify_start()
            .accessibility_state(AccessibilityState {
                selected: active,
                ..Default::default()
            })
            .when(active, |v| v.bg(SELECTED).shadow_sm())
            .child(glyph(path, 17., if active { ACCENT } else { SUB }))
            .child(
                label(title, 13.5, if active { INK } else { SUB }).font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                }),
            )
    };
    let mut rail = view()
        .w(px(195.))
        .flex_shrink_0()
        .px(px(13.))
        .pb(px(16.))
        .bg(RAIL)
        .border_r_1()
        .border_color(RULE)
        // Windows caption buttons sit on the top-right, so the left rail uses a compact drag inset.
        .child(view().h(px(16.)).window_drag(true))
        .child(brand())
        .child(
            view()
                .gap(px(4.))
                .child(tab("应用规则", GRID, false))
                .child(tab("切换统计", GRAPH, true)),
        )
        .child(view().flex_1().window_drag(true));
    if let Some(m) = model.filter(|v| !v.catalog.sources.is_empty()) {
        let mut bottom = view()
            .mx(px(12.))
            .child(stats::summary(m))
            .child(view().h(px(1.)).bg(RULE).mb(px(10.)));
        if !m.catalog.running {
            bottom = bottom.child(
                row()
                    .justify_between()
                    .h(px(36.))
                    .child(label("自动切换未启动", 12., WARN))
                    .child(
                        action("启动", move || ui.send(Command::Start))
                            .disabled(move || ui.busy())
                            .p(px(6.))
                            .child(label("启动", 13., TAG)),
                    ),
            );
        } else {
            let on = !m.rules.paused;
            let auto = switch()
                .checked(on)
                .accessibility_label("自动切换")
                .disabled(move || ui.busy())
                .flex_row_reverse()
                .justify_between()
                .items_center()
                .h(px(36.))
                .cursor_pointer()
                .focus_visible(|s| {
                    s.outline(px(2.))
                        .outline_offset(px(2.))
                        .outline_color(ACCENT)
                })
                .track_style(move |s| {
                    s.w(px(32.)).h(px(20.)).p(px(2.)).rounded_full().bg(if on {
                        BRIGHT
                    } else {
                        AdaptiveColor::rgb(0x959598, 0x757578)
                    })
                })
                .thumb_style(move |s| {
                    s.w(px(16.))
                        .h(px(16.))
                        .rounded_full()
                        .bg(WHITE)
                        .translate_x(px(if on { 12. } else { 0. }))
                        .shadow_sm()
                })
                .on_change(move |_: &bool| ui.send(Command::Pause))
                .child(label("自动切换", 13., INK).font_weight(FontWeight::MEDIUM));
            bottom = bottom.child(auto);
        }
        rail = rail.child(bottom);
    }
    rail
}

pub(crate) fn heading(title: &str, button: impl IntoElement) -> View {
    row()
        .h(px(58.))
        .pb(px(6.))
        .flex_shrink_0()
        .child(
            row()
                .flex_1()
                .h_full()
                .window_drag(true)
                .child(strong(title, 22.)),
        )
        .child(button)
}

fn auto_icon() -> View {
    view()
        .w(px(34.))
        .h(px(34.))
        .rounded(px(10.))
        .bg(TINT)
        .items_center()
        .justify_center()
        .child(glyph(AUTO, 20., ACCENT))
}

fn global(model: &Model, ui: Controls) -> View {
    let selected = model.rules.fixed.as_ref();
    let (hint, color) = match selected {
        Some(t) if model.missing(t) => ("输入源已移除，请重新选择。", WARN),
        Some(_) => ("未单独设置的应用都使用这个输入目标。", SUB),
        None => ("在应用里手动切换一次，下次回来自动恢复。", SUB),
    };
    row()
        .min_h(px(67.))
        .flex_shrink_0()
        .gap(px(12.))
        .pb(px(15.))
        .border_b_1()
        .border_color(RULE)
        .child(auto_icon())
        .child(
            view()
                .flex_1()
                .gap(px(4.))
                .child(strong("全局模式", 14.))
                .child(
                    text(hint)
                        .text_size(px(12.))
                        .text_color(color)
                        .number_of_lines(2u32),
                ),
        )
        .child(picker::source(model, ui, "", Slot::App, selected))
}

fn column_titles(first_run: bool) -> View {
    row()
        .h(px(39.))
        .pt(px(10.))
        .pl(px(2.))
        .pr(px(9.))
        .justify_between()
        .child(label(
            if first_run {
                "应用　选择右侧的输入法即可保存"
            } else {
                "应用"
            },
            12.,
            SUB,
        ))
        .child(label("输入目标", 12., SUB))
}

fn app_row(model: &Model, id: &str, ui: Controls) -> View {
    let rule = model.rules.apps.get(id).cloned().unwrap_or_default();
    let name = model.app(id);
    let mut left = view()
        .flex_1()
        .min_w(px(0.))
        .gap(px(2.))
        .child(label(&name, 14., INK).font_weight(FontWeight::MEDIUM));
    if !rule.ignored
        && rule.target.is_none()
        && model.rules.fixed.is_none()
        && let Some(t) = model.state.remembered.get(id)
    {
        left = left.child(label(
            format!("记忆 · {}", model.name(t)),
            11.,
            if model.missing(t) { WARN } else { SUB },
        ));
    }
    let mut group = view().child(
        row()
            .h(px(52.))
            .gap(px(11.))
            .child(icon(model.catalog.icons.get(id), &name, 35.))
            .child(left)
            .child(picker::source(
                model,
                ui,
                id,
                Slot::App,
                rule.target.as_ref(),
            )),
    );
    if supports_regions(id) && !rule.ignored {
        let pinyin = model
            .catalog
            .mode_sources
            .iter()
            .find(|id| win_common::is_microsoft_pinyin(id));
        for (slot, title, path, t) in [
            (Slot::Address, "地址栏", ADDRESS, rule.address.as_ref()),
            (Slot::Page, "网页", WEB, rule.page.as_ref()),
        ] {
            let mut region = row()
                .gap(px(9.))
                .flex_1()
                .min_w(px(0.))
                .child(label(title, 13., SUB));
            if t.is_none()
                && (slot == Slot::Address
                    || rule
                        .address
                        .as_ref()
                        .is_some_and(|t| t.mode == Some(Mode::Latin)))
                && let Some(source) = pinyin
            {
                let (mode, caption) = if slot == Slot::Address {
                    (Mode::Latin, "用英文")
                } else {
                    (Mode::Native, "用中文")
                };
                let key = Target::new(source, Some(mode)).to_key();
                let id = id.to_owned();
                region = region.child(
                    action(format!("{title}{caption}（微软拼音）"), move || {
                        ui.send(Command::Set(id.clone(), slot, key.clone()))
                    })
                    .disabled(move || ui.busy())
                    .h(px(26.))
                    .px(px(8.))
                    .rounded(px(6.))
                    .bg(TINT)
                    .child(label(caption, 12., TAG).font_weight(FontWeight::MEDIUM)),
                );
            }
            let stem = view()
                .absolute()
                .left(px(17.))
                .top(px(-3.))
                .w(px(17.))
                .h(px(21.))
                .border_l_1()
                .border_b_1()
                .border_color(RULE)
                .rounded_bl(px(7.));
            group = group.child(
                row()
                    .pl(px(46.))
                    .gap(px(9.))
                    .h(px(35.))
                    .when(slot == Slot::Address, |v| {
                        v.child(
                            view()
                                .absolute()
                                .left(px(17.))
                                .top(px(0.))
                                .h_full()
                                .w(px(1.))
                                .bg(RULE),
                        )
                    })
                    .child(stem)
                    .child(glyph(path, 15., SUB))
                    .child(region)
                    .child(picker::source(model, ui, id, slot, t)),
            );
        }
        group = group.pb(px(9.));
    }
    group
}

fn rules(model: &Rc<Model>, ui: Controls) -> View {
    let (ids, explicit) = model.ordered_apps(&PROFILE);
    let page = view()
        .flex_1()
        .child(heading("应用规则", picker::add(ui)))
        .child(global(model, ui))
        .child(column_titles(
            model.rules.apps.is_empty() && model.pending_app.is_none(),
        ));
    if ids.is_empty() {
        return page.child(view().flex_1().items_center().justify_center().child(label(
            "还没有应用，点右上角添加。",
            13.,
            SUB,
        )));
    }
    let ids = Rc::new(ids);
    let items = model.clone();
    let rows = list(ids.len(), move |at| {
        let ids = ids.clone();
        let items = items.clone();
        dynamic(move || {
            let i = at.index();
            let mut cell = view().px(px(8.));
            if i > 0 {
                cell = cell.border_t_1().border_color(RULE);
            }
            if i == explicit {
                cell = cell.child(label("自动记忆", 12., SUB).py(px(10.)));
            }
            if let Some(id) = ids.get(i) {
                cell = cell.child(app_row(&items, id, ui));
            }
            cell
        })
    })
    .flex_1()
    .mx(px(-8.))
    .estimated_item_size(px(53.));
    page.child(rows)
}

fn footer(model: &Model, ui: Controls) -> View {
    let (path, hint) = if !model.catalog.running {
        (PAUSE, "启动后规则才会生效")
    } else if model.rules.paused {
        (PAUSE, "已暂停自动切换")
    } else {
        (LOCK, "规则仅保存在本机")
    };
    let trigger = row()
        .gap(px(6.))
        .rounded(px(6.))
        .h(px(27.))
        .px(px(5.))
        .cursor_pointer()
        .accessible(true)
        .label("Chrome 分区说明")
        .hover(|s| s.bg(HOVER))
        .active(|s| s.opacity(0.72))
        .focus_visible(|s| s.outline(px(2.)).outline_color(ACCENT))
        .child(glyph(INFO, 13., SUB))
        .child(label("Chrome 分区说明", 12., SUB));
    let help = popover()
        .placement(Placement::Top)
        .align(Align::End)
        .margin(px(10.))
        .offset(px(5.))
        .trigger(trigger)
        .popup_style(|s| {
            s.w(px(276.))
                .p(px(15.))
                .gap(px(10.))
                .rounded(px(13.))
                .bg(PAPER)
                .border_1()
                .border_color(RULE)
                .shadow_lg()
        })
        .child(strong("Chrome 分区", 14.))
        .child(
            text("想在地址栏打英文、网页打中文？先点地址栏旁的「用英文」，再点网页旁的「用中文」。\n\n网页未指定时，优先沿用应用或全局设置、自动记忆。都没有时，恢复进入地址栏前的模式。\n\n两个区域都选「跟随应用」即可关闭分区。TypePilot 不读取网址或输入内容。")
                .text_size(px(13.))
                .text_color(SUB),
        );
    row()
        .border_t_1()
        .border_color(RULE)
        .h(px(42.))
        .justify_between()
        .child(
            row()
                .gap(px(6.))
                .child(glyph(path, 13., SUB))
                .child(dynamic(move || {
                    label(
                        match ui.cmd.get() {
                            Some(Command::Start) => "正在启动…",
                            Some(
                                Command::Pause
                                | Command::Global(_)
                                | Command::Set(..)
                                | Command::Seconds(_),
                            ) => "正在保存…",
                            _ => hint,
                        },
                        11.5,
                        SUB,
                    )
                })),
        )
        .child(help)
}

fn content() -> impl IntoElement {
    let data = signal(None::<Rc<Model>>);
    let today = signal(true);
    let send = signal(Some(Command::Refresh));
    let stats = signal(false);
    let picking = signal(false);
    let ui = Controls { cmd: send, picking };
    let stale = signal(false);
    let (request_refresh, mut requests) = tokio::sync::mpsc::channel(1);
    spawn(async move {
        if let Ok(Some(mut changes)) = run_on_main_thread(model::changes).await {
            while changes.recv().await.is_some() {
                stale.set(true);
            }
        }
    });
    spawn(async move {
        if let Ok(Some(quit_rx)) = run_on_main_thread(model::quit_signal).await
            && quit_rx.await.is_ok()
        {
            desktop::quit();
        }
    });
    spawn(async move {
        let _ = run_on_main_thread(model::apply_window_icon).await;
    });
    desktop::current_window().on_focus_change(move |focused| {
        if focused && send.get().is_none() {
            stale.set(true);
        }
    });
    effect(move || {
        if let Some(cmd) = send.get() {
            spawn(async move {
                data.set(Some(Rc::new(model::apply(cmd).await)));
                picking.set(false);
                send.set(None);
            });
        }
    });
    // An effect owns and cancels its tasks when it reruns. Keep the
    // consumer on the window instead so clearing stale cannot cancel it.
    effect(move || {
        if stale.get() && !picking.get() && send.get().is_none() {
            stale.set(false);
            let _ = request_refresh.try_send(());
        }
    });
    spawn(async move {
        while requests.recv().await.is_some() {
            let Some(previous) = data.get() else {
                continue;
            };
            let next = model::apply(Command::Refresh).await;
            if picking.get() {
                stale.set(true);
            } else if send.get().is_none()
                && data.with(|current| current.as_ref().is_some_and(|m| Rc::ptr_eq(&previous, m)))
            {
                data.set(Some(Rc::new(next)));
            }
        }
    });
    view().flex_1().bg(PAPER).child(dynamic(move || {
        let m = data.get();
        let stats_open = stats.get();
        let title = if stats_open {
            "切换统计"
        } else {
            "应用规则"
        };
        // Reserve 36pt at the top of the right pane so native Windows `─ □ ✕` caption buttons
        // (~138x32pt on the top-right) never overlap action buttons or segment controls.
        let mut right = view()
            .flex_1()
            .min_w(px(0.))
            .px(px(27.))
            .child(view().h(px(36.)).flex_shrink_0().window_drag(true));
        let shell =
            row()
                .flex_1()
                .gap(px(0.))
                .items_stretch()
                .child(sidebar(m.as_deref(), ui, stats));
        let Some(model) = m else {
            return shell.child(
                right
                    .child(heading(title, view()))
                    .child(
                        row()
                            .h(px(67.))
                            .pb(px(15.))
                            .gap(px(12.))
                            .child(auto_icon())
                            .child(
                                view()
                                    .gap(px(4.))
                                    .child(strong("全局模式", 14.))
                                    .child(label("正在读取输入源…", 12., SUB)),
                            ),
                    )
                    .child(column_titles(false)),
            );
        };
        if let Some(issue) = model.issue.or_else(|| {
            model
                .catalog
                .sources
                .is_empty()
                .then_some("没有可用的键盘输入源")
        }) {
            let mut banner = row()
                .py(px(8.))
                .child(
                    text(issue)
                        .text_size(px(13.))
                        .text_color(WARN)
                        .number_of_lines(3u32)
                        .flex_1(),
                )
                .child(
                    action("重新读取", move || ui.send(Command::Refresh))
                        .disabled(move || ui.busy())
                        .p(px(7.))
                        .child(strong("重新读取", 13.)),
                );
            if model.catalog.sources.is_empty() && model.issue.is_none() {
                banner = banner.child(
                    action("打开键盘设置", move || ui.send(Command::Permission))
                        .disabled(move || ui.busy())
                        .p(px(7.))
                        .child(label("打开键盘设置", 13., TAG)),
                );
            }
            if model.catalog.sources.is_empty() || (stats_open && model.state_unavailable) {
                return shell.child(right.child(heading(title, view())).child(banner));
            }
            right = right.child(banner);
        }
        let page = if stats_open {
            stats::page(&model, ui, today)
        } else {
            rules(&model, ui)
        };
        shell.child(right.child(page).child(footer(&model, ui)))
    }))
}

#[component]
fn App() -> impl IntoElement {
    let mut attrs = nsh_core::desktop::WindowAttributes::default();
    let mut title = nsh_core::desktop::TitleBarOptions::default();
    title.style = nsh_core::desktop::TitleBarStyle::Hidden;
    title.height = Some(px(36.));
    attrs.title_bar = Some(title);
    attrs.min_size = Some(Some(size(px(680.), px(462.))));
    desktop::window()
        .id("sidebar")
        .title("TypePilot")
        .attributes(attrs)
        .default_size(size(px(772.), px(524.)))
        .restore_bounds(true)
        .on_open_change(|event| {
            if !event.open {
                desktop::quit();
            }
        })
        .content(content)
}

pub(crate) fn run() -> impl std::process::Termination {
    let background = std::env::args().skip(1).any(|arg| arg == "--background");
    platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<App>()),
        platform::AppOptions {
            title: "TypePilot".into(),
            app_id: "app.typepilot.panel".into(),
            icon: model::sibling_icon_path(),
            size: (772, 524),
            single_instance: true,
            background,
            ..Default::default()
        },
    )
}
