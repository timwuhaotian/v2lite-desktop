//! 分享链接输入框。长链接只在显示时折行，导入仍按原始换行分隔。

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, ElementInputHandler, EntityInputHandler,
    FocusHandle, Focusable, HighlightStyle, KeyBinding, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, Point, ScrollHandle, StyledText, TextLayout, UTF16Selection,
    UnderlineStyle, Window, actions, canvas, div, fill, point, prelude::*, px, size,
};

use crate::theme;

const LINE_HEIGHT: Pixels = px(20.);

actions!(
    import_field,
    [SelectAll, Copy, Cut, Paste, Backspace, Delete, Newline]
);

pub fn bindings() -> Vec<KeyBinding> {
    let field = Some("ImportField");
    vec![
        KeyBinding::new("cmd-a", SelectAll, field),
        KeyBinding::new("ctrl-a", SelectAll, field),
        KeyBinding::new("cmd-c", Copy, field),
        KeyBinding::new("ctrl-c", Copy, field),
        KeyBinding::new("cmd-x", Cut, field),
        KeyBinding::new("ctrl-x", Cut, field),
        KeyBinding::new("cmd-v", Paste, field),
        KeyBinding::new("ctrl-v", Paste, field),
        KeyBinding::new("backspace", Backspace, field),
        KeyBinding::new("delete", Delete, field),
        KeyBinding::new("enter", Newline, field),
        KeyBinding::new("shift-enter", Newline, field),
    ]
}

pub struct ImportField {
    focus: FocusHandle,
    text: String,
    // 内部和排版用 UTF-8 字节偏移，只在系统输入法边界转换为 UTF-16。
    anchor: usize,
    cursor: usize,
    marked: Option<Range<usize>>,
    dragging: bool,
    layout: Option<TextLayout>,
    scroll: ScrollHandle,
    reveal_cursor: bool,
}

