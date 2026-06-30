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
    div, img, px, rgb, svg, FontStyle, FontWeight, HighlightStyle, Hsla, Image, ImageFormat,
    InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement,
    StrikethroughStyle, Styled,
};
use gpui::{AnyElement, App, ClipboardItem, Context, ElementId, Entity, RenderOnce, Window};
use mermaid_rs_renderer::{render_with_options, RenderOptions, Theme};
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

// ── parsing ──────────────────────────────────────────────────────────────────

fn parse(source: &str) -> Vec<Block> {
    let opts = Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_TABLES
        | Options::ENABLE_SMART_PUNCTUATION;
    let events: Vec<Event> = Parser::new_ext(source, opts).collect();
    let mut i = 0;
    collect_blocks(&events, &mut i, true)
}

/// Read sibling blocks until the parent container's `End` (which it consumes and
/// returns on). At the top level (`top`), a stray `End` is just skipped. Nested
/// containers (lists, quotes, items) recurse, each consuming its own matching
/// `End`, so the only `End` this loop sees at its top is its parent's.
fn collect_blocks(ev: &[Event], i: &mut usize, top: bool) -> Vec<Block> {
    let mut out = Vec::new();
    while *i < ev.len() {
        match &ev[*i] {
            Event::Start(tag) => match tag {
                Tag::Paragraph => {
                    *i += 1;
                    out.push(Block::Paragraph(collect_inline(ev, i)));
                }
                Tag::Heading { level, .. } => {
                    let level = heading_level(*level);
                    *i += 1;
                    out.push(Block::Heading {
                        level,
                        inline: collect_inline(ev, i),
                    });
                }
                Tag::CodeBlock(kind) => {
                    let info = code_block_info(kind);
                    *i += 1;
                    out.push(Block::Code {
                        info,
                        text: collect_code(ev, i),
                    });
                }
                Tag::BlockQuote(_) => {
                    *i += 1;
                    out.push(Block::Quote(collect_blocks(ev, i, false)));
                }
                Tag::List(start) => {
                    let ordered = start.is_some();
                    let start = start.unwrap_or(1);
                    *i += 1;
                    out.push(Block::List {
                        ordered,
                        start,
                        items: collect_items(ev, i),
                    });
                }
                Tag::Table(aligns) => {
                    let aligns = aligns.clone();
                    *i += 1;
                    let (head, rows) = collect_table(ev, i);
                    out.push(Block::Table { aligns, head, rows });
                }
                // Unknown container (html block, …): drain and drop so its
                // `End` doesn't terminate us early.
                _ => {
                    *i += 1;
                    let _ = collect_blocks(ev, i, false);
                }
            },
            Event::End(_) => {
                *i += 1;
                if !top {
                    return out;
                }
            }
            Event::Rule => {
                *i += 1;
                out.push(Block::Rule);
            }
            // Loose text/code outside a paragraph (rare): wrap as a paragraph.
            Event::Text(_) | Event::Code(_) => {
                out.push(Block::Paragraph(collect_inline_loose(ev, i)));
            }
            _ => *i += 1,
        }
    }
    out
}

/// List items: each `Start(Item)` opens a block sequence closed by `End(Item)`;
/// returns when the list's own `End` arrives (consumed).
fn collect_items(ev: &[Event], i: &mut usize) -> Vec<Vec<Block>> {
    let mut items = Vec::new();
    while *i < ev.len() {
        match &ev[*i] {
            Event::Start(Tag::Item) => {
                *i += 1;
                items.push(collect_blocks(ev, i, false));
            }
            Event::End(_) => {
                *i += 1; // End(List)
                break;
            }
            _ => *i += 1,
        }
    }
    items
}

/// Concatenate the verbatim text of a fenced/indented code block until its `End`.
fn collect_code(ev: &[Event], i: &mut usize) -> String {
    let mut s = String::new();
    while *i < ev.len() {
        match &ev[*i] {
            Event::Text(t) => {
                s.push_str(t);
                *i += 1;
            }
            Event::End(_) => {
                *i += 1;
                break;
            }
            _ => *i += 1,
        }
    }
    while s.ends_with('\n') {
        s.pop();
    }
    s
}

fn code_block_info(kind: &CodeBlockKind) -> Option<String> {
    match kind {
        CodeBlockKind::Fenced(info) => {
            let info = info.trim();
            (!info.is_empty()).then(|| info.to_string())
        }
        CodeBlockKind::Indented => None,
    }
}

