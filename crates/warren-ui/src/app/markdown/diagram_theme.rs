use super::*;

/// Accent hues cycled across nodes (Tokyo-Night palette). The node fill is this
/// hue blended over `DIAGRAM_NODE` so the box reads as distinctly colored (like
/// Zed's player-color accents); the border is the full-strength hue.
const NODE_ACCENTS: &[u32] = &[
    theme::ACCENT,  // blue
    theme::GATE,    // amber
    theme::OK,      // green
    theme::DANGER,  // pink
    theme::OUTWARD, // purple
    0x7dcfff,       // teal
];

/// Fraction of the accent hue mixed into the node fill (rest is `DIAGRAM_NODE`).
/// Enough to color the box without washing out the light label text.
const ACCENT_FILL_MIX: f32 = 0.28;

/// Blend `fg` over `bg` by `t` (0 = all `bg`, 1 = all `fg`), per RGB channel.
fn blend(fg: u32, bg: u32, t: f32) -> u32 {
    let ch = |shift: u32| {
        let f = ((fg >> shift) & 0xff) as f32;
        let b = ((bg >> shift) & 0xff) as f32;
        (b + (f - b) * t).round().clamp(0.0, 255.0) as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// Add a `warren-accent-N` class to each real node group, cycling through the
/// palette in document order. merman emits node groups as `<g class="node …">`;
/// its foreignObject fallback groups start with a `data-merman-foreignobject`
/// attribute instead, so matching `<g class="node ` hits only real nodes.
/// Start/end markers and fork/join bars are skipped so they keep the theme fill
/// (Zed leaves them uncolored too). [`node_accent_css`] styles the classes.
pub(super) fn tag_node_accents(svg: &str) -> String {
    const MARK: &str = "<g class=\"node ";
    let mut out = String::with_capacity(svg.len() + 64);
    let mut rest = svg;
    let mut idx = 0usize;
    while let Some(pos) = rest.find(MARK) {
        let insert_at = pos + MARK.len();
        let tag_end = rest[pos..].find('>').map(|e| pos + e).unwrap_or(rest.len());
        let tag = &rest[pos..tag_end];
        // Markers (`[*]` start/end) and fork/join bars carry these tokens and are
        // left to the theme, matching Zed.
        let is_marker = ["root_start", "root_end", "fork", "state-start", "state-end"]
            .iter()
            .any(|m| tag.contains(m));
        out.push_str(&rest[..insert_at]);
        if !is_marker {
            out.push_str("warren-accent-");
            out.push_str(&(idx % NODE_ACCENTS.len()).to_string());
            out.push(' ');
            idx += 1;
        }
        rest = &rest[insert_at..];
    }
    out.push_str(rest);
    out
}

/// Per-accent CSS, one rule per node group. usvg/resvg's cascade is
/// non-conformant — a generic `.node rect` rule beats `g.warren-accent-N rect`
/// regardless of specificity or source order — so [`mermaid_theme_css`] omits
/// its generic node-fill rule for accented graphs and lets these accent rules be
/// the only thing that fills node shapes. Each selector matches on its own (verified),
/// so with no competing `.node` rule the accent applies cleanly.
fn node_accent_css() -> String {
    let mut css = String::new();
    for (i, hue) in NODE_ACCENTS.iter().enumerate() {
        let fill = hex(blend(*hue, theme::DIAGRAM_NODE, ACCENT_FILL_MIX));
        let stroke = hex(*hue);
        css.push_str(&format!(
            ".warren-accent-{i} rect, .warren-accent-{i} polygon, \
             .warren-accent-{i} path, .warren-accent-{i} circle {{ \
             fill: {fill} !important; stroke: {stroke} !important; }}"
        ));
    }
    css
}

/// Drop the `background-color:<...>` declaration merman bakes into the root
/// `<svg>` `style` attribute (Mermaid's `base` theme hardcodes white). Without
/// this the diagram paints a white rectangle over Warren's card; removing it
/// lets the transparent SVG show the card through, matching Zed.
pub(super) fn strip_svg_background(svg: &str) -> String {
    let Some(tag_end) = svg.find('>') else {
        return svg.to_string();
    };
    let (open_tag, rest) = svg.split_at(tag_end);
    let Some(bg) = open_tag.find("background-color:") else {
        return svg.to_string();
    };
    // The declaration runs to the next `;` or the closing quote of the attr.
    let after = &open_tag[bg..];
    let decl_len = after
        .find([';', '"'])
        .map(|i| {
            if after.as_bytes()[i] == b';' {
                i + 1
            } else {
                i
            }
        })
        .unwrap_or(after.len());
    let mut out = String::with_capacity(svg.len());
    out.push_str(&open_tag[..bg]);
    out.push_str(&open_tag[bg + decl_len..]);
    out.push_str(rest);
    out
}

/// Inject a themed `<style>` block right after the opening `<svg>` tag. Every
/// rule is `!important`; since [`CssOverridePostprocessor::strip_existing_important`]
/// already dropped merman's own `!important`, ours always win regardless of
/// source order. Mirrors the selector set Zed drives in its (GPL) mermaid
/// adapter, themed to Warren's dark diagram palette. The Mermaid class names are
/// functional identifiers, not copied code.
pub(super) fn inject_theme_css(svg: &str, accented: bool) -> String {
    let Some(tag_end) = svg.find('>') else {
        return svg.to_string();
    };
    let mut css = mermaid_theme_css(accented);
    if accented {
        css.push_str(&node_accent_css());
    }
    let mut out = String::with_capacity(svg.len() + css.len() + 16);
    out.push_str(&svg[..=tag_end]);
    out.push_str("<style>");
    out.push_str(&css);
    out.push_str("</style>");
    out.push_str(&svg[tag_end + 1..]);
    out
}

/// The `!important` CSS injected into every Mermaid SVG. Colors come from
/// Warren's `theme` module; `transparent` fills let the card show through the
/// way Zed renders Mermaid (no inner rectangles).
///
/// When `accented`, the generic node-shape fill rule is omitted: for flowchart /
/// state diagrams [`node_accent_css`] fills each node per-accent, and a generic
/// `.node rect` rule here would (thanks to usvg's non-conformant cascade) beat
/// the accent rules. Non-accented diagrams (sequence, class, ER, …) keep it so
/// their nodes still get the flat themed fill.
fn mermaid_theme_css(accented: bool) -> String {
    let text = hex(theme::TEXT);
    let primary = hex(theme::DIAGRAM_NODE);
    let border = hex(theme::DIAGRAM_BORDER);
    let line = hex(theme::DIAGRAM_LINE);
    let panel = hex(theme::PANEL);
    let surface = hex(theme::SURFACE);
    let note_bg = hex(theme::SURFACE);
    let note_border = hex(theme::GATE);
    let font = format!("{}, monospace", theme::MONO_FONT);
    // Card shows through anywhere Mermaid's base theme would paint white.
    let bg = "transparent";

    // Flat node fill for non-accented diagrams only (see doc comment).
    let node_fill = if accented {
        String::new()
    } else {
        format!(
            ".node rect, .node path, .node polygon, .node circle, .label-container path, \
             .entityBox {{ fill: {primary} !important; stroke: {border} !important; }}"
        )
    };

    format!(
        "\
text, tspan, .nodeLabel, .edgeLabel, .label, .cluster-label {{ font-family: {font} !important; fill: {text} !important; color: {text} !important; }}\
{node_fill}\
.cluster rect, .statediagram-cluster rect {{ fill: {panel} !important; stroke: {border} !important; }}\
.statediagram-cluster.statediagram-cluster .inner {{ fill: {bg} !important; }}\
.statediagram-cluster.statediagram-cluster-alt .inner {{ fill: {panel} !important; }}\
g.stateGroup rect {{ fill: {primary} !important; stroke: {border} !important; }}\
g.stateGroup text, g.stateGroup .state-title, .stateLabel text, .statediagramTitleText {{ fill: {text} !important; }}\
.stateGroup .composit {{ fill: {bg} !important; }}\
.stateLabel .box {{ fill: {primary} !important; stroke: none !important; }}\
.node circle.state-start, .node .fork-join {{ fill: {line} !important; stroke: {line} !important; }}\
.node circle.state-end {{ fill: {border} !important; stroke: {bg} !important; }}\
.end-state-inner {{ fill: {bg} !important; }}\
.transition, .edgePaths path, .relationshipLine, .relation {{ stroke: {line} !important; fill: none !important; }}\
.marker, #statediagram-barbEnd, #arrowhead path, #crosshead path {{ fill: {line} !important; stroke: {line} !important; }}\
.edgeLabel rect, .edgeLabel .label rect, .labelBkg {{ fill: {surface} !important; background-color: {surface} !important; opacity: 1 !important; }}\
.edgeLabel, .edgeLabel p, .edgeLabel .label text, .statediagram .edgeLabel {{ fill: {text} !important; color: {text} !important; background-color: {surface} !important; }}\
.note, .state-note, .statediagram-note rect {{ fill: {note_bg} !important; stroke: {note_border} !important; }}\
.noteText, .noteText > tspan, .state-note text, .statediagram-note text {{ fill: {text} !important; }}\
.actor {{ fill: {primary} !important; stroke: {border} !important; }}\
.actor-line {{ stroke: {border} !important; }}\
text.actor > tspan, .labelText, .labelText > tspan, .messageText, .loopText, .loopText > tspan {{ fill: {text} !important; }}\
.messageLine0, .messageLine1 {{ stroke: {text} !important; }}\
.activation0, .activation1, .activation2 {{ fill: {panel} !important; stroke: {border} !important; }}\
.pieTitleText, .slice, .legend text {{ fill: {text} !important; }}\
.pieOuterCircle, .pieCircle {{ stroke: {border} !important; }}\
"
    )
}
