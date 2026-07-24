//! A vertical scrollbar thumb for `overflow_y_scroll()` containers, styled
//! after Zed's own `ui::Scrollbar` but trimmed to what Warren needs: a single
//! draggable/clickable thumb built from plain `div()`s (no custom `Element`,
//! no autohide animation). Drag state lives on [`Warren`] — not `AppState`,
//! which stays GPUI-free — and is wired up at the window root exactly like the
//! sidebar-resize drag in `app.rs`.

use super::*;

/// Thumb width and minimum thumb length, matching Zed's "Regular" scrollbar.
const TRACK_WIDTH: Pixels = px(8.);
const THUMB_MIN: Pixels = px(24.);

/// An in-progress thumb drag. Stored as `Option<ScrollDrag>` on [`Warren`];
/// the root view's mouse-move/mouse-up handlers close over it the same way
/// `sidebar_resizing` drives the sidebar-width drag.
#[derive(Clone)]
pub(super) struct ScrollDrag {
    handle: ScrollHandle,
    /// Distance from the thumb's top edge to the point the user grabbed, so
    /// dragging doesn't snap the thumb to be centered under the cursor.
    grab_offset: Pixels,
}

impl ScrollDrag {
    /// Recompute and apply the scroll offset for the mouse's current y.
    pub(super) fn drag_to(&self, mouse_y: Pixels) {
        let Some(geometry) = ThumbGeometry::compute(&self.handle) else {
            return;
        };
        let click_y = mouse_y - self.handle.bounds().origin.y;
        let mut offset = self.handle.offset();
        offset.y = -geometry.offset_for_thumb_top(click_y - self.grab_offset);
        self.handle.set_offset(offset);
    }
}

/// Thumb geometry derived from a [`ScrollHandle`]'s current viewport/offset.
struct ThumbGeometry {
    top: Pixels,
    height: Pixels,
    /// Track length the thumb can travel along (viewport height minus thumb height).
    available: Pixels,
    max_offset: Pixels,
}

impl ThumbGeometry {
    /// `None` when the content doesn't overflow — no scrollbar to show.
    fn compute(handle: &ScrollHandle) -> Option<Self> {
        let viewport = handle.bounds().size.height;
        let max_offset = handle.max_offset().height;
        if viewport <= px(0.) || max_offset <= px(0.) {
            return None;
        }
        let content = viewport + max_offset;
        let height = THUMB_MIN.max(viewport * (viewport / content));
        if height >= viewport {
            return None;
        }
        let available = viewport - height;
        let scrolled = (-handle.offset().y).clamp(px(0.), max_offset);
        let top = (scrolled / max_offset) * available;
        Some(Self {
            top,
            height,
            available,
            max_offset,
        })
    }

    /// Given a candidate thumb-top position, return the scroll offset (as a
    /// positive distance) that puts the thumb there.
    fn offset_for_thumb_top(&self, top: Pixels) -> Pixels {
        let top = top.clamp(px(0.), self.available);
        let percentage = if self.available > px(0.) {
            top / self.available
        } else {
            0.
        };
        self.max_offset * percentage
    }
}

/// Wrap a vertical scroll container with a thumb bound to `handle`. Call this
/// from inside a `.relative()` wrapper that's the same size as the scroll
/// container, alongside it (not nested inside it), so the thumb's absolute
/// positioning lines up with the viewport.
pub(super) fn v_scrollbar(handle: ScrollHandle, cx: &mut Context<Warren>) -> AnyElement {
    let Some(geometry) = ThumbGeometry::compute(&handle) else {
        return div().into_any_element();
    };

    let click_handle = handle.clone();
    div()
        .absolute()
        .top_0()
        .right_0()
        .bottom_0()
        .w(TRACK_WIDTH)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                let Some(geometry) = ThumbGeometry::compute(&click_handle) else {
                    return;
                };
                let click_y = ev.position.y - click_handle.bounds().origin.y;
                if click_y >= geometry.top && click_y <= geometry.top + geometry.height {
                    this.scroll_drag = Some(ScrollDrag {
                        handle: click_handle.clone(),
                        grab_offset: click_y - geometry.top,
                    });
                } else {
                    // Track click (missed the thumb): jump so the thumb
                    // centers on the click point, no drag.
                    ScrollDrag {
                        handle: click_handle.clone(),
                        grab_offset: geometry.height / 2.,
                    }
                    .drag_to(ev.position.y);
                }
                cx.notify();
            }),
        )
        .child(
            div()
                .absolute()
                .top(geometry.top)
                .right_0()
                .w(TRACK_WIDTH)
                .h(geometry.height)
                .rounded_full()
                .bg(rgb(theme::BORDER))
                .hover(|s| s.bg(rgb(theme::MUTED))),
        )
        .into_any_element()
}
