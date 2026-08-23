//! Warren's adapter over the [`gpui_selectable_text`] crate.
//!
//! The element itself is the published, host-agnostic `gpui-selectable-text`
//! crate, pinned at the workspace root. It depends only on `gpui`. This module
//! is the thin Warren-flavored layer on top:
//! it installs the theme and keyboard bridge, picks Warren's copy policy and
//! word rules, wires right-click into the status bar, and exposes the [`sel`]
//! family so every call site stays a one-word change from a bare `.child("…")`.
//!
//! ## Why the element is not a `TextInput`
//! A plain `div().child("…")` renders through GPUI's internal `StyledText` but
//! hides the `TextLayout`, so there is no hit-testing and the text cannot be
//! selected. Wrapping it in [`TextInput`](super::text_input) would turn a label
//! into a focusable, IME-driven input with a caret and force the call site to
//! restructure. See `docs/engineering/ui-selectable-text.md`.
//!
//! **This is the only sanctioned way to render copyable read-only text.** Do not
//! construct `gpui::StyledText` / `InteractiveText` elsewhere and do not
//! repurpose `TextInput` for display (grep-enforced by
//! `scripts/check-selectable-text.sh`).

use std::cell::RefCell;
use std::ops::Range;
use std::time::{Duration, Instant};

use gpui::{App, ElementId, Global, HighlightStyle, ScrollHandle, SharedString};
use gpui_selectable_text::{CharClassifier, CopyPolicy, SelectableText, SelectionStyle};

/// Selection-highlight tint (matches the editable `TextInput` selection).
const SELECTION_BG: u32 = 0x7aa2f733;

/// How long a right-click notice stays on the status bar.
const NOTICE_TTL: Duration = Duration::from_secs(4);

/// Warren's copy policy: **`Ctrl/Cmd+C` only.**
///
/// The old behavior wrote the clipboard the instant a drag ended, because with
/// no focus handle there was no way to receive `Ctrl+C` at all. The keyboard
/// bridge removed that constraint, so selecting text no longer silently
/// overwrites whatever the user had on the clipboard — the browser behavior.
///
/// On Linux the *primary* selection is still written on drag end under this
/// policy, so middle-click paste keeps working; it is a separate buffer and
/// cannot clobber a `Ctrl+C`.
const COPY_POLICY: CopyPolicy = CopyPolicy::CommandOnly;

/// A transient status-bar message set by the selection layer (currently: "copied
/// link"). Kept as a global rather than on `Warren` because the `sel*` helpers
/// are free functions with no entity in hand.
#[derive(Default)]
struct Notice {
    message: Option<(String, Instant)>,
}

impl Global for Notice {}

/// The live notice, if one was set recently enough to still be worth showing.
pub(super) fn notice(cx: &App) -> Option<String> {
    cx.try_global::<Notice>()?
        .message
        .as_ref()
        .filter(|(_, at)| at.elapsed() < NOTICE_TTL)
        .map(|(message, _)| message.clone())
}

fn set_notice(cx: &mut App, message: impl Into<String>) {
    cx.default_global::<Notice>().message = Some((message.into(), Instant::now()));
    // The status bar only re-reads the notice when something re-renders, so
    // schedule the frame that lets the engine status come back.
    cx.spawn(async move |cx| {
        cx.background_executor().timer(NOTICE_TTL).await;
        cx.update(|cx| cx.refresh_windows()).ok();
    })
    .detach();
}

/// Install the app-wide selection theme and the focus-free keyboard bridge
/// (`Ctrl/Cmd+C` copies, `Ctrl/Cmd+A` selects the block, `Escape` clears).
/// Call once at startup, alongside `text_input::register_keybindings`.
pub fn install(cx: &mut App) {
    gpui_selectable_text::set_selection_theme(
        cx,
        SelectionStyle::from_background(gpui::rgba(SELECTION_BG)),
    );
    // A keystroke observer, not a keybinding: it only fires when nothing else
    // claimed the key, so a focused `TextInput` keeps its own Ctrl+C. See the
    // `gpui_selectable_text::keyboard` module docs.
    gpui_selectable_text::register_keyboard_bridge(cx).detach();
}

thread_local! {
    /// The scroll container that runs built right now should autoscroll.
    ///
    /// A thread-local rather than a parameter because it would otherwise have to
    /// be threaded through every one of the markdown renderer's block/inline
    /// functions to reach five `sel*` calls. Scoped and popped by
    /// [`AutoscrollScope`], and only ever read during synchronous element
    /// construction on the main thread, so it cannot leak across frames.
    static AUTOSCROLL: RefCell<Option<ScrollHandle>> = const { RefCell::new(None) };
}

/// While this guard is alive, every `sel*` built on this thread autoscrolls the
/// given container as a drag reaches its edge. Open one around any block of long
/// content — a rendered markdown body inside a scrolling pane — so a selection
/// can be extended past the fold.
pub(super) struct AutoscrollScope {
    previous: Option<ScrollHandle>,
}

impl AutoscrollScope {
    pub(super) fn new(handle: ScrollHandle) -> Self {
        let previous = AUTOSCROLL.with(|slot| slot.borrow_mut().replace(handle));
        AutoscrollScope { previous }
    }
}

impl Drop for AutoscrollScope {
    fn drop(&mut self) {
        AUTOSCROLL.with(|slot| *slot.borrow_mut() = self.previous.take());
    }
}

/// Shared configuration for every Warren selectable run.
fn base(id: impl Into<ElementId>, text: impl Into<SharedString>) -> SelectableText {
    let mut text_element = SelectableText::new(id, text)
        .copy_policy(COPY_POLICY)
        // Right-click on a link copies its URL — but says so. The previous
        // behavior wrote the clipboard silently, which was undiscoverable.
        .on_context_menu(|request, _window, cx| {
            if let Some(url) = request.link.clone() {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(url.to_string()));
                set_notice(cx, format!("Copied link: {url}"));
            }
        });
    if let Some(handle) = AUTOSCROLL.with(|slot| slot.borrow().clone()) {
        text_element = text_element.autoscroll(handle);
    }
    text_element
}

/// A selectable run inheriting the parent's text style. The canonical entry
/// point — reach for this wherever a copyable string would otherwise be a bare
/// `.child("…")`.
pub fn sel(id: impl Into<ElementId>, text: impl Into<SharedString>) -> SelectableText {
    base(id, text)
}

/// Like [`sel`], but with identifier-aware word rules: `-`, `.`, `/`, `:` and
/// `@` count as word characters, so a double-click on an id, path, URL or
/// command selects the whole token instead of one fragment.
pub fn sel_ident(id: impl Into<ElementId>, text: impl Into<SharedString>) -> SelectableText {
    base(id, text).classifier(CharClassifier::IDENTIFIER)
}

/// A selectable run carrying inline style highlights. The markdown renderer
/// (`super::markdown`) is the canonical caller: it paints a whole block as one
/// text layout so drag-select and copy span the styled runs, the way Zed layers
/// selection over `RichText`.
pub fn sel_styled(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
) -> SelectableText {
    base(id, text).highlights(highlights)
}

/// Like [`sel_styled`], with clickable link ranges.
pub fn sel_linked(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
    links: Vec<(Range<usize>, SharedString)>,
) -> SelectableText {
    base(id, text).highlights(highlights).links(links)
}
