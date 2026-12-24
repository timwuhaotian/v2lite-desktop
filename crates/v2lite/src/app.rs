//! 主窗口：一个玻璃开关就是整个产品。开 = 全局 TUN 上网，关 = 完全恢复。

use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui::{
    Div, MouseButton, Task, Window, actions, div, linear_color_stop, linear_gradient, prelude::*,
    px, rgba,
};
use v2lite_link::{Node, parse_links};
use v2lite_runtime::{Store, TunnelManager, tcp_ping};

use crate::glass;
use crate::import::ImportField;
use crate::theme;

actions!(v2lite, [CloseSheet]);

const TOGGLE_H: f32 = 120.0;
const KNOB: f32 = 100.0;
const KNOB_PAD: f32 = 10.0;

#[derive(PartialEq)]
enum Phase {
    Off,
    Starting,
    On,
    Failed(String),
}

pub struct AppView {
    nodes: Vec<Node>,
    selected: usize,
    rtts: Vec<Option<u16>>,
    phase: Phase,
    progress: f32,
    drift: f32,
    drift_task: Option<Task<()>>,
    anim: Option<Task<()>>,
    ping_task: Option<Task<()>>,
    tunnel: Arc<Mutex<TunnelManager>>,
    store: Option<Store>,
    sheet: Option<gpui::Entity<ImportField>>,
    notice: Option<String>,
}

