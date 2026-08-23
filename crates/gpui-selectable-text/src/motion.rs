//! Keyboard selection motions — where `shift`+arrow moves the head.
//!
//! Most motions are pure [`core::boundary`](crate::core::boundary) math, but the
//! vertical ones are not: "one visual row up" only means anything against a laid
//! out [`TextLayout`], because a soft-wrapped paragraph has rows the string
//! itself knows nothing about. That split is why this module sits outside `core`.

use gpui::{point, Pixels, ScrollHandle, TextLayout};

use crate::core::{boundary, CharClassifier, Selection};

/// A keyboard motion applied to a selection's moving edge.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum SelectionMotion {
    /// `shift`+`←` — one grapheme cluster left.
    PreviousGrapheme,
    /// `shift`+`→` — one grapheme cluster right.
    NextGrapheme,
    /// `ctrl`/`alt`+`shift`+`←` — previous word boundary.
    PreviousWord,
    /// `ctrl`/`alt`+`shift`+`→` — next word boundary.
    NextWord,
    /// `shift`+`↑` — one visual row up. Needs a layout.
    PreviousRow,
    /// `shift`+`↓` — one visual row down. Needs a layout.
    NextRow,
    /// `shift`+`Home` (`cmd`+`shift`+`←`) — start of the logical line.
    LineStart,
    /// `shift`+`End` (`cmd`+`shift`+`→`) — end of the logical line.
    LineEnd,
    /// `ctrl`+`shift`+`Home` (`cmd`+`shift`+`↑`) — start of the run.
    RunStart,
    /// `ctrl`+`shift`+`End` (`cmd`+`shift`+`↓`) — end of the run.
    RunEnd,
}

impl SelectionMotion {
    /// Whether this motion needs a laid-out `TextLayout` to resolve.
    pub fn needs_layout(self) -> bool {
        matches!(self, Self::PreviousRow | Self::NextRow)
    }

    /// The new head offset, or `None` when the motion cannot be resolved (a row
    /// motion with no layout, or a layout that has not been painted yet).
    pub(crate) fn target(
        self,
        text: &str,
        selection: &Selection,
        layout: Option<&TextLayout>,
        classifier: &CharClassifier,
    ) -> Option<usize> {
        let head = selection.head();
        Some(match self {
            Self::PreviousGrapheme => boundary::previous_grapheme(text, head),
            Self::NextGrapheme => boundary::next_grapheme(text, head),
            Self::PreviousWord => boundary::previous_word_boundary(text, head, classifier),
            Self::NextWord => boundary::next_word_boundary(text, head, classifier),
            Self::LineStart => boundary::line_start(text, head),
            Self::LineEnd => boundary::line_end(text, head),
            Self::RunStart => 0,
            Self::RunEnd => text.len(),
            Self::PreviousRow => row_offset(text, layout?, head, -1)?,
            Self::NextRow => row_offset(text, layout?, head, 1)?,
        })
    }
}

/// The offset one visual row away from `head`, keeping roughly the same x.
///
/// Probes the *middle* of the target row rather than its top edge: GPUI's
/// `index_for_position` walks line bottoms, so a probe sitting exactly on a
/// boundary is ambiguous about which row it belongs to.
///
/// Clamps rather than failing at the ends — pressing `shift`+`↑` on the first row
/// should select to the start of the run, which is what every text view does.
fn row_offset(text: &str, layout: &TextLayout, head: usize, rows: i32) -> Option<usize> {
    let origin = layout.position_for_index(head)?;
    let line_height = layout.line_height();
    if line_height <= Pixels::ZERO {
        return None;
    }
    let bounds = layout.bounds();
    let target_y = origin.y + line_height * rows as f32 + line_height / 2.;
    if target_y < bounds.top() {
        return Some(0);
    }
    if target_y > bounds.bottom() {
        return Some(text.len());
    }
    let probe = point(origin.x, target_y);
    let raw = layout.index_for_position(probe).unwrap_or_else(|e| e);
    Some(boundary::snap(text, raw))
}

/// Scroll `handle` just far enough to bring the row containing `offset` into
/// view, with one line of breathing room. Returns whether the offset moved.
///
/// Keyboard extension needs this the way mouse extension needs autoscroll:
/// without it, `shift`+`↓` walks the head off the bottom of the pane and the
/// user is growing a selection they cannot see.
pub(crate) fn reveal(layout: &TextLayout, handle: &ScrollHandle, offset: usize) -> bool {
    let Some(position) = layout.position_for_index(offset) else {
        return false;
    };
    let line_height = layout.line_height();
    if line_height <= Pixels::ZERO {
        return false;
    }
    let viewport = handle.bounds();
    if viewport.size.height <= Pixels::ZERO {
        return false;
    }

    let top = position.y - line_height;
    let bottom = position.y + line_height * 2.;
    let delta = if top < viewport.top() {
        viewport.top() - top
    } else if bottom > viewport.bottom() {
        viewport.bottom() - bottom
    } else {
        return false;
    };

    let current = handle.offset();
    // Offsets run from 0 (top) to -max_offset.height (bottom).
    let next_y = (current.y + delta).clamp(-handle.max_offset().height, Pixels::ZERO);
    if next_y == current.y {
        return false;
    }
    handle.set_offset(point(current.x, next_y));
    true
}