/// Table contents: the header row (cells under `TableHead`) plus the body rows
/// (cells under each `TableRow`). Each cell holds inline content. Returns when
/// the table's own `End` arrives (consumed).
fn collect_table(ev: &[Event], i: &mut usize) -> (Vec<Inline>, Vec<Vec<Inline>>) {
    let mut head = Vec::new();
    let mut rows = Vec::new();
    let mut in_head = false;
    let mut row: Vec<Inline> = Vec::new();
    while *i < ev.len() {
        match &ev[*i] {
            Event::Start(Tag::TableHead) => {
                in_head = true;
                *i += 1;
            }
            Event::Start(Tag::TableRow) => {
                row = Vec::new();
                *i += 1;
            }
            Event::Start(Tag::TableCell) => {
                *i += 1;
                let cell = collect_inline(ev, i);
                if in_head {
                    head.push(cell);
                } else {
                    row.push(cell);
                }
            }
            Event::End(pulldown_cmark::TagEnd::TableHead) => {
                in_head = false;
                *i += 1;
            }
            Event::End(pulldown_cmark::TagEnd::TableRow) => {
                rows.push(std::mem::take(&mut row));
                *i += 1;
            }
            Event::End(pulldown_cmark::TagEnd::Table) => {
                *i += 1;
                break;
            }
            _ => *i += 1,
        }
    }
    (head, rows)
}

/// Inline content of a paragraph/heading: walk to the container's `End`,
/// accumulating text and pushing a style run per styled segment.
fn collect_inline(ev: &[Event], i: &mut usize) -> Inline {
    let mut inl = Inline::default();
    // Stack of active inline styles; only inline `TagEnd`s close these.
    let mut stack: Vec<Sty> = Vec::new();
    while *i < ev.len() {
        let e = &ev[*i];
        *i += 1;
        match e {
            Event::Start(tag) => {
                if let Some(style) = classify_start(tag) {
                    stack.push(style);
                }
            }
            Event::End(end) => {
                if let Some(style) = classify_end(end) {
                    if let Some(pos) = stack.iter().rposition(|s| s.same_kind(&style)) {
                        stack.remove(pos);
                    }
                } else {
                    break; // the paragraph/heading/table-cell container End
                }
            }
            Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => {
                inl.push(t, active_style(&stack), active_link(&stack))
            }
            Event::Code(t) => inl.push(t, Some(code_run()), active_link(&stack)),
            Event::SoftBreak => inl.push(" ", None, active_link(&stack)),
            Event::HardBreak => inl.push("\n", None, active_link(&stack)),
            Event::TaskListMarker(done) => {
                inl.push(if *done { "✓ " } else { "○ " }, None, active_link(&stack))
            }
            _ => {}
        }
    }
    inl
}

/// Like [`collect_inline`] but for loose inline text that has no opening block
/// `Start` — stops at the first `End` or block-level `Start`.
fn collect_inline_loose(ev: &[Event], i: &mut usize) -> Inline {
    let mut inl = Inline::default();
    let mut stack: Vec<Sty> = Vec::new();
    while *i < ev.len() {
        match &ev[*i] {
            Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => {
                inl.push(t, active_style(&stack), active_link(&stack));
                *i += 1;
            }
            Event::Start(tag) => {
                if let Some(style) = classify_start(tag) {
                    stack.push(style);
                    *i += 1;
                } else {
                    break;
                }
            }
            Event::End(end) => {
                if let Some(style) = classify_end(end) {
                    if let Some(pos) = stack.iter().rposition(|s| s.same_kind(&style)) {
                        stack.remove(pos);
                    }
                    *i += 1;
                } else {
                    break;
                }
            }
            Event::Code(t) => {
                inl.push(t, Some(code_run()), active_link(&stack));
                *i += 1;
            }
            Event::SoftBreak | Event::HardBreak => {
                inl.push(" ", None, active_link(&stack));
                *i += 1;
            }
            _ => break,
        }
    }
    inl
}

/// Inline style kinds tracked on the active-style stack.
#[derive(Clone, PartialEq)]
enum Sty {
    Bold,
    Italic,
    Strike,
    Link(SharedString),
    Other,
}

