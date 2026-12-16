mod model;
mod picker;
mod stats;
mod visual;

use model::{Command, Model, PICKS, Slot};
use nsh_base::{popover, switch};
use nsh_core::{element::desktop, prelude::*};
use nsh_platform_macos as platform;
use pilot::CHROME;
use std::rc::Rc;
use visual::*;

#[derive(Clone, Copy)]
struct Controls {
    cmd: Signal<Option<Command>>,
    picking: Signal<bool>,
}

impl Controls {
    fn busy(self) -> bool {
        self.cmd.get().is_some()
    }

    fn send(self, cmd: Command) {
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
        .child(view().h(px(44.)).window_drag(true))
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
                    .child(label("核心未运行", 12., WARN))
                    .child(
                        action("启动", move || ui.send(Command::Start))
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

fn heading(title: &str, button: impl IntoElement) -> View {
    row()
        .h(px(76.))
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
        Some(_) => ("未单独设置的应用都使用这个输入源。", SUB),
        None => ("回到应用时恢复上次的输入源。", SUB),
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

fn column_titles() -> View {
    row()
        .h(px(39.))
        .pt(px(10.))
        .pl(px(2.))
        .pr(px(9.))
        .justify_between()
        .child(label("应用", 12., SUB))
        .child(label("输入源", 12., SUB))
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
    if id == CHROME && !rule.ignored {
        for (slot, title, path, t) in [
            (Slot::Address, "地址栏", ADDRESS, rule.address.as_ref()),
            (Slot::Page, "网页", WEB, rule.page.as_ref()),
        ] {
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
                    .child(label(title, 13., SUB).flex_1())
                    .child(picker::source(model, ui, id, slot, t)),
            );
        }
        group = group.pb(px(9.));
    }
    group
}

fn rules(model: &Rc<Model>, ui: Controls) -> View {
    let mut ids: Vec<_> = model
        .rules
        .apps
        .keys()
        .filter(|id| !PICKS.contains(&id.as_str()))
        .cloned()
        .collect();
    ids.sort_by_cached_key(|id| model.app(id));
    ids.extend(
        PICKS
            .into_iter()
            .filter(|id| model.catalog.apps.contains_key(*id) || model.rules.apps.contains_key(*id))
            .map(str::to_owned),
    );
    if let Some(id) = &model.pending_app {
        ids.retain(|v| v != id);
        ids.insert(0, id.clone());
    }
    let explicit = ids.len();
    if model.rules.fixed.is_none() {
        let mut memories: Vec<_> = model
            .state
            .remembered
            .keys()
            .filter(|id| {
                !model.rules.apps.contains_key(*id)
                    && !PICKS.contains(&id.as_str())
                    && Some(*id) != model.pending_app.as_ref()
            })
            .cloned()
            .collect();
        memories.sort_by_cached_key(|id| model.app(id));
        ids.extend(memories);
    }
    let page = view()
        .flex_1()
        .child(heading("应用规则", picker::add(ui)))
        .child(global(model, ui))
        .child(column_titles());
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
    let (path, hint) = if model.rules.paused {
        (PAUSE, "已暂停自动切换")
    } else {
        (LOCK, "仅保存在本机")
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
            s.w(px(268.)).p(px(15.)).gap(px(10.)).rounded(px(13.))
                .bg(PAPER).border_1().border_color(RULE).shadow_lg()
        })
        .child(strong("Chrome 分区", 14.))
        .child(text("地址栏和网页可分别指定输入源。使用分区需要给 TypePilot 授予辅助功能权限。授权状态可在菜单栏查看。")
            .text_size(px(13.)).text_color(SUB))
        .child(
            action("打开辅助功能设置", move || ui.send(Command::Permission))
                .h(px(30.)).bg(PILL)
                .child(label("打开辅助功能设置", 13., TAG)),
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
                .child(label(hint, 11.5, SUB)),
        )
        .child(help)
}

fn content() -> impl IntoElement {
    let data = signal(None::<Rc<Model>>);
    let today = signal(true);
    let send = signal(Some(Command::Start));
    let stats = signal(false);
    let picking = signal(false);
    let ui = Controls { cmd: send, picking };
    let stale = signal(false);
    let refreshing = signal(false);
    spawn(async move {
        if let Ok(Some(mut changes)) = run_on_main_thread(model::changes).await {
            while changes.recv().await.is_some() {
                stale.set(true);
            }
        }
    });
    desktop::current_window().on_focus_change(move |focused| {
        if focused && send.get().is_none() {
            stale.set(true);
        }
    });
    effect(move || {
        if let Some(cmd) = send.get() {
            spawn(async move {
                if cmd == Command::Start
                    && let Ok(started) = run_on_main_thread(model::start_core).await
                {
                    let _ = started.await;
                }
                let result = run_on_main_thread(move || Model::apply(cmd)).await;
                data.set(Some(Rc::new(result.unwrap_or_else(|_| Model {
                    issue: Some("读取失败，请重试"),
                    ..Model::default()
                }))));
                picking.set(false);
                send.set(None);
            });
        }
    });
    // A background read must not disable the controls or overwrite a newer edit.
    effect(move || {
        if stale.get() && !refreshing.get() && !picking.get() && send.get().is_none() {
            refreshing.set(true);
            stale.set(false);
            spawn(async move {
                if let Ok(next) = run_on_main_thread(|| Model::apply(Command::Refresh)).await {
                    if picking.get() {
                        stale.set(true);
                    } else if send.get().is_none() {
                        data.set(Some(Rc::new(next)));
                    }
                }
                refreshing.set(false);
            });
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
        let mut right = view().flex_1().min_w(px(0.)).px(px(27.));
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
                    .child(column_titles()),
            );
        };
        if let Some(issue) = model.issue.or_else(|| {
            model
                .catalog
                .sources
                .is_empty()
                .then_some("没有可用的键盘输入源")
        }) {
            let banner = row()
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
                        .p(px(7.))
                        .child(strong("重新读取", 13.)),
                );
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
    title.height = Some(px(44.));
    title.controls_offset = Some(point(px(18.), px(16.)));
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
fn main() -> impl std::process::Termination {
    platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<App>()),
        platform::AppOptions {
            title: "TypePilot".into(),
            app_id: "app.typepilot.panel".into(),
            size: (772, 524),
            ..Default::default()
        },
    )
}
