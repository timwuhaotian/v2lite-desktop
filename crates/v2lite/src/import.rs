//! 粘贴配置的文本域：接受 v2rayN 分享链接文本。

use std::ops::Range;

use gpui::{
    App, Bounds, Context, CursorStyle, Element, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, Focusable, GlobalElementId, HighlightStyle, InspectorElementId,
    KeyBinding, LayoutId, MouseButton, Pixels, Point, StyledText, UTF16Selection, Window, actions,
    div, prelude::*,
};

use crate::theme;

actions!(
    import_field,
    [Paste, Backspace, Newline, Clear]
);

/// 编辑按键，只在文本域聚焦时生效。
pub fn bindings() -> Vec<KeyBinding> {
    let cx = Some("ImportField");
    vec![
        KeyBinding::new("cmd-v", Paste, cx),
        KeyBinding::new("ctrl-v", Paste, cx),
        KeyBinding::new("backspace", Backspace, cx),
        KeyBinding::new("enter", Newline, cx),
        KeyBinding::new("cmd-a", Clear, cx),
        KeyBinding::new("ctrl-a", Clear, cx),
    ]
}

pub const PLACEHOLDER_TAIL: &str = "v2rayN 分享链接，一行一个";

/// 占位文案，快捷键按平台。
pub fn placeholder() -> String {
    format!("在这里粘贴（{}）{}", crate::theme::paste_key(), PLACEHOLDER_TAIL)
}

/// 多行文本域：光标恒在末尾，够粘贴链接就行。
pub struct ImportField {
    focus: FocusHandle,
    text: String,
}

impl Focusable for ImportField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ImportField {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            text: String::new(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.text.clear();
        cx.notify();
    }

    fn paste(&mut self, cx: &mut Context<Self>) {
        let text = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default();
        self.text.push_str(&text);
        cx.notify();
    }

    fn utf16_to_byte(&self, utf16: usize) -> usize {
        let mut units = 0;
        for (i, ch) in self.text.char_indices() {
            if units >= utf16 {
                return i;
            }
            units += ch.len_utf16();
        }
        self.text.len()
    }

    fn byte_to_utf16(&self, byte: usize) -> usize {
        self.text[..byte.min(self.text.len())].encode_utf16().count()
    }
}

impl Render for ImportField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let empty = self.text.is_empty();
        // 末尾的空格承载光标：给它一个品牌色底，就是液态光标。
        let placeholder = placeholder();
        let body_text = if empty {
            placeholder.as_str()
        } else {
            self.text.as_str()
        };
        let display = format!("{body_text} ");
        let caret = display.len() - 1;
        let mut highlights = Vec::new();
        if empty {
            highlights.push((
                0..caret,
                HighlightStyle {
                    color: Some(theme::ink_faint()),
                    ..HighlightStyle::default()
                },
            ));
        }
        highlights.push((
            caret..display.len(),
            HighlightStyle {
                background_color: Some(theme::accent()),
                color: Some(theme::glass_strong()),
                ..HighlightStyle::default()
            },
        ));
        let text = StyledText::new(display).with_highlights(highlights);

        div()
            .key_context("ImportField")
            .track_focus(&self.focus)
            .w_full()
            .h_full()
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(|this, _: &Paste, _, cx| this.paste(cx)))
            .on_action(cx.listener(|this, _: &Backspace, _, cx| {
                this.text.pop();
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Newline, _, cx| {
                this.text.push('\n');
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &Clear, _, cx| this.clear(cx)))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, _| {
                window.focus(&this.focus);
            }))
            .child(InputHost {
                field: cx.entity(),
                inner: text.into_any_element(),
            })
    }
}

impl EntityInputHandler for ImportField {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let start = self.utf16_to_byte(range.start);
        let end = self.utf16_to_byte(range.end);
        actual.replace(self.byte_to_utf16(start)..self.byte_to_utf16(end));
        Some(self.text[start..end].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let end = self.text.len();
        Some(UTF16Selection {
            range: self.byte_to_utf16(end)..self.byte_to_utf16(end),
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match range {
            Some(range) => {
                let start = self.utf16_to_byte(range.start);
                let end = self.utf16_to_byte(range.end);
                self.text.replace_range(start..end, text);
            }
            None => self.text.push_str(text),
        }
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_text_in_range(range, text, window, cx);
    }

    fn bounds_for_range(
        &mut self,
        _range: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(element_bounds)
    }

    fn character_index_for_point(
        &mut self,
        _position: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.text.len())
    }
}

/// 把输入处理器挂进绘制阶段；正文由内层元素绘制。
struct InputHost {
    field: Entity<ImportField>,
    inner: gpui::AnyElement,
}

impl Element for InputHost {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (self.inner.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.inner.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.field.read(cx).focus.clone();
        window.handle_input(&focus, ElementInputHandler::new(bounds, self.field.clone()), cx);
        self.inner.paint(window, cx);
    }
}

impl IntoElement for InputHost {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}
