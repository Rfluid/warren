use super::*;

pub(super) struct TextElement {
    pub(super) input: Entity<TextInput>,
}

pub(super) struct PrepaintState {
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
pub(super) struct MultiLineTextElement {
    pub(super) input: Entity<TextInput>,
}

pub(super) struct MultiLinePrepaint {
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
