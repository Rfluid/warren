use super::*;

impl Inline {
    /// Append `s`; if `style` is set, record a run covering exactly that segment.
    pub(super) fn push(
        &mut self,
        s: &str,
        style: Option<HighlightStyle>,
        link: Option<SharedString>,
    ) {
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

    pub(super) fn char_len(&self) -> usize {
        self.text.chars().count()
    }

    /// Truncate to `max` chars with an ellipsis, clamping/dropping runs that fall
    /// past the cut (used only when one block alone overflows the collapse budget).
    pub(super) fn truncated(&self, max: usize) -> Inline {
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

pub(super) fn hsla(c: u32) -> Hsla {
    rgb(c).into()
}

/// Combine the active stack into one highlight (leaving `color: None` so plain
/// runs keep the parent's color). Returns `None` when nothing is active.
pub(super) fn active_style(stack: &[Sty]) -> Option<HighlightStyle> {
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

pub(super) fn active_link(stack: &[Sty]) -> Option<SharedString> {
    stack.iter().rev().find_map(|style| match style {
        Sty::Link(url) => Some(url.clone()),
        _ => None,
    })
}

/// Inline `code` run: a subtle chip behind the glyphs (GPUI can't swap font
/// family per run, so background + tint carries the "code" affordance).
pub(super) fn code_run() -> HighlightStyle {
    HighlightStyle {
        background_color: Some(hsla(theme::PANEL_HOVER)),
        color: Some(hsla(theme::GATE)),
        ..Default::default()
    }
}
