//! Color palette + spacing tokens for the desktop UI.
//!
//! Colors are plain `u32` `0xRRGGBB` so this module stays GPUI-agnostic (the
//! render code wraps them in `gpui::rgb`). One dark theme, tuned to read like a
//! calm operator console — the approval queue is the one place that gets warm
//! accent color, because that is where the human's attention belongs.

/// App background (window).
pub const BG: u32 = 0x16161e;
/// Sidebar / secondary surface.
pub const SURFACE: u32 = 0x1a1b26;
/// Raised panel (cards, rows).
pub const PANEL: u32 = 0x20212e;
/// Panel on hover.
pub const PANEL_HOVER: u32 = 0x2a2b3d;
/// Hairline borders.
pub const BORDER: u32 = 0x2f3043;

/// Primary text.
pub const TEXT: u32 = 0xe0def4;
/// Muted/secondary text.
pub const MUTED: u32 = 0x8b8da3;
/// Faint text (timestamps, ids).
pub const FAINT: u32 = 0x5c5e73;

/// Accent (selected workspace, primary buttons).
pub const ACCENT: u32 = 0x7aa2f7;
/// Warm accent for the safety gate (pending approvals).
pub const GATE: u32 = 0xe0af68;
/// Approve / success.
pub const OK: u32 = 0x9ece6a;
/// Reject / danger.
pub const DANGER: u32 = 0xf7768e;
/// Outward-send marker (always-gated class).
pub const OUTWARD: u32 = 0xbb9af7;

/// Text on a filled accent/danger/ok button.
pub const ON_ACCENT: u32 = 0x16161e;

// ── Diagram (Mermaid/DOT/…) palette ───────────────────────────────────────────
// Tuned for the GPUI SVG previews so nodes read clearly against the card
// `SURFACE`, the way GitHub/Zed render Mermaid: a node fill a step lighter than
// the surface, a soft visible border, and edges brighter than the border so the
// flow stands out. Distinct from the chrome borders, which are deliberately faint.

/// Monospace family for code blocks and diagram labels (the Zed look). Falls
/// back to the generic `monospace` when absent — see `mono_font`/`mermaid_theme`.
pub const MONO_FONT: &str = "FiraCode Nerd Font Mono";

/// Diagram node / actor fill (one step lighter than `PANEL` for contrast).
pub const DIAGRAM_NODE: u32 = 0x262838;
/// Diagram node / cluster / actor border (soft lavender-gray, clearly visible).
pub const DIAGRAM_BORDER: u32 = 0x565a7e;
/// Diagram edges, arrows, and lifelines (brighter than the border so flow reads).
pub const DIAGRAM_LINE: u32 = 0x9aa0c0;

/// Claude brand color (agent icon tint).
pub const CLAUDE: u32 = 0xd97757;
/// OpenAI icon color.
pub const OPENAI: u32 = 0xffffff;

/// Color for a task state chip.
pub fn task_state_color(state: warren_types::TaskState) -> u32 {
    use warren_types::TaskState::*;
    match state {
        Open => ACCENT,
        InProgress => GATE,
        Done => OK,
        Dropped => FAINT,
    }
}
