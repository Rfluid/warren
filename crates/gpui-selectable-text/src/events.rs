//! Callbacks a host can hang off a selectable run.
//!
//! The point of this module is that nothing user-visible is hard-coded in the
//! element. Opening a link, writing the clipboard and reacting to a right-click
//! are all overridable, so a host can route them into its own status bar,
//! command palette or context menu instead of inheriting our defaults.

use std::ops::Range;
use std::rc::Rc;

use gpui::{App, Modifiers, MouseButton, Pixels, Point, SharedString, Window};

/// A click that landed on the run.
#[derive(Clone, Debug)]
pub struct ClickInfo {
    /// Byte offset in the run's text nearest the pointer.
    pub offset: usize,
    /// 1 for a single click, 2 for a double, and so on — straight from
    /// `MouseDownEvent::click_count`.
    pub click_count: usize,
    /// Which button.
    pub button: MouseButton,
    /// Modifiers held at press time.
    pub modifiers: Modifiers,
    /// Window-space pointer position.
    pub position: Point<Pixels>,
    /// The link under the pointer, if the click landed on one.
    pub link: Option<SharedString>,
}

/// A right-click (or the platform's context-menu gesture) on the run.
///
/// The host is expected to open its own menu — GPUI 0.2.2 ships no menu
/// primitive, and a crate-owned overlay would fight the host's z-order and
/// theming. Everything a sensible menu needs is here.
#[derive(Clone, Debug)]
pub struct ContextMenuRequest {
    /// Window-space position to anchor the menu at.
    pub position: Point<Pixels>,
    /// Byte offset under the pointer.
    pub offset: usize,
    /// The link under the pointer, if any — for a `Copy link` / `Open link` item.
    pub link: Option<SharedString>,
    /// The current selection in this run, if any — for a `Copy` item.
    pub selection: Option<String>,
}

/// A pending clipboard write, handed to [`SelectableTextHandlers::on_copy`] so a
/// host can rewrite or veto it.
#[derive(Clone, Debug)]
pub struct CopyRequest {
    /// The text about to be written. Mutate to transform it.
    pub text: String,
    /// The selected byte range in the run's text.
    pub range: Range<usize>,
    /// What triggered the copy.
    pub trigger: CopyTrigger,
}

/// Why a copy is happening.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum CopyTrigger {
    /// A drag finished and [`CopyPolicy`](crate::CopyPolicy) says to copy.
    DragEnd,
    /// `Ctrl/Cmd+C`, or an explicit host call.
    Command,
}

/// When a finished selection is written to the clipboard automatically.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default)]
pub enum CopyPolicy {
    /// Both: copy when a drag ends *and* on `Ctrl/Cmd+C`.
    ///
    /// Copy-on-release exists because a focus-free element cannot receive
    /// `Ctrl+C` through GPUI's focus-path dispatch, and for a long time it was
    /// the only way to get read-only text onto the clipboard. Now that
    /// [`crate::keyboard`] provides the keyboard path, this is a convenience
    /// rather than a necessity — but it is still the default, because it is what
    /// existing callers were built against.
    #[default]
    DragEndAndCommand,
    /// Only on `Ctrl/Cmd+C`. The browser-like behavior: selecting text never
    /// touches the clipboard on its own.
    CommandOnly,
    /// Only when a drag ends.
    DragEndOnly,
    /// Never automatically; the host copies explicitly via
    /// [`copy_active_selection`](crate::copy_active_selection).
    Never,
}

impl CopyPolicy {
    pub(crate) fn copies_on_drag_end(self) -> bool {
        matches!(self, Self::DragEndAndCommand | Self::DragEndOnly)
    }

    /// Whether the Linux primary selection should be written when a drag ends.
    ///
    /// Always true: writing the *primary* selection on select is the X11/Wayland
    /// convention (that is what middle-click paste reads), and it is a different
    /// buffer from the clipboard, so it never clobbers a `Ctrl+C`.
    pub(crate) fn writes_primary_on_drag_end(self) -> bool {
        !matches!(self, Self::Never)
    }
}

type Listener<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

/// A copy hook: rewrite `CopyRequest::text` in place, return `false` to veto.
pub(crate) type OnCopy = Rc<dyn Fn(&mut CopyRequest, &mut Window, &mut App) -> bool>;

/// A selection-change hook. Held on the run state as well as the element so a
/// keyboard-driven change reports the same as a mouse-driven one.
pub(crate) type OnSelectionChange = Listener<SelectionChange>;

/// The handler bundle a [`SelectableText`](crate::SelectableText) carries.
/// Cloned into the paint-phase mouse listeners, hence the `Rc`s.
#[derive(Clone, Default)]
pub(crate) struct SelectableTextHandlers {
    pub(crate) on_selection_change: Option<OnSelectionChange>,
    pub(crate) on_click: Option<Listener<ClickInfo>>,
    pub(crate) on_double_click: Option<Listener<ClickInfo>>,
    pub(crate) on_link_click: Option<Listener<SharedString>>,
    pub(crate) on_context_menu: Option<Listener<ContextMenuRequest>>,
    pub(crate) on_copy: Option<OnCopy>,
}

/// The selection changed. `text` is the selected slice, empty when the selection
/// was just cleared.
#[derive(Clone, Debug)]
pub struct SelectionChange {
    /// The new selected range in the run's text.
    pub range: Range<usize>,
    /// The selected text.
    pub text: String,
}
