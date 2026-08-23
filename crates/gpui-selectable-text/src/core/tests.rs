use std::ops::Range;

use super::boundary::*;
use super::char_kind::{CharClassifier, CharKind};
use super::granularity::Granularity;
use super::selection::Selection;

const PROSE: CharClassifier = CharClassifier::PROSE;
const IDENT: CharClassifier = CharClassifier::IDENTIFIER;

// ── classification ──────────────────────────────────────────────────────────

#[test]
fn classifies_like_zed() {
    assert_eq!(PROSE.kind('a'), CharKind::Word);
    assert_eq!(PROSE.kind('_'), CharKind::Word);
    assert_eq!(PROSE.kind('7'), CharKind::Word);
    assert_eq!(PROSE.kind('é'), CharKind::Word);
    assert_eq!(PROSE.kind(' '), CharKind::Whitespace);
    assert_eq!(PROSE.kind('\n'), CharKind::Whitespace);
    assert_eq!(PROSE.kind('.'), CharKind::Punctuation);
    // The identifier preset folds separators into words.
    assert_eq!(PROSE.kind('-'), CharKind::Punctuation);
    assert_eq!(IDENT.kind('-'), CharKind::Word);
    assert_eq!(IDENT.kind('/'), CharKind::Word);
}

// ── grapheme stepping ───────────────────────────────────────────────────────

/// A family emoji is one grapheme cluster made of 7 codepoints joined by ZWJ.
/// Stepping by `char` (the old `TextInput` behavior) would split it.
const FAMILY: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";

#[test]
fn steps_whole_grapheme_clusters() {
    let text = format!("a{FAMILY}b");
    assert_eq!(next_grapheme(&text, 0), 1);
    assert_eq!(next_grapheme(&text, 1), 1 + FAMILY.len());
    assert_eq!(previous_grapheme(&text, 1 + FAMILY.len()), 1);
    // Combining marks, too: "e" + U+0301 is one cluster.
    let combining = "e\u{301}x";
    assert_eq!(next_grapheme(combining, 0), 3);
}

#[test]
fn snap_lands_on_cluster_boundaries() {
    let text = format!("a{FAMILY}b");
    // Every offset inside the emoji snaps back to its start.
    for probe in 2..(1 + FAMILY.len()) {
        assert_eq!(snap(&text, probe), 1, "probe {probe}");
    }
    assert_eq!(snap(&text, 0), 0);
    assert_eq!(snap(&text, text.len()), text.len());
    // Past the end clamps rather than panicking.
    assert_eq!(snap(&text, 9_999), text.len());
}

#[test]
fn snap_range_normalizes_and_clamps() {
    let text = "hello";
    // A reversed range (head before anchor) comes back ordered. Built at runtime
    // so clippy does not flag the literal as an empty range.
    let reversed = Range { start: 4, end: 1 };
    assert_eq!(snap_range(text, reversed), 1..4);
    assert_eq!(snap_range(text, 0..900), 0..5);
}

// ── word motion ─────────────────────────────────────────────────────────────

#[test]
fn word_motion_skips_trailing_punctuation_like_vscode() {
    // `hello.|` jumps to `|hello.`, not `hello|.`
    let text = "hello.";
    assert_eq!(previous_word_boundary(text, 6, &PROSE), 0);
    assert_eq!(next_word_boundary("(hello", 0, &PROSE), 6);
}

#[test]
fn word_motion_walks_words() {
    let text = "one two three";
    assert_eq!(next_word_boundary(text, 0, &PROSE), 3);
    assert_eq!(next_word_boundary(text, 3, &PROSE), 7);
    assert_eq!(previous_word_boundary(text, 13, &PROSE), 8);
    assert_eq!(previous_word_boundary(text, 8, &PROSE), 4);
    assert_eq!(previous_word_boundary(text, 0, &PROSE), 0);
    assert_eq!(next_word_boundary(text, 13, &PROSE), 13);
}

// ── double-click: word_at ───────────────────────────────────────────────────

#[test]
fn double_click_selects_the_word_under_the_caret() {
    let text = "the quick brown fox";
    for probe in 4..=9 {
        assert_eq!(word_at(text, probe, &PROSE), 4..9, "probe {probe}");
    }
}

#[test]
fn double_click_at_a_word_edge_prefers_the_word_over_the_space() {
    let text = "hello world";
    // Caret right after `hello`: the char after is a space, so the char before
    // wins and we get the word — Chrome's behavior.
    assert_eq!(word_at(text, 5, &PROSE), 0..5);
    // Caret right before `world`: the char after is a word char and wins.
    assert_eq!(word_at(text, 6, &PROSE), 6..11);
}

