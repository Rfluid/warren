//! The keyboard bridge: `Ctrl/Cmd+C`, `Ctrl/Cmd+A` and `Escape` for text that
//! has no focus handle.
//!
//! ## Why this is not just a keybinding
//!
//! [`SelectableText`](crate::SelectableText) is deliberately unfocusable — that
//! is the whole point of it, and giving it a focus handle would make every label
//! in the app a focus target with a caret. But GPUI dispatches key events along
//! the *focus path*, so an unfocused element can never receive `Ctrl+C`.
//!
//! The obvious workaround — register a context-free `KeyBinding` for a custom
//! `Copy` action — is worse than it looks. `Keymap::binding_enabled` scores a
//! binding with **no** context predicate as `Some(contexts.len())`, the maximum
//! possible depth, so a context-free `ctrl-c` ties with (or beats) a text
//! field's `ctrl-c` bound to the `TextInput` context. Ties break on registration
//! order. A crate that shadows the host's text-field copy depending on the order
//! two `bind_keys` calls happened is not a crate anyone should install.
//!
//! So instead this listens through [`App::observe_keystrokes`], which fires
//! *after* the whole action and event pipeline has resolved, and only acts when
//! `KeystrokeEvent::action` is `None` — i.e. when nothing else claimed the key.
//! A focused text field keeps its own `Ctrl+C`; when nothing is focused, the
//! read-only selection gets it. Nothing is shadowed either way.

use gpui::{App, Modifiers, Subscription};

use crate::motion::SelectionMotion;
use crate::registry;

/// Which keyboard shortcuts the bridge handles.
#[derive(Copy, Clone, Debug)]
pub struct KeyboardBridge {
    /// `Ctrl+C` / `Cmd+C` copies the active selection.
    pub copy: bool,
    /// `Ctrl+A` / `Cmd+A` selects the whole run that was last interacted with.
    pub select_all: bool,
    /// `Escape` clears the active selection.
    pub clear_on_escape: bool,
    /// `shift`+arrows / `Home` / `End` extend the active selection, so a mouse
    /// selection can be continued from the keyboard.
    ///
    /// The modifier layout mirrors what editable fields use on each platform:
    /// word-wise motion on `ctrl` (Linux/Windows) or `alt` (macOS), line-wise on
    /// `Home`/`End` or `cmd`+`←`/`→`, run-wise on `ctrl`+`Home`/`End` or
    /// `cmd`+`↑`/`↓`.
    pub extend_with_arrows: bool,
}

impl Default for KeyboardBridge {
    fn default() -> Self {
        KeyboardBridge {
            copy: true,
            select_all: true,
            clear_on_escape: true,
            extend_with_arrows: true,
        }
    }
}

impl KeyboardBridge {
    /// Only the copy shortcut — the conservative choice for a host that already
    /// binds `Ctrl+A` and `Escape` to something app-wide.
    pub fn copy_only() -> Self {
        KeyboardBridge {
            copy: true,
            select_all: false,
            clear_on_escape: false,
            extend_with_arrows: false,
        }
    }
}

/// Install the keyboard bridge with the default shortcuts.
///
/// Call once at startup and keep (or detach) the subscription:
///
/// ```ignore
/// gpui_selectable_text::register_keyboard_bridge(cx).detach();
/// ```
pub fn register_keyboard_bridge(cx: &mut App) -> Subscription {
    register_keyboard_bridge_with(cx, KeyboardBridge::default())
}

/// Install the keyboard bridge with a custom shortcut set.
pub fn register_keyboard_bridge_with(cx: &mut App, bridge: KeyboardBridge) -> Subscription {
    cx.observe_keystrokes(move |event, window, cx| {
        // Something else already handled this keystroke — a focused text field,
        // a menu, a host action. Never second-guess it.
        if event.action.is_some() {
            return;
        }
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        // `platform` is cmd on macOS, super on Linux, win on Windows; accept
        // either it or control so one binding covers every desktop.
        let accel = modifiers.control || modifiers.platform;

        match keystroke.key.as_str() {
            "c" if bridge.copy && accel && !modifiers.shift && !modifiers.alt => {
                registry::copy_active_selection(window, cx);
            }
            "a" if bridge.select_all && accel && !modifiers.shift && !modifiers.alt => {
                registry::select_all_active(window, cx);
            }
            "escape" if bridge.clear_on_escape && !modifiers.modified() => {
                registry::clear_active_selection(window, cx);
            }
            key if bridge.extend_with_arrows && modifiers.shift => {
                if let Some(motion) = motion_for(key, modifiers) {
                    registry::extend_active_selection(motion, window, cx);
                }
            }
            _ => {}
        }
    })
}

/// Map a `shift`-modified keystroke to a selection motion.
///
/// Returns `None` for anything that is not a selection key, so unrelated
/// `shift`+X keystrokes fall through untouched.
fn motion_for(key: &str, modifiers: Modifiers) -> Option<SelectionMotion> {
    // Word-wise motion lives on ctrl on Linux/Windows and on alt on macOS;
    // accepting either means one table covers every desktop, matching what
    // editable fields bind.
    let word = modifiers.control || modifiers.alt;
    // `platform` is cmd on macOS, where line/document motion lives on the arrows
    // rather than Home/End.
    let line = modifiers.platform;

    Some(match key {
        "left" if word => SelectionMotion::PreviousWord,
        "right" if word => SelectionMotion::NextWord,
        "left" if line => SelectionMotion::LineStart,
        "right" if line => SelectionMotion::LineEnd,
        "left" => SelectionMotion::PreviousGrapheme,
        "right" => SelectionMotion::NextGrapheme,

        "up" if line => SelectionMotion::RunStart,
        "down" if line => SelectionMotion::RunEnd,
        "up" => SelectionMotion::PreviousRow,
        "down" => SelectionMotion::NextRow,

        "home" if modifiers.control => SelectionMotion::RunStart,
        "end" if modifiers.control => SelectionMotion::RunEnd,
        "home" => SelectionMotion::LineStart,
        "end" => SelectionMotion::LineEnd,

        _ => return None,
    })
}
