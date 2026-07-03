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

/// Regression: a *tight* list item whose first inline is `**bold**` (no
/// `Paragraph` wrapper from pulldown-cmark) must not be mistaken for an
/// unknown block container — doing so dropped the item's text and drained
/// every block after it (KAN-872 task detail rendered as a lone bullet).
fn block_texts(blocks: &[Block]) -> Vec<String> {
    let mut out = Vec::new();
    for b in blocks {
        match b {
            Block::Heading { inline, .. } | Block::Paragraph(inline) => {
                out.push(inline.text.clone())
            }
            Block::Quote(bs) => out.extend(block_texts(bs)),
            Block::List { items, .. } => {
                for item in items {
                    out.extend(block_texts(item));
                }
            }
            _ => {}
        }
    }
    out
}

#[test]
fn tight_list_item_starting_with_bold_keeps_text_and_following_blocks() {
    let src = "# Codebase audit\n\
               - **AccountConfig (Pydantic)** accounts/types.py:349; more text.\n  \
               - `enable_notifications: bool` already daily.\n\
               - **Sale hook** signals.py:623 second item.\n\n\
               # Acceptance criteria\n\nfinal paragraph survives.";
    let blocks = parse(src);
    let texts = block_texts(&blocks).join("\n");

    // Lead bold text of the first item is preserved (was dropped by the bug).
    assert!(
        texts.contains("AccountConfig (Pydantic) accounts/types.py:349; more text."),
        "missing first item lead text; got:\n{texts}"
    );
    assert!(
        texts.contains("enable_notifications: bool"),
        "missing nested child"
    );
    assert!(texts.contains("Sale hook"), "missing second item");
    // Everything after the list must still render (was drained by the bug).
    assert!(
        texts.contains("Acceptance criteria"),
        "heading after list dropped"
    );
    assert!(
        texts.contains("final paragraph survives."),
        "trailing block dropped"
    );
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

/// The state diagram that rendered badly under the old `mermaid-rs` engine
/// (overlapping edge labels) must render through `merman` to valid SVG, with
/// native `<text>` labels (no `<foreignObject>`, which resvg can't rasterize)
/// and our themed text color applied.
#[test]
fn renders_state_diagram_to_svg() {
    let svg = render_mermaid_svg(
        "stateDiagram-v2\n    \
         [*] --> Unread\n    \
         Unread --> Read: mark_read\n    \
         Read --> Unread: mark_unread\n    \
         Read --> Removed: delete\n    \
         Removed --> [*]",
    )
    .expect("state diagram should render");

    assert!(svg.contains("<svg"), "expected an SVG document, got: {svg}");
    assert!(
        !svg.contains("<foreignObject"),
        "labels must be native SVG text, not foreignObject: {svg}"
    );
    // The three transition labels survive as text content.
    for label in ["mark_read", "mark_unread", "delete"] {
        assert!(svg.contains(label), "missing transition label {label}");
    }
    // No white background rectangle — the card must show through.
    assert!(
        !svg.contains("background-color:white"),
        "root <svg> still paints a white background: {svg}"
    );
    // Our themed light text color is injected as `!important`.
    assert!(
        svg.contains(&format!("fill: {} !important", hex(theme::TEXT))),
        "themed text color not injected"
    );
    // Real state nodes get cycled per-node accent classes (Zed-style), and
    // the accent CSS is injected. The generic `.node` fill rule that would
    // beat the accents under usvg's cascade must be absent for graphs.
    assert!(
        svg.contains("warren-accent-0") && svg.contains("warren-accent-1"),
        "state nodes not tagged with accent classes"
    );
    assert!(
        svg.contains(".warren-accent-0 rect"),
        "accent CSS not injected"
    );
    assert!(
        !svg.contains(".node rect, .node path"),
        "generic node-fill rule present for an accented graph; it beats accents in usvg"
    );
}

#[test]
fn sequence_diagram_is_not_accented() {
    // Sequence isn't a node-graph: it keeps the flat themed node fill and
    // gets no accent classes.
    let svg = render_mermaid_svg("sequenceDiagram\n    Alice->>Bob: Hi\n    Bob-->>Alice: Yo")
        .expect("sequence should render");
    assert!(
        !svg.contains("warren-accent-"),
        "sequence must not be accented"
    );
    assert!(
        svg.contains(".node rect, .node path"),
        "non-accented diagram lost its base node fill"
    );
}

#[test]
fn strip_svg_background_removes_only_the_bg_declaration() {
    let svg = r#"<svg id="x" style="max-width:106px;background-color:white" class="s"><g/></svg>"#;
    let out = strip_svg_background(svg);
    assert!(!out.contains("background-color"), "bg not stripped: {out}");
    assert!(
        out.contains("max-width:106px"),
        "clobbered other style: {out}"
    );
    assert!(out.contains(r#"class="s""#), "clobbered later attrs: {out}");
}
