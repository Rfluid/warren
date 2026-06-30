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
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::ops::Range;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};

use gpui::AnyElement;
use gpui::{
    div, img, px, rgb, FontStyle, FontWeight, HighlightStyle, Hsla, Image, ImageFormat,
    InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement,
    StrikethroughStyle, Styled, UnderlineStyle,
};
use mermaid_rs_renderer::{render_with_options, RenderOptions, Theme};
use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag};

use super::selectable_text::{sel, sel_styled};
use super::theme;

/// A run of text plus the inline style spans painted over it (byte ranges into
/// the text). Gaps inherit the surrounding element's text style.
#[derive(Clone, Default)]
struct Inline {
    text: String,
    runs: Vec<(Range<usize>, HighlightStyle)>,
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
    pub has_more: bool,
}

/// Parse `source` as CommonMark and render it to GPUI elements.
///
/// `seed` namespaces the element ids (use the list index so two briefs don't
/// collide). When `!expanded`, only the leading blocks that fit `collapse_limit`
/// plaintext chars are rendered; `has_more` is set from the *full* length so the
/// toggle stays put across expand/collapse.
pub fn render(seed: usize, source: &str, expanded: bool, collapse_limit: usize) -> Rendered {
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
        .map(|b| render_block(seed, &mut id, b))
        .collect();
    Rendered { elements, has_more }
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
    // Stack of active inline styles; the closing `End` for each pops one.
    let mut stack: Vec<Sty> = Vec::new();
    while *i < ev.len() {
        let e = &ev[*i];
        *i += 1;
        match e {
            Event::Start(tag) => stack.push(classify(tag)),
            Event::End(_) => {
                if stack.pop().is_none() {
                    break; // the container's own End
                }
            }
            Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => {
                inl.push(t, active_style(&stack))
            }
            Event::Code(t) => inl.push(t, Some(code_run())),
            Event::SoftBreak => inl.push(" ", None),
            Event::HardBreak => inl.push("\n", None),
            Event::TaskListMarker(done) => inl.push(if *done { "✓ " } else { "○ " }, None),
            _ => {}
        }
    }
    inl
}

/// Like [`collect_inline`] but for loose inline text that has no opening block
/// `Start` — stops at the first `End` or block-level `Start`.
fn collect_inline_loose(ev: &[Event], i: &mut usize) -> Inline {
    let mut inl = Inline::default();
    while *i < ev.len() {
        match &ev[*i] {
            Event::Text(t) | Event::Html(t) | Event::InlineHtml(t) => {
                inl.push(t, None);
                *i += 1;
            }
            Event::Code(t) => {
                inl.push(t, Some(code_run()));
                *i += 1;
            }
            Event::SoftBreak | Event::HardBreak => {
                inl.push(" ", None);
                *i += 1;
            }
            _ => break,
        }
    }
    inl
}

/// Inline style kinds tracked on the active-style stack.
#[derive(Clone, Copy, PartialEq)]
enum Sty {
    Bold,
    Italic,
    Strike,
    Link,
    Other,
}