impl Sty {
    fn same_kind(&self, other: &Sty) -> bool {
        matches!(
            (self, other),
            (Sty::Bold, Sty::Bold)
                | (Sty::Italic, Sty::Italic)
                | (Sty::Strike, Sty::Strike)
                | (Sty::Link(_), Sty::Link(_))
                | (Sty::Other, Sty::Other)
        )
    }
}

fn classify_start(tag: &Tag) -> Option<Sty> {
    match tag {
        Tag::Strong => Some(Sty::Bold),
        Tag::Emphasis => Some(Sty::Italic),
        Tag::Strikethrough => Some(Sty::Strike),
        Tag::Link { dest_url, .. } => Some(Sty::Link(dest_url.to_string().into())),
        // Keep image alt text inside the current inline flow even though Warren
        // does not render inline image nodes yet.
        Tag::Image { .. } => Some(Sty::Other),
        _ => None,
    }
}

fn classify_end(tag: &TagEnd) -> Option<Sty> {
    match tag {
        TagEnd::Strong => Some(Sty::Bold),
        TagEnd::Emphasis => Some(Sty::Italic),
        TagEnd::Strikethrough => Some(Sty::Strike),
        TagEnd::Link => Some(Sty::Link("".into())),
        TagEnd::Image => Some(Sty::Other),
        _ => None,
    }
}

