use gpui::{Context, Div, Focusable, FontWeight, ScrollHandle, Window, div, prelude::*, px, rgba};
use v2lite_link::{LinkError, parse_links};

use super::{AppView, ImportField};
use crate::{glass, theme};

impl AppView {
    pub(super) fn open_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sheet.is_some() {
            return;
        }
        let field = cx.new(ImportField::new);
        cx.observe(&field, |this, _, cx| {
            if this.notice.take().is_some() {
                cx.notify();
            }
        })
        .detach();
        window.focus(&field.focus_handle(cx));
        self.sheet = Some(field);
        cx.notify();
    }

    pub(super) fn paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_import(window, cx);
        if let Some(field) = &self.sheet {
            window.focus(&field.focus_handle(cx));
            field.update(cx, ImportField::paste);
        }
    }

    pub(super) fn close_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sheet = None;
        self.notice = None;
        window.focus(&self.focus);
        cx.notify();
    }

    pub(super) fn commit_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = &self.sheet else {
            return;
        };
        let text = field.read(cx).text();
        match parse_links(text) {
            Ok(nodes) if !nodes.is_empty() => {
                if let Some(store) = &self.store {
                    store.save_links(text);
                    store.save_selected(0);
                }
                self.nodes = nodes;
                self.selected = 0;
                self.scroll = ScrollHandle::new();
                self.close_import(window, cx);
                self.start_pings(cx);
                self.node_changed(cx);
            }
            Err(LinkError::InvalidLine { line, .. }) => {
                self.notice = Some(format!("第 {line} 行无法识别，请粘贴完整的分享链接"));
            }
            _ => self.notice = Some("请先粘贴至少一条分享链接".to_owned()),
        }
        cx.notify();
    }

    fn hint(&self) -> Div {
        let (text, color) = if let Some(error) = &self.notice {
            (error.as_str(), theme::danger_text())
        } else if self.nodes.is_empty() {
            (
                "支持 vmess / vless / ss / trojan，每行一条",
                theme::ink_soft(),
            )
        } else {
            ("每行一条，导入后将替换现有节点", theme::ink_soft())
        };
        div()
            .text_size(px(12.))
            .line_height(px(18.))
            .text_color(color)
            .child(text.to_owned())
    }

    pub(super) fn import_sheet(&self, window: &Window, cx: &Context<Self>) -> Option<Div> {
        let field = self.sheet.clone()?;
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x1823_3E57))
                .child(
                    glass::panel()
                        .w(px(364.))
                        .p(px(20.))
                        .bg(theme::sheet())
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(18.))
                                        .font_weight(FontWeight::BOLD)
                                        .child("粘贴配置"),
                                )
                                .child(
                                    glass::button("clipboard", false)
                                        .h(px(30.))
                                        .px(px(12.))
                                        .tab_index(1)
                                        .text_size(px(12.))
                                        .text_color(theme::accent())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.paste(window, cx);
                                        }))
                                        .child("从剪贴板粘贴"),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(162.))
                                .p(px(12.))
                                .rounded_xl()
                                .bg(theme::glass_strong())
                                .border_1()
                                .border_color(if self.notice.is_some() {
                                    theme::danger()
                                } else if field.focus_handle(cx).is_focused(window) {
                                    theme::accent()
                                } else {
                                    theme::edge_dark()
                                })
                                .child(field),
                        )
                        .child(self.hint())
                        .child(
                            div()
                                .flex()
                                .gap(px(10.))
                                .justify_end()
                                .items_center()
                                .mt(px(4.))
                                .child(
                                    glass::button("cancel", false)
                                        .tab_index(2)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.close_import(window, cx);
                                        }))
                                        .child("取消"),
                                )
                                .child(
                                    glass::button("commit", true)
                                        .tab_index(3)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.commit_import(window, cx);
                                        }))
                                        .child("导入"),
                                ),
                        ),
                ),
        )
    }
}
