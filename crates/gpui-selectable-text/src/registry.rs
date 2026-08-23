//! Scopes and the app-global "who currently owns a selection" map.
//!
//! Two jobs:
//!
//! 1. **Mutual exclusion.** Starting a selection clears every other live
//!    selection that shares a [`SelectionScope`] with it, so the user never sees
//!    two highlighted runs at once (unless a caller deliberately opted into a
//!    disjoint scope).
//! 2. **A handle for the keyboard bridge.** The element has no focus handle, so
//!    `Ctrl+C` cannot reach it through GPUI's focus-path dispatch. Instead the
//!    registry remembers the most recently activated run, and
//!    [`crate::keyboard`] acts on it from a window-level keystroke observer.
//!
//! Entries are [`Weak`], so a dropped element's slot goes inert on its own — no
//! teardown pass, no leak.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use gpui::{
    App, ClipboardItem, Global, Pixels, Point, ScrollHandle, SharedString, TextLayout, Window,
};

use crate::core::{CharClassifier, Selection};
use crate::events::{CopyRequest, CopyTrigger, OnCopy, OnSelectionChange, SelectionChange};
use crate::motion::{self, SelectionMotion};

/// A namespace a selection belongs to.
///
/// [`Global`](SelectionScope::Global) is one shared namespace across the whole
/// app: every global selection mutually excludes every other, which is what
/// users expect from a document. `Named` scopes are the escape hatch — a run
/// that subscribes only to a private scope keeps its highlight while selections
/// elsewhere come and go (a pinned diff pane next to a log, say).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum SelectionScope {
    /// The default app-wide scope.
    Global,
    /// A named scope; only selections sharing this name exclude each other.
    Named(SharedString),
}

/// Per-run mutable state, shared between the paint-phase mouse listeners, the
/// next frame's highlight paint, and the keyboard bridge.
pub(crate) struct RunState {
    /// The run's current source text, refreshed every paint. The keyboard bridge
    /// needs it to slice a copy without touching the element.
    pub(crate) text: RefCell<SharedString>,
    /// Optional replacement text used when the *entire* run is selected — lets a
    /// markdown renderer hand back the original source (bullets, fences and all)
    /// instead of the flattened glyph text. Partial selections still slice
    /// `text`, because there is no offset map between the two.
    pub(crate) copy_source: RefCell<Option<SharedString>>,
    /// The live selection, or `None` when nothing is selected here.
    pub(crate) selection: RefCell<Option<Selection>>,
    /// Word rules for this run.
    pub(crate) classifier: RefCell<CharClassifier>,
    /// True between mouse-down and mouse-up inside this run.
    pub(crate) dragging: Cell<bool>,
    /// Where the current press started, so mouse-up can tell a drag from a
    /// click and suppress an enclosing row's `on_click`.
    pub(crate) press_position: Cell<Option<Point<Pixels>>>,
    /// Whether the pointer moved far enough since the press to count as a drag.
    pub(crate) moved: Cell<bool>,
    /// The run's `on_copy` hook, refreshed every paint. Kept here rather than
    /// only on the element so a `Ctrl+C` routed through the keyboard bridge
    /// honors the same veto/transform as a copy-on-release would.
    pub(crate) on_copy: RefCell<Option<OnCopy>>,
    /// Ditto for `on_selection_change`: keyboard extension must report the same
    /// as a drag.
    pub(crate) on_selection_change: RefCell<Option<OnSelectionChange>>,
    /// The last painted text layout, so vertical (`shift`+arrow) motion can ask
    /// which offset sits one visual row away. `None` before the first paint.
    pub(crate) layout: RefCell<Option<TextLayout>>,
    /// The scrolling container this run lives in, if the host supplied one — used
    /// to keep a keyboard-extended head on screen.
    pub(crate) autoscroll: RefCell<Option<ScrollHandle>>,
}

impl Default for RunState {
    fn default() -> Self {
        RunState {
            text: RefCell::new(SharedString::default()),
            copy_source: RefCell::new(None),
            selection: RefCell::new(None),
            classifier: RefCell::new(CharClassifier::default()),
            dragging: Cell::new(false),
            press_position: Cell::new(None),
            moved: Cell::new(false),
            on_copy: RefCell::new(None),
            on_selection_change: RefCell::new(None),
            layout: RefCell::new(None),
            autoscroll: RefCell::new(None),
        }
    }
}

