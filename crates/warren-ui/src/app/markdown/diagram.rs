use super::*;

#[allow(clippy::too_many_arguments)]
pub(super) fn render_svg_diagram<F>(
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
                    // Center diagrams narrower than the card. `mx_auto` clamps to
                    // 0 when the image is wider than the viewport, so the left
                    // edge stays reachable by the horizontal scroll (never clips
                    // wide diagram titles).
                    .child(img(source).max_w_full().mx_auto())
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

/// Render Mermaid the way Zed does: through the `merman` crate (a headless 1:1
/// re-implementation of Mermaid). Earlier Warren used `mermaid-rs`, whose state
/// and flowchart layout overlapped edge labels with nodes; `merman` carries
/// Mermaid's real layout engine, so diagrams match what Zed/Mermaid produce.
///
/// We follow Zed's render setup: a vendored text measurer (deterministic sizing
/// without depending on system fonts) and merman's `resvg_safe` SVG pipeline,
/// which rewrites the constructs GPUI's usvg/resvg rasterizer can't handle
/// (HTML `<foreignObject>` labels, unsupported CSS, invalid attributes). The
/// `strip_existing_important` postprocessor drops merman's `!important`
/// declarations so the themed CSS we inject afterwards wins consistently.
///
/// merman's `themeVariables` only partially reach some diagram types (state
/// diagrams in particular still emit Mermaid's light `base` colors), and the
/// SVG root carries a hard `background-color:white`. So, exactly like Zed, we
/// don't trust the renderer's theming: we strip the root background and inject
/// our own `<style>` with `!important` rules for fonts, text, fills, and
/// backgrounds ([`inject_theme_css`]).
pub(super) fn render_mermaid_svg(code: &str) -> anyhow::Result<String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    // Unique element-id prefix per render so multiple diagrams on one page don't
    // collide on SVG ids (merman namespaces ids by this).
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let diagram_id = format!("warren-mermaid-{}", COUNTER.fetch_add(1, Ordering::Relaxed));

    let renderer = HeadlessRenderer::new()
        .with_site_config(merman_config())
        .with_vendored_text_measurer()
        .with_diagram_id(&diagram_id);
    let pipeline = SvgPipeline::resvg_safe()
        .with_postprocessor(CssOverridePostprocessor::strip_existing_important());

    let svg = renderer
        .render_svg_with_pipeline_sync(code, &pipeline)
        .map_err(|err| anyhow::anyhow!("merman render failed: {err}"))?
        .ok_or_else(|| anyhow::anyhow!("merman returned no SVG for the given input"))?;

    // Zed gives each graph node a distinct accent color (its GPL postprocess
    // cycles `zed-accent-N` classes over player colors); merman alone fills every
    // node flat. For flowcharts and state diagrams we do the same with our own
    // palette so the graph reads at a glance, matching how Warren rendered before
    // the merman switch.
    let accented = is_accent_graph(code);
    let svg = strip_svg_background(&svg);
    let svg = if accented {
        tag_node_accents(&svg)
    } else {
        svg
    };
    Ok(inject_theme_css(&svg, accented))
}

/// Node accents apply to the graph diagram types whose nodes read as distinct
/// boxes (flowchart + state). Other diagrams (sequence, pie, gantt, …) keep the
/// flat themed fill.
fn is_accent_graph(code: &str) -> bool {
    let first = code
        .trim_start()
        .split(|c: char| c.is_whitespace())
        .next()
        .unwrap_or("");
    matches!(
        first.to_ascii_lowercase().as_str(),
        "flowchart" | "graph" | "statediagram" | "statediagram-v2"
    )
}

pub(super) fn render_dot_svg(code: &str) -> anyhow::Result<String> {
    let node_fill = hex(theme::DIAGRAM_NODE);
    let node_border = hex(theme::DIAGRAM_BORDER);
    let text = hex(theme::TEXT);
    let line = hex(theme::DIAGRAM_LINE);
    // Graphviz *default* graph/node/edge attributes (`-G`/`-N`/`-E`), themed dark
    // to match the Mermaid diagrams. These are defaults, so any color the DOT
    // source sets explicitly still wins — same "theme what isn't authored" rule
    // as the Mermaid path. `bgcolor=transparent` lets the card show through.
    let args = [
        "-Tsvg".to_string(),
        "-Gbgcolor=transparent".to_string(),
        format!("-Gfontcolor={text}"),
        format!("-Gcolor={line}"),
        "-Nstyle=filled".to_string(),
        format!("-Nfillcolor={node_fill}"),
        format!("-Ncolor={node_border}"),
        format!("-Nfontcolor={text}"),
        format!("-Ecolor={line}"),
        format!("-Efontcolor={text}"),
    ];
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    render_command_svg(
        "dot",
        &args,
        code,
        "install Graphviz, e.g. `sudo apt install graphviz`",
    )
}

pub(super) fn render_plantuml_svg(code: &str) -> anyhow::Result<String> {
    render_command_svg(
        "plantuml",
        &["-tsvg", "-pipe"],
        code,
        "install PlantUML, e.g. `sudo apt install plantuml`",
    )
}

