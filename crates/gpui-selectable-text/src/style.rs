//! Theming. Everything a host might want to recolor lives in [`SelectionStyle`].
//!
//! One knob is deliberately absent: a **foreground override for selected
//! glyphs**. Recoloring text means handing different `TextRun`s to the layout,
//! and GPUI 0.2.2 refuses element-state access during `request_layout`
//! (`Window::with_element_state` asserts paint-or-prepaint), so an element
//! cannot know its own selection at the moment it needs to build those runs.
//! The selection is therefore always painted as translucent quads *behind* the
//! glyphs — which has the side benefit that extending a selection never
//! re-shapes the text.
//!
//! Resolution order for each element: an explicit
//! [`SelectableText::style`](crate::SelectableText::style) wins, else the
//! app-global [`SelectionTheme`] set by [`set_selection_theme`], else
//! [`SelectionStyle::default`].

use gpui::{px, App, CursorStyle, Global, Hsla, Pixels, Rgba};

/// Colors and cursors for a selectable run.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionStyle {
    /// Highlight behind the selected glyphs while the window is focused.
    pub background: Hsla,
    /// Highlight while the window is **not** focused. Browsers and both native
    /// desktops dim the selection here so the focused window is unambiguous.
    pub background_inactive: Hsla,
    /// Corner rounding on the highlight quads. Zero is the browser look.
    pub corner_radius: Pixels,
    /// Cursor over selectable text.
    pub cursor: CursorStyle,
    /// Cursor over a link range.
    pub link_cursor: CursorStyle,
}

impl Default for SelectionStyle {
    fn default() -> Self {
        SelectionStyle {
            // A translucent blue that reads on both light and dark surfaces; the
            // alpha is what makes it theme-agnostic.
            background: Rgba {
                r: 0.478,
                g: 0.635,
                b: 0.968,
                a: 0.20,
            }
            .into(),
            background_inactive: Rgba {
                r: 0.478,
                g: 0.635,
                b: 0.968,
                a: 0.09,
            }
            .into(),
            corner_radius: px(0.),
            cursor: CursorStyle::IBeam,
            link_cursor: CursorStyle::PointingHand,
        }
    }
}

impl SelectionStyle {
    /// A style built from one highlight color, with the inactive tint derived by
    /// halving its alpha. The common case for a host that has exactly one
    /// selection token in its palette.
    pub fn from_background(background: impl Into<Hsla>) -> Self {
        let background = background.into();
        let mut inactive = background;
        inactive.a *= 0.45;
        SelectionStyle {
            background,
            background_inactive: inactive,
            ..Default::default()
        }
    }

    /// Builder: round the highlight corners.
    pub fn with_corner_radius(mut self, radius: Pixels) -> Self {
        self.corner_radius = radius;
        self
    }

    /// The background to paint given window focus.
    pub(crate) fn background_for(&self, window_active: bool) -> Hsla {
        if window_active {
            self.background
        } else {
            self.background_inactive
        }
    }
}

/// App-global default style. Set once at startup with [`set_selection_theme`].
#[derive(Clone, Debug, Default)]
pub struct SelectionTheme(pub SelectionStyle);

impl Global for SelectionTheme {}

/// Install the app-wide default selection style. Call from the app's startup
/// closure; every [`SelectableText`](crate::SelectableText) without an explicit
/// `.style(..)` picks it up.
pub fn set_selection_theme(cx: &mut App, style: SelectionStyle) {
    cx.set_global(SelectionTheme(style));
}

/// The app-wide default, or [`SelectionStyle::default`] if none was installed.
pub fn selection_theme(cx: &App) -> SelectionStyle {
    cx.try_global::<SelectionTheme>()
        .map(|theme| theme.0.clone())
        .unwrap_or_default()
}
