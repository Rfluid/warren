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
        SelectHome,
        SelectEnd,
        DocumentStart,
        DocumentEnd,
        SelectToDocumentStart,
        SelectToDocumentEnd,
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
        // Shift extends the selection to the line edge; ctrl jumps to the
        // document edge (and ctrl-shift selects to it).
        KeyBinding::new("shift-home", SelectHome, ctx),
        KeyBinding::new("shift-end", SelectEnd, ctx),
        KeyBinding::new("ctrl-home", DocumentStart, ctx),
        KeyBinding::new("ctrl-end", DocumentEnd, ctx),
        KeyBinding::new("ctrl-shift-home", SelectToDocumentStart, ctx),
        KeyBinding::new("ctrl-shift-end", SelectToDocumentEnd, ctx),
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
        KeyBinding::new("cmd-shift-left", SelectHome, ctx),
        KeyBinding::new("cmd-shift-right", SelectEnd, ctx),
        KeyBinding::new("cmd-up", DocumentStart, ctx),
        KeyBinding::new("cmd-down", DocumentEnd, ctx),
        KeyBinding::new("cmd-shift-up", SelectToDocumentStart, ctx),
        KeyBinding::new("cmd-shift-down", SelectToDocumentEnd, ctx),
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

mod edit;
mod element;
mod handler;

use element::*;
