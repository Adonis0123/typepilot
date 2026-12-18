use nsh_core::{element::ImageSrc, prelude::*};

pub const PAPER: AdaptiveColor = AdaptiveColor::rgb(0xfdfdfd, 0x29292b);
pub const INK: AdaptiveColor = AdaptiveColor::rgb(0x242425, 0xf3f3f3);
pub const SUB: AdaptiveColor = AdaptiveColor::rgb(0x636365, 0xcdcbca);
pub const RULE: AdaptiveColor = AdaptiveColor::rgb(0xeaeaec, 0x414143);
pub const RAIL: AdaptiveColor = AdaptiveColor::rgb(0xf2f2f3, 0x39393c);
pub const SELECTED: AdaptiveColor = AdaptiveColor::rgb(0xffffff, 0x4c4c50);
pub const PILL: AdaptiveColor = AdaptiveColor::rgb(0xf1f1f2, 0x353537);
pub const HOVER: AdaptiveColor = AdaptiveColor::rgb(0xf3f3f4, 0x404042);
pub const TINT: AdaptiveColor = AdaptiveColor::rgb(0xfce8e1, 0x5b492d);
pub const ACCENT: AdaptiveColor = AdaptiveColor::rgb(0xc9421b, 0xffd078);
pub const TAG: AdaptiveColor = AdaptiveColor::rgb(0xbb3c17, 0xffd078);
pub const BRIGHT: AdaptiveColor = AdaptiveColor::rgb(0xed572c, 0xf9b844);
pub const FILL: AdaptiveColor = AdaptiveColor::rgb(0xc9421b, 0xf9b844);
pub const ON_FILL: AdaptiveColor = AdaptiveColor::rgb(0xffffff, 0x36290d);
pub const WHITE: AdaptiveColor = AdaptiveColor::rgb(0xffffff, 0xffffff);
pub const BAR: AdaptiveColor = AdaptiveColor::rgb(0xd6d6d9, 0x56565a);
pub const WARN: AdaptiveColor = AdaptiveColor::rgb(0xad3a15, 0xffd078);

pub fn label(value: impl Into<String>, n: f32, color: AdaptiveColor) -> Text {
    text(value.into())
        .text_size(px(n))
        .text_color(color)
        .truncate()
}
pub fn strong(value: impl Into<String>, n: f32) -> Text {
    label(value, n, INK).font_weight(FontWeight::SEMIBOLD)
}
pub fn row() -> View {
    view().flex_row().items_center().gap(px(10.))
}
pub fn action(label: impl Into<String>, press: impl Fn() + 'static) -> View {
    row()
        .focusable(true)
        .accessible(true)
        .role(AccessibilityRole::Button)
        .label(label.into())
        .cursor_pointer()
        .flex_shrink_0()
        .rounded(px(9.))
        .justify_center()
        .hover(|s| s.bg(HOVER))
        .active(|s| s.opacity(0.72))
        .focus_visible(|s| {
            s.outline(px(2.))
                .outline_offset(px(2.))
                .outline_color(ACCENT)
        })
        .disabled_style(|s| s.opacity(0.52))
        .on_press(press)
}

pub fn toggle(
    title: &'static str,
    on: bool,
    disabled: impl Fn() -> bool + 'static,
    changed: impl Fn(bool) + 'static,
    caption: impl IntoElement,
) -> impl IntoElement {
    nsh_base::switch()
        .checked(on)
        .accessibility_label(title)
        .disabled(disabled)
        .flex_row_reverse()
        .justify_between()
        .items_center()
        .min_h(px(36.))
        .cursor_pointer()
        .disabled_style(|s| s.opacity(0.52))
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
        .on_change(move |next: &bool| changed(*next))
        .child(caption)
}

pub const GEAR: &str = "M10 2h4l.6 2.5 1.8.8 2.3-1.2 2.8 3-1.4 2.3.6 1.7 2.1.8v2.7l-2.5.5-1 1.8.9 2-3.2 2.4-2.1-1.5-1.6.4-.8 2.1H9.7L9 20l-1.7-.8-2.1 1-2.5-3.1 1.4-2.2-.5-1.8-2.2-.8V9.6l2.4-.6.9-1.7-1-2 3-2.5L9 4.1ZM8.6 12a3.4 3.4 0 1 0 6.8 0 3.4 3.4 0 1 0-6.8 0Z";
pub const POWER: &str = "M12 3v9M6.5 5.7a8.5 8.5 0 1 0 11 0";
pub const SHIELD: &str = "M12 3l7 3v5c0 4.8-3 8.3-7 10-4-1.7-7-5.2-7-10V6l7-3Z";
pub const DOWNLOAD: &str = "M12 4v11m0 0-4-4m4 4 4-4M5 19h14";
pub const EXTERNAL: &str = "M6 18 18 6M7 6h11v11";