#[test]
fn double_click_in_whitespace_selects_the_whitespace_run() {
    let text = "a   b";
    assert_eq!(word_at(text, 2, &PROSE), 1..4);
}

#[test]
fn double_click_selects_punctuation_runs_separately() {
    let text = "foo::bar";
    assert_eq!(word_at(text, 0, &PROSE), 0..3);
    assert_eq!(word_at(text, 4, &PROSE), 3..5);
    assert_eq!(word_at(text, 6, &PROSE), 5..8);
    // With the identifier classifier `:` joins, so the whole token is one word.
    assert_eq!(word_at(text, 6, &IDENT), 0..8);
}

#[test]
fn double_click_never_splits_a_grapheme_cluster() {
    let text = format!("hi {FAMILY} there");
    let range = word_at(&text, 4, &PROSE);
    // The emoji is not alphanumeric, so it forms its own punctuation run — the
    // point is that both edges are cluster boundaries and slicing is safe.
    assert!(text.get(range.clone()).is_some(), "range {range:?}");
}

#[test]
fn word_at_on_empty_text_is_empty() {
    assert_eq!(word_at("", 0, &PROSE), 0..0);
    assert_eq!(word_at("", 99, &PROSE), 0..0);
}

// ── triple-click: line_at ───────────────────────────────────────────────────

#[test]
fn triple_click_on_a_single_line_run_takes_the_whole_run() {
    let text = "a soft-wrapped paragraph with no newline at all";
    assert_eq!(line_at(text, 10), 0..text.len());
}

#[test]
fn triple_click_on_a_multi_line_run_takes_one_line() {
    let text = "first\nsecond\nthird";
    assert_eq!(line_at(text, 0), 0..5);
    assert_eq!(line_at(text, 7), 6..12);
    assert_eq!(line_at(text, 18), 13..18);
    // The newline itself belongs to neither line.
    assert_eq!(line_at(text, 5), 0..5);
}

#[test]
fn paragraph_at_is_blank_line_delimited() {
    let text = "one\ntwo\n\nthree";
    assert_eq!(paragraph_at(text, 0), 0..7);
    assert_eq!(paragraph_at(text, 10), 9..14);
}

// ── granularity escalation ──────────────────────────────────────────────────

#[test]
fn click_count_escalates_granularity() {
    assert_eq!(Granularity::from_click_count(1), Granularity::Character);
    assert_eq!(Granularity::from_click_count(2), Granularity::Word);
    assert_eq!(Granularity::from_click_count(3), Granularity::Line);
    assert_eq!(Granularity::from_click_count(4), Granularity::All);
    assert_eq!(Granularity::from_click_count(9), Granularity::All);
    // GPUI has been seen to report 0 on synthetic events; treat it as one click.
    assert_eq!(Granularity::from_click_count(0), Granularity::Character);
}

// ── the selection model ─────────────────────────────────────────────────────

#[test]
fn single_click_selects_nothing() {
    let text = "hello world";
    let sel = Selection::at(text, 4, Granularity::Character, &PROSE);
    assert!(sel.is_empty());
    assert_eq!(sel.range(), 4..4);
    assert_eq!(sel.slice(text), None);
}

#[test]
fn double_click_selects_the_word_immediately() {
    let text = "hello world";
    let sel = Selection::at(text, 2, Granularity::Word, &PROSE);
    assert_eq!(sel.range(), 0..5);
    assert_eq!(sel.slice(text), Some("hello"));
}

#[test]
fn drag_after_double_click_extends_by_whole_words() {
    let text = "one two three four";
    let mut sel = Selection::at(text, 5, Granularity::Word, &PROSE);
    assert_eq!(sel.slice(text), Some("two"));
    // Pointer lands mid-way through `three`: the whole word comes along.
    sel.extend_to(text, 10, &PROSE);
    assert_eq!(sel.slice(text), Some("two three"));
    // ...and mid-way through `four`.
    sel.extend_to(text, 15, &PROSE);
    assert_eq!(sel.slice(text), Some("two three four"));
}

#[test]
fn drag_backwards_after_double_click_keeps_the_anchor_word_whole() {
    let text = "one two three";
    let mut sel = Selection::at(text, 5, Granularity::Word, &PROSE);
    sel.extend_to(text, 1, &PROSE);
    assert_eq!(sel.slice(text), Some("one two"));
    assert!(sel.is_reversed());
}