fn heading_level(l: HeadingLevel) -> u8 {
    match l {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

impl Inline {
    /// Append `s`; if `style` is set, record a run covering exactly that segment.
    fn push(&mut self, s: &str, style: Option<HighlightStyle>, link: Option<SharedString>) {
        if s.is_empty() {
            return;
        }
        let start = self.text.len();
        self.text.push_str(s);
        if let Some(style) = style {
            self.runs.push((start..self.text.len(), style));
        }
        if let Some(link) = link {
            self.links.push((start..self.text.len(), link));
        }
    }

    fn char_len(&self) -> usize {
        self.text.chars().count()
    }

    /// Truncate to `max` chars with an ellipsis, clamping/dropping runs that fall
    /// past the cut (used only when one block alone overflows the collapse budget).
    fn truncated(&self, max: usize) -> Inline {
        if self.char_len() <= max {
            return self.clone();
        }
        let cut = self
            .text
            .char_indices()
            .nth(max.saturating_sub(1))
            .map(|(b, _)| b)
            .unwrap_or(self.text.len());
        let mut text: String = self.text[..cut].to_string();
        let runs = self
            .runs
            .iter()
            .filter(|(r, _)| r.start < cut)
            .map(|(r, s)| (r.start..r.end.min(cut), *s))
            .collect();
        let links = self
            .links
            .iter()
            .filter(|(r, _)| r.start < cut)
            .map(|(r, url)| (r.start..r.end.min(cut), url.clone()))
            .collect();
        text.push('…');
        Inline { text, runs, links }
    }
}

// ── inline styles (resolved against the inherited text color) ─────────────────

fn hsla(c: u32) -> Hsla {
    rgb(c).into()
}

/// Combine the active stack into one highlight (leaving `color: None` so plain
/// runs keep the parent's color). Returns `None` when nothing is active.
fn active_style(stack: &[Sty]) -> Option<HighlightStyle> {
    let any = |k: Sty| stack.iter().any(|style| style.same_kind(&k));
    let (bold, italic, strike, link) = (
        any(Sty::Bold),
        any(Sty::Italic),
        any(Sty::Strike),
        stack.iter().any(|style| matches!(style, Sty::Link(_))),
    );
    if !(bold || italic || strike || link) {
        return None;
    }
    let mut h = HighlightStyle::default();
    if bold {
        h.font_weight = Some(FontWeight::BOLD);
    }
    if italic {
        h.font_style = Some(FontStyle::Italic);
    }
    if strike {
        h.strikethrough = Some(StrikethroughStyle {
            thickness: px(1.),
            color: None,
        });
    }
    if link {
        h.color = Some(hsla(theme::ACCENT));
    }
    Some(h)
}

fn active_link(stack: &[Sty]) -> Option<SharedString> {
    stack.iter().rev().find_map(|style| match style {
        Sty::Link(url) => Some(url.clone()),
        _ => None,
    })
}

/// Inline `code` run: a subtle chip behind the glyphs (GPUI can't swap font
/// family per run, so background + tint carries the "code" affordance).
fn code_run() -> HighlightStyle {
    HighlightStyle {
        background_color: Some(hsla(theme::PANEL_HOVER)),
        color: Some(hsla(theme::GATE)),
        ..Default::default()
    }
}

// ── see-more (block-granular) ─────────────────────────────────────────────────

impl Block {
    /// Plaintext length in chars (the see-more budget unit).
    fn text_len(&self) -> usize {
        match self {
            Block::Heading { inline, .. } | Block::Paragraph(inline) => inline.char_len(),
            Block::Code { text, .. } => text.chars().count(),
            Block::Quote(bs) => bs.iter().map(Block::text_len).sum(),
            Block::List { items, .. } => items.iter().flatten().map(Block::text_len).sum(),
            Block::Table { head, rows, .. } => {
                head.iter().map(Inline::char_len).sum::<usize>()
                    + rows.iter().flatten().map(Inline::char_len).sum::<usize>()
            }
            Block::Rule => 0,
        }
    }
}

/// Keep leading whole blocks until `limit` plaintext chars are used. If the very
/// first block alone overflows, truncate its inline text rather than show nothing.
fn collapse(blocks: Vec<Block>, limit: usize) -> Vec<Block> {
    let mut out = Vec::new();
    let mut used = 0usize;
    for b in blocks {
        let len = b.text_len();
        if out.is_empty() && len > limit {
            out.push(match b {
                Block::Paragraph(inl) => Block::Paragraph(inl.truncated(limit)),
                Block::Heading { level, inline } => Block::Heading {
                    level,
                    inline: inline.truncated(limit),
                },
                other => other,
            });
            break;
        }
        if !out.is_empty() && used + len > limit {
            break;
        }
        used += len;
        out.push(b);
    }
    out
}

// ── rendering ─────────────────────────────────────────────────────────────────

/// Next unique element id for a selectable run within this brief's body.
fn next_id(seed: usize, id: &mut usize) -> (&'static str, usize) {
    let n = *id;
    *id += 1;
    ("md", seed.wrapping_mul(4096).wrapping_add(n))
}

fn render_block(
    seed: usize,
    id: &mut usize,
    block: &Block,
    diagram_code: &HashSet<String>,
    diagram_control: &mut dyn FnMut(String, bool) -> AnyElement,
) -> AnyElement {
    match block {
        Block::Heading { level, inline } => {
            let base = div()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(theme::TEXT));
            let styled = match level {
                1 => base.text_xl(),
                2 => base.text_lg(),
                3 => base.text_base(),
                _ => base.text_sm(),
            };
            styled.child(inline_el(seed, id, inline)).into_any_element()
        }
        Block::Paragraph(inline) => div()
            .text_sm()
            .text_color(rgb(theme::TEXT))
            .child(inline_el(seed, id, inline))
            .into_any_element(),
        Block::Code { info, text } => render_fenced_code(
            seed,
            id,
            text,
            info.as_deref(),
            diagram_code,
            diagram_control,
        ),
        Block::Quote(inner) => {
            let children: Vec<AnyElement> = inner
                .iter()
                .map(|b| render_block(seed, id, b, diagram_code, diagram_control))
                .collect();
            div()
                .flex()
                .flex_col()
                .gap_1()
                .pl_3()
                .border_l_2()
                .border_color(rgb(theme::BORDER))
                .text_color(rgb(theme::MUTED))
                .children(children)
                .into_any_element()
        }
        Block::List {
            ordered,
            start,
            items,
        } => {
            let rows: Vec<AnyElement> = items
                .iter()
                .enumerate()
                .map(|(n, item)| {
                    let marker = if *ordered {
                        format!("{}.", start + n as u64)
                    } else {
                        "•".to_string()
                    };
                    let body: Vec<AnyElement> = item
                        .iter()
                        .map(|b| render_block(seed, id, b, diagram_code, diagram_control))
                        .collect();
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .child(
                            div()
                                .min_w(px(16.))
                                .text_sm()
                                .text_color(rgb(theme::MUTED))
                                .child(marker),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .children(body),
                        )
                        .into_any_element()
                })
                .collect();
            div()
                .flex()
                .flex_col()
                .gap_1()
                .children(rows)
                .into_any_element()
        }
        Block::Table { aligns, head, rows } => {
            let header = table_row(seed, id, head, aligns, true);
            let body: Vec<AnyElement> = rows
                .iter()
                .map(|r| table_row(seed, id, r, aligns, false))
                .collect();
            div()
                .flex()
                .flex_col()
                .border_1()
                .border_color(rgb(theme::BORDER))
                .rounded_md()
                .text_sm()
                .text_color(rgb(theme::TEXT))
                .child(header)
                .children(body)
                .into_any_element()
        }
        Block::Rule => div()
            .h(px(1.))
            .my_1()
            .bg(rgb(theme::BORDER))
            .into_any_element(),
    }
}

fn render_code(
    seed: usize,
    id: &mut usize,
    code: &str,
    info: Option<&str>,
    note: Option<String>,
) -> AnyElement {
    let copy = code_copy_button(next_id(seed, id), code.to_string(), true);
    let mut block = div()
        .group("code_block")
        .min_w_0()
        .p_2()
        .rounded_md()
        .bg(rgb(theme::SURFACE))
        .border_1()
        .border_color(rgb(theme::BORDER))
        .text_xs()
        .text_color(rgb(theme::TEXT))
        .font_family("monospace");

    {
        let label = info
            .and_then(|s| s.split_whitespace().next())
            .unwrap_or("code")
            .to_string();
        block = block.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .mb_1()
                .text_color(rgb(theme::MUTED))
                .font_family("sans-serif")
                .child(label)
                .children(note.map(|n| div().child(n)))
                .child(div().flex_1())
                .child(copy),
        );
    }

    let scroll_id = next_id(seed, id);
    let text_id = next_id(seed, id);
    block
        .child(
            div()
                .id(scroll_id)
                .min_w_0()
                .overflow_x_scroll()
                .child(sel(text_id, code.to_string())),
        )
        .into_any_element()
}