pub const GRID: &str = "M5 3h3q2 0 2 2v3q0 2-2 2H5Q3 10 3 8V5q0-2 2-2ZM16 3h3q2 0 2 2v3q0 2-2 2h-3q-2 0-2-2V5q0-2 2-2ZM5 14h3q2 0 2 2v3q0 2-2 2H5q-2 0-2-2v-3q0-2 2-2ZM16 14h3q2 0 2 2v3q0 2-2 2h-3q-2 0-2-2v-3q0-2 2-2Z";
pub const GRAPH: &str = "M4 20V11M12 20V4M20 20V8";
pub const PLUS: &str = "M5 12h14M12 5v14";
pub const SWITCH: &str = "M3 7h17l-4-4m5 14H4l4 4";
pub const KEYBOARD: &str = "M5 5h14q3 0 3 3v8q0 3-3 3H5q-3 0-3-3V8q0-3 3-3ZM6 9h.1m3.9 0h.1m3.9 0h.1m3.9 0h.1M6 12h.1m3.9 0h.1m3.9 0h.1m3.9 0h.1M9 15h6";
pub const MENU: &str = "M6.5 9 12 3.5 17.5 9M6.5 15 12 20.5 17.5 15";
pub const CHECK: &str = "M4.5 12.5l5 5 10-11";
pub const IGNORE: &str = "M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0ZM8 12h8";
pub const FOLLOW: &str = "M5 4v7a4 4 0 0 0 4 4h10m-5-5 5 5-5 5";
pub const ADDRESS: &str = "M4 10.5a6.5 6.5 0 1 0 13 0 6.5 6.5 0 1 0-13 0ZM16 16l5 5";
pub const WEB: &str =
    "M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0ZM8 12a4 9 0 1 0 8 0 4 9 0 1 0-8 0ZM3 12h18";
pub const CLOCK: &str = "M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0ZM12 7v5l3 2";
pub const UNDO: &str = "M9 5l-5 5 5 5M4 10h10a5 5 0 0 1 0 10h-3";
pub const INFO: &str = "M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0ZM12 11v5m0-9v.1";
pub const AUTO: &str =
    "M4 10a8.2 8.2 0 0 1 14-4l2 2M4 5v5h5M20 14a8.2 8.2 0 0 1-14 4l-2-2m16 3v-5h-5";
pub const PAUSE: &str = "M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0ZM9.5 9v6m5-6v6";
pub const FOLDER: &str =
    "M2 18V6a2 2 0 0 1 2-2h5l3 3h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2ZM2 10h20";
pub const LOCK: &str =
    "M8 10h8q3 0 3 3v5q0 3-3 3H8q-3 0-3-3v-5q0-3 3-3ZM8 10V7a4 4 0 0 1 8 0v3m-4 4v3";

pub fn glyph(path: &str, n: f32, color: AdaptiveColor) -> impl IntoElement {
    use nsh_core::canvas::{LineCap, LineJoin};
    let width = match path {
        GRAPH => 2.65,
        PLUS => 2.1,
        MENU | CHECK => 2.4,
        _ => 1.75,
    };
    let drawing = Painter::new()
        .scale(n / 24., n / 24.)
        .stroke_style_from_view(nsh_core::SvgPaint::CurrentColor)
        .line_cap(LineCap::Round)
        .line_join(LineJoin::Round)
        .line_width(width)
        .stroke_svg(path);
    canvas(drawing)
        .w(px(n))
        .h(px(n))
        .flex_shrink_0()
        .text_color(color)
}

pub fn brand() -> View {
    let key = |s: &str, fg, bg, x, y, angle| {
        view()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(25.))
            .h(px(25.))
            .items_center()
            .justify_center()
            .rotate(deg(angle))
            .rounded(px(7.))
            .bg(bg)
            .shadow_sm()
            .child(label(s, 14., fg).font_weight(FontWeight::SEMIBOLD))
    };
    row()
        .gap(px(9.))
        .h(px(75.))
        .pl(px(8.))
        .pb(px(13.))
        .window_drag(true)
        .child(
            view()
                .w(px(40.))
                .h(px(38.))
                .child(key(
                    "A",
                    AdaptiveColor::rgb(0x363638, 0x363638),
                    WHITE,
                    0.,
                    1.,
                    -10.,
                ))
                .child(key("文", ON_FILL, FILL, 15., 12., 8.)),
        )
        .child(strong("TypePilot", 19.))
}

pub fn icon(uri: Option<&String>, name: &str, n: f32) -> View {
    let slot = view()
        .w(px(n))
        .h(px(n))
        .flex_shrink_0()
        .items_center()
        .justify_center();
    if let Some(uri) = uri {
        slot.child(image(ImageSrc::from(uri.clone())).w_full().h_full())
    } else {
        slot.bg(PILL)
            .rounded(px(n * 0.23))
            .child(strong(name.chars().take(1).collect::<String>(), n * 0.46))
    }
}
