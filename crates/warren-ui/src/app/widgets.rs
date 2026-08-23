use super::*;

/// The brand-tinted icon for an agent backend.
pub(super) fn agent_icon(kind: AgentKind, sz: f32) -> Svg {
    let color = match kind {
        AgentKind::ClaudeCode => theme::CLAUDE,
        AgentKind::Codex => theme::OPENAI,
        AgentKind::Custom => theme::MUTED,
    };

    svg()
        .path(kind.icon())
        .size(px(sz))
        .text_color(rgb(color))
        .flex_shrink_0()
}

/// A square SVG glyph inside a clickable box of side `box_px`. Shared core of
/// [`icon_ghost`] (outlined) and [`icon_button`] (filled).
fn icon_box(id: impl Into<ElementId>, icon: &'static str, fg: u32, box_px: f32) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(box_px))
        .rounded_md()
        .cursor_pointer()
        .child(
            svg()
                .path(icon)
                .size(px(15.))
                .text_color(rgb(fg))
                .flex_shrink_0(),
        )
}

/// A square *outlined* icon button (e.g. pause/resume/remove on schedules).
/// Same border + hover affordance as [`ghost`].
pub(super) fn icon_ghost(id: impl Into<ElementId>, icon: &'static str, fg: u32) -> Stateful<Div> {
    icon_box(id, icon, fg, 28.)
        .border_1()
        .border_color(rgb(theme::BORDER))
        .hover(|s| s.bg(rgb(theme::PANEL_HOVER)))
}

/// A square *filled* icon button (e.g. approve/reject on approvals). The glyph
/// is tinted `fg`, the box `fill` — same emphasis as [`button`].
pub(super) fn icon_button(
    id: impl Into<ElementId>,
    icon: &'static str,
    fill: u32,
    fg: u32,
) -> Stateful<Div> {
    icon_box(id, icon, fg, 28.).bg(rgb(fill))
}

/// A borderless icon button — just the glyph, with a subtle hover tint. Used
/// for the task expand/collapse chevron beside the id.
///
/// The hover refinement covers *both* the box tint and the glyph brightening in
/// one closure: GPUI's `hover` is a single slot, and calling it twice on the same
/// div trips a debug assert (and silently drops the first style in release).
pub(super) fn icon_plain(id: impl Into<ElementId>, icon: &'static str, fg: u32) -> Stateful<Div> {
    icon_box(id, icon, fg, 20.)
        .hover(|s| s.bg(rgb(theme::PANEL_HOVER)).text_color(rgb(theme::TEXT)))
}

/// A continuously-spinning loading glyph, sized to match an inline label. Used
/// as the refresh buttons' content while a reload is in flight.
pub(super) fn spinner(id: impl Into<ElementId>, fg: u32) -> impl IntoElement {
    svg()
        .path("icons/spinner.svg")
        .size(px(14.))
        .text_color(rgb(fg))
        .flex_shrink_0()
        .with_animation(
            id.into(),
            Animation::new(Duration::from_millis(900)).repeat(),
            |s, delta| {
                s.with_transformation(Transformation::rotate(radians(
                    delta * std::f32::consts::TAU,
                )))
            },
        )
}

// ---- small element helpers ---------------------------------------------------

/// A filled, clickable button base (caller attaches `.on_click`).
pub(super) fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    fill: u32,
    fg: u32,
) -> Stateful<Div> {
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(fill))
        .text_sm()
        .text_color(rgb(fg))
        .cursor_pointer()
        .child(label.into())
}

/// A subtle (outlined) clickable button base.
pub(super) fn ghost(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    fg: u32,
) -> Stateful<Div> {
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(rgb(theme::BORDER))
        .text_sm()
        .text_color(rgb(fg))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(theme::PANEL_HOVER)))
        .child(label.into())
}

/// A small status pill.
pub(super) fn chip(label: impl Into<SharedString>, fg: u32) -> Div {
    div()
        .px_2()
        .py(px(1.))
        .rounded_md()
        .bg(rgb(theme::PANEL))
        .text_xs()
        .text_color(rgb(fg))
        .child(label.into())
}

/// A [`chip`] whose label is selectable/copyable. Use for chips that carry
/// content worth copying (a schedule's period/spec); keep the bare [`chip`] for
/// transient status (counts, "paused", "next …").
pub(super) fn sel_chip(id: impl Into<ElementId>, label: impl Into<SharedString>, fg: u32) -> Div {
    div()
        .px_2()
        .py(px(1.))
        .rounded_md()
        .bg(rgb(theme::PANEL))
        .text_xs()
        .text_color(rgb(fg))
        .child(sel(id, label))
}

pub(super) fn markdown_mode_toggle(
    id: impl Into<ElementId>,
    key: String,
    raw: bool,
    cx: &mut Context<Warren>,
) -> Stateful<Div> {
    icon_plain(
        id,
        if raw {
            "icons/eye_off.svg"
        } else {
            "icons/eye.svg"
        },
        theme::MUTED,
    )
    .on_click(cx.listener(move |this, _, _, cx| {
        this.state.set_markdown_raw(key.clone(), !raw);
        cx.notify();
    }))
}

