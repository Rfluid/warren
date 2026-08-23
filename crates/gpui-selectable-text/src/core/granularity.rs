//! Selection granularity — the unit a drag snaps to.
//!
//! This is the piece that makes double-click feel right. Browsers do not merely
//! select a word on double-click; they *remember* that the selection is
//! word-granular, so continuing to drag extends it word by word rather than
//! character by character. Same for triple-click and lines. Without the sticky
//! part, double-click-then-drag immediately degrades to a character selection
//! and the gesture feels broken.

use std::ops::Range;

use super::boundary;
use super::char_kind::CharClassifier;

/// The unit a selection snaps to while it is being extended.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Hash)]
pub enum Granularity {
    /// Grapheme clusters — a plain click-drag.
    #[default]
    Character,
    /// Words (see [`boundary::word_at`]) — double-click.
    Word,
    /// Logical lines (see [`boundary::line_at`]) — triple-click.
    Line,
    /// The whole run — quadruple-click, or `Select All`.
    All,
}

impl Granularity {
    /// Map a [`gpui::MouseDownEvent::click_count`] to a granularity, the way
    /// browsers escalate: 1 char, 2 word, 3 line/block, 4+ everything.
    pub fn from_click_count(clicks: usize) -> Self {
        match clicks {
            0 | 1 => Granularity::Character,
            2 => Granularity::Word,
            3 => Granularity::Line,
            _ => Granularity::All,
        }
    }

    /// The span this granularity covers at `offset`.
    pub fn expand(self, text: &str, offset: usize, classifier: &CharClassifier) -> Range<usize> {
        match self {
            Granularity::Character => {
                let o = boundary::snap(text, offset);
                o..o
            }
            Granularity::Word => boundary::word_at(text, offset, classifier),
            Granularity::Line => boundary::line_at(text, offset),
            Granularity::All => 0..text.len(),
        }
    }
}
