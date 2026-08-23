//! The [`SelectableText`] element: a read-only, drag-selectable run of text.
//!
//! It wraps [`gpui::StyledText`], so wrapping, auto-height and glyph painting
//! come free via `request_measured_layout`, and adds the interaction layer on
//! top of the resulting [`TextLayout`]:
//!
//! * **gestures** — click-drag, double-click (word), triple-click (line),
//!   quadruple-click (all), `shift+click` to extend, with the click granularity
//!   *sticking* so a drag after a double-click extends word by word;
//! * **a painted highlight** — translucent quads behind the glyphs, dimmed while
//!   the window is inactive;
//! * **clipboard** — a configurable [`CopyPolicy`], plus the keyboard path in
//!   [`crate::keyboard`];
//! * **links** — hover cursor, click to open (or a host callback);
//! * **autoscroll** — extend a selection past the edge of a scrolling container.
//!
//! There is no focus handle and no entity: it drops into any existing `div` as a
//! leaf child, exactly where a bare string went.
//!
//! ## What it deliberately does not do
//!
//! Selection is **per-run**. A drag that starts in one run and ends in another
//! selects only within the first — there is no cross-run selection document yet.
//! For a stack of markdown blocks that means selecting a whole document takes
//! one gesture per block.

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    fill, point, px, App, Bounds, Corners, DispatchPhase, Element, ElementId, GlobalElementId,
    HighlightStyle, Hitbox, HitboxBehavior, InspectorElementId, IntoElement, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, PaintQuad, Pixels, Point, ScrollHandle,
    SharedString, StyledText, TextLayout, Window,
};

use crate::core::{boundary, CharClassifier, Granularity, Selection};
use crate::events::{
    ClickInfo, ContextMenuRequest, CopyPolicy, CopyRequest, CopyTrigger, SelectableTextHandlers,
    SelectionChange,
};
use crate::registry::{self, RunState, SelectionScope};
use crate::style::{selection_theme, SelectionStyle};

/// How far the pointer must travel from the press point before a gesture counts
/// as a drag rather than a click. Matches GPUI's own `DRAG_THRESHOLD`.
const DRAG_THRESHOLD: f64 = 2.;

/// How close to a scrolling container's edge the pointer must get before a drag
/// starts autoscrolling.
const AUTOSCROLL_MARGIN: f32 = 24.;
/// Pixels scrolled per frame at the very edge of the container.
const AUTOSCROLL_MAX_SPEED: f32 = 18.;

/// A read-only, drag-selectable run of text.
///
/// Build it with [`SelectableText::new`] and hand it to `.child(..)` like any
/// string. Text color and size are inherited from the surrounding `div`.
///
/// ```ignore
/// use gpui_selectable_text::{SelectableText, CopyPolicy};
///
/// div().child(
///     SelectableText::new("task-detail", detail)
///         .copy_policy(CopyPolicy::CommandOnly)
///         .on_link_click(|url, _window, cx| cx.open_url(url)),
/// )
/// ```
pub struct SelectableText {
    id: ElementId,
    /// The source string. Byte offsets from the layout index into this, and a
    /// copy slices it.
    text: SharedString,
    inner: StyledText,
    links: Vec<(Range<usize>, SharedString)>,
    scopes: Vec<SelectionScope>,
    style: Option<SelectionStyle>,
    classifier: CharClassifier,
    copy_policy: CopyPolicy,
    copy_source: Option<SharedString>,
    autoscroll: Option<ScrollHandle>,
    handlers: SelectableTextHandlers,
}