impl Focusable for ImportField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ImportField {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
            text: String::new(),
            anchor: 0,
            cursor: 0,
            marked: None,
            dragging: false,
            layout: None,
            scroll: ScrollHandle::new(),
            reveal_cursor: false,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn paste(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text())
            && !text.is_empty()
        {
            self.replace(None, &text.replace("\r\n", "\n").replace('\r', "\n"), cx);
        }
    }

    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    fn move_to(&mut self, index: usize, extend: bool, cx: &mut Context<Self>) {
        if !extend {
            self.anchor = index;
        }
        self.cursor = index;
        self.marked = None;
        self.reveal_cursor = true;
        cx.notify();
    }

    fn replace(&mut self, range: Option<Range<usize>>, text: &str, cx: &mut Context<Self>) {
        let range = range
            .or_else(|| self.marked.take())
            .unwrap_or_else(|| self.selection());
        let end = range.start + text.len();
        self.text.replace_range(range, text);
        self.layout = None;
        self.move_to(end, false, cx);
    }

    fn copy(&self, cx: &App) {
        let selection = self.selection();
        if !selection.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.text[selection].to_owned()));
        }
    }

    fn adjacent(&self, forward: bool) -> usize {
        if forward {
            self.text.ceil_char_boundary(self.cursor + 1)
        } else {
            self.text.floor_char_boundary(self.cursor.saturating_sub(1))
        }
    }

    fn delete(&mut self, forward: bool, cx: &mut Context<Self>) {
        if self.anchor == self.cursor {
            self.anchor = self.adjacent(forward);
        }
        self.replace(None, "", cx);
    }

    fn line(&self, index: usize) -> Range<usize> {
        let start = self.text[..index].rfind('\n').map_or(0, |i| i + 1);
        let end = self.text[index..]
            .find('\n')
            .map_or(self.text.len(), |i| index + i);
        start..end
    }

    fn index_at(&self, position: Point<Pixels>) -> usize {
        let Some(layout) = &self.layout else {
            return self.cursor;
        };
        let index = layout.index_for_position(position).unwrap_or_else(|i| i);
        self.text.floor_char_boundary(index)
    }

    fn cursor_position(&self) -> Option<Point<Pixels>> {
        let layout = self.layout.as_ref()?;
        let pos = layout.position_for_index(self.cursor)?;
        // GPUI 将软折行边界归到上一行末尾；行首向下移动时不能停在原地。
        if self.cursor < self.text.len()
            && !self.text[self.cursor..].starts_with('\n')
            && let Some(next) = layout.position_for_index(self.adjacent(true))
            && next.y > pos.y
        {
            return Some(point(layout.bounds().left(), next.y));
        }
        Some(pos)
    }

    fn navigate(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;
        let index = match key {
            "home" if mods.control => 0,
            "end" if mods.control => self.text.len(),
            "up" if mods.platform => 0,
            "down" if mods.platform => self.text.len(),
            "left" if mods.platform => self.line(self.cursor).start,
            "right" if mods.platform => self.line(self.cursor).end,
            "home" => self.line(self.cursor).start,
            "end" => self.line(self.cursor).end,
            "left" | "right" if !mods.shift && self.anchor != self.cursor => {
                if key == "left" {
                    self.selection().start
                } else {
                    self.selection().end
                }
            }
            "left" | "right" => self.adjacent(key == "right"),
            "up" | "down" => {
                let Some(pos) = self.cursor_position() else {
                    return;
                };
                let dy = if key == "up" { -0.5 } else { 1.5 };
                self.index_at(pos + point(px(0.), LINE_HEIGHT * dy))
            }
            _ => return,
        };
        cx.stop_propagation();
        self.move_to(index, mods.shift, cx);
    }

    fn utf16_range(&self, range: Range<usize>) -> Range<usize> {
        let start = self.text[..range.start].encode_utf16().count();
        start..start + self.text[range].encode_utf16().count()
    }

    fn paint_caret(&self, reveal: bool, window: &mut Window) {
        let Some(pos) = self.cursor_position() else {
            return;
        };
        // 仅在编辑和移动光标后跟滚，不能把用户的手动滚动拉回去。
        if reveal {
            let viewport = self.scroll.bounds();
            let top = pos.y.clamp(
                viewport.top(),
                (viewport.bottom() - LINE_HEIGHT).max(viewport.top()),
            );
            if top != pos.y {
                self.scroll
                    .set_offset(self.scroll.offset() + point(px(0.), top - pos.y));
                window.request_animation_frame();
            }
        }
        if self.focus.is_focused(window) && self.anchor == self.cursor {
            let bounds = Bounds::new(pos + point(px(0.), px(2.)), size(px(1.5), px(16.)));
            window.paint_quad(fill(bounds, theme::accent()));
        }
    }

    fn styled_text(&self) -> StyledText {
        if self.text.is_empty() {
            return StyledText::new(format!("粘贴分享链接（{}）", theme::paste_key()));
        }
        let highlight = if let Some(marked) = &self.marked {
            Some((
                marked.clone(),
                HighlightStyle {
                    underline: Some(UnderlineStyle {
                        thickness: px(1.),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ))
        } else if self.anchor != self.cursor {
            Some((
                self.selection(),
                HighlightStyle {
                    background_color: Some(theme::accent().opacity(0.2)),
                    ..Default::default()
                },
            ))
        } else {
            None
        };
        StyledText::new(self.text.clone()).with_highlights(highlight)
    }
}

impl Render for ImportField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.styled_text();
        self.layout = Some(text.layout().clone());
        let field = cx.entity();
        let reveal = std::mem::take(&mut self.reveal_cursor);
        if reveal && self.cursor == self.text.len() {
            self.scroll.scroll_to_bottom();
        }
        let caret = canvas(
            |_, _, _| (),
            move |_, (), window, cx| {
                let input = field.read(cx);
                let viewport = input.scroll.bounds();
                window.handle_input(
                    &input.focus,
                    ElementInputHandler::new(viewport, field.clone()),
                    cx,
                );
                input.paint_caret(reveal, window);
            },
        );

        div()
            .id("import-field")
            .key_context("ImportField")
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .overflow_hidden()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .cursor(CursorStyle::IBeam)
            .text_size(px(13.))
            .line_height(LINE_HEIGHT)
            .text_color(if self.text.is_empty() {
                theme::ink_faint()
            } else {
                theme::ink()
            })
            .whitespace_normal()
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| {
                this.anchor = 0;
                this.move_to(this.text.len(), true, cx);
            }))
            .on_action(cx.listener(|this, _: &Copy, _, cx| this.copy(cx)))
            .on_action(cx.listener(|this, _: &Cut, _, cx| {
                if this.anchor != this.cursor {
                    this.copy(cx);
                    this.replace(None, "", cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Paste, _, cx| this.paste(cx)))
            .on_action(cx.listener(|this, _: &Backspace, _, cx| this.delete(false, cx)))
            .on_action(cx.listener(|this, _: &Delete, _, cx| this.delete(true, cx)))
            .on_action(cx.listener(|this, _: &Newline, _, cx| this.replace(None, "\n", cx)))
            .on_key_down(cx.listener(Self::navigate))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    window.focus(&this.focus);
                    let index = this.index_at(event.position);
                    this.dragging = event.click_count == 1;
                    if this.dragging {
                        this.move_to(index, event.modifiers.shift, cx);
                    } else {
                        let line = this.line(index);
                        this.anchor = line.start;
                        this.move_to(line.end, true, cx);
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if this.dragging && event.pressed_button == Some(MouseButton::Left) {
                    this.move_to(this.index_at(event.position), true, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.dragging = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.dragging = false),
            )
            .child(div().w_full().pr(px(2.)).child(text))
            .child(caret.absolute().top_0().left_0().size_full())
    }
}

fn byte_range(text: &str, range: Range<usize>) -> Range<usize> {
    let byte = |offset| {
        let mut units = 0;
        for (index, ch) in text.char_indices() {
            if units >= offset {
                return index;
            }
            units += ch.len_utf16();
        }
        text.len()
    };
    byte(range.start)..byte(range.end.max(range.start))
}

impl EntityInputHandler for ImportField {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = byte_range(&self.text, range);
        *actual = Some(self.utf16_range(range.clone()));
        Some(self.text[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.utf16_range(self.selection()),
            reversed: self.cursor < self.anchor,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.clone().map(|range| self.utf16_range(range))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace(range.map(|r| byte_range(&self.text, r)), text, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_text_in_range(range, text, window, cx);
        let start = self.cursor - text.len();
        self.marked = (!text.is_empty()).then_some(start..self.cursor);
        if let Some(selected) = selected {
            let selected = byte_range(text, selected);
            self.anchor = start + selected.start;
            self.cursor = start + selected.end;
        }
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let index = byte_range(&self.text, range).start;
        let origin = self
            .layout
            .as_ref()
            .and_then(|l| l.position_for_index(index))
            .unwrap_or(element_bounds.origin);
        Some(Bounds::new(origin, size(px(1.), LINE_HEIGHT)))
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.text[..self.index_at(position)].encode_utf16().count())
    }
}