impl AppView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let store = Store::new().ok();
        let mut nodes = Vec::new();
        let mut selected = 0;
        if let Some(store) = &store {
            if let Some(text) = store.load_links()
                && let Ok(parsed) = parse_links(&text)
            {
                nodes = parsed;
            }
            selected = store.load_selected().unwrap_or(0);
        }
        if selected >= nodes.len() {
            selected = 0;
        }
        let rtts = vec![None; nodes.len()];
        let mut view = Self {
            nodes,
            selected,
            rtts,
            phase: Phase::Off,
            progress: 0.0,
            drift: 0.0,
            drift_task: None,
            anim: None,
            ping_task: None,
            tunnel: Arc::new(Mutex::new(TunnelManager::new())),
            store,
            sheet: None,
            notice: None,
        };
        view.start_pings(cx);
        view.start_ambient(cx);
        let tunnel = Arc::clone(&view.tunnel);
        cx.on_window_closed(move |_| {
            if let Ok(mut mgr) = tunnel.lock() {
                let _ = mgr.stop();
            }
        })
        .detach();
        view
    }

    fn status_word(&self) -> &'static str {
        match &self.phase {
            Phase::Off => "未连接",
            Phase::Starting => "正在开启…",
            Phase::On => "已保护",
            Phase::Failed(_) => "连接失败",
        }
    }

    fn status_hint(&self) -> String {
        match &self.phase {
            Phase::Off if self.nodes.is_empty() => "先粘贴一段配置，再打开开关".to_owned(),
            Phase::Off => "点一下开关，开始全局上网".to_owned(),
            Phase::Starting => "第一次开启会请求系统密码授权".to_owned(),
            Phase::On => "全部流量已经走代理".to_owned(),
            Phase::Failed(err) => err.clone(),
        }
    }

    fn start_pings(&mut self, cx: &mut Context<Self>) {
        self.ping_task = Some(cx.spawn(async move |this, cx| loop {
            let targets = match this.update(cx, |this, _| {
                this.nodes
                    .iter()
                    .map(|node| (node.server.clone(), node.port))
                    .collect::<Vec<_>>()
            }) {
                Ok(targets) => targets,
                Err(_) => break,
            };
            let results = cx
                .background_executor()
                .spawn(async move {
                    targets
                        .iter()
                        .map(|(host, port)| {
                            tcp_ping(host, *port, Duration::from_millis(1200))
                                .rtt
                                .map(|rtt| rtt.as_millis().min(u128::from(u16::MAX)) as u16)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            if this
                .update(cx, |this, cx| {
                    this.rtts = results;
                    cx.notify();
                })
                .is_err()
            {
                break;
            }
            cx.background_executor().timer(Duration::from_secs(5)).await;
        }));
    }

    /// 环境色场的慢流动：30 秒一个来回，幅度很小。
    fn start_ambient(&mut self, cx: &mut Context<Self>) {
        self.drift_task = Some(cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(200)).await;
            if this
                .update(cx, |this, cx| {
                    this.drift = (this.drift + 0.006) % 1.0;
                    cx.notify();
                })
                .is_err()
            {
                break;
            }
        }));
    }

    fn animate_to(&mut self, target: f32, cx: &mut Context<Self>) {
        self.anim = Some(cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(16)).await;
            let done = match this.update(cx, |this, _cx| {
                this.progress += (target - this.progress) * 0.22;
                if (target - this.progress).abs() < 0.01 {
                    this.progress = target;
                    true
                } else {
                    false
                }
            }) {
                Ok(done) => done,
                Err(_) => break,
            };
            let _ = this.update(cx, |_, cx| cx.notify());
            if done {
                break;
            }
        }));
    }

    fn toggle_power(&mut self, cx: &mut Context<Self>) {
        match &self.phase {
            Phase::Off | Phase::Failed(_) => {
                if self.nodes.is_empty() {
                    self.notice = Some("还没有节点：点下面「粘贴配置」粘贴一段链接".to_owned());
                    self.open_import(cx);
                    return;
                }
                let node = self.nodes[self.selected].clone();
                self.phase = Phase::Starting;
                self.notice = None;
                self.animate_to(1.0, cx);
                let tunnel = Arc::clone(&self.tunnel);
                cx.spawn(async move |this, cx| {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            match tunnel.lock() {
                                Ok(mut mgr) => mgr.start(&node),
                                Err(_) => Ok(()),
                            }
                        })
                        .await;
                    let _ = this.update(cx, |this, cx| {
                        this.phase = match result {
                            Ok(()) => Phase::On,
                            Err(err) => {
                                this.notice = None;
                                // 开关不说谎：失败就回拨，红字报错。
                                this.animate_to(0.0, cx);
                                Phase::Failed(err.to_string())
                            }
                        };
                        cx.notify();
                    });
                })
                .detach();
            }
            Phase::On | Phase::Starting => {
                self.phase = Phase::Off;
                self.notice = None;
                self.animate_to(0.0, cx);
                let tunnel = Arc::clone(&self.tunnel);
                cx.spawn(async move |this, cx| {
                    let _ = cx
                        .background_executor()
                        .spawn(async move {
                            if let Ok(mut mgr) = tunnel.lock() {
                                let _ = mgr.stop();
                            }
                        })
                        .await;
                    let _ = this.update(cx, |_, cx| cx.notify());
                })
                .detach();
            }
        }
    }

    fn select_node(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.nodes.len() {
            return;
        }
        self.selected = index;
        if let Some(store) = &self.store {
            store.save_selected(index);
        }
        cx.notify();
        if self.phase == Phase::On {
            // 换节点：整条隧道重启，用户不必懂发生了什么。
            self.phase = Phase::Off;
            self.toggle_power(cx);
        }
    }

    fn open_import(&mut self, cx: &mut Context<Self>) {
        self.sheet = Some(cx.new(ImportField::new));
        cx.notify();
    }

    fn close_import(&mut self, cx: &mut Context<Self>) {
        self.sheet = None;
        cx.notify();
    }

    fn commit_import(&mut self, cx: &mut Context<Self>) {
        let Some(field) = self.sheet.clone() else {
            return;
        };
        let text = field.read(cx).text().to_owned();
        if text.trim().is_empty() {
            self.notice = Some(format!(
                "还没有粘贴内容：复制 v2rayN 分享链接后按 {}",
                theme::paste_key()
            ));
            cx.notify();
            return;
        }
        match parse_links(&text) {
            Ok(nodes) => {
                self.nodes = nodes;
                self.selected = 0;
                self.rtts = vec![None; self.nodes.len()];
                self.notice = None;
                if let Some(store) = &self.store {
                    store.save_links(&text);
                    store.save_selected(0);
                }
                self.close_import(cx);
                self.start_pings(cx);
                if self.phase == Phase::On {
                    self.phase = Phase::Off;
                    self.toggle_power(cx);
                }
                cx.notify();
            }
            Err(err) => {
                self.notice = Some(err.to_string());
                cx.notify();
            }
        }
    }

    fn rtt_label(&self, index: usize) -> String {
        match self.rtts.get(index).copied().flatten() {
            Some(ms) => format!("{ms} ms"),
            None => "—".to_owned(),
        }
    }

    fn toggle(&self, cx: &Context<Self>) -> gpui::Stateful<Div> {
        let travel = 364.0 - KNOB - 2.0 * KNOB_PAD;
        let x = KNOB_PAD + travel * self.progress;
        let fill = match &self.phase {
            Phase::Failed(_) => theme::danger(),
            Phase::Starting => theme::amber(),
            _ => theme::live(),
        };
        div()
            .id("toggle")
            .relative()
            .overflow_hidden()
            .w_full()
            .h(px(TOGGLE_H))
            .rounded_full()
            .bg(theme::glass_strong())
            .shadow_lg()
            .border_1()
            .border_color(theme::edge_light())
            .child(
                div()
                    .absolute()
                    .top(px(KNOB_PAD / 2.))
                    .left(px(KNOB_PAD / 2.))
                    .h(px(TOGGLE_H - KNOB_PAD))
                    .w(px((364.0 - KNOB_PAD) * self.progress))
                    .rounded_full()
                    .opacity(0.9 * self.progress.max(0.0))
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(fill, 0.),
                        linear_color_stop(theme::accent(), 1.),
                    )),
            )
            .child(
                // 液态高光：一道随进度滑动的柔光。
                div()
                    .absolute()
                    .top(px(8.))
                    .left(px(-70. + (364.0 + 70.0) * self.progress))
                    .w(px(70.))
                    .h(px(TOGGLE_H - 16.))
                    .rounded_full()
                    .opacity(if self.progress > 0.01 && self.progress < 0.99 {
                        0.8
                    } else {
                        0.0
                    })
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(rgba(0xFFFFFF00), 0.),
                        linear_color_stop(rgba(0xFFFFFFB8), 1.),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .top(px(KNOB_PAD))
                    .left(px(x))
                    .size(px(KNOB))
                    .rounded_full()
                    .bg(theme::glass_strong())
                    .shadow_lg()
                    .border_1()
                    .border_color(theme::edge_light()),
            )
            .on_click(cx.listener(|this, _, _, cx| this.toggle_power(cx)))
            .cursor(gpui::CursorStyle::PointingHand)
    }

    fn node_row(&self, index: usize, cx: &Context<Self>) -> gpui::Stateful<Div> {
        let node = &self.nodes[index];
        let selected = index == self.selected;
        let ms = self.rtts.get(index).copied().flatten();
        let ms_color = if ms.is_some() {
            if self.phase == Phase::On && selected {
                theme::live_text()
            } else {
                theme::ink_soft()
            }
        } else {
            theme::ink_faint()
        };
        div()
            .id(index)
            .flex()
            .items_center()
            .justify_between()
            .px(px(14.))
            .h(px(42.))
            .rounded_xl()
            .when(selected, |row| row.bg(rgba(0xFFFFFF8C)))
            .on_click(cx.listener(move |this, _, _, cx| this.select_node(index, cx)))
            .cursor(gpui::CursorStyle::PointingHand)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_w(px(0.))
                    .child(
                        div()
                            .size(px(7.))
                            .rounded_full()
                            .bg(if selected {
                                theme::accent()
                            } else {
                                rgba(0x1B223026).into()
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(theme::ink())
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(node.name.clone()),
                    ),
            )
            .child(
                div()
                    .w(px(58.))
                    .text_right()
                    .text_size(px(12.))
                    .text_color(ms_color)
                    .whitespace_nowrap()
                    .child(self.rtt_label(index)),
            )
    }

    fn import_sheet(&self, cx: &Context<Self>) -> Option<Div> {
        let field = self.sheet.clone()?;
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h_full()
                .bg(rgba(0x1B223052))
                // 吸收点击：浮层后面的一切都点不到。
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    glass::panel()
                        .absolute()
                        .top(px(96.))
                        .left(px(28.))
                        .w(px(364.))
                        .p(px(18.))
                        .bg(theme::sheet())
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(
                            div()
                                .text_size(px(17.))
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme::ink())
                                .child("粘贴配置"),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(150.))
                                .p(px(2.))
                                .rounded_xl()
                                .border_1()
                                .border_color(theme::edge_light())
                                .bg(rgba(0xFFFFFFA3))
                                .child(field),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(theme::ink_faint())
                                .child("支持 vmess:// vless:// ss:// trojan://，一行一个"),
                        )
                        .children(self.notice.clone().map(|text| {
                            div()
                                .text_size(px(11.))
                                .text_color(theme::danger_text())
                                .child(text)
                        }))
                        .child(
                            div()
                                .flex()
                                .gap(px(10.))
                                .justify_end()
                                .child(
                                    div()
                                        .id("cancel-btn")
                                        .px(px(18.))
                                        .py(px(9.))
                                        .rounded_full()
                                        .border_1()
                                        .border_color(theme::edge_dark())
                                        .text_size(px(13.))
                                        .text_color(theme::ink_soft())
                                        .cursor(gpui::CursorStyle::PointingHand)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.close_import(cx);
                                        }))
                                        .child("取消"),
                                )
                                .child(
                                    div()
                                        .id("import-btn")
                                        .px(px(22.))
                                        .py(px(9.))
                                        .rounded_full()
                                        .shadow_lg()
                                        .bg(theme::accent())
                                        .text_size(px(13.))
                                        .text_color(rgba(0xFFFFFFFF))
                                        .cursor(gpui::CursorStyle::PointingHand)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.commit_import(cx);
                                        }))
                                        .child("导入"),
                                ),
                        ),
                ),
        )
    }
}