impl SelectableText {
    /// A selectable run. `id` must be unique among the parent's children — in
    /// lists use a keyed id like `("task-detail", ix)`.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        SelectableText {
            id: id.into(),
            text: text.clone(),
            inner: StyledText::new(text),
            links: Vec::new(),
            scopes: vec![SelectionScope::Global],
            style: None,
            classifier: CharClassifier::default(),
            copy_policy: CopyPolicy::default(),
            copy_source: None,
            autoscroll: None,
            handlers: SelectableTextHandlers::default(),
        }
    }

    /// Paint inline style runs (bold, italic, code, links…) over the text, so a
    /// whole styled block is one selectable layout and a drag spans the runs.
    ///
    /// Each `(range, style)` indexes byte offsets into the text; gaps inherit the
    /// parent text style. Ranges must be sorted and non-overlapping — GPUI's
    /// `compute_runs` walks them in order.
    pub fn highlights(
        mut self,
        highlights: impl IntoIterator<Item = (Range<usize>, HighlightStyle)>,
    ) -> Self {
        self.inner = StyledText::new(self.text.clone()).with_highlights(highlights);
        self
    }

    /// Mark byte ranges as links. Hovering shows the link cursor; a click that
    /// did not drag opens it (via `on_link_click`, or `cx.open_url` by default).
    pub fn links(mut self, links: impl IntoIterator<Item = (Range<usize>, SharedString)>) -> Self {
        self.links = links.into_iter().collect();
        self
    }

    /// Replace the scopes this run participates in (default `[Global]`).
    pub fn in_scopes(mut self, scopes: impl IntoIterator<Item = SelectionScope>) -> Self {
        self.scopes = scopes.into_iter().collect();
        self
    }

    /// Override the selection colors for this run. Without this the app-global
    /// [`crate::set_selection_theme`] applies.
    pub fn style(mut self, style: SelectionStyle) -> Self {
        self.style = Some(style);
        self
    }

    /// Choose the word rules. Pass [`CharClassifier::IDENTIFIER`] for ids, paths
    /// and commands so a double-click grabs the whole token.
    pub fn classifier(mut self, classifier: CharClassifier) -> Self {
        self.classifier = classifier;
        self
    }

    /// When a finished selection is written to the clipboard.
    pub fn copy_policy(mut self, policy: CopyPolicy) -> Self {
        self.copy_policy = policy;
        self
    }

    /// Text to copy **instead of** the rendered text when the whole run is
    /// selected — e.g. the original markdown for a block that renders as
    /// flattened prose.
    ///
    /// Only applies to a whole-run selection: there is no offset map between the
    /// rendered text and the source, so a partial selection still slices what is
    /// on screen.
    pub fn copy_source(mut self, source: impl Into<SharedString>) -> Self {
        self.copy_source = Some(source.into());
        self
    }

    /// Autoscroll the given container while a drag approaches its edge. Pass the
    /// same [`ScrollHandle`] the enclosing `overflow_y_scroll()` uses.
    pub fn autoscroll(mut self, handle: ScrollHandle) -> Self {
        self.autoscroll = Some(handle);
        self
    }

    /// Called whenever the selected range changes, including when it is cleared.
    pub fn on_selection_change(
        mut self,
        handler: impl Fn(&SelectionChange, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.handlers.on_selection_change = Some(Rc::new(handler));
        self
    }

    /// Called on a left click that did not drag. Fires for every click,
    /// including the second of a double-click (check `click_count`).
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickInfo, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.handlers.on_click = Some(Rc::new(handler));
        self
    }

    /// Called on the second click of a double-click, after the word has been
    /// selected.
    pub fn on_double_click(
        mut self,
        handler: impl Fn(&ClickInfo, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.handlers.on_double_click = Some(Rc::new(handler));
        self
    }

    /// Override what happens when a link is clicked. Without this the element
    /// calls `cx.open_url`.
    pub fn on_link_click(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.handlers.on_link_click = Some(Rc::new(handler));
        self
    }

    /// Called on a right click, so the host can open its own context menu.
    ///
    /// Without a handler a right click does **nothing**. That is deliberate: the
    /// alternative — silently rewriting the clipboard on right click — is
    /// undiscoverable, and GPUI 0.2.2 ships no menu primitive for the crate to
    /// use instead.
    pub fn on_context_menu(
        mut self,
        handler: impl Fn(&ContextMenuRequest, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.handlers.on_context_menu = Some(Rc::new(handler));
        self
    }

    /// Inspect, rewrite or veto a clipboard write. Return `false` to cancel it.
    pub fn on_copy(
        mut self,
        handler: impl Fn(&mut CopyRequest, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.handlers.on_copy = Some(Rc::new(handler));
        self
    }

    // ── geometry helpers ────────────────────────────────────────────────────

    /// Map a window-space position to a byte offset in the source text.
    ///
    /// The result is always a valid grapheme boundary within `text`, whatever
    /// GPUI's `Err` payload happens to be for an out-of-bounds position.
    fn offset_at(layout: &TextLayout, position: Point<Pixels>, text: &str) -> usize {
        let raw = layout.index_for_position(position).unwrap_or_else(|e| e);
        boundary::snap(text, raw)
    }

    fn link_at(
        links: &[(Range<usize>, SharedString)],
        layout: &TextLayout,
        position: Point<Pixels>,
    ) -> Option<SharedString> {
        let ix = layout.index_for_position(position).ok()?;
        links
            .iter()
            .find(|(range, _)| range.contains(&ix))
            .map(|(_, url)| url.clone())
    }

    /// One highlight quad per visual row covering `range`.
    ///
    /// Coordinates are absolute — [`TextLayout::position_for_index`] already adds
    /// the element's bounds origin. Row stepping divides by the layout's
    /// `line_height`, which is exact: GPUI keeps one line height per layout and
    /// advances y in whole multiples of it, including across soft wraps and hard
    /// newlines.
    fn selection_quads(
        layout: &TextLayout,
        range: &Range<usize>,
        style: &SelectionStyle,
        window_active: bool,
    ) -> Vec<PaintQuad> {
        if range.start >= range.end {
            return Vec::new();
        }
        let (Some(start), Some(end)) = (
            layout.position_for_index(range.start),
            layout.position_for_index(range.end),
        ) else {
            return Vec::new();
        };
        let line_height = layout.line_height();
        if line_height <= Pixels::ZERO {
            return Vec::new();
        }
        let bounds = layout.bounds();
        let color = style.background_for(window_active);
        let radii = Corners::all(style.corner_radius);
        let rect = |x0: Pixels, y: Pixels, x1: Pixels| {
            fill(
                Bounds::from_corners(point(x0, y), point(x1.max(x0), y + line_height)),
                color,
            )
            .corner_radii(radii)
        };

        // Number of visual rows the selection straddles (0 ⇒ single row).
        let rows = ((end.y - start.y) / line_height).round() as i32;
        if rows <= 0 {
            return vec![rect(start.x, start.y, end.x)];
        }
        // Middle rows fill to the element's edge, which is what browsers do for a
        // multi-row selection.
        let mut quads = Vec::with_capacity(rows as usize + 1);
        quads.push(rect(start.x, start.y, bounds.right()));
        for r in 1..rows {
            quads.push(rect(
                bounds.left(),
                start.y + line_height * r as f32,
                bounds.right(),
            ));
        }
        quads.push(rect(bounds.left(), end.y, end.x));
        quads
    }

    /// Scroll `handle` if `position` is inside the autoscroll margin at either
    /// edge of its viewport. Returns whether the offset actually moved.
    fn autoscroll_step(handle: &ScrollHandle, position: Point<Pixels>) -> bool {
        let viewport = handle.bounds();
        if viewport.size.height <= Pixels::ZERO {
            return false;
        }
        let margin = px(AUTOSCROLL_MARGIN);
        let above = viewport.top() + margin - position.y;
        let below = position.y - (viewport.bottom() - margin);
        // Ramp from 0 at the margin to full speed at the edge (and stay at full
        // speed once the pointer leaves the viewport entirely).
        let delta = if above > Pixels::ZERO {
            px(AUTOSCROLL_MAX_SPEED * (f32::from(above) / AUTOSCROLL_MARGIN).min(1.))
        } else if below > Pixels::ZERO {
            px(-AUTOSCROLL_MAX_SPEED * (f32::from(below) / AUTOSCROLL_MARGIN).min(1.))
        } else {
            return false;
        };

        let offset = handle.offset();
        // Offsets run from 0 (top) to -max_offset.height (bottom).
        let min_y = -handle.max_offset().height;
        let next_y = (offset.y + delta).clamp(min_y, Pixels::ZERO);
        if next_y == offset.y {
            return false;
        }
        handle.set_offset(point(offset.x, next_y));
        true
    }
}

impl IntoElement for SelectableText {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for SelectableText {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        // StyledText owns the measured layout (wrap + auto-height).
        self.inner.request_layout(None, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        // Touch the element state so it exists for the paint phase.
        window.with_optional_element_state::<Rc<RunState>, _>(global_id, |run, _| {
            ((), Some(run.flatten().unwrap_or_default()))
        });
        self.inner
            .prepaint(None, inspector_id, bounds, state, window, cx);
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let layout = self.inner.layout().clone();
        let text = self.text.clone();
        let links = self.links.clone();
        let scopes = self.scopes.clone();
        let handlers = self.handlers.clone();
        let classifier = self.classifier.clone();
        let policy = self.copy_policy;
        let autoscroll = self.autoscroll.clone();
        let style = self.style.clone().unwrap_or_else(|| selection_theme(cx));

        window.with_element_state::<Rc<RunState>, _>(global_id.unwrap(), |run, window| {
            let run: Rc<RunState> = run.unwrap_or_default();

            // ── 1. Re-sync the run's snapshot with what we are rendering now.
            //
            // Element state is keyed by `ElementId` and outlives a re-render with
            // *different* text, so any retained selection may reference bytes
            // that no longer exist. Revalidating here is what keeps a later
            // `text[range]` from slicing mid-grapheme.
            let text_changed = *run.text.borrow() != text;
            if text_changed {
                *run.text.borrow_mut() = text.clone();
                let mut selection = run.selection.borrow_mut();
                if let Some(sel) = selection.as_mut() {
                    if !sel.revalidate(text.as_ref()) {
                        *selection = None;
                    }
                }
            }
            *run.copy_source.borrow_mut() = self.copy_source.clone();
            *run.classifier.borrow_mut() = classifier.clone();
            *run.on_copy.borrow_mut() = handlers.on_copy.clone();
            *run.on_selection_change.borrow_mut() = handlers.on_selection_change.clone();
            // Vertical `shift`+arrow motion needs the laid-out rows, which only
            // exist here. Cheap: `TextLayout` is an `Rc` over the shared layout.
            *run.layout.borrow_mut() = Some(layout.clone());
            *run.autoscroll.borrow_mut() = autoscroll.clone();

            // ── 2. Highlight behind the glyphs (painted first, so text sits on
            //       top). Dimmed while the window is inactive, like every other
            //       desktop text view.
            let window_active = window.is_window_active();
            if let Some(range) = run.selection.borrow().as_ref().map(|s| s.range()) {
                for quad in Self::selection_quads(&layout, &range, &style, window_active) {
                    window.paint_quad(quad);
                }
            }

            // ── 3. Cursor. The hitbox owns the I-beam either way; the extra link
            //       probe costs an `index_for_position`, so it only runs while the
            //       pointer is actually over this run. Without the hover gate that
            //       is one hit-test per selectable run per frame.
            let hovering_link = hitbox.is_hovered(window)
                && Self::link_at(&links, &layout, window.mouse_position()).is_some();
            window.set_cursor_style(
                if hovering_link {
                    style.link_cursor
                } else {
                    style.cursor
                },
                hitbox,
            );

            // ── 4. Autoscroll: while a drag is live and the pointer sits in a
            //       scrolling container's edge margin, scroll and keep extending
            //       even if the pointer never moves again.
            //
            //       The re-arm has to be `request_animation_frame`, not
            //       `Window::refresh` — refresh is a no-op while the window is
            //       drawing (`invalidator.not_drawing()`), which is exactly where
            //       we are. The loop ends on its own once the scroll offset hits
            //       its limit or the button comes up.
            if run.dragging.get() {
                if let Some(handle) = autoscroll.as_ref() {
                    let position = window.mouse_position();
                    if Self::autoscroll_step(handle, position) {
                        let before = run.selection.borrow().as_ref().map(|s| s.range());
                        let head = Self::offset_at(&layout, position, text.as_ref());
                        if let Some(sel) = run.selection.borrow_mut().as_mut() {
                            sel.extend_to(text.as_ref(), head, &classifier);
                        }
                        registry::notify_change(&run, before, window, cx);
                        window.request_animation_frame();
                    }
                }
            }

            // ── 5a. Press: start, extend, or clear a selection.
            window.on_mouse_event({
                let (run, layout, hitbox, links, scopes, handlers, classifier, text) = (
                    run.clone(),
                    layout.clone(),
                    hitbox.clone(),
                    links.clone(),
                    scopes.clone(),
                    handlers.clone(),
                    classifier.clone(),
                    text.clone(),
                );
                move |event: &MouseDownEvent, phase, window: &mut Window, cx: &mut App| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    if !hitbox.is_hovered(window) {
                        // Press landed elsewhere (blank space or another widget):
                        // drop our selection, so a click anywhere clears it.
                        if event.button == MouseButton::Left && run.selection.borrow().is_some() {
                            let before = run.selection.borrow().as_ref().map(|s| s.range());
                            run.clear();
                            registry::notify_change(&run, before, window, cx);
                            window.refresh();
                        }
                        return;
                    }

                    let offset = SelectableText::offset_at(&layout, event.position, text.as_ref());
                    let link = SelectableText::link_at(&links, &layout, event.position);

                    if event.button == MouseButton::Right {
                        if let Some(handler) = handlers.on_context_menu.clone() {
                            handler(
                                &ContextMenuRequest {
                                    position: event.position,
                                    offset,
                                    link,
                                    selection: run.selected_text(),
                                },
                                window,
                                cx,
                            );
                            cx.stop_propagation();
                            window.prevent_default();
                        }
                        return;
                    }
                    if event.button != MouseButton::Left {
                        return;
                    }

                    let before = run.selection.borrow().as_ref().map(|s| s.range());

                    // Claim our scopes, clearing any other selection in them.
                    registry::activate(cx, &scopes, &run);

                    if event.modifiers.shift && run.selection.borrow().is_some() {
                        // Shift+click extends from the existing anchor rather
                        // than starting over.
                        if let Some(sel) = run.selection.borrow_mut().as_mut() {
                            sel.extend_to(text.as_ref(), offset, &classifier);
                        }
                    } else {
                        let granularity = Granularity::from_click_count(event.click_count);
                        *run.selection.borrow_mut() = Some(Selection::at(
                            text.as_ref(),
                            offset,
                            granularity,
                            &classifier,
                        ));
                    }

                    run.dragging.set(true);
                    run.press_position.set(Some(event.position));
                    run.moved.set(false);

                    registry::notify_change(&run, before, window, cx);
                    window.refresh();
                }
            });

            // ── 5b. Move while dragging: extend, snapping to the granularity the
            //        press established. Tracks past the element bounds so the
            //        drag keeps working once the cursor leaves the text.
            window.on_mouse_event({
                let (run, layout, classifier, text) = (
                    run.clone(),
                    layout.clone(),
                    classifier.clone(),
                    text.clone(),
                );
                move |event: &MouseMoveEvent, phase, window: &mut Window, cx: &mut App| {
                    if phase != DispatchPhase::Bubble || !run.dragging.get() {
                        return;
                    }
                    if let Some(press) = run.press_position.get() {
                        if (event.position - press).magnitude() > DRAG_THRESHOLD {
                            run.moved.set(true);
                        }
                    }
                    let before = run.selection.borrow().as_ref().map(|s| s.range());
                    let head = SelectableText::offset_at(&layout, event.position, text.as_ref());
                    if let Some(sel) = run.selection.borrow_mut().as_mut() {
                        sel.extend_to(text.as_ref(), head, &classifier);
                    }
                    registry::notify_change(&run, before, window, cx);
                    window.refresh();
                }
            });

            // ── 5c. Release: end the drag, copy per policy, fire click/link.
            window.on_mouse_event({
                let (run, layout, links, handlers, policy) = (
                    run.clone(),
                    layout.clone(),
                    links.clone(),
                    handlers.clone(),
                    policy,
                );
                move |event: &MouseUpEvent, phase, window: &mut Window, cx: &mut App| {
                    if phase != DispatchPhase::Bubble || !run.dragging.get() {
                        return;
                    }
                    run.dragging.set(false);
                    let dragged = run.moved.get();
                    run.press_position.set(None);
                    run.moved.set(false);

                    let has_selection = run
                        .selection
                        .borrow()
                        .as_ref()
                        .is_some_and(|s| !s.is_empty());

                    if has_selection {
                        let to_clipboard = policy.copies_on_drag_end();
                        let to_primary = policy.writes_primary_on_drag_end();
                        if to_clipboard || to_primary {
                            registry::copy_run(
                                &run,
                                CopyTrigger::DragEnd,
                                to_clipboard,
                                to_primary,
                                window,
                                cx,
                            );
                        }
                    }

                    if !dragged && event.button == MouseButton::Left {
                        let link = SelectableText::link_at(&links, &layout, event.position);
                        let offset = SelectableText::offset_at(
                            &layout,
                            event.position,
                            run.text.borrow().as_ref(),
                        );
                        let info = ClickInfo {
                            offset,
                            click_count: event.click_count,
                            button: event.button,
                            modifiers: event.modifiers,
                            position: event.position,
                            link: link.clone(),
                        };
                        if event.click_count >= 2 {
                            if let Some(handler) = handlers.on_double_click.clone() {
                                handler(&info, window, cx);
                            }
                        }
                        if let Some(handler) = handlers.on_click.clone() {
                            handler(&info, window, cx);
                        }
                        // A link only opens when nothing was selected — a drag
                        // that happens to end on a link is a selection, not a
                        // navigation.
                        if let Some(url) = link.filter(|_| !has_selection) {
                            match handlers.on_link_click.clone() {
                                Some(handler) => handler(&url, window, cx),
                                None => cx.open_url(url.as_ref()),
                            }
                            cx.stop_propagation();
                        }
                    }

                    // The A16 fix: GPUI only cancels a pending click on pointer
                    // movement when the element registered a `drag_listener`.
                    // Warren-style clickable rows use bare `on_click`, so without
                    // this a drag-select inside a row would also activate the
                    // row. Our listener runs before the ancestor's in the bubble
                    // phase, so stopping here suppresses the click.
                    if dragged {
                        cx.stop_propagation();
                    }
                }
            });

            // ── 6. The glyphs themselves.
            self.inner
                .paint(None, inspector_id, bounds, &mut (), &mut (), window, cx);

            ((), run)
        });
    }
}
