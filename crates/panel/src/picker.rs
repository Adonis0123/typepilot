use crate::{
    Controls,
    model::{Command, Model, Slot},
    visual::*,
};
use nsh_base::{
    SelectElement, SelectEntry, SelectEvent, SelectGroup, SelectItem, SelectValue, select,
};
use nsh_core::prelude::*;
use pilot::Target;

fn mark(key: &str) -> View {
    let short = match key {
        "com.apple.keylayout.ABC" => "A",
        "com.apple.inputmethod.SCIM.ITABC" => "拼",
        _ => {
            return view()
                .w(px(17.))
                .items_center()
                .child(glyph(KEYBOARD, 16., SUB));
        }
    };
    view()
        .w(px(17.))
        .h(px(17.))
        .rounded(px(4.5))
        .bg(TINT)
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .child(label(short, 10.5, TAG).font_weight(FontWeight::SEMIBOLD))
}

fn menu(ui: Controls, scope: String, candidate: bool) -> SelectElement {
    let el = select()
        .disabled(move || ui.busy())
        .accessibility_label(scope)
        .cover(false).align(Align::End).offset(px(5.)).margin(px(10.))
        .popup_style(|s| s.bg(PAPER).min_w(px(200.)).rounded(px(13.))
            .p(px(5.)).border_1().border_color(RULE).shadow_lg())
        .list_style(|s| s.max_h(px(265.)))
        .item_style(|s| s.h(px(32.)).rounded(px(8.)).justify_center().cursor_pointer())
        .item_class("focus:bg-[#f1f1f2] dark:focus:bg-[#48484a] focus-visible:outline-2 focus-visible:outline-[#c9421b] dark:focus-visible:outline-[#ffd078]")
        .group_style(|s|s.h(px(9.)).justify_center())
        .render_group(|_: &SelectGroup| view().mx(px(6.)).h(px(1.)).bg(RULE))
        .on_open_change(move |event:&SelectEvent| {
            if let SelectEvent::OpenChange(next, _) = event {
                ui.picking.set(*next);
                if candidate && !next && !ui.busy() {ui.send(Command::Refresh);}
            }
        });
    if reduce_motion() {
        el
    } else {
        el.popup_class("transition duration-150 ease-out")
            .popup_starting_style(|s| s.translate_y(px(-3.)).opacity(0.))
            .popup_ending_style(|s| s.opacity(0.))
    }
}

struct Choice {
    title: String,
    key: String,
    options: Vec<SelectItem>,
    missing: bool,
    global: bool,
    timed: bool,
    initial: bool,
}