#[test]
fn dragging_back_inside_the_anchor_word_does_not_split_it() {
    let text = "one two three";
    let mut sel = Selection::at(text, 5, Granularity::Word, &PROSE);
    // Pointer inside `two` itself — the unit stays whole.
    sel.extend_to(text, 5, &PROSE);
    assert_eq!(sel.slice(text), Some("two"));
    sel.extend_to(text, 6, &PROSE);
    assert_eq!(sel.slice(text), Some("two"));
}

#[test]
fn character_drag_tracks_exactly() {
    let text = "hello world";
    let mut sel = Selection::at(text, 2, Granularity::Character, &PROSE);
    sel.extend_to(text, 8, &PROSE);
    assert_eq!(sel.range(), 2..8);
    assert!(!sel.is_reversed());
    sel.extend_to(text, 0, &PROSE);
    assert_eq!(sel.range(), 0..2);
    assert!(sel.is_reversed());
}

#[test]
fn triple_click_drag_extends_line_by_line() {
    let text = "first\nsecond\nthird";
    let mut sel = Selection::at(text, 2, Granularity::Line, &PROSE);
    assert_eq!(sel.slice(text), Some("first"));
    sel.extend_to(text, 8, &PROSE);
    assert_eq!(sel.slice(text), Some("first\nsecond"));
    sel.extend_to(text, 15, &PROSE);
    assert_eq!(sel.slice(text), Some("first\nsecond\nthird"));
}

#[test]
fn select_all_covers_the_run() {
    let text = "hello world";
    let sel = Selection::all(text);
    assert_eq!(sel.slice(text), Some(text));
}

#[test]
fn set_granularity_re_expands_around_the_anchor() {
    let text = "one two three";
    let mut sel = Selection::at(text, 5, Granularity::Character, &PROSE);
    assert!(sel.is_empty());
    sel.set_granularity(text, Granularity::Word, &PROSE);
    assert_eq!(sel.slice(text), Some("two"));
    sel.set_granularity(text, Granularity::Line, &PROSE);
    assert_eq!(sel.slice(text), Some(text));
}

// ── the stale-offset defect this model exists to prevent ─────────────────────

#[test]
fn revalidate_salvages_a_selection_after_the_text_shrinks() {
    let long = "a fairly long piece of text";
    let mut sel = Selection::at(long, 20, Granularity::Word, &PROSE);
    assert!(!sel.is_empty());
    // Same ElementId, much shorter text: the retained offsets are out of range.
    let short = "tiny";
    assert!(!sel.revalidate(short));
    // Whatever the caller does next, slicing is safe rather than panicking.
    assert_eq!(sel.slice(short), None);
}

#[test]
fn revalidate_keeps_a_selection_that_still_fits() {
    let before = "hello world";
    let mut sel = Selection::at(before, 0, Granularity::Word, &PROSE);
    let after = "hello there";
    assert!(sel.revalidate(after));
    assert_eq!(sel.slice(after), Some("hello"));
}

#[test]
fn slicing_a_stale_mid_cluster_offset_cannot_panic() {
    // A selection anchored inside a multi-byte cluster in the old text, then
    // applied to new text where that offset is mid-cluster. The old code did
    // `text[range]` guarded only by `end <= len` and would panic here.
    let before = "xxxxxxxx";
    let mut sel = Selection::at(before, 3, Granularity::Character, &PROSE);
    sel.extend_to(before, 6, &PROSE);
    let after = format!("ab{FAMILY}cd");
    let _ = sel.revalidate(&after);
    // No panic, and whatever comes back is a valid str slice.
    if let Some(slice) = sel.slice(&after) {
        assert!(after.contains(slice));
    }
}

// ── keyboard extension: head/tail and set_head ──────────────────────────────
//
// These cover the model half of `shift`+arrow. The row-wise motions live in
// `crate::motion` because they need a laid-out `TextLayout`.

#[test]
fn head_and_tail_track_drag_direction() {
    let text = "one two three";
    let mut sel = Selection::at(text, 0, Granularity::Character, &PROSE);
    sel.extend_to(text, 7, &PROSE);
    assert_eq!(sel.tail(), 0);
    assert_eq!(sel.head(), 7);

    sel.extend_to(text, 0, &PROSE);
    sel.extend_to(text, 0, &PROSE);
    let mut back = Selection::at(text, 7, Granularity::Character, &PROSE);
    back.extend_to(text, 2, &PROSE);
    assert!(back.is_reversed());
    assert_eq!(back.tail(), 7);
    assert_eq!(back.head(), 2);
}

