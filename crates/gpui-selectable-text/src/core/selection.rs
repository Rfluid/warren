//! The selection model: a *granular anchor* plus a moving head.
//!
//! The naive model — one normalized `Range<usize>` — cannot express the two
//! things every real text view needs:
//!
//! 1. **Direction.** `shift+click` and `shift+arrow` must know which end is
//!    pinned. A `min..max` range has forgotten.
//! 2. **A granular anchor.** After a double-click the anchored *word* must stay
//!    fully selected even when the pointer drags back into the middle of it, and
//!    the far edge must snap outward to whole words. That needs the anchor's
//!    span, not just a point.
//!
//! So the state is `anchor: Range` (the anchored unit) + `head: usize` (already
//! snapped to the granularity) + the granularity itself.

use std::ops::Range;

use super::boundary;
use super::char_kind::CharClassifier;
use super::granularity::Granularity;

/// A single contiguous selection over one run of text, in UTF-8 byte offsets.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Selection {
    /// The anchored unit: a point for [`Granularity::Character`], the whole word
    /// or line for the coarser modes. Extending never eats into this.
    anchor: Range<usize>,
    /// The moving edge, already snapped outward to `granularity`.
    head: usize,
    /// The unit this selection snaps to while extending.
    granularity: Granularity,
}

impl Selection {
    /// Start a selection at `offset` with the given granularity — what a
    /// mouse-down does. `Character` yields an empty selection (a click that
    /// selects nothing); the coarser modes immediately select the whole unit.
    pub fn at(
        text: &str,
        offset: usize,
        granularity: Granularity,
        classifier: &CharClassifier,
    ) -> Self {
        let anchor = granularity.expand(text, offset, classifier);
        let head = anchor.end;
        Selection {
            anchor,
            head,
            granularity,
        }
    }

    /// The whole run, as [`Granularity::All`].
    pub fn all(text: &str) -> Self {
        Selection {
            anchor: 0..0,
            head: text.len(),
            granularity: Granularity::All,
        }
    }

    /// The ordered byte range this selection covers.
    ///
    /// When the head is *inside* the anchored unit (drag back into the word you
    /// double-clicked) the anchor span itself is the answer — the unit stays
    /// whole, which is what browsers do.
    pub fn range(&self) -> Range<usize> {
        if self.head >= self.anchor.end {
            self.anchor.start..self.head
        } else if self.head <= self.anchor.start {
            self.head..self.anchor.end
        } else {
            self.anchor.clone()
        }
    }

    /// Nothing is selected (a plain click).
    pub fn is_empty(&self) -> bool {
        let r = self.range();
        r.start >= r.end
    }

    /// True when the head sits before the anchor — the user dragged leftward /
    /// upward. Callers need this to grow or shrink from the correct end.
    pub fn is_reversed(&self) -> bool {
        self.head < self.anchor.start
    }

    /// The granularity this selection snaps to.
    pub fn granularity(&self) -> Granularity {
        self.granularity
    }

    /// The moving edge — where a `shift`+arrow starts from.
    ///
    /// Not the same as the raw `head` field: under a coarse granularity the
    /// visible edge is the snapped one, and when the head sits inside the anchor
    /// unit the range collapses onto that unit.
    pub fn head(&self) -> usize {
        let range = self.range();
        if self.is_reversed() {
            range.start
        } else {
            range.end
        }
    }

    /// The pinned edge — the one a `shift`+arrow leaves alone.
    pub fn tail(&self) -> usize {
        let range = self.range();
        if self.is_reversed() {
            range.end
        } else {
            range.start
        }
    }

    /// Put the moving edge at `offset` exactly, pinning the current [`tail`] and
    /// dropping to character granularity.
    ///
    /// [`tail`]: Self::tail
    ///
    /// This is keyboard extension, and it is deliberately *not* [`extend_to`]:
    /// after a double-click, `shift`+`→` should grow the selection by one
    /// character, not by a whole word. Browsers behave the same way — the click
    /// granularity governs the mouse gesture that created it, and the first
    /// arrow key hands control to the caret.
    ///
    /// Collapsing the anchor to a point is what makes the *word* you
    /// double-clicked stop being sticky, so a `shift`+`←` can eat back into it.
    ///
    /// [`extend_to`]: Self::extend_to
    pub fn set_head(&mut self, text: &str, offset: usize) {
        let tail = self.tail();
        self.anchor = tail..tail;
        self.granularity = Granularity::Character;
        self.head = boundary::snap(text, offset);
    }

    /// Move the head to `offset`, snapping outward to the current granularity.
    /// This is both "drag" and "shift+click" — they are the same operation.
    pub fn extend_to(&mut self, text: &str, offset: usize, classifier: &CharClassifier) {
        let span = self.granularity.expand(text, offset, classifier);
        // Snap *outward*: dragging right takes the far edge of the unit under
        // the pointer, dragging left takes its near edge.
        self.head = if span.start >= self.anchor.end {
            span.end
        } else if span.end <= self.anchor.start {
            span.start
        } else {
            // Pointer is inside the anchored unit — collapse back onto it.
            if offset >= self.anchor.end {
                self.anchor.end
            } else {
                self.anchor.start
            }
        };
    }

    /// Escalate (or reset) the granularity in place, re-expanding both ends.
    /// Used when a second/third click lands without moving the pointer.
    pub fn set_granularity(
        &mut self,
        text: &str,
        granularity: Granularity,
        classifier: &CharClassifier,
    ) {
        let pivot = self.anchor.start;
        *self = Selection::at(text, pivot, granularity, classifier);
    }

    /// Re-validate against `text` after the content may have changed under us.
    ///
    /// Element state is keyed by `ElementId` and outlives a re-render with
    /// different text, so a retained selection can reference bytes that no
    /// longer exist — or, worse, land mid-grapheme, which would panic the moment
    /// anything sliced the string. Returns `false` when the selection could not
    /// be salvaged and should be dropped.
    #[must_use]
    pub fn revalidate(&mut self, text: &str) -> bool {
        self.anchor = boundary::snap_range(text, self.anchor.clone());
        self.head = boundary::snap(text, self.head);
        !(self.anchor.start == self.anchor.end && self.head == self.anchor.start)
    }

    /// The selected slice of `text`. `None` when the selection is empty.
    ///
    /// Safe by construction: every offset stored in a `Selection` has been
    /// through [`boundary::snap`].
    pub fn slice<'a>(&self, text: &'a str) -> Option<&'a str> {
        let range = boundary::snap_range(text, self.range());
        if range.start >= range.end {
            return None;
        }
        text.get(range)
    }
}
