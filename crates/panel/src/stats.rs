use crate::{Controls, model::Model, picker, visual::*};
use nsh_core::prelude::*;

fn plot(model: &Model, mini: bool) -> View {
    let week: Vec<_> = model
        .catalog
        .week
        .iter()
        .map(|(day, name)| (name, model.state.totals(Some(day)).switches))
        .collect();
    if mini && week.iter().all(|(_, n)| *n == 0) {
        return view().child(label("切换后显示近 7 天趋势", 11., SUB));
    }
    let max = week.iter().map(|&(_, n)| n).max().unwrap_or(0).max(1);
    let mut chart = row()
        .gap(px(if mini { 7. } else { 12. }))
        .items_end()
        .h(px(if mini { 43. } else { 103. }));
    for (i, (day, n)) in week.into_iter().enumerate() {
        let mut col = view().gap(px(6.)).flex_1().min_w(px(0.)).items_center();
        if !mini {
            col = col.child(label(n.to_string(), 11., SUB));
        }
        let height = if mini { 43. } else { 60. };
        let h = if n == 0 {
            1.5
        } else {
            (n as f32 / max as f32 * height).max(3.)
        };
        let bar = view()
            .w_full()
            .h(px(h))
            .rounded(px(if mini { 3. } else { 5. }))
            .bg(if i == 6 && n != 0 { BRIGHT } else { BAR });
        col = col.child(view().w_full().when(!mini, |v| v.px(px(8.))).child(bar));
        if !mini {
            col = col.child(label(day, 11., SUB));
        }
        chart = chart.child(col);
    }
    chart
}

pub fn summary(model: &Model) -> View {
    if model.state_unavailable {
        return view().pb(px(14.)).child(label("统计暂不可用", 12., WARN));
    }
    let n = model
        .catalog
        .week
        .last()
        .map(|(day, _)| model.state.totals(Some(day)).switches)
        .unwrap_or(0);
    view()
        .gap(px(11.))
        .pb(px(14.))
        .child(
            row()
                .justify_between()
                .child(label("今天切换", 12., SUB))
                .child(label(format!("{n} 次"), 12., INK).font_weight(FontWeight::MEDIUM)),
        )
        .child(plot(model, true))
}

fn line(path: &str, title: &str, right: impl IntoElement) -> View {
    row()
        .gap(px(12.))
        .min_h(px(54.))
        .border_b_1()
        .border_color(RULE)
        .child(glyph(path, 17., SUB))
        .child(label(title, 14., INK).flex_1())
        .child(right)
}

pub fn page(model: &Model, ui: Controls, today: Signal<bool>) -> View {
    let daily = today.get();
    let day = model.catalog.week.last().map(|(d, _)| d.as_str());
    let c = model.state.totals(if daily { day } else { None });
    let secs = c.estimate(model.rules.seconds);
    let estimate = if secs < 60. {
        format!("{secs:.1} 秒")
    } else if secs < 3600. {
        format!("{:.1} 分钟", secs / 60.)
    } else {
        format!("{:.1} 小时", secs / 3600.)
    };
    let segment = |title: &str, selected: bool| {
        action(title, move || today.set(selected))
            .h(px(26.))
            .px(px(13.))
            .rounded(px(6.))
            .accessibility_state(AccessibilityState {
                selected: daily == selected,
                ..Default::default()
            })
            .when(daily == selected, |v| v.bg(SELECTED).shadow_sm())
            .child(label(
                title,
                12.5,
                if daily == selected { INK } else { SUB },
            ))
    };
    let filter = row()
        .p(px(3.))
        .rounded(px(9.))
        .bg(PILL)
        .gap(px(1.))
        .child(segment("今天", true))
        .child(segment("累计", false));
    let mut details = view()
        .px(px(2.))
        .pb(px(12.))
        .child(
            view()
                .gap(px(8.))
                .pb(px(19.))
                .border_b_1()
                .border_color(RULE)
                .child(
                    row()
                        .justify_between()
                        .child(label("最近 7 天", 13., SUB))
                        .child(label("自动切换次数", 13., SUB)),
                )
                .child(plot(model, false)),
        )
        .child(line(
            SWITCH,
            "自动切换",
            strong(format!("{} 次", c.switches), 15.),
        ))
        .child(line(
            UNDO,
            "手动纠正",
            strong(format!("{} 次", c.corrections), 15.),
        ))
        .child(line(CLOCK, "估算节省时间", strong(estimate, 15.)))
        .child(line(AUTO, "每次手动切换耗时", picker::seconds(model, ui)));
    if c.failures > 0 {
        details =
            details.child(label(format!("有 {} 次切换未确认", c.failures), 12., WARN).pt(px(10.)));
    }
    let hint = if c.switches == 0 {
        "还没有自动切换记录。切换生效后，次数和估算时间会显示在这里。"
    } else {
        "自动切换后 5 秒内改回原输入源，计为一次纠正。估算时会扣除这些次数。"
    };
    details = details.child(
        text(hint)
            .text_color(SUB)
            .text_size(px(12.))
            .number_of_lines(3u32)
            .pt(px(12.)),
    );
    view()
        .flex_1()
        .child(crate::heading("切换统计", filter))
        .child(scroll().flex_1().child(details))
}
