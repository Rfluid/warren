//! A reusable text input — single-line fields and a Zed-like multi-line editor.
//!
//! Adapted from GPUI's `input.rs` example (the framework ships no text field):
//! a focusable entity implementing [`EntityInputHandler`] so the platform/IME
//! drives character insertion, plus custom [`Element`]s that shape the text and
//! paint cursor + selection. Char boundaries replace grapheme segmentation so we
//! pull in no extra crate.
//!
//! Two modes share one editing model (selection, word motion, clipboard):
//!   * **single-line** ([`TextInput::new`]) — one [`TextElement`], horizontal
//!     scroll, newlines collapsed on paste. Used by every form field.
//!   * **multi-line** ([`TextInput::multiline`]) — a [`MultiLineTextElement`]
//!     that soft-wraps, auto-grows from `min_lines` to `max_lines` (then scrolls
//!     vertically), navigates rows with up/down, and inserts a newline on Enter.
//!     This mirrors Zed's agent prompt editor (`agent_ui::message_editor`, an
//!     `EditorMode::AutoHeight` soft-wrapped buffer) for writing long prompts /
//!     outgoing drafts. Used by the draft editor and the agent-prompt fields.
//!
//! Each form field / editor in the app is one `Entity<TextInput>`; the views read
//! [`TextInput::content`] when an action fires. Keybindings are registered once
//! in [`register_keybindings`].

use std::ops::Range;

use gpui::{
    actions, div, fill, point, prelude::*, px, relative, rgb, rgba, size, App, Bounds,
    ClipboardItem, ContentMask, Context, CursorStyle, Element, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, FocusHandle, Focusable, GlobalElementId, KeyBinding, LayoutId,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point,
    ShapedLine, SharedString, Style, TextAlign, TextRun, UTF16Selection, UnderlineStyle, Window,
    WrappedLine,
};

use super::theme;

/// Character class used for word-wise motion, mirroring Zed's `CharKind`.
#[derive(Copy, Clone, Eq, PartialEq)]
enum CharKind {
    Whitespace,
    Punctuation,
    Word,
}

/// Classify a char the way Zed's `CharClassifier::kind` does for a plain buffer
/// (no language scope): alphanumeric or `_` is a word char, Unicode whitespace
/// is whitespace, everything else is punctuation.
fn char_kind(c: char) -> CharKind {
    if c.is_alphanumeric() || c == '_' {
        CharKind::Word
    } else if c.is_whitespace() {
        CharKind::Whitespace
    } else {
        CharKind::Punctuation
    }
}

actions!(
    warren_input,
    [
        Backspace,
        Delete,
        DeleteWordLeft,
        DeleteWordRight,
        Left,
        Right,
        Up,
        Down,
        WordLeft,
        WordRight,
        SelectLeft,
        SelectRight,
        SelectUp,
        SelectDown,
        SelectWordLeft,
        SelectWordRight,
        SelectAll,
        Home,
        End,
        Newline,
        Paste,
        Cut,
        Copy,
    ]
);

