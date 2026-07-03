use super::*;

// ── see-more (block-granular) ─────────────────────────────────────────────────

impl Block {
    /// Plaintext length in chars (the see-more budget unit).
    pub(super) fn text_len(&self) -> usize {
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
pub(super) fn collapse(blocks: Vec<Block>, limit: usize) -> Vec<Block> {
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
pub(super) fn next_id(seed: usize, id: &mut usize) -> (&'static str, usize) {
    let n = *id;
    *id += 1;
    ("md", seed.wrapping_mul(4096).wrapping_add(n))
}

pub(super) fn render_block(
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

/// Monospace font for code/diagram text with a `monospace` generic fallback, so
/// the Zed-style `FiraCode Nerd Font Mono` is used when installed and any system
/// monospace otherwise (gpui resolves the family, then the fallback stack).
fn mono_font() -> Font {
    Font {
        family: theme::MONO_FONT.into(),
        features: FontFeatures::default(),
        fallbacks: Some(FontFallbacks::from_fonts(vec!["monospace".to_string()])),
        weight: FontWeight::default(),
        style: FontStyle::Normal,
    }
}

pub(super) fn render_code(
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
        .font(mono_font());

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
                .children(note.map(|n| {
                    let note_id = next_id(seed, id);
                    div().child(sel(note_id, n))
                }))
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
