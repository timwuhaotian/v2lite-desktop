use gpui::{
    Context, Div, FontWeight, Render, Stateful, Window, div, linear_color_stop, linear_gradient,
    prelude::*, px, rgba, svg,
};

use super::{AppView, Latency, Phase};
use crate::{glass, import, menu, theme};

fn img(name: &'static str) -> gpui::Img {
    gpui::img(gpui::ImageSource::Resource(gpui::Resource::Embedded(
        name.into(),
    )))
}

const TRACK: f32 = 304.;
const HEIGHT: f32 = 120.;
const KNOB: f32 = 100.;

impl AppView {
    fn switch(&self, cx: &Context<Self>) -> Stateful<Div> {
        let progress = self.progress;
        let x = (HEIGHT - KNOB) / 2. + (TRACK - HEIGHT) * progress;
        let color = match self.phase {
            Phase::Failed(_) | Phase::StopFailed => theme::danger(),
            Phase::Starting | Phase::Stopping => theme::amber(),
            _ => theme::live(),
        };
        let enabled = self.phase != Phase::Stopping;
        div()
            .id("power")
            .group("switch")
            .relative()
            .w(px(TRACK))
            .h(px(HEIGHT))
            .flex_none()
            .rounded_full()
            .shadow(glass::lift())
            .when(enabled, |s| {
                s.tab_index(1)
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_power(window, cx)))
            })
            .child(img("track.png").absolute().inset_0().size_full())
            .when(progress > 0., |s| {
                s.child(
                    div()
                        .absolute()
                        .top(px(6.))
                        .left(px(6.))
                        .h(px(HEIGHT - 12.))
                        .w(px(HEIGHT - 12. + (TRACK - HEIGHT) * progress))
                        .rounded_full()
                        .opacity((progress * 2.).min(1.))
                        .bg(linear_gradient(
                            90.,
                            linear_color_stop(color, 0.),
                            linear_color_stop(theme::accent(), 1.),
                        )),
                )
            })
            .child(
                div()
                    .absolute()
                    .top(px(10.))
                    .left(px(x))
                    .size(px(KNOB))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .shadow(vec![gpui::BoxShadow {
                        color: rgba(0x253E_734A).into(),
                        offset: gpui::point(px(1.), px(5.)),
                        blur_radius: px(10.),
                        spread_radius: px(-1.),
                    }])
                    .child(img("lens.png").absolute().inset_0().size_full())
                    .child(
                        svg()
                            .path("power.svg")
                            .id("power-icon")
                            .size(px(38.))
                            .text_color(if self.phase == Phase::On {
                                theme::live_text()
                            } else {
                                rgba(0x6072_99FF).into()
                            })
                            .group_hover("switch", |s| s.text_color(theme::accent()))
                            .group_active("switch", |s| s.size(px(35.))),
                    ),
            )
            .focus(|s| {
                s.shadow(vec![gpui::BoxShadow {
                    color: theme::accent(),
                    offset: gpui::point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(2.),
                }])
            })
    }

    fn status(&self) -> Div {
        let (word, hint, color) = match self.phase {
            Phase::Off if self.nodes.is_empty() => {
                ("未连接", "粘贴分享链接，添加第一个节点", theme::ink())
            }
            Phase::Off => ("未连接", "点击开关，开启全局上网", theme::ink()),
            Phase::Starting => (
                "正在开启…",
                "首次开启时，请在系统弹窗中授权",
                theme::amber_text(),
            ),
            Phase::On => ("已保护", "全部流量已通过代理", theme::live_text()),
            Phase::Stopping => ("正在断开…", "正在恢复系统网络", theme::amber_text()),
            Phase::Failed(err) => ("连接失败", err, theme::danger_text()),
            Phase::StopFailed => ("断开失败", "请再次点击开关断开连接", theme::danger_text()),
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(6.))
            .mt(px(22.))
            .child(
                div()
                    .text_size(px(26.))
                    .line_height(px(36.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(color)
                    .child(word),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(theme::ink_soft())
                    .child(hint),
            )
    }

    fn latency(&self, index: usize, large: bool) -> Div {
        let color = if self.phase == Phase::On && self.selected == index {
            theme::live_text()
        } else if large {
            theme::ink()
        } else {
            theme::ink_soft()
        };
        let label = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(12.))
            .text_color(color);
        match self.rtts[index] {
            Latency::Pending => label.child("测速中…"),
            Latency::Unreachable => label.child("无法连接"),
            Latency::Measured(ms) => label
                .child(
                    div()
                        .when(large, |s| {
                            s.text_size(px(26.)).font_weight(FontWeight::BOLD)
                        })
                        .child(if ms == 0 {
                            "<1".to_owned()
                        } else {
                            ms.to_string()
                        }),
                )
                .child(div().when(large, |s| s.mt(px(8.))).child("ms")),
        }
    }

    fn row(&self, i: usize, cx: &Context<Self>) -> Stateful<Div> {
        let active = self.selected == i;
        div()
            .id(i)
            .h(px(42.))
            .px(px(12.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.))
            .rounded_xl()
            .cursor_pointer()
            .text_size(px(13.))
            .border_1()
            .border_color(gpui::transparent_black())
            .when(active, |s| {
                s.bg(rgba(0x4B4E_E713))
                    .text_color(theme::accent())
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .when(!active, |s| {
                s.hover(|s| s.bg(theme::glass_strong()))
                    .active(|s| s.bg(theme::edge_dark()))
            })
            .on_click(cx.listener(move |this, _, _, cx| this.select_node(i, cx)))
            .child(
                div()
                    .size(px(16.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(active, |s| {
                        s.child(
                            svg()
                                .path("check.svg")
                                .size(px(16.))
                                .text_color(theme::accent()),
                        )
                    })
                    .when(!active, |s| {
                        s.child(div().size(px(6.)).rounded_full().bg(rgba(0x7280_9B78)))
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.nodes[i].name.clone()),
            )
            .child(self.latency(i, false))
    }

    fn nodes_panel(&self, cx: &Context<Self>) -> Div {
        let node = &self.nodes[self.selected];
        let current = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.))
            .h(px(88.))
            .px(px(20.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(16.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(node.name.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(theme::ink_faint())
                            .child(format!("{}:{}", node.server, node.port)),
                    ),
            )
            .child(self.latency(self.selected, true));
        glass::panel()
            .w_full()
            .child(current)
            .when(self.nodes.len() > 1, |p| {
                p.child(div().mx(px(20.)).h(px(1.)).bg(theme::edge_dark()))
                    .child(
                        div().p(px(8.)).child(
                            div()
                                .id("nodes")
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .max_h(px(132.))
                                .border_1()
                                .border_color(gpui::transparent_black())
                                .rounded_xl()
                                .overflow_y_scroll()
                                .track_scroll(&self.scroll)
                                .tab_index(2)
                                .focus(|s| s.border_color(theme::accent()))
                                .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, _, cx| {
                                    match e.keystroke.key.as_str() {
                                        "up" => {
                                            this.select_node(this.selected.saturating_sub(1), cx);
                                        }
                                        "down" => this.select_node(this.selected + 1, cx),
                                        _ => return,
                                    }
                                    cx.stop_propagation();
                                }))
                                .children((0..self.nodes.len()).map(|i| self.row(i, cx))),
                        ),
                    )
            })
    }

    fn controls(&self, cx: &Context<Self>) -> Div {
        let empty = self.nodes.is_empty();
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .items_center()
            .px(px(28.))
            .pb(px(28.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(7.))
                    .h(px(60.))
                    .flex_none()
                    .child(img("brand.png").size(px(23.)))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(17.))
                            .child("v2lite"),
                    ),
            )
            .child(div().h(px(self.hero_top() - 60.)).flex_none())
            .child(self.switch(cx))
            .child(self.status())
            .when(!empty, |s| {
                s.child(div().mt(px(24.)).w_full().child(self.nodes_panel(cx)))
            })
            .when(empty, |s| s.child(div().h(px(42.))))
            .when(!empty, |s| s.child(div().flex_1()))
            .child(
                glass::button("paste", empty)
                    .flex_none()
                    .w(px(208.))
                    .h(px(46.))
                    .text_size(px(14.))
                    .tab_index(3)
                    .on_click(cx.listener(|this, _, window, cx| this.open_import(window, cx)))
                    .child(
                        svg()
                            .path("clipboard.svg")
                            .size(px(18.))
                            .text_color(if empty {
                                gpui::white()
                            } else {
                                theme::ink_soft()
                            }),
                    )
                    .child("粘贴配置"),
            )
            .when(empty, |s| {
                s.child(
                    div()
                        .mt(px(14.))
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(theme::ink_faint())
                        .child("支持 vmess / vless / ss / trojan 分享链接"),
                )
            })
    }

    fn hero_top(&self) -> f32 {
        match self.nodes.len() {
            0 => 182.,
            1 => 144.,
            _ => 88.,
        }
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context("App")
            .track_focus(&self.focus)
            .tab_group()
            .size_full()
            .relative()
            .overflow_hidden()
            .font_family(theme::font())
            .text_color(theme::ink())
            .bg(rgba(0xFAFC_FFFA))
            .on_action(|_: &menu::Next, w, _| w.focus_next())
            .on_action(|_: &menu::Previous, w, _| w.focus_prev())
            .on_action(|_: &menu::Minimize, w, _| w.minimize_window())
            .on_action(|_: &menu::Close, w, _| w.remove_window())
            .on_action(menu::help)
            .on_action(menu::about)
            .on_action(menu::check_update)
            .on_action(cx.listener(|this, _: &import::Paste, w, cx| this.paste(w, cx)))
            .when(self.sheet.is_none(), |s| {
                s.on_action(cx.listener(|this, _: &menu::Toggle, w, cx| this.toggle_power(w, cx)))
                    .on_action(
                        cx.listener(|this, _: &menu::OpenImport, w, cx| this.open_import(w, cx)),
                    )
            })
            .when(self.sheet.is_some(), |s| {
                s.on_action(
                    cx.listener(|this, _: &menu::CloseSheet, w, cx| this.close_import(w, cx)),
                )
                .on_action(cx.listener(|this, _: &menu::Commit, w, cx| this.commit_import(w, cx)))
            })
            .child(div().absolute().inset_0().bg(linear_gradient(
                140.,
                linear_color_stop(theme::field_day(), 0.),
                linear_color_stop(theme::field_violet(), 1.),
            )))
            .child(div().absolute().inset_0().bg(linear_gradient(
                320.,
                linear_color_stop(theme::field_teal(), 0.),
                linear_color_stop(theme::field_apricot(), 1.),
            )))
            .child(
                img("tide.png")
                    .absolute()
                    .w_full()
                    .h(px(560.))
                    .top(px(self.hero_top() - 220.)),
            )
            .child(
                self.import_sheet(window, cx)
                    .unwrap_or_else(|| self.controls(cx)),
            )
    }
}