/// Register the input keybindings (call once at startup). Scoped to the
/// `TextInput` key context so they only fire while a field is focused.
pub fn register_keybindings(cx: &mut App) {
    let ctx = Some("TextInput");
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, ctx),
        KeyBinding::new("delete", Delete, ctx),
        KeyBinding::new("left", Left, ctx),
        KeyBinding::new("right", Right, ctx),
        // Row-wise motion (no-op in single-line fields).
        KeyBinding::new("up", Up, ctx),
        KeyBinding::new("down", Down, ctx),
        KeyBinding::new("shift-up", SelectUp, ctx),
        KeyBinding::new("shift-down", SelectDown, ctx),
        KeyBinding::new("shift-left", SelectLeft, ctx),
        KeyBinding::new("shift-right", SelectRight, ctx),
        KeyBinding::new("home", Home, ctx),
        KeyBinding::new("end", End, ctx),
        // Enter inserts a newline in multi-line editors (ignored single-line, so
        // it bubbles up to any form-level handler). shift-enter is an alias.
        KeyBinding::new("enter", Newline, ctx),
        KeyBinding::new("shift-enter", Newline, ctx),
        KeyBinding::new("ctrl-a", SelectAll, ctx),
        KeyBinding::new("ctrl-c", Copy, ctx),
        KeyBinding::new("ctrl-v", Paste, ctx),
        KeyBinding::new("ctrl-x", Cut, ctx),
        // Word-wise navigation / deletion (ctrl on Linux/Windows).
        KeyBinding::new("ctrl-left", WordLeft, ctx),
        KeyBinding::new("ctrl-right", WordRight, ctx),
        KeyBinding::new("ctrl-shift-left", SelectWordLeft, ctx),
        KeyBinding::new("ctrl-shift-right", SelectWordRight, ctx),
        KeyBinding::new("ctrl-backspace", DeleteWordLeft, ctx),
        KeyBinding::new("ctrl-delete", DeleteWordRight, ctx),
        // macOS-friendly aliases (harmless elsewhere). On macOS word-wise
        // motion lives on alt/option, line motion on cmd.
        KeyBinding::new("cmd-a", SelectAll, ctx),
        KeyBinding::new("cmd-c", Copy, ctx),
        KeyBinding::new("cmd-v", Paste, ctx),
        KeyBinding::new("cmd-x", Cut, ctx),
        KeyBinding::new("alt-left", WordLeft, ctx),
        KeyBinding::new("alt-right", WordRight, ctx),
        KeyBinding::new("alt-shift-left", SelectWordLeft, ctx),
        KeyBinding::new("alt-shift-right", SelectWordRight, ctx),
        KeyBinding::new("alt-backspace", DeleteWordLeft, ctx),
        KeyBinding::new("alt-delete", DeleteWordRight, ctx),
        KeyBinding::new("cmd-left", Home, ctx),
        KeyBinding::new("cmd-right", End, ctx),
    ]);
}

pub struct TextInput {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    is_selecting: bool,
    /// Horizontal scroll so the cursor stays visible when the line is wider
    /// than the field (single-line inputs don't wrap).
    scroll_offset: Pixels,

    // ---- multi-line mode (Zed-like prompt editor) -----------------------
    /// Soft-wrap + accept newlines + grow vertically. False = one-line field.
    multiline: bool,
    /// Auto-height floor / ceiling in visual rows (only when `multiline`).
    min_lines: usize,
    max_lines: usize,
    /// Wrapped logical lines from the last paint (hit-testing + row motion).
    wrapped: Vec<WrappedLine>,
    /// Byte offset in `content` where each logical line begins (parallel to
    /// `wrapped`); newlines sit between lines and belong to neither.
    line_starts: Vec<usize>,
    /// Top y (relative to the text origin) of each logical line.
    line_tops: Vec<Pixels>,
    /// Line height of the last paint (used by the cached layout helpers).
    line_height: Pixels,
    /// Visual row count measured last paint; drives the auto-height request.
    measured_rows: usize,
    /// Vertical scroll once the content exceeds `max_lines`.
    v_scroll_offset: Pixels,
}

impl TextInput {
    /// A single-line field (forms). Newlines are collapsed on paste.
    pub fn new(cx: &mut Context<Self>, placeholder: impl Into<SharedString>) -> Self {
        Self::with_mode(cx, placeholder, false, 1, 1)
    }

    /// A multi-line, soft-wrapping editor that grows from `min_lines` to
    /// `max_lines` rows (then scrolls), à la Zed's agent prompt editor.
    pub fn multiline(
        cx: &mut Context<Self>,
        placeholder: impl Into<SharedString>,
        min_lines: usize,
        max_lines: usize,
    ) -> Self {
        Self::with_mode(
            cx,
            placeholder,
            true,
            min_lines.max(1),
            max_lines.max(min_lines.max(1)),
        )
    }

