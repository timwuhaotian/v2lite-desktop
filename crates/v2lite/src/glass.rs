//! 玻璃面：面板与内缘亮线，液态玻璃的基本材质。

use gpui::{Div, div, px, prelude::*};

/// 一块玻璃面板：柔光填充 + 1px 内缘亮线 + 软阴影。内容直接 `.child(…)` 追加。
pub fn panel() -> Div {
    div()
        .relative()
        .overflow_hidden()
        .rounded_2xl()
        .bg(crate::theme::glass())
        .shadow_lg()
        .border_1()
        .border_color(crate::theme::edge_light())
        .child(edges())
}

/// 面板内缘：顶亮底暗两根发丝线，横向内缩避开圆角。
pub fn edges() -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .h_full()
        .child(
            div()
                .absolute()
                .top_0()
                .left(px(12.))
                .right(px(12.))
                .h(px(1.))
                .bg(crate::theme::edge_light()),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .left(px(12.))
                .right(px(12.))
                .h(px(1.))
                .bg(crate::theme::edge_dark()),
        )
}
