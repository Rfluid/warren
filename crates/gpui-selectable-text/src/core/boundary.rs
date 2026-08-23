//! Byte-offset boundary math over a `&str`: grapheme steps, word motion, line
//! and paragraph spans.
//!
//! Everything here takes a UTF-8 byte offset and returns a UTF-8 byte offset on
//! a **grapheme-cluster boundary**, clamped into `0..=text.len()`. Callers may
//! pass a garbage offset (a stale one from a previous frame, or one that landed
//! mid-cluster); every entry point runs it through [`snap`] first, so nothing
//! downstream can slice a `str` at an invalid index.
//!
//! Word motion is a port of Zed's `editor::movement::previous_word_start` /
//! `next_word_end`, kept char-wise (the transition test only makes sense between
//! adjacent chars) but with the *step* taken in grapheme clusters so a
//! multi-codepoint emoji is never split.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

use super::char_kind::{CharClassifier, CharKind};

/// Clamp `offset` into the string and snap it **down** to the nearest grapheme
/// cluster boundary. The identity for any offset already on a boundary.
///
/// This is the guard that makes stale offsets safe: element state is keyed by
/// `ElementId` and survives a re-render with different text, so a retained
/// range can point anywhere. Snapping (rather than resetting) keeps the
/// selection roughly where the user put it when the text only changed a little.
pub fn snap(text: &str, offset: usize) -> usize {
    if offset >= text.len() {
        return text.len();
    }
    // Walk cluster starts and take the last one at or before `offset`. Cheap in
    // practice: these are single-block runs, not documents.
    let mut last = 0;
    for (start, _) in text.grapheme_indices(true) {
        if start > offset {
            break;
        }
        last = start;
    }
    last
}

/// Snap both ends of a range and normalize it so `start <= end`.
pub fn snap_range(text: &str, range: Range<usize>) -> Range<usize> {
    let a = snap(text, range.start);
    let b = snap(text, range.end);
    a.min(b)..a.max(b)
}

/// The offset one grapheme cluster before `offset` (saturating at 0).
pub fn previous_grapheme(text: &str, offset: usize) -> usize {
    let offset = snap(text, offset);
    text[..offset]
        .grapheme_indices(true)
        .next_back()
        .map(|(ix, _)| ix)
        .unwrap_or(0)
}

/// The offset one grapheme cluster after `offset` (saturating at `text.len()`).
pub fn next_grapheme(text: &str, offset: usize) -> usize {
    let offset = snap(text, offset);
    text[offset..]
        .graphemes(true)
        .next()
        .map(|g| offset + g.len())
        .unwrap_or(text.len())
}

/// Start of the word-wise motion target to the left of `offset`.
///
/// The first-iteration punctuation skip mirrors VSCode/Zed so `hello.|` jumps to
/// `|hello.` rather than `hello|.`.
pub fn previous_word_boundary(text: &str, offset: usize, classifier: &CharClassifier) -> usize {
    let mut offset = snap(text, offset);
    let mut right: Option<char> = None;
    let mut is_first = true;
    while offset > 0 {
        let prev = previous_grapheme(text, offset);
        // The transition test compares adjacent *chars*; for a multi-char
        // cluster the leading char is the one that carries its class.
        let left = match text[prev..offset].chars().next() {
            Some(c) => c,
            None => break,
        };
        if let Some(right) = right {
            let boundary = if is_first
                && classifier.kind(right) == CharKind::Punctuation
                && classifier.kind(left) != CharKind::Punctuation
            {
                false
            } else {
                classifier.kind(left) != classifier.kind(right)
                    && classifier.kind(right) != CharKind::Whitespace
            };
            is_first = false;
            if boundary {
                break;
            }
        }
        offset = prev;
        right = Some(left);
    }
    offset
}