    fn with_mode(
        cx: &mut Context<Self>,
        placeholder: impl Into<SharedString>,
        multiline: bool,
        min_lines: usize,
        max_lines: usize,
    ) -> Self {
        TextInput {
            focus_handle: cx.focus_handle(),
            content: SharedString::default(),
            placeholder: placeholder.into(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            is_selecting: false,
            scroll_offset: px(0.),
            multiline,
            min_lines,
            max_lines,
            wrapped: Vec::new(),
            line_starts: Vec::new(),
            line_tops: Vec::new(),
            line_height: px(20.),
            measured_rows: min_lines,
            v_scroll_offset: px(0.),
        }
    }

    /// Current text.
    pub fn content(&self) -> String {
        self.content.to_string()
    }

    /// Replace the whole content and move the cursor to the end.
    pub fn set_content(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.content = text.into();
        let end = self.content.len();
        self.selected_range = end..end;
        self.marked_range = None;
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.set_content("", cx);
    }

    // ---- editing actions ------------------------------------------------

    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), cx);
        } else {
            self.move_to(self.selected_range.start, cx)
        }
    }

    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), cx);
        } else {
            self.move_to(self.selected_range.end, cx)
        }
    }

    fn up(&mut self, _: &Up, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(offset) = self.offset_above(self.cursor_offset()) {
            self.move_to(offset, cx);
        }
    }

    fn down(&mut self, _: &Down, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(offset) = self.offset_below(self.cursor_offset()) {
            self.move_to(offset, cx);
        }
    }

    fn select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(offset) = self.offset_above(self.cursor_offset()) {
            self.select_to(offset, cx);
        }
    }

    fn select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(offset) = self.offset_below(self.cursor_offset()) {
            self.select_to(offset, cx);
        }
    }

    fn newline(&mut self, _: &Newline, window: &mut Window, cx: &mut Context<Self>) {
        if self.multiline {
            self.replace_text_in_range(None, "\n", window, cx);
        }
    }

    fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), cx);
    }

    fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), cx);
    }

    fn word_left(&mut self, _: &WordLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.previous_word_boundary(self.cursor_offset()), cx);
    }

    fn word_right(&mut self, _: &WordRight, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.next_word_boundary(self.cursor_offset()), cx);
    }

    fn select_word_left(&mut self, _: &SelectWordLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_word_boundary(self.cursor_offset()), cx);
    }

    fn select_word_right(&mut self, _: &SelectWordRight, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_word_boundary(self.cursor_offset()), cx);
    }

    fn delete_word_left(
        &mut self,
        _: &DeleteWordLeft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected_range.is_empty() {
            self.select_to(self.previous_word_boundary(self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete_word_right(
        &mut self,
        _: &DeleteWordRight,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected_range.is_empty() {
            self.select_to(self.next_word_boundary(self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
        self.select_to(self.content.len(), cx)
    }

    fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        // Multi-line: start of the current logical line; single-line: start.
        let target = if self.multiline {
            self.line_bounds(self.cursor_offset()).0
        } else {
            0
        };
        self.move_to(target, cx);
    }

    fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        let target = if self.multiline {
            self.line_bounds(self.cursor_offset()).1
        } else {
            self.content.len()
        };
        self.move_to(target, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.previous_boundary(self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.next_boundary(self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.is_selecting = true;
        window.focus(&self.focus_handle); // click-to-focus so typing lands here
        if event.modifiers.shift {
            self.select_to(self.index_for_mouse_position(event.position), cx);
        } else {
            self.move_to(self.index_for_mouse_position(event.position), cx)
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), cx);
        }
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            // Single-line fields stay one line; multi-line keeps newlines.
            let text = if self.multiline {
                text
            } else {
                text.replace('\n', " ")
            };
            self.replace_text_in_range(None, &text, window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx)
        }
    }

    // ---- selection helpers ----------------------------------------------

    fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        cx.notify()
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }
        let Some(bounds) = self.last_bounds.as_ref() else {
            return 0;
        };
        if self.multiline {
            // Map into text-local coords (undo the vertical scroll), then ask
            // the cached wrapped layout which character is closest.
            let local = point(
                position.x - bounds.left(),
                position.y - bounds.top() + self.v_scroll_offset,
            );
            return self.offset_for_point(local);
        }
        let Some(line) = self.last_layout.as_ref() else {
            return 0;
        };
        if position.y < bounds.top() {
            return 0;
        }
        if position.y > bounds.bottom() {
            return self.content.len();
        }
        line.closest_index_for_x(position.x - bounds.left() + self.scroll_offset)
    }

    // ---- multi-line layout helpers (read the last paint's caches) -------

    /// Byte range `[start, end]` of the logical line containing `offset`.
    fn line_bounds(&self, offset: usize) -> (usize, usize) {
        let start = self.content[..offset]
            .rfind('\n')
            .map(|i| i + 1)
            .unwrap_or(0);
        let end = self.content[offset..]
            .find('\n')
            .map(|i| offset + i)
            .unwrap_or(self.content.len());
        (start, end)
    }

    /// Pixel position (relative to the text origin, pre-scroll) of `offset`,
    /// using the wrapped layout cached during the last paint.
    fn point_for_offset(&self, offset: usize) -> Option<Point<Pixels>> {
        if self.wrapped.is_empty() {
            return None;
        }
        let mut ix = 0;
        for i in 0..self.wrapped.len() {
            ix = i;
            let end = self.line_starts[i] + self.wrapped[i].text.len();
            if offset <= end {
                break;
            }
        }
        let local = offset
            .saturating_sub(self.line_starts[ix])
            .min(self.wrapped[ix].text.len());
        let p = self.wrapped[ix].position_for_index(local, self.line_height)?;
        Some(point(p.x, self.line_tops[ix] + p.y))
    }

    /// Inverse of [`Self::point_for_offset`]: nearest character offset to a
    /// text-local point.
    fn offset_for_point(&self, p: Point<Pixels>) -> usize {
        if self.wrapped.is_empty() {
            return 0;
        }
        if p.y < Pixels::ZERO {
            return 0;
        }
        for i in 0..self.wrapped.len() {
            let top = self.line_tops[i];
            let height = self.wrapped[i].size(self.line_height).height;
            if p.y < top + height {
                let local = point(p.x, p.y - top);
                let idx = self.wrapped[i]
                    .closest_index_for_position(local, self.line_height)
                    .unwrap_or_else(|e| e)
                    .min(self.wrapped[i].text.len());
                // Clamp to real content: while a placeholder is shown the cache
                // reflects the placeholder text, which is longer than "".
                return (self.line_starts[i] + idx).min(self.content.len());
            }
        }
        self.content.len()
    }

    /// Offset one visual row above `offset` (same x), or `None` if no layout.
    fn offset_above(&self, offset: usize) -> Option<usize> {
        if !self.multiline || self.content.is_empty() {
            return None;
        }
        let p = self.point_for_offset(offset)?;
        Some(self.offset_for_point(point(p.x, p.y - self.line_height + px(1.))))
    }

    /// Offset one visual row below `offset` (same x), or `None` if no layout.
    fn offset_below(&self, offset: usize) -> Option<usize> {
        if !self.multiline || self.content.is_empty() {
            return None;
        }
        let p = self.point_for_offset(offset)?;
        Some(self.offset_for_point(point(p.x, p.y + self.line_height + px(1.))))
    }

    fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset
        } else {
            self.selected_range.end = offset
        };
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        cx.notify()
    }

    // ---- char-boundary navigation (no grapheme crate) -------------------

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content[..offset]
            .chars()
            .next_back()
            .map(|c| offset - c.len_utf8())
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content[offset..]
            .chars()
            .next()
            .map(|c| offset + c.len_utf8())
            .unwrap_or_else(|| self.content.len())
    }

    // ---- word-wise navigation (ported from Zed's editor::movement) ------
    //
    // Single-line port of `previous_word_start` / `next_word_end`: scan over
    // adjacent (left, right) char pairs and stop at a kind transition that
    // isn't into whitespace. The first-iteration punctuation skip mirrors
    // VSCode/Zed so `hello.|` jumps to `|hello.` rather than `hello|.`.

    fn previous_word_boundary(&self, from: usize) -> usize {
        let mut offset = from;
        let mut right: Option<char> = None;
        let mut is_first = true;
        for left in self.content[..offset].chars().rev() {
            if let Some(right) = right {
                let boundary = if is_first
                    && char_kind(right) == CharKind::Punctuation
                    && char_kind(left) != CharKind::Punctuation
                {
                    false
                } else {
                    char_kind(left) != char_kind(right) && char_kind(right) != CharKind::Whitespace
                };
                is_first = false;
                if boundary {
                    break;
                }
            }
            offset -= left.len_utf8();
            right = Some(left);
        }
        offset
    }

    fn next_word_boundary(&self, from: usize) -> usize {
        let mut offset = from;
        let mut left: Option<char> = None;
        let mut is_first = true;
        for right in self.content[offset..].chars() {
            if let Some(left) = left {
                let boundary = if is_first
                    && char_kind(left) == CharKind::Punctuation
                    && char_kind(right) != CharKind::Punctuation
                {
                    false
                } else {
                    char_kind(left) != char_kind(right) && char_kind(left) != CharKind::Whitespace
                };
                is_first = false;
                if boundary {
                    break;
                }
            }
            offset += right.len_utf8();
            left = Some(right);
        }
        offset
    }

    // ---- utf16 conversions (for the platform input handler) -------------

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());
        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        self.selected_range = range.start + new_text.len()..range.start + new_text.len();
        self.marked_range.take();
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());
        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        if !new_text.is_empty() {
            self.marked_range = Some(range.start..range.start + new_text.len());
        } else {
            self.marked_range = None;
        }
        self.selected_range = new_selected_range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .map(|new_range| new_range.start + range.start..new_range.end + range.start)
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let last_layout = self.last_layout.as_ref()?;
        let range = self.range_from_utf16(&range_utf16);
        Some(Bounds::from_corners(
            point(
                bounds.left() + last_layout.x_for_index(range.start),
                bounds.top(),
            ),
            point(
                bounds.left() + last_layout.x_for_index(range.end),
                bounds.bottom(),
            ),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let line_point = self.last_bounds?.localize(&point)?;
        let last_layout = self.last_layout.as_ref()?;
        let utf8_index = last_layout.index_for_x(point.x - line_point.x)?;
        Some(self.offset_to_utf16(utf8_index))
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TextInput {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context("TextInput")
            .track_focus(&self.focus_handle(cx))
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::delete_word_left))
            .on_action(cx.listener(Self::delete_word_right))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::word_left))
            .on_action(cx.listener(Self::word_right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::select_word_left))
            .on_action(cx.listener(Self::select_word_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::newline))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .w_full()
            .overflow_hidden()
            .px_2()
            .py_1()
            .bg(rgb(theme::BG))
            .border_1()
            .border_color(rgb(theme::BORDER))
            .rounded_md()
            .text_color(rgb(theme::TEXT))
            .text_sm()
            .line_height(px(20.))
            .child(if self.multiline {
                MultiLineTextElement { input: cx.entity() }.into_any_element()
            } else {
                TextElement { input: cx.entity() }.into_any_element()
            })
    }
}

