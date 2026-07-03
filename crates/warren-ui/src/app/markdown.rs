//! Minimal CommonMark → GPUI renderer for read-only prose (Feed brief bodies).
//!
//! ## Why hand-rolled
//! Zed renders markdown in `crates/markdown` by parsing with `pulldown-cmark`
//! into a flat event stream, then walking it to build a tree of GPUI elements,
//! painting inline styles as *highlight runs* over one text layout per block so
//! selection spans the styled text. That crate is wired into Zed-internal
//! `ui`/`theme`/`language` crates, so it can't be vendored against the published
//! `gpui` crate. This module reproduces the shape Zed uses — pulldown-cmark
//! events → block tree → elements, inline styles as runs over a selectable
//! block — while keeping Warren's surface area small (headings, paragraphs,
//! lists, code, Mermaid diagrams, quotes, tables, rules, and inline
//! bold/italic/code/strike/links).
//!
//! ## See-more
//! [`render`] truncates at **block boundaries** (never mid-syntax) when
//! collapsed, so a half-open `**` or list marker never leaks. The caller owns
//! the expanded/collapsed bit (Feed keeps it in `expanded_briefs`); we just
//! report `has_more` so it knows whether to draw the toggle.

use std::collections::HashMap;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::ops::Range;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use gpui::{
    div, img, px, rgb, svg, Font, FontFallbacks, FontFeatures, FontStyle, FontWeight,
    HighlightStyle, Hsla, Image, ImageFormat, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, StrikethroughStyle, Styled,
};
use gpui::{AnyElement, App, ClipboardItem, Context, ElementId, Entity, RenderOnce, Window};
use merman::render::{CssOverridePostprocessor, HeadlessRenderer, SvgPipeline};
use merman::MermaidConfig;
use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use super::selectable_text::{sel, sel_linked, sel_styled};
use super::theme;

/// A run of text plus the inline style spans painted over it (byte ranges into
/// the text). Gaps inherit the surrounding element's text style.
#[derive(Clone, Default)]
struct Inline {
    text: String,
    runs: Vec<(Range<usize>, HighlightStyle)>,
    links: Vec<(Range<usize>, SharedString)>,
}

/// One parsed block. Mirrors the handful of CommonMark block kinds a brief uses.
#[derive(Clone)]
enum Block {
    Heading {
        level: u8,
        inline: Inline,
    },
    Paragraph(Inline),
    Code {
        info: Option<String>,
        text: String,
    },
    Quote(Vec<Block>),
    List {
        ordered: bool,
        start: u64,
        items: Vec<Vec<Block>>,
    },
    Table {
        aligns: Vec<Alignment>,
        head: Vec<Inline>,
        rows: Vec<Vec<Inline>>,
    },
    Rule,
}

/// Result of [`render`]: ready-to-mount block elements plus whether collapsing
/// hides anything (so the caller can decide to draw a see-more toggle).
pub struct Rendered {
    pub elements: Vec<AnyElement>,
}

/// Parse `source` as CommonMark and render it to GPUI elements.
///
/// `seed` namespaces the element ids (use the list index so two briefs don't
/// collide). When `!expanded`, only the leading blocks that fit `collapse_limit`
/// plaintext chars are rendered; `has_more` is set from the *full* length so the
/// toggle stays put across expand/collapse.
pub fn render(
    seed: usize,
    source: &str,
    expanded: bool,
    collapse_limit: usize,
    diagram_code: &HashSet<String>,
    diagram_control: &mut dyn FnMut(String, bool) -> AnyElement,
) -> Rendered {
    let blocks = parse(source);
    let total: usize = blocks.iter().map(Block::text_len).sum();
    let has_more = total > collapse_limit;

    let shown = if expanded || !has_more {
        blocks
    } else {
        collapse(blocks, collapse_limit)
    };

    let mut id = 0usize;
    let elements = shown
        .iter()
        .map(|b| render_block(seed, &mut id, b, diagram_code, diagram_control))
        .collect();
    Rendered { elements }
}

pub fn has_more(source: &str, collapse_limit: usize) -> bool {
    parse(source).iter().map(Block::text_len).sum::<usize>() > collapse_limit
}

/// Render the original markdown source as a selectable, horizontally-scrollable
/// code block. Used by the preview/source toggle at markdown call sites.
pub fn render_source(seed: usize, source: &str) -> AnyElement {
    let mut id = 0usize;
    render_code(seed, &mut id, source, Some("markdown"), None)
}

mod copy;
mod diagram;
mod diagram_theme;
mod inline;
mod parser;
mod render;
#[cfg(test)]
mod tests;

use copy::*;
use diagram::*;
use diagram_theme::*;
use inline::*;
use parser::*;
use render::*;
