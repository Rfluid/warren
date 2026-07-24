use super::*;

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

    pub(super) fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), cx);
        } else {
            self.move_to(self.selected_range.start, cx)
        }
    }

    pub(super) fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), cx);
        } else {
            self.move_to(self.selected_range.end, cx)
        }
    }

    pub(super) fn up(&mut self, _: &Up, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(offset) = self.offset_above(self.cursor_offset()) {
            self.move_to(offset, cx);
        }
    }

    pub(super) fn down(&mut self, _: &Down, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(offset) = self.offset_below(self.cursor_offset()) {
            self.move_to(offset, cx);
        }
    }

    pub(super) fn select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(offset) = self.offset_above(self.cursor_offset()) {
            self.select_to(offset, cx);
        }
    }

    pub(super) fn select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(offset) = self.offset_below(self.cursor_offset()) {
            self.select_to(offset, cx);
        }
    }

    pub(super) fn newline(&mut self, _: &Newline, window: &mut Window, cx: &mut Context<Self>) {
        if self.multiline {
            self.replace_text_in_range(None, "\n", window, cx);
        }
    }

    pub(super) fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), cx);
    }

    pub(super) fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), cx);
    }

    pub(super) fn word_left(&mut self, _: &WordLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.previous_word_boundary(self.cursor_offset()), cx);
    }

    pub(super) fn word_right(&mut self, _: &WordRight, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.next_word_boundary(self.cursor_offset()), cx);
    }

    pub(super) fn select_word_left(
        &mut self,
        _: &SelectWordLeft,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.previous_word_boundary(self.cursor_offset()), cx);
    }

    pub(super) fn select_word_right(
        &mut self,
        _: &SelectWordRight,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.next_word_boundary(self.cursor_offset()), cx);
    }

    pub(super) fn delete_word_left(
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

    pub(super) fn delete_word_right(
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

    pub(super) fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
        self.select_to(self.content.len(), cx)
    }

    pub(super) fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.home_target(), cx);
    }

    pub(super) fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.end_target(), cx);
    }

    pub(super) fn select_home(&mut self, _: &SelectHome, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.home_target(), cx);
    }

    pub(super) fn select_end(&mut self, _: &SelectEnd, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.end_target(), cx);
    }

    pub(super) fn document_start(
        &mut self,
        _: &DocumentStart,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_to(0, cx);
    }

    pub(super) fn document_end(&mut self, _: &DocumentEnd, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), cx);
    }

    pub(super) fn select_to_document_start(
        &mut self,
        _: &SelectToDocumentStart,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(0, cx);
    }

    pub(super) fn select_to_document_end(
        &mut self,
        _: &SelectToDocumentEnd,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_to(self.content.len(), cx);
    }

    /// Start of the current logical line (multi-line) or the field (single).
    fn home_target(&self) -> usize {
        if self.multiline {
            self.line_bounds(self.cursor_offset()).0
        } else {
            0
        }
    }

    /// End of the current logical line (multi-line) or the field (single).
    fn end_target(&self) -> usize {
        if self.multiline {
            self.line_bounds(self.cursor_offset()).1
        } else {
            self.content.len()
        }
    }

    pub(super) fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.previous_boundary(self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    pub(super) fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.next_boundary(self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    pub(super) fn on_mouse_down(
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

    pub(super) fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    pub(super) fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_selecting {
            self.select_to(self.index_for_mouse_position(event.position), cx);
        }
    }

    pub(super) fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    pub(super) fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn cursor_offset(&self) -> usize {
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

    pub(super) fn offset_to_utf16(&self, offset: usize) -> usize {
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

    pub(super) fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    pub(super) fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }
}
