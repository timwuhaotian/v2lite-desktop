//! 面板与控件共用的玻璃材质。

use gpui::{BoxShadow, Div, FontWeight, Stateful, div, point, prelude::*, px, rgba};

use crate::theme;

pub fn lift() -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: rgba(0x3448_7620).into(),
        offset: point(px(0.), px(6.)),
        blur_radius: px(18.),
        spread_radius: px(-3.),
    }]
}

pub fn panel() -> Div {
    div()
        .relative()
        .rounded(px(20.))
        .bg(theme::glass())
        .shadow(lift())
        .border_1()
        .border_color(theme::edge_light())
}

pub fn button(id: &'static str, primary: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .cursor_pointer()
        .rounded_full()
        .border_1()
        .h(px(38.))
        .px(px(20.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(13.))
        .when(primary, |b| {
            b.bg(theme::accent())
                .border_color(theme::accent())
                .text_color(gpui::white())
                .shadow(lift())
                .hover(|s| s.bg(rgba(0x393C_D4FF)))
                .active(|s| s.bg(rgba(0x3134_B6FF)))
        })
        .when(!primary, |b| {
            b.bg(theme::glass_strong())
                .border_color(theme::edge_dark())
                .text_color(theme::ink())
                .hover(|s| s.bg(gpui::white()))
                .active(|s| s.bg(rgba(0xE0E6_F9FF)))
        })
        .focus(|s| s.border_color(theme::ink()).border_2())
}