pub(super) fn render_vega_lite_svg(code: &str) -> anyhow::Result<String> {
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

/// Build merman's site config from Warren's dark diagram palette, mirroring
/// Zed's `to_merman_config` (Mermaid's `base` theme driven entirely by
/// `themeVariables`). Keeping the same keys Zed sets means our diagrams match
/// Zed's, themed to Warren's colors. `htmlLabels: false` forces native SVG
/// `<text>` labels (soft-wrapped via `<tspan>`) instead of `<foreignObject>`,
/// which resvg can't rasterize; the flowchart `padding` matches Zed's 16px.
fn merman_config() -> MermaidConfig {
    let text = hex(theme::TEXT);
    let primary = hex(theme::DIAGRAM_NODE);
    let primary_border = hex(theme::DIAGRAM_BORDER);
    let line = hex(theme::DIAGRAM_LINE);
    let panel = hex(theme::PANEL);
    let surface = hex(theme::SURFACE);
    // Monospace labels (Zed look); the vendored measurer falls back to a generic
    // metric, and resvg picks `FiraCode Nerd Font Mono` when present.
    let font = format!("{}, monospace", theme::MONO_FONT);

    let mut theme_vars = serde_json::json!({
        "primaryColor": primary,
        "primaryTextColor": text,
        "primaryBorderColor": primary_border,
        "lineColor": line,
        "secondaryColor": panel,
        "secondaryTextColor": text,
        "tertiaryColor": panel,
        "tertiaryTextColor": text,
        // No background fill — the SVG is transparent so the diagram card shows
        // through, the way Zed renders Mermaid (no inner rectangle).
        "background": "transparent",
        "mainBkg": primary,
        "nodeBorder": primary_border,
        "nodeTextColor": text,
        "clusterBkg": panel,
        "clusterBorder": primary_border,
        "titleColor": text,
        // SURFACE chip behind edge labels so lines don't bleed through the text.
        "edgeLabelBackground": surface,
        "textColor": text,
        "fontFamily": font,
        "noteBkgColor": surface,
        "noteBorderColor": hex(theme::GATE),
        "noteTextColor": text,
        "actorBkg": primary,
        "actorBorder": primary_border,
        "actorTextColor": text,
        "labelTextColor": text,
        "labelColor": text,
        "loopTextColor": text,
        "signalColor": text,
        "signalTextColor": text,
        "activationBkgColor": panel,
        "activationBorderColor": primary_border,
        "classText": text,
        "pieTitleTextColor": text,
        // Dark slice labels for contrast on the bright pie fills.
        "pieSectionTextColor": hex(theme::ON_ACCENT),
        "pieLegendTextColor": text,
        "pieStrokeColor": surface,
        "pieOuterStrokeColor": primary_border,
    });

    // Vivid, distinct pie/scale colors (read far better than the grays a
    // monochrome theme derives). Mermaid keys these as `pie1..pie12`.
    const PALETTE: &[u32] = &[
        theme::ACCENT,
        theme::OK,
        theme::OUTWARD,
        theme::GATE,
        theme::DANGER,
        0x7dcfff,
        0x73daca,
        0xff9e64,
        0x9d7cd8,
        0xb4f9f8,
        0x7aa2f7,
        0xbb9af7,
    ];
    if let Some(map) = theme_vars.as_object_mut() {
        for (i, color) in PALETTE.iter().enumerate() {
            map.insert(format!("pie{}", i + 1), hex(*color).into());
        }
    }

    MermaidConfig::from_value(serde_json::json!({
        "theme": "base",
        "darkMode": true,
        "fontFamily": font,
        // resvg can't rasterize HTML `<foreignObject>` labels, and the fallback
        // loses soft wrapping, so emit native SVG text. Nodes read the top-level
        // key; edges read `flowchart`.
        "htmlLabels": false,
        "flowchart": {
            "htmlLabels": false,
            "padding": 16,
        },
        "themeVariables": theme_vars,
    }))
}

fn diagram_key(kind: DiagramKind, code: &str) -> String {
    let key = DiagramCacheKey::new(kind, code);
    format!("{}:{}:{:016x}", kind.label(), key.len, key.hash)
}

pub(super) fn hex(c: u32) -> String {
    format!("#{c:06x}")
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) enum DiagramKind {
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

pub(super) fn diagram_kind(info: Option<&str>) -> Option<DiagramKind> {
    let lang = info?.split_whitespace().next()?.to_ascii_lowercase();
    match lang.as_str() {
        "mermaid" => Some(DiagramKind::Mermaid),
        "dot" | "graphviz" => Some(DiagramKind::Dot),
        "plantuml" | "puml" => Some(DiagramKind::PlantUml),
        "vega-lite" | "vegalite" | "vl" => Some(DiagramKind::VegaLite),
        _ => None,
    }
}

pub(super) fn is_supported_mermaid(source: &str) -> bool {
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