/// End of the word-wise motion target to the right of `offset`.
pub fn next_word_boundary(text: &str, offset: usize, classifier: &CharClassifier) -> usize {
    let mut offset = snap(text, offset);
    let mut left: Option<char> = None;
    let mut is_first = true;
    while offset < text.len() {
        let next = next_grapheme(text, offset);
        let right = match text[offset..next].chars().next() {
            Some(c) => c,
            None => break,
        };
        if let Some(left) = left {
            let boundary = if is_first
                && classifier.kind(left) == CharKind::Punctuation
                && classifier.kind(right) != CharKind::Punctuation
            {
                false
            } else {
                classifier.kind(left) != classifier.kind(right)
                    && classifier.kind(left) != CharKind::Whitespace
            };
            is_first = false;
            if boundary {
                break;
            }
        }
        offset = next;
        left = Some(right);
    }
    offset
}

/// The word (or punctuation run, or whitespace run) containing `offset` — what a
/// **double-click** selects.
///
/// Rule, matching Chrome and the common native behavior: the class of the char
/// *after* the caret wins unless it is whitespace, in which case the char
/// *before* it wins. So clicking anywhere inside `hello` — including the gap
/// right after the final `o` — yields `hello`, while clicking in the run of
/// spaces between two words yields that run of spaces.
pub fn word_at(text: &str, offset: usize, classifier: &CharClassifier) -> Range<usize> {
    if text.is_empty() {
        return 0..0;
    }
    let offset = snap(text, offset);
    let after = text[offset..].chars().next();
    let before = text[..offset].chars().next_back();

    let kind = match (after, before) {
        (Some(a), _) if classifier.kind(a) != CharKind::Whitespace => classifier.kind(a),
        (_, Some(b)) if classifier.kind(b) != CharKind::Whitespace => classifier.kind(b),
        (Some(a), _) => classifier.kind(a),
        (None, Some(b)) => classifier.kind(b),
        (None, None) => return 0..0,
    };

    // If the class came from the char *before* the caret, the run to expand
    // starts one cluster back.
    let seed = match after {
        Some(a) if classifier.kind(a) == kind => offset,
        _ => previous_grapheme(text, offset),
    };

    let mut start = seed;
    while start > 0 {
        let prev = previous_grapheme(text, start);
        let Some(c) = text[prev..start].chars().next() else {
            break;
        };
        if classifier.kind(c) != kind {
            break;
        }
        start = prev;
    }

    let mut end = seed;
    while end < text.len() {
        let next = next_grapheme(text, end);
        let Some(c) = text[end..next].chars().next() else {
            break;
        };
        if classifier.kind(c) != kind {
            break;
        }
        end = next;
    }

    start..end
}

/// Start of the logical line (`\n`-delimited) containing `offset`.
pub fn line_start(text: &str, offset: usize) -> usize {
    let offset = snap(text, offset);
    text[..offset].rfind('\n').map(|i| i + 1).unwrap_or(0)
}

/// End of the logical line containing `offset` (the offset *of* the newline, or
/// `text.len()` on the last line).
pub fn line_end(text: &str, offset: usize) -> usize {
    let offset = snap(text, offset);
    text[offset..]
        .find('\n')
        .map(|i| offset + i)
        .unwrap_or(text.len())
}

/// The logical line containing `offset` — what a **triple-click** selects.
///
/// For a run with no newline this is the whole run, which is exactly the browser
/// behavior for a soft-wrapped `<p>`: triple-click selects the block, not one
/// visual row. For a run that *does* carry newlines (a code block, a `git
/// status` dump) it selects one line, again matching the browser's `<pre>`.
pub fn line_at(text: &str, offset: usize) -> Range<usize> {
    line_start(text, offset)..line_end(text, offset)
}

/// The blank-line-delimited paragraph containing `offset`. Not wired to a click
/// count by default; exposed for hosts that render several paragraphs into one
/// run and want a coarser step than [`line_at`].
pub fn paragraph_at(text: &str, offset: usize) -> Range<usize> {
    let offset = snap(text, offset);
    let start = text[..offset].rfind("\n\n").map(|i| i + 2).unwrap_or(0);
    let end = text[offset..]
        .find("\n\n")
        .map(|i| offset + i)
        .unwrap_or(text.len());
    start..end.max(start)
}