fn render_fenced_code(
    seed: usize,
    id: &mut usize,
    code: &str,
    info: Option<&str>,
    diagram_code: &HashSet<String>,
    diagram_control: &mut dyn FnMut(String, bool) -> AnyElement,
) -> AnyElement {
    match diagram_kind(info) {
        Some(kind @ DiagramKind::Mermaid) if is_supported_mermaid(code) => render_svg_diagram(
            seed,
            id,
            kind,
            code,
            info,
            diagram_code,
            diagram_control,
            || render_mermaid_svg(code),
        ),
        Some(kind @ DiagramKind::Dot) => render_svg_diagram(
            seed,
            id,
            kind,
            code,
            info,
            diagram_code,
            diagram_control,
            || render_dot_svg(code),
        ),
        Some(kind @ DiagramKind::PlantUml) => render_svg_diagram(
            seed,
            id,
            kind,
            code,
            info,
            diagram_code,
            diagram_control,
            || render_plantuml_svg(code),
        ),
        Some(kind @ DiagramKind::VegaLite) => render_svg_diagram(
            seed,
            id,
            kind,
            code,
            info,
            diagram_code,
            diagram_control,
            || render_vega_lite_svg(code),
        ),
        _ => render_code(seed, id, code, info, None),
    }
}

fn render_svg_diagram<F>(
    seed: usize,
    id: &mut usize,
    kind: DiagramKind,
    code: &str,
    info: Option<&str>,
    diagram_code: &HashSet<String>,
    diagram_control: &mut dyn FnMut(String, bool) -> AnyElement,
    render: F,
) -> AnyElement
where
    F: FnOnce() -> anyhow::Result<String>,
{
    match cached_diagram_svg(kind, code, render) {
        Ok(svg) => {
            let source = Arc::new(Image::from_bytes(ImageFormat::Svg, svg.as_bytes().to_vec()));
            let scroll_id = next_id(seed, id);
            let key = diagram_key(kind, code);
            let showing_code = diagram_code.contains(&key);
            let control = diagram_control(key, showing_code);
            let body = if showing_code {
                render_code(seed, id, code, info, None)
            } else {
                div()
                    .id(scroll_id)
                    .w_full()
                    .overflow_x_scroll()
                    .child(img(source).max_w_full())
                    .into_any_element()
            };
            let copy = (!showing_code)
                .then(|| code_copy_button(next_id(seed, id), code.to_string(), true));
            div()
                .group("code_block")
                .min_w_0()
                .p_2()
                .rounded_md()
                .bg(rgb(theme::SURFACE))
                .border_1()
                .border_color(rgb(theme::BORDER))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .mb_2()
                        .text_xs()
                        .text_color(rgb(theme::MUTED))
                        .child(kind.label())
                        .child(div().flex_1())
                        .children(copy)
                        .child(control),
                )
                .child(body)
                .into_any_element()
        }
        Err(err) => render_code(seed, id, code, info, Some(format!("render failed: {err}"))),
    }
}