fn picker(
    scope: String,
    choice: Choice,
    ui: Controls,
    change: impl Fn(String) -> Command + 'static,
) -> View {
    let Choice {
        title,
        key,
        options,
        missing,
        global,
        timed,
        initial,
    } = choice;
    let assigned = !timed && !key.is_empty() && key != "-";
    let tint = if missing {
        WARN
    } else if assigned || global || timed {
        INK
    } else {
        SUB
    };
    let trigger = row()
        .h(px(30.))
        .gap(px(7.))
        .max_w(px(196.))
        .px(px(8.))
        .rounded(px(8.))
        .cursor_pointer()
        .justify_end()
        .when(global || timed, |v| v.bg(PILL).px(px(10.)).gap(px(9.)))
        .hover(|s| s.bg(HOVER))
        .expanded_style(nsh_core::element::Style::from(
            nsh_core::element::StyleRefinement::default()
                .bg(PILL)
                .outline(px(1.))
                .outline_color(RULE),
        ))
        .active(|s| s.opacity(0.72))
        .focus_visible(|s| {
            s.outline(px(2.))
                .outline_offset(px(2.))
                .outline_color(ACCENT)
        })
        .disabled_style(|s| s.opacity(0.65))
        .when(assigned && !missing, |v| v.child(mark(&key)))
        .child(
            label(title, 13., tint).font_weight(if assigned || global || timed {
                FontWeight::MEDIUM
            } else {
                FontWeight::NORMAL
            }),
        )
        .child(glyph(MENU, 12., SUB));
    let dropdown = menu(ui, scope, initial)
        .on_open(move || ui.picking.set(true))
        .items(options)
        .value(SelectValue::from(key.clone()))
        .default_open(initial)
        .trigger(trigger)
        .render_item(move |item: &SelectEntry| {
            let id = item.value.as_ref();
            let checked = key == id;
            let tick = view()
                .w(px(15.))
                .flex_shrink_0()
                .when(checked, |v| v.child(glyph(CHECK, 15., ACCENT)));
            let tile = view().w(px(19.)).items_center().flex_shrink_0();
            let tile = match id {
                _ if timed => tile.child(glyph(CLOCK, 16., SUB)),
                "" => tile.child(glyph(if global { AUTO } else { FOLLOW }, 16., SUB)),
                "-" => tile.child(glyph(IGNORE, 16., SUB)),
                _ => tile.child(mark(id)),
            };
            row()
                .px(px(7.))
                .gap(px(8.))
                .h(px(32.))
                .child(tick)
                .child(tile)
                .child(
                    label(item.title.to_string(), 13.5, INK)
                        .font_weight(if checked {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .flex_1(),
                )
        })
        .on_change(move |v: &Option<SharedString>| {
            if let Some(v) = v {
                ui.send(change(v.to_string()));
            }
        });
    view().flex_shrink_0().items_end().child(dropdown)
}

pub fn source(
    model: &Model,
    ui: Controls,
    id: &str,
    slot: Slot,
    selected: Option<&Target>,
) -> View {
    let global = id.is_empty();
    let app = !global && slot == Slot::App;
    let ignored = app && model.rules.apps.get(id).is_some_and(|rule| rule.ignored);
    let base = if global {
        "自动记忆"
    } else if app {
        "跟随全局"
    } else {
        "跟随应用"
    };
    let key = if ignored {
        "-".into()
    } else {
        selected.map_or_else(String::new, |s| s.source.clone())
    };
    let missing = !ignored && selected.is_some_and(|t| model.missing(t));
    let title = if ignored {
        "已忽略".into()
    } else if missing {
        "输入源已移除".into()
    } else {
        selected.map_or_else(|| base.into(), |t| model.name(t))
    };
    let mut options = vec![SelectItem::new("", base)];
    let mut sources: Vec<_> = model.catalog.sources.iter().collect();
    sources.sort_by_key(|(k, _)| match k.as_str() {
        "com.apple.keylayout.ABC" => 0,
        "com.apple.inputmethod.SCIM.ITABC" => 1,
        _ => 2,
    });
    for (key, name) in sources {
        options.push(SelectItem::new(key.clone(), name.clone()).group("输入源"));
    }
    if app {
        options.push(SelectItem::new("-", "忽略此应用").group("忽略"));
    }
    let scope = match slot {
        Slot::Address => "Chrome 地址栏".to_owned(),
        Slot::Page => "Chrome 网页".to_owned(),
        Slot::App if global => "全局模式".to_owned(),
        Slot::App => model.app(id),
    };
    let initial = app && model.pending_app.as_deref() == Some(id);
    let id = id.to_owned();
    picker(
        format!("{scope}的输入源"),
        Choice {
            title,
            key,
            options,
            missing,
            global,
            timed: false,
            initial,
        },
        ui,
        move |value| {
            if global {
                Command::Global(value)
            } else {
                Command::Set(id.clone(), slot, value)
            }
        },
    )
}

pub fn seconds(model: &Model, ui: Controls) -> View {
    let key = model.rules.seconds.to_string();
    let options = [0.5, 1., 1.6, 2., 3., 5.]
        .into_iter()
        .map(|n| SelectItem::new(format!("{n}"), format!("{n} 秒 / 次")))
        .collect();
    picker(
        "每次手动切换耗时".into(),
        Choice {
            title: format!("{key} 秒 / 次"),
            key,
            options,
            missing: false,
            global: false,
            timed: true,
            initial: false,
        },
        ui,
        Command::Seconds,
    )
}

pub fn add(ui: Controls) -> impl IntoElement {
    let choices = signal(None::<Result<std::rc::Rc<crate::model::AppChoices>, ()>>);
    let options = move || {
        choices.with(|result| {
            let mut items = vec![];
            if let Some(Ok(data)) = result {
                items.extend(
                    data.apps
                        .iter()
                        .map(|(k, v)| SelectItem::new(k.clone(), v.clone()).group("正在运行")),
                );
                items.sort_by_cached_key(|item| item.title.to_lowercase());
            }
            if result.is_some() {
                let title = if matches!(result, Some(Err(_))) {
                    "读取失败，从磁盘选择…"
                } else {
                    "选择其他应用…"
                };
                items.insert(0, SelectItem::new("", title));
            }
            items
        })
    };
    let trigger = row()
        .gap(px(4.))
        .rounded(px(8.))
        .bg(FILL)
        .h(px(31.))
        .px(px(11.))
        .cursor_pointer()
        .focus_visible(|s| {
            s.outline(px(2.))
                .outline_offset(px(2.))
                .outline_color(ACCENT)
        })
        .active(|s| s.opacity(0.72))
        .hover(|s| s.opacity(0.89))
        .child(glyph(PLUS, 15., ON_FILL))
        .child(label("添加应用", 13., ON_FILL).font_weight(FontWeight::MEDIUM));
    menu(ui, "添加应用".into(), false)
        .on_open(move || {
            spawn(async move {
                let apps = run_on_main_thread(crate::model::applications)
                    .await
                    .unwrap_or(Err(()))
                    .map(std::rc::Rc::new);
                choices.set(Some(apps));
            });
        })
        .items(options)
        .searchable(true)
        .search_placeholder("搜索应用")
        .search_accessibility_label("搜索正在运行的应用")
        .search_style(|s| {
            s.text_size(px(13.))
                .text_color(INK)
                .h(px(32.))
                .px(px(9.))
                .bg(PILL)
                .rounded(px(7.))
        })
        .empty(dynamic(move || {
            let loading = choices.with(Option::is_none);
            let hint = if loading {
                "正在读取应用…"
            } else {
                "没有匹配的应用"
            };
            view()
                .p(px(8.))
                .gap(px(8.))
                .items_center()
                .child(label(hint, 13., SUB))
                .when(!loading, |v| {
                    v.child(
                        action("选择其他应用", move || {
                            ui.send(Command::Add(String::new()))
                        })
                        .h(px(30.))
                        .px(px(10.))
                        .child(label("选择其他应用…", 13., TAG)),
                    )
                })
        }))
        .trigger(trigger)
        .render_item(move |item: &SelectEntry| {
            let line = row().px(px(8.)).h(px(32.));
            let line = if item.value.is_empty() {
                line.child(glyph(FOLDER, 19., SUB))
            } else {
                line.child(choices.with(|result| {
                    let image = result
                        .as_ref()
                        .and_then(|r| r.as_ref().ok())
                        .and_then(|app| app.icons.get(item.value.as_ref()));
                    icon(image, item.title.as_ref(), 21.)
                }))
            };
            line.child(label(item.title.to_string(), 13., INK).flex_1())
        })
        .on_change(move |v: &Option<SharedString>| {
            if let Some(v) = v {
                ui.send(Command::Add(v.to_string()))
            }
        })
}