fn markdown_diagram_mode_toggle(
    id: impl Into<ElementId>,
    key: String,
    raw: bool,
    cx: &mut Context<Warren>,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .p_0p5()
        .rounded_md()
        .bg(rgb(theme::PANEL_HOVER))
        .border_1()
        .border_color(rgb(theme::BORDER))
        .child(
            div()
                .px_1()
                .py_0p5()
                .rounded_sm()
                .text_xs()
                .text_color(rgb(if raw { theme::MUTED } else { theme::TEXT }))
                .bg(rgb(if raw {
                    theme::PANEL_HOVER
                } else {
                    theme::SURFACE
                }))
                .child("Preview"),
        )
        .child(
            div()
                .px_1()
                .py_0p5()
                .rounded_sm()
                .text_xs()
                .text_color(rgb(if raw { theme::TEXT } else { theme::MUTED }))
                .bg(rgb(if raw {
                    theme::SURFACE
                } else {
                    theme::PANEL_HOVER
                }))
                .child("Code"),
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.state.set_markdown_diagram_raw(key.clone(), !raw);
            cx.notify();
        }))
}

pub(super) fn section_title(label: impl Into<SharedString>) -> Div {
    div()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::TEXT))
        .child(label.into())
}

pub(super) fn faint(label: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .text_color(rgb(theme::FAINT))
        .child(label.into())
}

pub(super) fn muted(label: impl Into<SharedString>) -> Div {
    div()
        .text_sm()
        .text_color(rgb(theme::MUTED))
        .child(label.into())
}