fn cached_diagram_svg<F>(kind: DiagramKind, code: &str, render: F) -> Result<Arc<str>, Arc<str>>
where
    F: FnOnce() -> anyhow::Result<String>,
{
    let key = DiagramCacheKey::new(kind, code);
    if let Some(cached) = diagram_cache()
        .lock()
        .ok()
        .and_then(|c| c.get(&key).cloned())
    {
        return cached.into_result();
    }

    let rendered = match render() {
        Ok(svg) => DiagramCacheValue::Svg(Arc::from(svg)),
        Err(err) => DiagramCacheValue::Error(Arc::from(format!("{err:#}"))),
    };

    if let Ok(mut cache) = diagram_cache().lock() {
        cache.insert(key, rendered.clone());
    }
    rendered.into_result()
}

fn diagram_cache() -> &'static Mutex<HashMap<DiagramCacheKey, DiagramCacheValue>> {
    static CACHE: OnceLock<Mutex<HashMap<DiagramCacheKey, DiagramCacheValue>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn render_mermaid_svg(code: &str) -> anyhow::Result<String> {
    render_with_options(
        code,
        RenderOptions {
            theme: mermaid_theme(),
            ..RenderOptions::default()
        },
    )
}

fn render_dot_svg(code: &str) -> anyhow::Result<String> {
    render_command_svg(
        "dot",
        &["-Tsvg"],
        code,
        "install Graphviz, e.g. `sudo apt install graphviz`",
    )
}

fn render_plantuml_svg(code: &str) -> anyhow::Result<String> {
    render_command_svg(
        "plantuml",
        &["-tsvg", "-pipe"],
        code,
        "install PlantUML, e.g. `sudo apt install plantuml`",
    )
}

fn render_vega_lite_svg(code: &str) -> anyhow::Result<String> {
    render_command_svg(
        "vl2svg",
        &[],
        code,
        "install the Vega-Lite CLI, e.g. `npm install -g vega-lite`",
    )
}

fn render_command_svg(
    program: &'static str,
    args: &[&str],
    stdin_text: &str,
    install_hint: &'static str,
) -> anyhow::Result<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                anyhow::anyhow!("missing renderer `{program}` ({install_hint})")
            } else {
                anyhow::anyhow!("failed to start `{program}`: {err}")
            }
        })?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(stdin_text.as_bytes())?;
    }

    let output = child.wait_with_output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let detail = if stderr.is_empty() {
            format!("exit status {}", output.status)
        } else {
            stderr
        };
        anyhow::bail!("`{program}` render failed: {detail}");
    }

    Ok(String::from_utf8(output.stdout)?)
}

fn mermaid_theme() -> Theme {
    let mut t = Theme::modern();
    t.background = hex(theme::PANEL);
    t.primary_color = hex(theme::SURFACE);
    t.primary_text_color = hex(theme::TEXT);
    t.primary_border_color = hex(theme::BORDER);
    t.line_color = hex(theme::BORDER);
    t.secondary_color = hex(theme::PANEL_HOVER);
    t.tertiary_color = hex(theme::PANEL_HOVER);
    t.edge_label_background = hex(theme::PANEL);
    t.cluster_background = hex(theme::PANEL);
    t.cluster_border = hex(theme::BORDER);
    t.sequence_actor_fill = hex(theme::PANEL_HOVER);
    t.sequence_actor_border = hex(theme::BORDER);
    t.sequence_actor_line = hex(theme::MUTED);
    t.sequence_note_fill = hex(theme::SURFACE);
    t.sequence_note_border = hex(theme::GATE);
    t.sequence_activation_fill = hex(theme::PANEL);
    t.sequence_activation_border = hex(theme::BORDER);
    t.text_color = hex(theme::TEXT);
    t.pie_title_text_color = hex(theme::TEXT);
    t.pie_section_text_color = hex(theme::TEXT);
    t.pie_legend_text_color = hex(theme::TEXT);
    t.pie_stroke_color = hex(theme::BORDER);
    t.pie_outer_stroke_color = hex(theme::BORDER);
    t
}