/// The painted line of a [`TextInput`] (cursor + selection + glyphs).
struct TextElement {
    input: Entity<TextInput>,
}

struct PrepaintState {
    line: Option<ShapedLine>,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
    scroll_offset: Pixels,
}

impl IntoElement for TextElement {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let content = input.content.clone();
        let selected_range = input.selected_range.clone();
        let cursor = input.cursor_offset();
        let prev_scroll = input.scroll_offset;
        let style = window.text_style();

        let (display_text, text_color) = if content.is_empty() {
            (input.placeholder.clone(), rgb(theme::MUTED).into())
        } else {
            (content, style.color)
        };

        let run = TextRun {
            len: display_text.len(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = if let Some(marked_range) = input.marked_range.as_ref() {
            vec![
                TextRun {
                    len: marked_range.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked_range.end - marked_range.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: display_text.len() - marked_range.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect()
        } else {
            vec![run]
        };

        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(display_text, font_size, &runs, None);

        let cursor_pos = line.x_for_index(cursor);

        // Horizontal scroll: shift the line so the cursor is always inside the
        // field. Keep a small margin on each edge; never scroll past the start
        // and don't leave a trailing gap once the end is reached.
        let margin = px(6.);
        let mut scroll = prev_scroll;
        if cursor_pos - scroll > bounds.size.width - margin {
            scroll = cursor_pos - bounds.size.width + margin;
        }
        if cursor_pos - scroll < px(0.) {
            scroll = cursor_pos;
        }
        let max_scroll = (line.width - bounds.size.width + margin).max(px(0.));
        scroll = scroll.clamp(px(0.), max_scroll);

        let (selection, cursor) = if selected_range.is_empty() {
            (
                None,
                Some(fill(
                    Bounds::new(
                        point(bounds.left() + cursor_pos - scroll, bounds.top()),
                        size(px(2.), bounds.bottom() - bounds.top()),
                    ),
                    rgb(theme::ACCENT),
                )),
            )
        } else {
            (
                Some(fill(
                    Bounds::from_corners(
                        point(
                            bounds.left() + line.x_for_index(selected_range.start) - scroll,
                            bounds.top(),
                        ),
                        point(
                            bounds.left() + line.x_for_index(selected_range.end) - scroll,
                            bounds.bottom(),
                        ),
                    ),
                    rgba(0x7aa2f733),
                )),
                None,
            )
        };
        PrepaintState {
            line: Some(line),
            cursor,
            selection,
            scroll_offset: scroll,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        let scroll = prepaint.scroll_offset;
        if let Some(selection) = prepaint.selection.take() {
            window.paint_quad(selection)
        }
        let line = prepaint.line.take().unwrap();
        let line_origin = point(bounds.origin.x - scroll, bounds.origin.y);
        line.paint(line_origin, window.line_height(), window, cx)
            .unwrap();

        if focus_handle.is_focused(window) {
            if let Some(cursor) = prepaint.cursor.take() {
                window.paint_quad(cursor);
            }
        }

        self.input.update(cx, |input, _| {
            input.last_layout = Some(line);
            input.last_bounds = Some(bounds);
            input.scroll_offset = scroll;
        });
    }
}

/// The painted body of a multi-line [`TextInput`]: soft-wrapped glyphs, a block
/// cursor, and multi-row selection. Auto-heights between `min_lines`/`max_lines`
/// (reading the row count measured on the previous paint) and scrolls
/// vertically once the content is taller than the box. Mirrors the feel of
/// Zed's `EditorMode::AutoHeight` soft-wrapped prompt editor.
struct MultiLineTextElement {
    input: Entity<TextInput>,
}

struct MultiLinePrepaint {
    lines: Vec<WrappedLine>,
    line_tops: Vec<Pixels>,
    line_height: Pixels,
    cursor: Option<PaintQuad>,
    selections: Vec<PaintQuad>,
    v_scroll: Pixels,
}

impl IntoElement for MultiLineTextElement {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for MultiLineTextElement {
    type RequestLayoutState = ();
    type PrepaintState = MultiLinePrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        // Auto-height: clamp the row count measured last paint into the
        // [min_lines, max_lines] band. Growth lags one frame, then settles.
        let input = self.input.read(cx);
        let rows = input.measured_rows.clamp(input.min_lines, input.max_lines);
        let line_height = window.line_height();
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = (line_height * rows as f32).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let content = input.content.clone();
        let placeholder = input.placeholder.clone();
        let selected_range = input.selected_range.clone();
        let cursor = input.cursor_offset();
        let marked_range = input.marked_range.clone();
        let prev_v = input.v_scroll_offset;
        let min_lines = input.min_lines;
        let max_lines = input.max_lines;
        let style = window.text_style();
        let line_height = window.line_height();

        let is_placeholder = content.is_empty();
        let (display_text, text_color) = if is_placeholder {
            (placeholder, rgb(theme::MUTED).into())
        } else {
            (content.clone(), style.color)
        };

        let run = TextRun {
            len: display_text.len(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = if let Some(marked) = marked_range.as_ref().filter(|_| !is_placeholder) {
            vec![
                TextRun {
                    len: marked.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked.end - marked.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: display_text.len() - marked.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|r| r.len > 0)
            .collect()
        } else {
            vec![run]
        };

        let font_size = style.font_size.to_pixels(window.rem_size());
        let lines: Vec<WrappedLine> = window
            .text_system()
            .shape_text(
                display_text,
                font_size,
                &runs,
                Some(bounds.size.width),
                None,
            )
            .map(|l| l.into_iter().collect())
            .unwrap_or_default();

        // Per-logical-line byte starts + top offsets, and the total visual rows.
        let mut line_starts = Vec::with_capacity(lines.len());
        let mut line_tops = Vec::with_capacity(lines.len());
        let mut byte = 0usize;
        let mut top = px(0.);
        let mut rows = 0usize;
        for line in &lines {
            line_starts.push(byte);
            line_tops.push(top);
            let line_rows = line.wrap_boundaries().len() + 1;
            rows += line_rows;
            top += line_height * line_rows as f32;
            byte += line.text.len() + 1; // skip the '\n'
        }
        let total_height = top;
        let box_height = bounds.size.height;

        // Pixel position (text-local, pre-scroll) of a byte offset.
        let pt = |offset: usize| -> Point<Pixels> {
            if lines.is_empty() {
                return point(px(0.), px(0.));
            }
            let mut ix = 0;
            for i in 0..lines.len() {
                ix = i;
                if offset <= line_starts[i] + lines[i].text.len() {
                    break;
                }
            }
            let local = offset
                .saturating_sub(line_starts[ix])
                .min(lines[ix].text.len());
            let p = lines[ix]
                .position_for_index(local, line_height)
                .unwrap_or_default();
            point(p.x, line_tops[ix] + p.y)
        };

        // Vertical scroll: keep the caret's row inside the box.
        let cp = pt(cursor);
        let mut v = prev_v;
        if cp.y < v {
            v = cp.y;
        }
        if cp.y + line_height > v + box_height {
            v = cp.y + line_height - box_height;
        }
        let max_v = (total_height - box_height).max(px(0.));
        v = v.clamp(px(0.), max_v);

        let cursor_quad = selected_range.is_empty().then(|| {
            fill(
                Bounds::new(
                    point(bounds.left() + cp.x, bounds.top() + cp.y - v),
                    size(px(2.), line_height),
                ),
                rgb(theme::ACCENT),
            )
        });

        // Selection: one rect per visual row (start row, full middle rows, end row).
        let mut selections = Vec::new();
        if !selected_range.is_empty() {
            let s = pt(selected_range.start);
            let e = pt(selected_range.end);
            let right = bounds.size.width;
            let rect = |x0: Pixels, y: Pixels, x1: Pixels| {
                fill(
                    Bounds::from_corners(
                        point(bounds.left() + x0, bounds.top() + y - v),
                        point(bounds.left() + x1, bounds.top() + y - v + line_height),
                    ),
                    rgba(0x7aa2f733),
                )
            };
            let rows_between = ((e.y - s.y) / line_height).round() as i32;
            if rows_between <= 0 {
                selections.push(rect(s.x, s.y, e.x));
            } else {
                selections.push(rect(s.x, s.y, right));
                for r in 1..rows_between {
                    selections.push(rect(px(0.), s.y + line_height * r as f32, right));
                }
                selections.push(rect(px(0.), e.y, e.x));
            }
        }

        // Publish the layout so motion / hit-testing can read it next frame, and
        // request a relayout if the row count (hence the auto-height) changed.
        let lines_for_cache = lines.clone();
        let line_starts_cache = line_starts.clone();
        let line_tops_cache = line_tops.clone();
        let clamped_rows = rows.clamp(min_lines, max_lines);
        self.input.update(cx, |this, cx| {
            // Store the clamped row count so request_layout reads it directly and
            // the change check is stable (no per-frame re-notify when rows < min).
            let changed = this.measured_rows != clamped_rows;
            this.wrapped = lines_for_cache;
            this.line_starts = line_starts_cache;
            this.line_tops = line_tops_cache;
            this.line_height = line_height;
            this.measured_rows = clamped_rows;
            this.v_scroll_offset = v;
            this.last_bounds = Some(bounds);
            if changed {
                cx.notify();
            }
        });

        MultiLinePrepaint {
            lines,
            line_tops,
            line_height,
            cursor: cursor_quad,
            selections,
            v_scroll: v,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );

        let v = prepaint.v_scroll;
        let line_height = prepaint.line_height;
        // Clip to the box so scrolled rows don't bleed into the padding.
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for selection in prepaint.selections.drain(..) {
                window.paint_quad(selection);
            }
            for (i, line) in prepaint.lines.iter().enumerate() {
                let origin = point(bounds.left(), bounds.top() + prepaint.line_tops[i] - v);
                line.paint(origin, line_height, TextAlign::Left, None, window, cx)
                    .unwrap();
            }
            if focus_handle.is_focused(window) {
                if let Some(cursor) = prepaint.cursor.take() {
                    window.paint_quad(cursor);
                }
            }
        });
    }
}
