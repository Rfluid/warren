//! Read-only **selectable** text for [GPUI](https://crates.io/crates/gpui).
//!
//! A plain `div().child("…")` renders its string through GPUI's internal
//! `StyledText` but hides the `TextLayout`, so there is no hit-testing and the
//! user cannot select or copy the text. The obvious workaround — wrapping the
//! string in an editable text field — turns a label into a focusable, IME-driven
//! input with a caret, and forces every call site to restructure.
//!
//! [`SelectableText`] is the third option: a leaf element that drops into an
//! existing `div` exactly where a string went, and adds selection on top of the
//! laid-out glyphs.
//!
//! ```ignore
//! use gpui_selectable_text::SelectableText;
//!
//! div().child(SelectableText::new("reason", request.reason.clone()))
//! ```
//!
//! # What you get
//!
//! | Gesture / key | Behavior |
//! |---|---|
//! | drag | select by grapheme cluster |
//! | double-click | select the word — and a drag after it extends **word by word** |
//! | triple-click | select the logical line (the whole run when it has no newline) |
//! | quadruple-click | select the run |
//! | `shift`+click | extend from the existing anchor, in the current granularity |
//! | drag past a scroll edge | autoscroll, with [`SelectableText::autoscroll`] |
//! | `shift`+`←`/`→` | extend by one grapheme cluster |
//! | `ctrl`/`alt`+`shift`+`←`/`→` | extend by one word |
//! | `shift`+`↑`/`↓` | extend by one visual row |
//! | `shift`+`Home`/`End` (`cmd`+`shift`+`←`/`→`) | extend to the line edge |
//! | `ctrl`+`shift`+`Home`/`End` (`cmd`+`shift`+`↑`/`↓`) | extend to the run edge |
//! | `Ctrl`/`Cmd`+`C` | copy — see [`keyboard`] |
//! | `Ctrl`/`Cmd`+`A` | select the whole run |
//! | `Escape` | clear |
//! | click elsewhere | clear |
//! | right-click | your [`SelectableText::on_context_menu`] handler |
//!
//! Only one run holds a selection at a time, per [`SelectionScope`].
//!
//! # Setup
//!
//! Two optional one-time calls at startup:
//!
//! ```ignore
//! // Match the selection highlight to your palette.
//! gpui_selectable_text::set_selection_theme(
//!     cx,
//!     gpui_selectable_text::SelectionStyle::from_background(my_accent_with_alpha),
//! );
//! // Enable Ctrl+C / Ctrl+A / Escape / shift+arrow for unfocused selections.
//! gpui_selectable_text::register_keyboard_bridge(cx).detach();
//! ```
//!
//! # Architecture
//!
//! * [`core`] — GPUI-free `&str` math: grapheme and word boundaries,
//!   [`Granularity`], and the [`Selection`] anchor/head model. Fully unit-tested
//!   without a window, and shareable with a host's editable text field so word
//!   motion has one implementation.
//! * [`style`] — [`SelectionStyle`] and the app-global [`SelectionTheme`].
//! * [`events`] — the callback surface: selection changes, clicks, links,
//!   context menus, and a vetoable [`CopyRequest`].
//! * [`motion`] — [`SelectionMotion`], the `shift`+arrow targets. Separate from
//!   `core` because row-wise motion needs a laid-out `TextLayout`.
//! * [`keyboard`] — the focus-free keyboard bridge, and why it is a keystroke
//!   observer rather than a keybinding.
//! * [`element`] — the GPUI [`Element`](gpui::Element) that wires it together.
//!
//! # Known limits
//!
//! * **Selection is per-run.** A drag from one run into another selects only
//!   within the first; there is no cross-run selection document yet. For stacked
//!   markdown blocks that means one gesture per block.
//! * **No selected-glyph recoloring.** GPUI 0.2.2 forbids element-state access
//!   during `request_layout`, so an element cannot know its own selection while
//!   building text runs. The highlight is always quads behind the glyphs. (Which
//!   is also why extending a selection never re-shapes the text.)
//! * **No caret.** Selection is extendable from the keyboard but there is no
//!   insertion point to move on its own, so *unmodified* arrow keys are left
//!   alone for the host to use.
//! * **No accessibility tree.** GPUI 0.2.2 exposes none to populate.
//! * **No `text/html` clipboard flavor.** `ClipboardItem` is string-or-image;
//!   there is no MIME negotiation to hang rich text off.
//! * **Word segmentation is Latin-biased.** Grapheme clusters are proper UAX #29;
//!   word runs are the alphanumeric/punctuation/whitespace classification Zed
//!   uses, which does not segment CJK or Thai. Use
//!   [`CharClassifier::IDENTIFIER`] for ids and paths.

pub mod core;
pub mod element;
pub mod events;
pub mod keyboard;
pub mod motion;
pub mod registry;
pub mod style;

pub use core::{boundary, char_kind, CharClassifier, CharKind, Granularity, Selection};
pub use element::SelectableText;
pub use events::{
    ClickInfo, ContextMenuRequest, CopyPolicy, CopyRequest, CopyTrigger, SelectionChange,
};
pub use keyboard::{register_keyboard_bridge, register_keyboard_bridge_with, KeyboardBridge};
pub use motion::SelectionMotion;
pub use registry::{
    active_selection_text, clear_active_selection, copy_active_selection, extend_active_selection,
    has_active_selection, select_all_active, SelectionScope,
};
pub use style::{selection_theme, set_selection_theme, SelectionStyle, SelectionTheme};