#[test]
fn head_and_tail_use_the_snapped_edges_under_coarse_granularity() {
    let text = "one two three";
    // Double-click `two`: the visible edges are the word's, not the raw head.
    let sel = Selection::at(text, 5, Granularity::Word, &PROSE);
    assert_eq!(sel.range(), 4..7);
    assert_eq!(sel.tail(), 4);
    assert_eq!(sel.head(), 7);
}

#[test]
fn mouse_selection_then_shift_arrow_keeps_growing() {
    // The reported bug: drag-select, then shift+arrow should continue from the
    // drag's head rather than doing nothing or starting over.
    let text = "one two three four";
    let mut sel = Selection::at(text, 0, Granularity::Character, &PROSE);
    sel.extend_to(text, 7, &PROSE);
    assert_eq!(sel.slice(text), Some("one two"));

    // shift+Right
    sel.set_head(text, next_grapheme(text, sel.head()));
    assert_eq!(sel.slice(text), Some("one two "));
    // shift+ctrl+Right
    sel.set_head(text, next_word_boundary(text, sel.head(), &PROSE));
    assert_eq!(sel.slice(text), Some("one two three"));
    // shift+Left shrinks from the same end
    sel.set_head(text, previous_grapheme(text, sel.head()));
    assert_eq!(sel.slice(text), Some("one two thre"));
}

#[test]
fn shift_arrow_after_a_double_click_moves_by_character_not_word() {
    // Browsers hand control to the caret on the first arrow key: the *click*
    // granularity governs the mouse gesture only.
    let text = "one two three";
    let mut sel = Selection::at(text, 5, Granularity::Word, &PROSE);
    assert_eq!(sel.slice(text), Some("two"));
    sel.set_head(text, next_grapheme(text, sel.head()));
    assert_eq!(sel.slice(text), Some("two "));
    assert_eq!(sel.granularity(), Granularity::Character);
}

#[test]
fn shift_arrow_can_eat_back_into_a_double_clicked_word() {
    // While the word is sticky a drag cannot split it (by design). An arrow key
    // collapses the anchor to a point, so it can.
    let text = "one two three";
    let mut sel = Selection::at(text, 5, Granularity::Word, &PROSE);
    sel.set_head(text, previous_grapheme(text, sel.head()));
    assert_eq!(sel.slice(text), Some("tw"));
}

#[test]
fn shift_arrow_can_reverse_past_the_anchor() {
    let text = "one two three";
    let mut sel = Selection::at(text, 4, Granularity::Character, &PROSE);
    sel.set_head(text, 7);
    assert_eq!(sel.slice(text), Some("two"));
    // Walk the head back past the tail; the selection flips direction.
    // "two" (4..7) → "tw" → "t" → "" (collapsed on the tail) → " " → "e ".
    for _ in 0..5 {
        sel.set_head(text, previous_grapheme(text, sel.head()));
    }
    assert!(sel.is_reversed());
    assert_eq!(sel.slice(text), Some("e "));
}

#[test]
fn shift_arrow_at_the_ends_is_a_no_op_rather_than_a_panic() {
    let text = "abc";
    let mut sel = Selection::at(text, 0, Granularity::Character, &PROSE);
    sel.set_head(text, previous_grapheme(text, sel.head()));
    assert_eq!(sel.head(), 0);
    sel.set_head(text, text.len());
    sel.set_head(text, next_grapheme(text, sel.head()));
    assert_eq!(sel.head(), 3);
}

#[test]
fn shift_arrow_steps_whole_grapheme_clusters() {
    let text = format!("a{FAMILY}b");
    let mut sel = Selection::at(&text, 0, Granularity::Character, &PROSE);
    sel.set_head(&text, next_grapheme(&text, sel.head()));
    sel.set_head(&text, next_grapheme(&text, sel.head()));
    // One "character" past `a` is the whole family emoji, not a fragment of it.
    assert_eq!(sel.slice(&text), Some(&*format!("a{FAMILY}")));
}

#[test]
fn shift_home_and_end_hit_the_logical_line() {
    let text = "first\nsecond\nthird";
    let mut sel = Selection::at(text, 9, Granularity::Character, &PROSE);
    sel.set_head(text, line_start(text, sel.head()));
    assert_eq!(sel.slice(text), Some("sec"));
    sel.set_head(text, line_end(text, sel.head()));
    assert_eq!(sel.slice(text), Some("ond"));
}