fn classify(tag: &Tag) -> Sty {
    match tag {
        Tag::Strong => Sty::Bold,
        Tag::Emphasis => Sty::Italic,
        Tag::Strikethrough => Sty::Strike,
        Tag::Link { .. } => Sty::Link,
        _ => Sty::Other,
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
    fn push(&mut self, s: &str, style: Option<HighlightStyle>) {
        if s.is_empty() {
            return;
        }
        let start = self.text.len();
        self.text.push_str(s);
        if let Some(style) = style {
            self.runs.push((start..self.text.len(), style));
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
        text.push('…');
        Inline { text, runs }
    }
}

// ── inline styles (resolved against the inherited text color) ─────────────────

fn hsla(c: u32) -> Hsla {
    rgb(c).into()
}

/// Combine the active stack into one highlight (leaving `color: None` so plain
/// runs keep the parent's color). Returns `None` when nothing is active.
fn active_style(stack: &[Sty]) -> Option<HighlightStyle> {
    let any = |k: Sty| stack.contains(&k);
    let (bold, italic, strike, link) = (
        any(Sty::Bold),
        any(Sty::Italic),
        any(Sty::Strike),
        any(Sty::Link),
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
        h.underline = Some(UnderlineStyle {
            thickness: px(1.),
            color: Some(hsla(theme::ACCENT)),
            wavy: false,
        });
    }
    Some(h)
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

fn render_block(seed: usize, id: &mut usize, block: &Block) -> AnyElement {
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
        Block::Code { info, text } => render_fenced_code(seed, id, text, info.as_deref()),
        Block::Quote(inner) => {
            let children: Vec<AnyElement> =
                inner.iter().map(|b| render_block(seed, id, b)).collect();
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
                    let body: Vec<AnyElement> =
                        item.iter().map(|b| render_block(seed, id, b)).collect();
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
    let mut block = div()
        .min_w_0()
        .p_2()
        .rounded_md()
        .bg(rgb(theme::SURFACE))
        .border_1()
        .border_color(rgb(theme::BORDER))
        .text_xs()
        .text_color(rgb(theme::TEXT))
        .font_family("monospace");

    if info.is_some() || note.is_some() {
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
                .children(note.map(|n| div().child(n))),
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

fn render_fenced_code(seed: usize, id: &mut usize, code: &str, info: Option<&str>) -> AnyElement {
    match diagram_kind(info) {
        Some(kind @ DiagramKind::Mermaid) if is_supported_mermaid(code) => {
            render_svg_diagram(seed, id, kind, code, info, || render_mermaid_svg(code))
        }
        Some(kind @ DiagramKind::Dot) => {
            render_svg_diagram(seed, id, kind, code, info, || render_dot_svg(code))
        }
        Some(kind @ DiagramKind::PlantUml) => {
            render_svg_diagram(seed, id, kind, code, info, || render_plantuml_svg(code))
        }
        Some(kind @ DiagramKind::VegaLite) => {
            render_svg_diagram(seed, id, kind, code, info, || render_vega_lite_svg(code))
        }
        _ => render_code(seed, id, code, info, None),
    }
}

fn render_svg_diagram<F>(
    seed: usize,
    id: &mut usize,
    kind: DiagramKind,
    code: &str,
    info: Option<&str>,
    render: F,
) -> AnyElement
where
    F: FnOnce() -> anyhow::Result<String>,
{
    match cached_diagram_svg(kind, code, render) {
        Ok(svg) => {
            let source = Arc::new(Image::from_bytes(ImageFormat::Svg, svg.as_bytes().to_vec()));
            let scroll_id = next_id(seed, id);
            div()
                .min_w_0()
                .p_2()
                .rounded_md()
                .bg(rgb(theme::SURFACE))
                .border_1()
                .border_color(rgb(theme::BORDER))
                .child(
                    div()
                        .mb_2()
                        .text_xs()
                        .text_color(rgb(theme::MUTED))
                        .child(kind.label()),
                )
                .child(
                    div()
                        .id(scroll_id)
                        .w_full()
                        .overflow_x_scroll()
                        .child(img(source).max_w_full()),
                )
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
    t.background = hex(theme::SURFACE);
    t.primary_color = hex(theme::PANEL_HOVER);
    t.primary_text_color = hex(theme::TEXT);
    t.primary_border_color = hex(theme::BORDER);
    t.line_color = hex(theme::MUTED);
    t.secondary_color = hex(theme::PANEL);
    t.tertiary_color = hex(theme::SURFACE);
    t.edge_label_background = hex(theme::SURFACE);
    t.cluster_background = hex(theme::PANEL);
    t.cluster_border = hex(theme::BORDER);
    t.sequence_actor_fill = hex(theme::PANEL_HOVER);
    t.sequence_actor_border = hex(theme::BORDER);
    t.sequence_actor_line = hex(theme::MUTED);
    t.sequence_note_fill = "#2d2a1f".to_string();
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

fn hex(c: u32) -> String {
    format!("#{c:06x}")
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
    if inline.runs.is_empty() {
        sel(next_id(seed, id), text).into_any_element()
    } else {
        sel_styled(next_id(seed, id), text, inline.runs.clone()).into_any_element()
    }
}