fn diagram_key(kind: DiagramKind, code: &str) -> String {
    let key = DiagramCacheKey::new(kind, code);
    format!("{}:{}:{:016x}", kind.label(), key.len, key.hash)
}

fn hex(c: u32) -> String {
    format!("#{c:06x}")
}

const COPIED_STATE_DURATION: Duration = Duration::from_secs(2);

struct CodeCopyState {
    copied_at: Option<Instant>,
}

impl CodeCopyState {
    fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self { copied_at: None }
    }

    fn is_copied(&self) -> bool {
        self.copied_at
            .is_some_and(|copied_at| copied_at.elapsed() < COPIED_STATE_DURATION)
    }
}

#[derive(IntoElement)]
struct CodeCopyButton {
    id: ElementId,
    code: SharedString,
    visible_on_hover: bool,
}

fn code_copy_button(
    id: impl Into<ElementId>,
    code: impl Into<SharedString>,
    visible_on_hover: bool,
) -> AnyElement {
    CodeCopyButton {
        id: id.into(),
        code: code.into(),
        visible_on_hover,
    }
    .into_any_element()
}

impl RenderOnce for CodeCopyButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state: Entity<CodeCopyState> =
            window.use_keyed_state(self.id.clone(), cx, CodeCopyState::new);
        let is_copied = state.read(cx).is_copied();
        let icon = if is_copied {
            "icons/check.svg"
        } else {
            "icons/copy.svg"
        };
        let color = if is_copied { theme::OK } else { theme::MUTED };
        let code = self.code.clone();
        let state_for_click = state.clone();

        let mut button = div()
            .id(self.id)
            .flex()
            .items_center()
            .justify_center()
            .size(px(20.))
            .rounded_md()
            .cursor_pointer()
            .bg(rgb(theme::SURFACE))
            .border_1()
            .border_color(rgb(theme::BORDER))
            .hover(|s| s.bg(rgb(theme::PANEL_HOVER)))
            .child(
                svg()
                    .path(icon)
                    .size(px(13.))
                    .text_color(rgb(color))
                    .flex_shrink_0(),
            )
            .on_click(move |_, _window, cx| {
                state_for_click.update(cx, |state, _cx| {
                    state.copied_at = Some(Instant::now());
                });
                cx.stop_propagation();
                cx.write_to_clipboard(ClipboardItem::new_string(code.to_string()));

                let state_id = state_for_click.entity_id();
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(COPIED_STATE_DURATION).await;
                    cx.update(|cx| cx.notify(state_id)).ok();
                })
                .detach();
            });

        if self.visible_on_hover && !is_copied {
            button = button
                .opacity(0.0)
                .group_hover("code_block", |s| s.opacity(1.0));
        }

        button
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum DiagramKind {
    Mermaid,
    Dot,
    PlantUml,
    VegaLite,
}