impl RunState {
    /// The text a copy of the current selection should yield, honoring
    /// `copy_source` for a whole-run selection.
    pub(crate) fn selected_text(&self) -> Option<String> {
        let selection = self.selection.borrow();
        let selection = selection.as_ref()?;
        let text = self.text.borrow();
        let range = selection.range();
        if range.start == 0 && range.end == text.len() && range.end > 0 {
            if let Some(source) = self.copy_source.borrow().as_ref() {
                return Some(source.to_string());
            }
        }
        selection.slice(text.as_ref()).map(str::to_owned)
    }

    pub(crate) fn clear(&self) {
        *self.selection.borrow_mut() = None;
        self.dragging.set(false);
        self.press_position.set(None);
        self.moved.set(false);
    }
}

/// The app-global scope → owner map, plus the most recent owner for the
/// keyboard bridge.
#[derive(Default)]
pub(crate) struct Registry {
    active: HashMap<SelectionScope, Weak<RunState>>,
    most_recent: Option<Weak<RunState>>,
}

impl Global for Registry {}

/// Claim `scopes` for `run`, clearing any other live selection that shares one.
///
/// The pointer-equality guard keeps a run from clearing *itself* when it
/// re-anchors on a second click.
pub(crate) fn activate(cx: &mut App, scopes: &[SelectionScope], run: &Rc<RunState>) {
    let registry = cx.default_global::<Registry>();
    for scope in scopes {
        if let Some(previous) = registry.active.get(scope).and_then(Weak::upgrade) {
            if !Rc::ptr_eq(&previous, run) {
                previous.clear();
            }
        }
        registry.active.insert(scope.clone(), Rc::downgrade(run));
    }
    registry.most_recent = Some(Rc::downgrade(run));
}

/// The run that most recently owned a selection, if it is still alive and still
/// has one.
fn most_recent_with_selection(cx: &App) -> Option<Rc<RunState>> {
    let run = cx
        .try_global::<Registry>()?
        .most_recent
        .as_ref()
        .and_then(Weak::upgrade)?;
    let has_selection = {
        let selection = run.selection.borrow();
        selection.as_ref().is_some_and(|s| !s.is_empty())
    };
    has_selection.then_some(run)
}

/// The run that most recently owned a selection, whether or not it still has a
/// non-empty one (so `Select All` can act on a run that was merely clicked).
fn most_recent(cx: &App) -> Option<Rc<RunState>> {
    cx.try_global::<Registry>()?
        .most_recent
        .as_ref()
        .and_then(Weak::upgrade)
}

/// Whether any selectable run currently holds a non-empty selection.
///
/// Hosts use this to enable a `Copy` menu item, or to decide whether their own
/// `Escape` handler should consume the key.
pub fn has_active_selection(cx: &App) -> bool {
    most_recent_with_selection(cx).is_some()
}

/// The currently selected text, if any.
pub fn active_selection_text(cx: &App) -> Option<String> {
    most_recent_with_selection(cx)?.selected_text()
}

/// Copy the active selection to the system clipboard (and, on Linux, the
/// X11/Wayland primary selection). Returns whether anything was copied.
///
/// Goes through the owning run's `on_copy` hook, so a host that rewrites or
/// vetoes copies gets the same treatment here as on copy-on-release.
pub fn copy_active_selection(window: &mut Window, cx: &mut App) -> bool {
    let Some(run) = most_recent_with_selection(cx) else {
        return false;
    };
    copy_run(&run, CopyTrigger::Command, true, true, window, cx)
}

/// Run one run's copy pipeline: resolve the text, let `on_copy` rewrite or veto
/// it, then write the requested buffers. Returns whether anything was written.
pub(crate) fn copy_run(
    run: &RunState,
    trigger: CopyTrigger,
    to_clipboard: bool,
    to_primary: bool,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let Some(text) = run.selected_text() else {
        return false;
    };
    if text.is_empty() {
        return false;
    }
    let range = run
        .selection
        .borrow()
        .as_ref()
        .map(|s| s.range())
        .unwrap_or(0..0);
    let mut request = CopyRequest {
        text,
        range,
        trigger,
    };
    let hook = run.on_copy.borrow().clone();
    if let Some(hook) = hook {
        if !hook(&mut request, window, cx) {
            return false;
        }
    }
    if request.text.is_empty() {
        return false;
    }
    if to_clipboard {
        write_clipboard(cx, request.text);
    } else if to_primary {
        write_primary_only(cx, request.text);
    } else {
        return false;
    }
    true
}

