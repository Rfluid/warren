use super::*;

// ── parsing ──────────────────────────────────────────────────────────────────

pub(super) fn parse(source: &str) -> Vec<Block> {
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
                // Inline content with no enclosing `Paragraph` — e.g. a *tight*
                // list item that begins with `**bold**`/`*em*`/`` `code` ``/a
                // link. pulldown-cmark omits the `Paragraph` wrapper in tight
                // lists, so the item's first event is an inline `Start`. Collect
                // it as a loose paragraph (handles the inline run + stops at the
                // next block/`End`) instead of mistaking it for a block container
                // and draining the rest of the document.
                _ if classify_start(tag).is_some() => {
                    out.push(Block::Paragraph(collect_inline_loose(ev, i)));
                }
                // Genuine unknown container (html block, …): drain and drop so
                // its `End` doesn't terminate us early.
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
pub(super) enum Sty {
    Bold,
    Italic,
    Strike,
    Link(SharedString),
    Other,
}

impl Sty {
    pub(super) fn same_kind(&self, other: &Sty) -> bool {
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