impl DiagramKind {
    fn label(self) -> &'static str {
        match self {
            DiagramKind::Mermaid => "mermaid",
            DiagramKind::Dot => "dot",
            DiagramKind::PlantUml => "plantuml",
            DiagramKind::VegaLite => "vega-lite",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
struct DiagramCacheKey {
    kind: DiagramKind,
    len: usize,
    hash: u64,
}

impl DiagramCacheKey {
    fn new(kind: DiagramKind, code: &str) -> Self {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        kind.hash(&mut hasher);
        code.hash(&mut hasher);
        Self {
            kind,
            len: code.len(),
            hash: hasher.finish(),
        }
    }
}

#[derive(Clone)]
enum DiagramCacheValue {
    Svg(Arc<str>),
    Error(Arc<str>),
}

impl DiagramCacheValue {
    fn into_result(self) -> Result<Arc<str>, Arc<str>> {
        match self {
            DiagramCacheValue::Svg(svg) => Ok(svg),
            DiagramCacheValue::Error(err) => Err(err),
        }
    }
}

fn diagram_kind(info: Option<&str>) -> Option<DiagramKind> {
    let lang = info?.split_whitespace().next()?.to_ascii_lowercase();
    match lang.as_str() {
        "mermaid" => Some(DiagramKind::Mermaid),
        "dot" | "graphviz" => Some(DiagramKind::Dot),
        "plantuml" | "puml" => Some(DiagramKind::PlantUml),
        "vega-lite" | "vegalite" | "vl" => Some(DiagramKind::VegaLite),
        _ => None,
    }
}

fn is_supported_mermaid(source: &str) -> bool {
    const SUPPORTED_PREFIXES: &[&str] = &[
        "flowchart",
        "graph",
        "sequenceDiagram",
        "classDiagram",
        "stateDiagram",
        "stateDiagram-v2",
        "erDiagram",
        "gantt",
        "pie",
        "gitGraph",
        "mindmap",
        "timeline",
        "quadrantChart",
        "xychart",
        "xychart-beta",
        "journey",
    ];
    let first = source
        .trim_start()
        .split(|c: char| c.is_whitespace() || c == '\n')
        .next()
        .unwrap_or("");
    SUPPORTED_PREFIXES
        .iter()
        .any(|prefix| first.eq_ignore_ascii_case(prefix))
}

/// One table row: each cell is a flex_1 column carrying its alignment. The
/// header row is bold with a divider beneath; body rows are separated by a
/// hairline border so the grid reads as a table.
fn table_row(
    seed: usize,
    id: &mut usize,
    cells: &[Inline],
    aligns: &[Alignment],
    is_head: bool,
) -> AnyElement {
    let cols: Vec<AnyElement> = cells
        .iter()
        .enumerate()
        .map(|(c, cell)| {
            let mut col = div().flex_1().min_w_0().px_2().py_1();
            col = match aligns.get(c).copied().unwrap_or(Alignment::None) {
                Alignment::Center => col.text_center(),
                Alignment::Right => col.text_right(),
                _ => col.text_left(),
            };
            if is_head {
                col = col.font_weight(FontWeight::BOLD);
            }
            col.child(inline_el(seed, id, cell)).into_any_element()
        })
        .collect();
    let mut row = div().flex().flex_row().border_color(rgb(theme::BORDER));
    if is_head {
        row = row.bg(rgb(theme::SURFACE));
    } else {
        row = row.border_t_1();
    }
    row.children(cols).into_any_element()
}

/// A selectable text run for one inline block, with its style highlights.
fn inline_el(seed: usize, id: &mut usize, inline: &Inline) -> AnyElement {
    let text: SharedString = inline.text.clone().into();
    if inline.runs.is_empty() && inline.links.is_empty() {
        sel(next_id(seed, id), text).into_any_element()
    } else if inline.links.is_empty() {
        sel_styled(next_id(seed, id), text, inline.runs.clone()).into_any_element()
    } else {
        sel_linked(
            next_id(seed, id),
            text,
            inline.runs.clone(),
            inline.links.clone(),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_link_text_and_trailing_punctuation_inside_list_item() {
        let blocks = parse(
            "- Links should be styled normally: [Mermaid syntax](https://mermaid.js.org/intro/).",
        );

        let Block::List { items, .. } = &blocks[0] else {
            panic!("expected list");
        };
        let Block::Paragraph(inline) = &items[0][0] else {
            panic!("expected list item paragraph");
        };

        assert_eq!(
            inline.text,
            "Links should be styled normally: Mermaid syntax."
        );

        let start = inline.text.find("Mermaid syntax").unwrap();
        let end = start + "Mermaid syntax".len();
        assert!(inline.runs.iter().any(|(range, style)| {
            range == &(start..end) && style.color == Some(hsla(theme::ACCENT))
        }));
        assert!(inline.links.iter().any(|(range, url)| {
            range == &(start..end) && url.as_ref() == "https://mermaid.js.org/intro/"
        }));
    }

    #[test]
    fn keeps_nested_list_text_after_inline_code_and_link() {
        let blocks = parse(
            "- A nested list should keep indentation:\n  - first child with [link](https://example.com) and `code`\n  - second child",
        );

        let Block::List { items, .. } = &blocks[0] else {
            panic!("expected outer list");
        };
        let Block::List {
            items: child_items, ..
        } = &items[0][1]
        else {
            panic!("expected nested list");
        };
        let Block::Paragraph(first_child) = &child_items[0][0] else {
            panic!("expected first nested item paragraph");
        };
        let Block::Paragraph(second_child) = &child_items[1][0] else {
            panic!("expected second nested item paragraph");
        };

        assert_eq!(first_child.text, "first child with link and code");
        assert_eq!(second_child.text, "second child");
    }
}