impl Render for AppView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 环境色场的慢流动：两层渐变各自缓慢摆动几度。
        let wave = self.drift * std::f32::consts::TAU;
        let angle_a = 140. + 7. * wave.sin();
        let angle_b = 320. + 7. * (wave + 2.1).sin();
        let node_count = self.nodes.len();
        let current = self.nodes.get(self.selected);
        let live = self.phase == Phase::On;
        let word_color = match &self.phase {
            Phase::On => theme::live_text(),
            Phase::Starting => theme::amber_text(),
            Phase::Failed(_) => theme::danger_text(),
            Phase::Off => theme::ink(),
        };
        let hint_color = match &self.phase {
            Phase::Failed(_) => theme::danger_text(),
            _ => theme::ink_soft(),
        };

        let header = div()
            .flex()
            .items_center()
            .gap(px(9.))
            .child(
                div()
                    .size(px(22.))
                    .rounded_full()
                    .shadow_lg()
                    .bg(linear_gradient(
                        120.,
                        linear_color_stop(theme::accent(), 0.),
                        linear_color_stop(theme::live(), 1.),
                    )),
            )
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme::ink_soft())
                    .child("v2lite"),
            );

        let status = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(5.))
            .child(
                div()
                    .text_size(px(24.))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(word_color)
                    .child(self.status_word()),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(hint_color)
                    .text_center()
                    .child(self.status_hint()),
            );

        let current_card = glass::panel()
            .flex()
            .items_center()
            .justify_between()
            .px(px(16.))
            .h(px(76.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .min_w(px(0.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme::ink_faint())
                            .child("当前节点"),
                    )
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme::ink())
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(current.map_or_else(|| "还没有节点".to_owned(), |n| n.name.clone())),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(theme::ink_faint())
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .child(current.map_or_else(
                                || "点下面「粘贴配置」导入".to_owned(),
                                |n| format!("{}:{}", n.server, n.port),
                            )),
                    ),
            )
            .child(
                div()
                    .w(px(88.))
                    .text_right()
                    .text_size(px(26.))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(if live {
                        theme::live_text()
                    } else {
                        theme::ink()
                    })
                    .child(current.map_or_else(|| "—".to_owned(), |_| {
                        self.rtt_label(self.selected)
                    })),
            );

        let list = glass::panel()
            .id("node-list")
            .flex()
            .flex_col()
            .gap(px(2.))
            .p(px(6.))
            .h(px(150.))
            .overflow_y_scroll()
            .children((0..node_count).map(|i| self.node_row(i, cx)));

        let empty_hint = div()
            .flex()
            .items_center()
            .justify_center()
            .h_full()
            .text_size(px(12.))
            .text_color(theme::ink_faint())
            .child("粘贴配置后，节点会出现在这里");

        let bottom = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .items_center()
            .child(
                div()
                    .id("paste-btn")
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .w(px(220.))
                    .h(px(46.))
                    .rounded_full()
                    .shadow_lg()
                    .border_1()
                    .border_color(theme::edge_light())
                    .bg(theme::glass_strong())
                    .cursor(gpui::CursorStyle::PointingHand)
                    .on_click(cx.listener(|this, _, _, cx| this.open_import(cx)))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme::ink())
                            .child("粘贴配置"),
                    ),
            )
            .child(
                // 玻璃底衬：提示永远坐在浅色上，对比度不随壁纸翻车。
                div()
                    .rounded_full()
                    .bg(theme::glass())
                    .border_1()
                    .border_color(theme::edge_light())
                    .px(px(14.))
                    .py(px(5.))
                    .text_size(px(11.))
                    .text_color(theme::ink_faint())
                    .text_center()
                    .child("支持 vmess / vless / ss / trojan 链接，一行一个"),
            );

        // 浮层开着时只在浮层里报错，主视图不再重复。
        let notice = self.notice.clone().filter(|_| self.sheet.is_none()).map(|text| {
            div()
                .text_size(px(11.))
                .text_color(theme::danger_text())
                .text_center()
                .child(text)
        });

        div()
            .key_context("App")
            .on_action(cx.listener(|this, _: &CloseSheet, _, cx| this.close_import(cx)))
            .size_full()
            .font_family(theme::font())
            .relative()
            .overflow_hidden()
            .text_color(theme::ink())
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h_full()
                    .bg(linear_gradient(
                        angle_a,
                        linear_color_stop(theme::field_day(), 0.),
                        linear_color_stop(theme::field_violet(), 1.),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h_full()
                    .bg(linear_gradient(
                        angle_b,
                        linear_color_stop(theme::field_teal(), 0.),
                        linear_color_stop(theme::field_apricot(), 1.),
                    )),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .size_full()
                    .px(px(28.))
                    .pt(px(50.))
                    .pb(px(24.))
                    .child(header)
                    .child(div().mt(px(14.)).child(self.toggle(cx)))
                    .child(div().mt(px(16.)).child(status))
                    .child(div().mt(px(18.)).child(current_card))
                    .child(div().mt(px(12.)).child(if node_count == 0 {
                        glass::panel().id("empty-list").h(px(150.)).child(empty_hint)
                    } else {
                        list
                    }))
                    .child(div().mt(px(4.)).children(notice))
                    .child(div().flex_1())
                    .child(bottom),
            )
            .children(self.import_sheet(cx))
    }
}