/// Selectable twins of [`muted`] / [`faint`]: identical styling, but the text
/// can be drag-selected and copied (copy-on-release). Reach for these for
/// agent-provided / copyable content — messages, reasons, summaries, ids,
/// commands — and keep the bare [`muted`] / [`faint`] for static chrome labels.
/// `id` must be unique among the parent's children (use `("kind", ix)` in
/// lists). See `docs/engineering/ui-selectable-text.md`.
pub(super) fn sel_muted(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Div {
    div()
        .text_sm()
        .text_color(rgb(theme::MUTED))
        .child(sel(id, text))
}

/// The faint variant is where ids, paths and `id · kind · command` metadata
/// lines live, so it uses identifier word rules: a double-click grabs the whole
/// token (`sched-4f2a`, `~/src/warren`, `claude --print`) instead of one
/// fragment between separators.
pub(super) fn sel_faint(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .text_color(rgb(theme::FAINT))
        .child(sel_ident(id, text))
}

/// [`sel_muted`] with identifier word rules — for a path or a shell command
/// rendered at body size.
pub(super) fn sel_muted_ident(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Div {
    div()
        .text_sm()
        .text_color(rgb(theme::MUTED))
        .child(sel_ident(id, text))
}

/// Case-insensitive substring filter: does any of `fields` contain `query`?
/// A blank query matches everything (so an empty search box shows the full list).
pub(super) fn matches_query(query: &str, fields: &[&str]) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    fields.iter().any(|f| f.to_lowercase().contains(&q))
}

pub(super) fn approval_matches(
    approval: &warren_types::ApprovalRequest,
    states: &[ApprovalState],
    query: &str,
) -> bool {
    (states.is_empty() || states.contains(&approval.state))
        && matches_query(
            query,
            &[
                &approval.actuator,
                approval.reason.as_deref().unwrap_or(""),
                approval.source.as_deref().unwrap_or(""),
                approval.draft.as_deref().unwrap_or(""),
                &format::payload_summary(approval),
                &approval.id,
                &format!("{:?}", approval.state),
            ],
        )
}

pub(super) fn task_matches(task: &warren_types::Task, states: &[TaskState], query: &str) -> bool {
    (states.is_empty() || states.contains(&task.state))
        && matches_query(query, &[&task.title, &task.detail, &task.id])
}

pub(super) fn brief_matches(
    brief: &warren_types::Brief,
    read_filters: &[FeedReadFilter],
    query: &str,
) -> bool {
    (read_filters.is_empty()
        || read_filters.iter().any(|filter| match filter {
            FeedReadFilter::Read => brief.read_at.is_some(),
            FeedReadFilter::Unread => brief.read_at.is_none(),
        }))
        && matches_query(
            query,
            &[&brief.title, &brief.body, &brief.tags.join(" "), &brief.id],
        )
}

pub(super) fn workflow_matches(workflow: &warren_types::Workflow, query: &str) -> bool {
    matches_query(
        query,
        &[
            &workflow.name,
            &workflow.command,
            &workflow.args.join(" "),
            &workflow.id,
        ],
    )
}

pub(super) fn schedule_matches(
    schedule: &warren_types::Schedule,
    workflow_name: &str,
    spec_label: &str,
    query: &str,
) -> bool {
    matches_query(
        query,
        &[&schedule.name, workflow_name, &schedule.id, spec_label],
    )
}

/// Toggle a multi-select filter: `None` is the "All" pill (clears the set);
/// `Some(v)` flips `v`'s membership (select if absent, deselect if present).
/// Empty `selected` means "All".
pub(super) fn toggle_filter<T: PartialEq>(selected: &mut Vec<T>, value: Option<T>) {
    match value {
        None => selected.clear(),
        Some(v) => match selected.iter().position(|x| *x == v) {
            Some(pos) => {
                selected.remove(pos);
            }
            None => selected.push(v),
        },
    }
}

/// A segmented status-filter row à la the Tasks pane: an "All" pill followed by
/// one pill per `options` entry. Multi-select: `selected` is the active set
/// (empty = All). Clicking a pill calls `set` with the chosen value (`None` for
/// "All", `Some(t)` to toggle that state) — pair it with [`toggle_filter`].
/// `id_prefix` namespaces the pill element ids.
pub(super) fn status_filter_row<T: Copy + PartialEq + 'static>(
    id_prefix: &'static str,
    selected: &[T],
    options: &[(&'static str, T)],
    set: impl Fn(&mut Warren, Option<T>, &mut Context<Warren>) + Clone + 'static,
    cx: &mut Context<Warren>,
) -> Div {
    // "All" (None) first, then one entry per option (Some).
    let mut entries: Vec<(&'static str, Option<T>)> = Vec::with_capacity(options.len() + 1);
    entries.push(("All", None));
    entries.extend(options.iter().map(|&(label, t)| (label, Some(t))));

    let pills = entries
        .into_iter()
        .enumerate()
        .map(|(ix, (label, value))| {
            // "All" is active only when nothing is selected; each state pill is
            // active when it's in the set.
            let active = match value {
                None => selected.is_empty(),
                Some(v) => selected.contains(&v),
            };
            let set = set.clone();
            div()
                .id((id_prefix, ix))
                .px_3()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .text_sm()
                .bg(rgb(if active { theme::ACCENT } else { theme::PANEL }))
                .text_color(rgb(if active {
                    theme::ON_ACCENT
                } else {
                    theme::MUTED
                }))
                .when(!active, |s| s.hover(|s| s.bg(rgb(theme::PANEL_HOVER))))
                .on_click(cx.listener(move |this, _, _, cx| {
                    set(this, value, cx);
                    cx.notify();
                }))
                .child(label)
        })
        .collect::<Vec<_>>();
    div().flex().flex_row().flex_wrap().gap_2().children(pills)
}

/// A full-width search box (live-filters the pane it sits above).
pub(super) fn search_box(input: &Entity<TextInput>) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .child(div().flex_1().min_w_0().child(input.clone()))
}

/// A labelled form field wrapping one `TextInput` entity.
pub(super) fn field(label: &str, input: &Entity<TextInput>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(faint(label.to_string()))
        .child(input.clone())
}

#[cfg(test)]
#[path = "widgets_tests.rs"]
mod tests;

/// A panel/card container.
pub(super) fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded_md()
        .bg(rgb(theme::PANEL))
        .border_1()
        .border_color(rgb(theme::BORDER))
}

// One over clippy's threshold since the autoscroll handle joined; every argument
// is a distinct render input and bundling them into a struct would only move the
// same list to the three call sites.
#[allow(clippy::too_many_arguments)]
pub(super) fn markdown_view(
    seed: usize,
    source: &str,
    raw: bool,
    expanded: bool,
    collapse_limit: usize,
    diagram_keys: std::collections::HashSet<String>,
    // The pane this body scrolls in, so a selection drag that reaches the edge
    // keeps going instead of stopping at the fold. See `AutoscrollScope`.
    scroll: ScrollHandle,
    cx: &mut Context<Warren>,
) -> Div {
    let _autoscroll = AutoscrollScope::new(scroll);
    let body = if raw {
        vec![markdown::render_source(seed, source)]
    } else {
        let rendered = markdown::render(
            seed,
            source,
            expanded,
            collapse_limit,
            &diagram_keys,
            &mut |key, showing_code| {
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                key.hash(&mut hasher);
                let id = hasher.finish();
                markdown_diagram_mode_toggle(("md-diagram", id), key, showing_code, cx)
                    .into_any_element()
            },
        );
        rendered.elements
    };

    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().flex().flex_col().gap_2().children(body))
}

pub(super) fn approval_state_color(s: ApprovalState) -> u32 {
    match s {
        ApprovalState::Pending => theme::GATE,
        ApprovalState::Approved | ApprovalState::Executed => theme::OK,
        ApprovalState::Rejected => theme::DANGER,
        ApprovalState::Forbidden => theme::FAINT,
    }
}