/// Clear the active selection. Returns whether there was one to clear.
pub fn clear_active_selection(window: &mut Window, cx: &mut App) -> bool {
    let Some(run) = most_recent_with_selection(cx) else {
        return false;
    };
    run.clear();
    window.refresh();
    true
}

/// Extend the active selection's moving edge by one keyboard motion — what
/// `shift`+arrow does. Returns whether anything moved.
///
/// Acts on the run last interacted with, which is why "select with the mouse,
/// then keep going with `shift`+arrow" works: the mouse-down that started the
/// drag already claimed that run. A plain click leaves an *empty* selection
/// behind, which is a caret, so `shift`+arrow starts a fresh selection from it.
pub fn extend_active_selection(motion: SelectionMotion, window: &mut Window, cx: &mut App) -> bool {
    let Some(run) = most_recent(cx) else {
        return false;
    };
    let text = run.text.borrow().clone();
    if text.is_empty() {
        return false;
    }
    let classifier = run.classifier.borrow().clone();
    let layout = run.layout.borrow().clone();

    let before = run.selection.borrow().as_ref().map(|s| s.range());
    {
        let mut slot = run.selection.borrow_mut();
        let Some(selection) = slot.as_mut() else {
            // Nothing has ever been clicked in this run, so there is no caret to
            // extend from. Leave the key for whoever else wants it.
            return false;
        };
        let Some(target) = motion.target(text.as_ref(), selection, layout.as_ref(), &classifier)
        else {
            return false;
        };
        if target == selection.head() {
            return false;
        }
        selection.set_head(text.as_ref(), target);
    }

    let after = run.selection.borrow().as_ref().map(|s| s.range());
    if after == before {
        return false;
    }

    // Keep the moving edge on screen, so a long block can actually be extended.
    if let (Some(layout), Some(handle)) = (
        run.layout.borrow().as_ref(),
        run.autoscroll.borrow().as_ref(),
    ) {
        let head = run.selection.borrow().as_ref().map(|s| s.head());
        if let Some(head) = head {
            motion::reveal(layout, handle, head);
        }
    }

    notify_change(&run, before, window, cx);
    window.refresh();
    true
}

/// Fire the run's `on_selection_change` hook if the range actually moved.
pub(crate) fn notify_change(
    run: &RunState,
    before: Option<std::ops::Range<usize>>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(handler) = run.on_selection_change.borrow().clone() else {
        return;
    };
    let after = run.selection.borrow().as_ref().map(|s| s.range());
    if before == after {
        return;
    }
    let range = after.unwrap_or(0..0);
    let text = {
        let selection = run.selection.borrow();
        let source = run.text.borrow();
        selection
            .as_ref()
            .and_then(|s| s.slice(source.as_ref()).map(str::to_owned))
            .unwrap_or_default()
    };
    handler(&SelectionChange { range, text }, window, cx);
}

/// Select the whole of the most recently touched run. Returns whether a run was
/// available to act on.
///
/// Deliberately scoped to one run: there is no cross-run selection model yet, so
/// "all" means "all of the block you were last in".
pub fn select_all_active(window: &mut Window, cx: &mut App) -> bool {
    let Some(run) = most_recent(cx) else {
        return false;
    };
    let text = run.text.borrow().clone();
    if text.is_empty() {
        return false;
    }
    *run.selection.borrow_mut() = Some(Selection::all(text.as_ref()));
    window.refresh();
    true
}

/// Write to the system clipboard, plus the primary selection on Linux so
/// middle-click paste works the way it does everywhere else on X11/Wayland.
pub(crate) fn write_clipboard(cx: &App, text: String) {
    #[cfg(target_os = "linux")]
    cx.write_to_primary(ClipboardItem::new_string(text.clone()));
    cx.write_to_clipboard(ClipboardItem::new_string(text));
}

/// Write only the X11/Wayland *primary* selection — the "selecting text makes it
/// available for middle-click paste" convention. A different buffer from the
/// clipboard, so this never clobbers a `Ctrl+C`. A no-op elsewhere.
pub(crate) fn write_primary_only(cx: &App, text: String) {
    #[cfg(target_os = "linux")]
    cx.write_to_primary(ClipboardItem::new_string(text));
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (cx, text);
    }
}
