//! GPUI desktop app — the real warren surface.
//!
//! Thin client over [`warren_core::Engine`]: the root [`Warren`] view holds an
//! [`AppState`] (which owns the engine) plus the `TextInput` entities that carry
//! typed text. Rendering reads `AppState`; clicks call its action methods and
//! `cx.notify()`. Layout: a workspace switcher sidebar, a tabbed main area
//! (Approvals / Tasks / Schedules / Sensors / Sync & Health), and a status bar.

mod format;
mod markdown;
mod selectable_text;
mod state;
mod text_input;
mod theme;

use std::hash::{Hash, Hasher};
use std::time::Duration;

use gpui::{
    actions, div, prelude::*, px, radians, rgb, size, svg, Animation, AnimationExt, AnyElement,
    App, Application, Bounds, ClipboardItem, Context, CursorStyle, Div, ElementId, Entity,
    Focusable, FontWeight, KeyBinding, MouseButton, MouseMoveEvent, SharedString, Stateful, Svg,
    TitlebarOptions, Transformation, Window, WindowBounds, WindowOptions,
};

use crate::updater::{self, UpdateInfo};
use selectable_text::sel;
use state::{AppState, CronField, CronMode, FeedReadFilter, LifecycleOp, Pane};
use text_input::{register_keybindings, TextInput};
use warren_types::{
    is_outward, AgentKind, ApprovalState, PromptDelivery, ScheduleSpec, SensorKind, TaskState,
};

/// Which form's agent override a pill picker writes to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AgentTarget {
    WorkflowForm,
    EditWorkflow,
    ScheduleForm,
}

/// Compiled-in assets (icons). Keyed by the paths in [`AgentKind::icon`].
struct Assets;

impl gpui::AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        macro_rules! icon {
            ($p:literal) => {
                Ok(Some(std::borrow::Cow::Borrowed(
                    &include_bytes!(concat!("../assets/", $p))[..],
                )))
            };
        }
        match path {
            "icons/claude.svg" => icon!("icons/claude.svg"),
            "icons/openai.svg" => icon!("icons/openai.svg"),
            "icons/pause.svg" => icon!("icons/pause.svg"),
            "icons/play.svg" => icon!("icons/play.svg"),
            "icons/trash.svg" => icon!("icons/trash.svg"),
            "icons/check.svg" => icon!("icons/check.svg"),
            "icons/copy.svg" => icon!("icons/copy.svg"),
            "icons/x.svg" => icon!("icons/x.svg"),
            "icons/pencil.svg" => icon!("icons/pencil.svg"),
            "icons/chevron-down.svg" => icon!("icons/chevron-down.svg"),
            "icons/chevron-up.svg" => icon!("icons/chevron-up.svg"),
            "icons/spinner.svg" => icon!("icons/spinner.svg"),
            "icons/refresh.svg" => icon!("icons/refresh.svg"),
            "icons/plus.svg" => icon!("icons/plus.svg"),
            "icons/eye.svg" => icon!("icons/eye.svg"),
            "icons/eye_off.svg" => icon!("icons/eye_off.svg"),
            _ => Ok(None),
        }
    }

    fn list(&self, _path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(vec![])
    }
}

/// The brand-tinted icon for an agent backend.
fn agent_icon(kind: AgentKind, sz: f32) -> Svg {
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
fn icon_ghost(id: impl Into<ElementId>, icon: &'static str, fg: u32) -> Stateful<Div> {
    icon_box(id, icon, fg, 28.)
        .border_1()
        .border_color(rgb(theme::BORDER))
        .hover(|s| s.bg(rgb(theme::PANEL_HOVER)))
}

/// A square *filled* icon button (e.g. approve/reject on approvals). The glyph
/// is tinted `fg`, the box `fill` — same emphasis as [`button`].
fn icon_button(id: impl Into<ElementId>, icon: &'static str, fill: u32, fg: u32) -> Stateful<Div> {
    icon_box(id, icon, fg, 28.).bg(rgb(fill))
}

/// A borderless icon button — just the glyph, with a subtle hover tint. Used
/// for the task expand/collapse chevron beside the id.
fn icon_plain(id: impl Into<ElementId>, icon: &'static str, fg: u32) -> Stateful<Div> {
    icon_box(id, icon, fg, 20.).hover(|s| s.text_color(rgb(theme::TEXT)))
}

/// A continuously-spinning loading glyph, sized to match an inline label. Used
/// as the refresh buttons' content while a reload is in flight.
fn spinner(id: impl Into<ElementId>, fg: u32) -> impl IntoElement {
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

actions!(warren, [Quit]);

/// Install a panic hook that appends the panic message + backtrace to
/// `logs/ui-panic.log` (and still prints to stderr). GPUI runs the UI on the
/// platform thread; an unhandled panic there tears the window down, so without
/// this a crash leaves no trace. Chains the previous hook.
fn install_panic_logger() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let bt = std::backtrace::Backtrace::force_capture();
        let line = format!("\n=== warren-ui panic ===\n{info}\n{bt}\n");
        let _ = std::fs::create_dir_all("logs");
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("logs/ui-panic.log")
        {
            use std::io::Write;
            let _ = f.write_all(line.as_bytes());
        }
        prev(info);
    }));
}

/// Work around an upstream GPUI / `zed-xim` crash on accented input.
///
/// Over the X Input Method bridge (XIM — used by IBus/fcitx), a committed
/// non-ASCII char arrives as a non-UTF-8 (Latin-1 / compound-text) byte and
/// `zed-xim` panics decoding it as UTF-8
/// (`compound_text_to_utf8(..).expect("Encoding Error")` at `client.rs:190`),
/// which tears the whole window down — so typing e.g. `ç` "closes the app".
/// Clearing `XMODIFIERS` makes GPUI skip the XIM bridge and fall back to its
/// built-in xkb/`xkbcommon` compose handling, which decodes accents and dead
/// keys correctly. Set `WARREN_KEEP_XIM=1` to keep XIM (e.g. for CJK input
/// methods), accepting the upstream crash risk until GPUI is upgraded.
#[cfg(target_os = "linux")]
fn disable_broken_xim() {
    if std::env::var_os("WARREN_KEEP_XIM").is_some() {
        return;
    }
    // SAFETY: called at the very top of `run`, before any X11 init or extra
    // threads are spawned, so there is no concurrent env access.
    unsafe {
        std::env::set_var("XMODIFIERS", "@im=none");
    }
}

/// Launch the desktop app. Validates the engine opens first (clean error rather
/// than a window-thread panic), then runs the GPUI event loop.
pub fn run() -> anyhow::Result<()> {
    // Must run before any X11/XIM initialization (i.e. before `Application`).
    #[cfg(target_os = "linux")]
    disable_broken_xim();

    // Surface engine-open errors here instead of inside the render thread.
    drop(warren_core::Engine::open_default()?);

    install_panic_logger();

    Application::new().with_assets(Assets).run(|cx: &mut App| {
        register_keybindings(cx);
        cx.bind_keys([KeyBinding::new("ctrl-q", Quit, None)]);
        cx.on_action(|_: &Quit, cx: &mut App| cx.quit());
        cx.activate(true);

        let bounds = Bounds::centered(None, size(px(1180.), px(780.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Warren".into()),
                    ..Default::default()
                }),
                // Set the window's app id → WM_CLASS (X11) / app_id (Wayland).
                // Must match the installed `.desktop` file basename (cargo-packager
                // names it `<main-binary>.desktop`, i.e. `warren-ui.desktop`) so the
                // desktop environment maps this running window back to that entry and
                // shows Warren's icon in the taskbar instead of the generic X icon.
                app_id: Some("warren-ui".into()),
                ..Default::default()
            },
            |_, cx| cx.new(Warren::new),
        )
        .expect("open warren window");
    });
    Ok(())
}

/// The root view: app state + one `TextInput` per form field / the draft editor.
struct Warren {
    state: AppState,

    /// Latest GitHub release, populated by a background fetch at startup. `None`
    /// = the check is pending, failed, or the local build is already current.
    /// Stays set after success; dismissing only writes the version to the
    /// registry, so re-rendering in the same session honours it without a flicker.
    update: Option<UpdateInfo>,

    // Add-workspace form.
    ws_id: Entity<TextInput>,
    ws_path: Entity<TextInput>,
    ws_name: Entity<TextInput>,
    ws_remote: Entity<TextInput>,

    // Add-agent form.
    agent_id: Entity<TextInput>,
    agent_name: Entity<TextInput>,
    agent_command: Entity<TextInput>,

    // Edit-agent form (id and kind are immutable, so only name + command).
    edit_agent_name: Entity<TextInput>,
    edit_agent_command: Entity<TextInput>,

    // Add-task form + ad-hoc agent prompt.
    task_title: Entity<TextInput>,
    task_detail: Entity<TextInput>,

    // Live-filter search boxes (Approvals / Tasks / Feed / Workflows / Schedules).
    appr_search: Entity<TextInput>,
    task_search: Entity<TextInput>,
    feed_search: Entity<TextInput>,
    wf_search: Entity<TextInput>,
    sched_search: Entity<TextInput>,

    // Add-workflow form + edit-workflow form.
    wf_name: Entity<TextInput>,
    wf_command: Entity<TextInput>,
    wf_args: Entity<TextInput>,
    edit_wf_name: Entity<TextInput>,
    edit_wf_command: Entity<TextInput>,
    edit_wf_args: Entity<TextInput>,

    // Add-schedule form.
    sched_name: Entity<TextInput>,
    sched_cron: Entity<TextInput>,

    // Bind-sensor form.
    sensor_scope: Entity<TextInput>,

    // Add-MCP-server form.
    mcp_id: Entity<TextInput>,
    mcp_command: Entity<TextInput>,
    mcp_tools: Entity<TextInput>,

    // Shared editor for the approval draft currently being edited.
    draft_editor: Entity<TextInput>,
}

impl Warren {
    fn new(cx: &mut Context<Self>) -> Self {
        let mk = |cx: &mut Context<Self>, ph: &'static str| cx.new(|cx| TextInput::new(cx, ph));
        // Soft-wrapping, auto-growing editors (Zed-like) for the long-text fields
        // where you write to the agent: task detail, schedule prompt, and the
        // outgoing draft. (min_lines, max_lines) bound the auto-height.
        let mk_multi = |cx: &mut Context<Self>, ph: &'static str, min: usize, max: usize| {
            cx.new(|cx| TextInput::multiline(cx, ph, min, max))
        };
        // Search boxes filter live: each keystroke notifies the box, and these
        // observers bubble that up so the root view re-renders the filtered list.
        let appr_search = mk(cx, "search approvals…");
        let task_search = mk(cx, "search tasks…");
        let feed_search = mk(cx, "search briefs…");
        let wf_search = mk(cx, "search workflows…");
        let sched_search = mk(cx, "search schedules…");
        for s in [
            &appr_search,
            &task_search,
            &feed_search,
            &wf_search,
            &sched_search,
        ] {
            cx.observe(s, |_, _, cx| cx.notify()).detach();
        }
        let state = AppState::new().expect("open warren engine");
        // Fire-and-forget release check. Skipped when the user muted the update
        // chip (`dismiss_all`) — that kill switch also skips the GitHub request.
        if !state.update_dismiss_all() {
            cx.spawn(async move |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move { updater::fetch_latest() })
                    .await;
                if let Ok(Some(info)) = result {
                    this.update(cx, |this, cx| {
                        this.update = Some(info);
                        cx.notify();
                    })
                    .ok();
                }
            })
            .detach();
        }
        Warren {
            state,
            update: None,
            ws_id: mk(cx, "id (e.g. work)"),
            ws_path: mk(cx, "/path/to/workspace/repo"),
            ws_name: mk(cx, "display name (optional)"),
            ws_remote: mk(cx, "git remote url (optional)"),
            agent_id: mk(cx, "id (e.g. claude)"),
            agent_name: mk(cx, "display name (optional)"),
            agent_command: mk(cx, "launch command (default: claude)"),
            edit_agent_name: mk(cx, "display name"),
            edit_agent_command: mk(cx, "launch command"),
            task_title: mk(cx, "task title"),
            task_detail: mk_multi(cx, "detail (optional)", 3, 10),
            appr_search,
            task_search,
            feed_search,
            wf_search,
            sched_search,
            wf_name: mk(cx, "name (e.g. nightly dep update)"),
            wf_command: mk_multi(cx, "prompt/command for the agent", 2, 8),
            wf_args: mk(cx, "extra agent flags (space-separated, optional)"),
            edit_wf_name: mk(cx, "name"),
            edit_wf_command: mk_multi(cx, "prompt/command for the agent", 2, 8),
            edit_wf_args: mk(cx, "extra agent flags (space-separated, optional)"),
            sched_name: mk(cx, "name (e.g. nightly dep update)"),
            sched_cron: mk(cx, "cron expression (e.g. 30 9 * * *)"),
            sensor_scope: mk(cx, "channel id / chat jid / JQL"),
            mcp_id: mk(cx, "id (e.g. whatsapp)"),
            mcp_command: mk(cx, "launch command (e.g. whatsapp-mcp)"),
            mcp_tools: mk(cx, "gated tools, comma-sep (e.g. send_message)"),
            draft_editor: mk_multi(cx, "edit the outgoing message…", 4, 16),
        }
    }
}

// ---- small element helpers ---------------------------------------------------

/// A filled, clickable button base (caller attaches `.on_click`).
fn button(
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
fn ghost(id: impl Into<ElementId>, label: impl Into<SharedString>, fg: u32) -> Stateful<Div> {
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
fn chip(label: impl Into<SharedString>, fg: u32) -> Div {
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
fn sel_chip(id: impl Into<ElementId>, label: impl Into<SharedString>, fg: u32) -> Div {
    div()
        .px_2()
        .py(px(1.))
        .rounded_md()
        .bg(rgb(theme::PANEL))
        .text_xs()
        .text_color(rgb(fg))
        .child(sel(id, label))
}

fn markdown_mode_toggle(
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

fn section_title(label: impl Into<SharedString>) -> Div {
    div()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::TEXT))
        .child(label.into())
}

fn faint(label: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .text_color(rgb(theme::FAINT))
        .child(label.into())
}

fn muted(label: impl Into<SharedString>) -> Div {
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
fn sel_muted(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Div {
    div()
        .text_sm()
        .text_color(rgb(theme::MUTED))
        .child(sel(id, text))
}

fn sel_faint(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .text_color(rgb(theme::FAINT))
        .child(sel(id, text))
}

/// Case-insensitive substring filter: does any of `fields` contain `query`?
/// A blank query matches everything (so an empty search box shows the full list).
fn matches_query(query: &str, fields: &[&str]) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    fields.iter().any(|f| f.to_lowercase().contains(&q))
}

/// Toggle a multi-select filter: `None` is the "All" pill (clears the set);
/// `Some(v)` flips `v`'s membership (select if absent, deselect if present).
/// Empty `selected` means "All".
fn toggle_filter<T: PartialEq>(selected: &mut Vec<T>, value: Option<T>) {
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
fn status_filter_row<T: Copy + PartialEq + 'static>(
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
fn search_box(input: &Entity<TextInput>) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .child(div().flex_1().min_w_0().child(input.clone()))
}

/// A labelled form field wrapping one `TextInput` entity.
fn field(label: &str, input: &Entity<TextInput>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(faint(label.to_string()))
        .child(input.clone())
}

/// A panel/card container.
fn card() -> Div {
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

fn markdown_view(
    seed: usize,
    source: &str,
    raw: bool,
    expanded: bool,
    collapse_limit: usize,
    diagram_keys: std::collections::HashSet<String>,
    cx: &mut Context<Warren>,
) -> Div {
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

fn approval_state_color(s: ApprovalState) -> u32 {
    match s {
        ApprovalState::Pending => theme::GATE,
        ApprovalState::Approved | ApprovalState::Executed => theme::OK,
        ApprovalState::Rejected => theme::DANGER,
        ApprovalState::Forbidden => theme::FAINT,
    }
}

impl Render for Warren {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let resizing = self.state.sidebar_resizing;
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(theme::BG))
            .text_color(rgb(theme::TEXT))
            .text_sm()
            .when(resizing, |d| {
                d.on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                    if this.state.sidebar_resizing {
                        this.state.set_sidebar_width(f32::from(ev.position.x));
                        cx.notify();
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.state.end_sidebar_resize();
                        cx.notify();
                    }),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_sidebar(cx))
                    .child(self.render_main(cx)),
            )
            .child(self.render_status_bar())
    }
}

impl Warren {
    /// Kick off a manual refresh with visible feedback: flip `refreshing` so the
    /// button shows a spinner this frame, then run the (synchronous) reload from
    /// a spawned task with a small floor so the spinner is actually perceptible.
    fn start_refresh(&mut self, cx: &mut Context<Self>) {
        if self.state.refreshing {
            return;
        }
        self.state.refreshing = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(400))
                .await;
            this.update(cx, |this, cx| {
                this.state.refresh();
                this.state.refreshing = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Kick off an integration lifecycle op with the same visible feedback the
    /// Refresh button gets: mark the op in-flight so its button shows a spinner
    /// this frame, then run the (blocking) op from a spawned task with a small
    /// floor so the spinner is perceptible. Re-clicks while busy are ignored.
    fn start_integration_op(&mut self, op: LifecycleOp, id: String, cx: &mut Context<Self>) {
        if self.state.inflight_integrations.contains_key(&id) {
            return;
        }
        self.state.inflight_integrations.insert(id.clone(), op);
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(400))
                .await;
            this.update(cx, |this, cx| {
                this.state.integration_op(op, id.clone());
                this.state.inflight_integrations.remove(&id);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// One integration lifecycle button with refresh-style in-flight feedback.
    /// While an op runs on this integration, the active op's button swaps in a
    /// spinner beside its label and the row's other buttons dim to inert — so
    /// every press lands with immediate, unambiguous feedback (cf. the Refresh
    /// button swapping its glyph for a spinner). `fill` is ignored when `ghosted`.
    #[allow(clippy::too_many_arguments)]
    fn int_button(
        &self,
        cx: &mut Context<Self>,
        id: &str,
        op: LifecycleOp,
        label: &'static str,
        ghosted: bool,
        fill: u32,
        fg: u32,
        inflight: Option<LifecycleOp>,
    ) -> AnyElement {
        let elem = SharedString::from(format!("int-{}-{}", op.slug(), id));
        let base = if ghosted {
            ghost(elem, label, fg)
        } else {
            button(elem, label, fill, fg)
        };
        match inflight {
            // This very op is running: keep the label, add a spinner, no click.
            Some(running) if running == op => base
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(spinner(
                    SharedString::from(format!("int-{}-{}-spin", op.slug(), id)),
                    fg,
                ))
                .into_any_element(),
            // Another op on this row is running: dim out and ignore clicks.
            Some(_) => base.opacity(0.4).cursor_default().into_any_element(),
            // Idle: wire the click through the spinner-aware launcher.
            None => {
                let id = id.to_string();
                base.on_click(cx.listener(move |this, _, _, cx| {
                    this.start_integration_op(op, id.clone(), cx);
                }))
                .into_any_element()
            }
        }
    }

    /// Whether the "Update available" header chip should render: there is
    /// fetched release info, the user hasn't muted updates, and they haven't
    /// already dismissed *this exact* version.
    fn show_update_button(&self) -> bool {
        let Some(info) = &self.update else {
            return false;
        };
        if self.state.update_dismiss_all() {
            return false;
        }
        !matches!(self.state.update_dismissed_version(), Some(v) if v == info.latest.to_string())
    }

    /// Persist a per-version dismissal so the chip stays hidden across relaunches
    /// for this release. A newer release re-shows it (the predicate compares
    /// strings). The `update` field is left set so the chip vanishes without a
    /// re-fetch this session.
    fn dismiss_update(&mut self, cx: &mut Context<Self>) {
        if let Some(info) = &self.update {
            let version = info.latest.to_string();
            self.state.dismiss_update(&version);
            cx.notify();
        }
    }

    /// The "Update available · vX.Y.Z | ×" chip in the header. A rounded
    /// container with two click targets split by a divider: the label opens the
    /// README's updating section, the trailing `×` dismisses this version.
    fn render_update_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(info) = &self.update else {
            return div().into_any_element();
        };
        let label = format!("Update available · v{}", info.latest);

        let label_btn = div()
            .id("update-open")
            .flex()
            .flex_row()
            .items_center()
            .px_2()
            .py_0p5()
            .rounded_l_md()
            .text_xs()
            .text_color(rgb(theme::TEXT))
            .hover(|d| d.bg(rgb(theme::PANEL_HOVER)))
            .child(SharedString::from(label))
            .on_click(
                cx.listener(|this, _, _, _| this.state.open_url(updater::UPDATE_INSTRUCTIONS_URL)),
            );

        let divider = div().w(px(1.)).h(px(14.)).bg(rgb(theme::BORDER));

        let dismiss_btn = div()
            .id("update-dismiss")
            .flex()
            .items_center()
            .justify_center()
            .h_full()
            .w(px(20.))
            .rounded_r_md()
            .text_xs()
            .text_color(rgb(theme::MUTED))
            .hover(|d| d.bg(rgb(theme::PANEL_HOVER)).text_color(rgb(theme::TEXT)))
            .child("×")
            .on_click(cx.listener(|this, _, _, cx| this.dismiss_update(cx)));

        div()
            .flex()
            .flex_row()
            .items_center()
            .rounded_md()
            .border_1()
            .border_color(rgb(theme::ACCENT))
            .bg(rgb(theme::PANEL))
            .child(label_btn)
            .child(divider)
            .child(dismiss_btn)
            .into_any_element()
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // Collapsed: a thin strip with just an expand button.
        if self.state.sidebar_collapsed {
            return div()
                .flex()
                .flex_col()
                .items_center()
                .w(px(44.))
                .flex_shrink_0()
                .h_full()
                .bg(rgb(theme::SURFACE))
                .border_r_1()
                .border_color(rgb(theme::BORDER))
                .py_3()
                .child(
                    ghost("sidebar-expand", "»", theme::ACCENT).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.state.toggle_sidebar();
                            cx.notify();
                        },
                    )),
                )
                .into_any_element();
        }

        let width = self.state.sidebar_width;
        let selected = self.state.selected.clone();
        let rows = self.state.workspaces.iter().enumerate().map(|(ix, w)| {
            let is_sel = selected.as_deref() == Some(w.id.as_str());
            let id_for_select = w.id.clone();
            let id_for_remove = w.id.clone();
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_1()
                .child(
                    div()
                        .id(("ws", ix))
                        .flex_1()
                        .px_2()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .bg(rgb(if is_sel { theme::PANEL } else { theme::SURFACE }))
                        .text_color(rgb(if is_sel { theme::ACCENT } else { theme::TEXT }))
                        .hover(|s| s.bg(rgb(theme::PANEL_HOVER)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.select(&id_for_select);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(sel(("ws-name", ix), w.display_name.clone())),
                                )
                                .child(sel_faint(
                                    ("ws-meta", ix),
                                    format!(
                                        "{} · {}",
                                        w.id,
                                        w.agent_ref.as_deref().unwrap_or("default")
                                    ),
                                )),
                        ),
                )
                .child(
                    ghost(("ws-rm", ix), "×", theme::DANGER).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.state.remove_workspace(id_for_remove.clone());
                            cx.notify();
                        },
                    )),
                )
        });

        let panel = div()
            .flex()
            .flex_col()
            .w(px(width))
            .flex_shrink_0()
            .h_full()
            .bg(rgb(theme::SURFACE))
            .child(
                div()
                    .p_3()
                    .flex()
                    .flex_row()
                    .items_start()
                    .justify_between()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(FontWeight::BOLD)
                                    .child("warren"),
                            )
                            .child(faint("local-first agent orchestrator")),
                    )
                    .child(
                        ghost("sidebar-collapse", "«", theme::MUTED).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.state.toggle_sidebar();
                                cx.notify();
                            },
                        )),
                    ),
            )
            .child(
                div()
                    .px_3()
                    .pb_2()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(faint("WORKSPACES"))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .id("ws-refresh")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(20.))
                                    .rounded_md()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(rgb(theme::PANEL_HOVER)))
                                    .child(if self.state.refreshing {
                                        spinner("ws-refresh-spin", theme::MUTED).into_any_element()
                                    } else {
                                        svg()
                                            .path("icons/refresh.svg")
                                            .size(px(15.))
                                            .text_color(rgb(theme::MUTED))
                                            .flex_shrink_0()
                                            .into_any_element()
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| this.start_refresh(cx))),
                            )
                            .child(
                                icon_plain(
                                    "ws-add-toggle",
                                    if self.state.workspace_form_open {
                                        "icons/x.svg"
                                    } else {
                                        "icons/plus.svg"
                                    },
                                    theme::ACCENT,
                                )
                                .hover(|s| s.bg(rgb(theme::PANEL_HOVER)))
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.state.workspace_form_open =
                                            !this.state.workspace_form_open;
                                        cx.notify();
                                    },
                                )),
                            ),
                    ),
            )
            .child(
                div()
                    .id("ws-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_2()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(rows)
                    .children(if self.state.workspaces.is_empty() {
                        Some(
                            div()
                                .p_2()
                                .child(muted("No workspaces yet. Click + to add one.")),
                        )
                    } else {
                        None
                    }),
            )
            .children(if self.state.workspace_form_open {
                Some(self.render_workspace_form(cx))
            } else {
                None
            });

        // A thin drag handle on the sidebar's right edge.
        let handle = div()
            .id("sidebar-resize")
            .w(px(5.))
            .flex_shrink_0()
            .h_full()
            .cursor(CursorStyle::ResizeLeftRight)
            .bg(rgb(if self.state.sidebar_resizing {
                theme::ACCENT
            } else {
                theme::BORDER
            }))
            .hover(|s| s.bg(rgb(theme::ACCENT)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.state.begin_sidebar_resize();
                    cx.notify();
                }),
            );

        div()
            .flex()
            .flex_row()
            .h_full()
            .flex_shrink_0()
            .child(panel)
            .child(handle)
            .into_any_element()
    }

    fn render_workspace_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        card()
            .m_2()
            .child(section_title("Add workspace"))
            .child(field("Id", &self.ws_id))
            .child(field("Folder", &self.ws_path))
            .child(field("Name", &self.ws_name))
            .child(field("Git remote", &self.ws_remote))
            .child(self.render_ws_agent_picker(cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        button("ws-create", "Create", theme::ACCENT, theme::ON_ACCENT).on_click(
                            cx.listener(|this, _, _, cx| {
                                let id = this.ws_id.read(cx).content();
                                let path = this.ws_path.read(cx).content();
                                let name = this.ws_name.read(cx).content();
                                let remote = this.ws_remote.read(cx).content();
                                this.state.add_workspace(id, path, name, remote);
                                if !this.state.status_is_error {
                                    for f in
                                        [&this.ws_id, &this.ws_path, &this.ws_name, &this.ws_remote]
                                    {
                                        f.update(cx, |i, cx| i.clear(cx));
                                    }
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ghost("ws-cancel", "Cancel", theme::MUTED).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.state.workspace_form_open = false;
                                cx.notify();
                            },
                        )),
                    ),
            )
    }

    /// Agent selector inside the add-workspace form (defaults to the default agent).
    fn render_ws_agent_picker(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.state.ws_form_agent.clone();
        let pills: Vec<AnyElement> = self
            .state
            .agents
            .iter()
            .enumerate()
            .map(|(ix, a)| {
                let is_sel = selected.as_deref() == Some(a.id.as_str());
                let id = a.id.clone();
                div()
                    .id(("ws-agent", ix))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .border_1()
                    .border_color(rgb(if is_sel { theme::ACCENT } else { theme::BORDER }))
                    .bg(rgb(if is_sel {
                        theme::PANEL_HOVER
                    } else {
                        theme::PANEL
                    }))
                    .hover(|s| s.bg(rgb(theme::PANEL_HOVER)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.ws_form_agent = Some(id.clone());
                        cx.notify();
                    }))
                    .child(agent_icon(a.kind, 16.))
                    .child(div().text_sm().child(a.display_name.clone()))
                    .into_any_element()
            })
            .collect();

        let body = if pills.is_empty() {
            faint("No agents — add one in the Agents tab.").into_any_element()
        } else {
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .children(pills)
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(faint("Agent"))
            .child(body)
    }

    fn render_main(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(self.render_topbar(cx))
            .child(
                div()
                    .id("pane")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_4()
                    .child(self.render_pane(cx)),
            )
    }

    fn render_topbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let header = match self.state.current() {
            Some(w) => div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(sel("topbar-ws-name", w.display_name.clone())),
                )
                .child(sel_faint(
                    "topbar-ws-meta",
                    format!(
                        "{} · agent {} · {}",
                        w.repo_path,
                        w.agent_ref.as_deref().unwrap_or("default"),
                        w.git_remote.clone().unwrap_or_else(|| "no remote".into())
                    ),
                )),
            None => div().child(muted("No workspace selected")),
        };

        // Build the update chip before `tabs` (whose lazy map closure borrows
        // `cx`) so its `cx.listener`s don't overlap that borrow.
        let update_chip = self
            .show_update_button()
            .then(|| self.render_update_button(cx));

        let tabs = Pane::ALL.iter().map(|p| {
            let p = *p;
            let selected = self.state.pane == p;
            let count = self.pane_badge(p);
            let label = if let Some(n) = count {
                format!("{} {}", p.label(), n)
            } else {
                p.label().to_string()
            };
            div()
                .id(p.label())
                .flex_shrink_0()
                .px_3()
                .py_1()
                .pb(px(6.))
                .cursor_pointer()
                .text_sm()
                .border_b_2()
                .border_color(rgb(if selected {
                    theme::ACCENT
                } else {
                    theme::SURFACE
                }))
                .text_color(rgb(if selected { theme::TEXT } else { theme::MUTED }))
                .rounded_t_md()
                .hover(|s| s.bg(rgb(theme::PANEL)).text_color(rgb(theme::TEXT)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.set_pane(p);
                    cx.notify();
                }))
                .child(label)
        });

        div()
            .flex()
            .flex_col()
            .gap_2()
            .px_4()
            .pt_3()
            .bg(rgb(theme::SURFACE))
            .border_b_1()
            .border_color(rgb(theme::BORDER))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_start()
                    .justify_between()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(header))
                    .children(update_chip)
                    .child(
                        ghost("ws-data-refresh", "", theme::MUTED)
                            .flex_shrink_0()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .child(if self.state.refreshing {
                                spinner("ws-data-refresh-spin", theme::MUTED).into_any_element()
                            } else {
                                div().child("↻").into_any_element()
                            })
                            .child("Refresh")
                            .on_click(cx.listener(|this, _, _, cx| this.start_refresh(cx))),
                    ),
            )
            .child(
                div()
                    .id("pane-tabs")
                    .flex()
                    .flex_row()
                    .gap_2()
                    .overflow_x_scroll()
                    .children(tabs),
            )
    }

    /// Optional count badge for a pane tab.
    fn pane_badge(&self, p: Pane) -> Option<usize> {
        let n = match p {
            Pane::Approvals => self
                .state
                .approvals
                .iter()
                .filter(|a| a.state == ApprovalState::Pending)
                .count(),
            Pane::Tasks => self.state.tasks.len(),
            Pane::Feed => self
                .state
                .briefs
                .iter()
                .filter(|b| b.read_at.is_none())
                .count(),
            Pane::Workflows => self.state.workflows.len(),
            Pane::Schedules => self.state.schedules.len(),
            Pane::Mcp => self.state.mcp_servers.len(),
            Pane::Integrations => self
                .state
                .integration_health
                .iter()
                .filter(|h| !h.healthy)
                .count(),
            Pane::Doctor => self
                .state
                .doctor_report
                .as_ref()
                .map(|r| {
                    r.checks
                        .iter()
                        .filter(|c| c.status != warren_types::CheckStatus::Ok)
                        .count()
                })
                .unwrap_or(0),
            Pane::Sensors => self.state.sensors.len(),
            Pane::Health => 0,
            Pane::Agents => self.state.agents.len(),
        };
        (n > 0).then_some(n)
    }

    fn render_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        // Agents are machine-global, so this pane works without any workspace.
        if self.state.pane == Pane::Agents {
            return self.render_agents(cx).into_any_element();
        }
        if !self.state.has_workspaces() {
            return card()
                .child(section_title("Welcome to warren"))
                .child(muted("Add a workspace from the sidebar (click +) to begin. A workspace is the isolation boundary: its own folder, agent, sensors, and approval policy."))
                .into_any_element();
        }
        match self.state.pane {
            Pane::Approvals => self.render_approvals(cx).into_any_element(),
            Pane::Tasks => self.render_tasks(cx).into_any_element(),
            Pane::Feed => self.render_feed(cx).into_any_element(),
            Pane::Workflows => self.render_workflows(cx).into_any_element(),
            Pane::Schedules => self.render_schedules(cx).into_any_element(),
            Pane::Mcp => self.render_mcp(cx).into_any_element(),
            Pane::Integrations => self.render_integrations(cx).into_any_element(),
            Pane::Doctor => self.render_doctor(cx).into_any_element(),
            Pane::Sensors => self.render_sensors(cx).into_any_element(),
            Pane::Health => self.render_health(cx).into_any_element(),
            Pane::Agents => self.render_agents(cx).into_any_element(),
        }
    }

    // ---- Agents ---------------------------------------------------------

    fn render_agents(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let form_open = self.state.agent_form_open;
        let editing = self.state.editing_agent_id.clone();
        let rows: Vec<AnyElement> = self
            .state
            .agents
            .iter()
            .enumerate()
            .map(|(ix, a)| {
                let is_default = a.is_default;
                let is_editing = editing.as_deref() == Some(a.id.as_str());
                let id_default = a.id.clone();
                let id_remove = a.id.clone();
                let id_edit = a.id.clone();
                card()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .child(agent_icon(a.kind, 22.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap_2()
                                            .child(div().font_weight(FontWeight::MEDIUM).child(
                                                sel(("ag-name", ix), a.display_name.clone()),
                                            ))
                                            .children(
                                                is_default.then(|| chip("default", theme::ACCENT)),
                                            ),
                                    )
                                    .child(sel_faint(
                                        ("ag-meta", ix),
                                        format!("{} · {} · `{}`", a.id, a.kind.label(), a.command),
                                    )),
                            )
                            .child(if is_editing {
                                div().into_any_element()
                            } else {
                                ghost(("ag-edit", ix), "Edit", theme::ACCENT)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        let (name, command) = this
                                            .state
                                            .agents
                                            .iter()
                                            .find(|x| x.id == id_edit)
                                            .map(|x| (x.display_name.clone(), x.command.clone()))
                                            .unwrap_or_default();
                                        this.state.begin_edit_agent(id_edit.clone());
                                        this.edit_agent_name
                                            .update(cx, |i, cx| i.set_content(name, cx));
                                        this.edit_agent_command
                                            .update(cx, |i, cx| i.set_content(command, cx));
                                        let h = this.edit_agent_name.read(cx).focus_handle(cx);
                                        window.focus(&h);
                                        cx.notify();
                                    }))
                                    .into_any_element()
                            })
                            .child(if is_default {
                                div().into_any_element()
                            } else {
                                ghost(("ag-default", ix), "Make default", theme::ACCENT)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.state.set_default_agent(id_default.clone());
                                        cx.notify();
                                    }))
                                    .into_any_element()
                            })
                            .child(
                                ghost(("ag-rm", ix), "×", theme::DANGER).on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.state.remove_agent(id_remove.clone());
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .children(is_editing.then(|| self.render_agent_edit_form(a.id.clone(), ix, cx)))
                    .into_any_element()
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(section_title("Agents"))
                    .child(
                        button("ag-add-toggle", if form_open { "Cancel" } else { "+ Add agent" }, theme::ACCENT, theme::ON_ACCENT)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.agent_form_open = !this.state.agent_form_open;
                                cx.notify();
                            })),
                    ),
            )
            .child(muted("An agent is the backend warren launches in a workspace: which tool and how. Claude Code, Codex, and Custom (any interactive or headless command) are supported."))
            .children(form_open.then(|| self.render_agent_form(cx)))
            .children(rows)
            .into_any_element()
    }

    fn render_agent_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // One clickable pill per supported backend kind.
        let current = self.state.agent_form_kind;
        let kind_pills = AgentKind::supported().iter().map(|k| {
            let k = *k;
            let selected = k == current;
            div()
                .id(("ag-kind", k as usize))
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .px_3()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .border_1()
                .border_color(rgb(if selected {
                    theme::ACCENT
                } else {
                    theme::BORDER
                }))
                .bg(rgb(if selected {
                    theme::PANEL_HOVER
                } else {
                    theme::PANEL
                }))
                .hover(|s| s.bg(rgb(theme::PANEL_HOVER)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.agent_form_kind = k;
                    cx.notify();
                }))
                .child(agent_icon(k, 16.))
                .child(div().text_sm().child(k.label()))
        });

        let is_custom = current == AgentKind::Custom;
        card()
            .child(section_title("Add agent"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(faint("Backend"))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .children(kind_pills),
                    ),
            )
            .child(field("Id", &self.agent_id))
            .child(field("Name", &self.agent_name))
            .child(field("Command", &self.agent_command))
            .children(is_custom.then(|| self.render_custom_launch_knobs(cx)))
            .child(
                button("ag-create", "Create", theme::ACCENT, theme::ON_ACCENT).on_click(
                    cx.listener(|this, _, _, cx| {
                        let id = this.agent_id.read(cx).content();
                        let name = this.agent_name.read(cx).content();
                        let command = this.agent_command.read(cx).content();
                        this.state.add_agent(id, name, command);
                        if !this.state.status_is_error {
                            for f in [&this.agent_id, &this.agent_name, &this.agent_command] {
                                f.update(cx, |i, cx| i.clear(cx));
                            }
                        }
                        cx.notify();
                    }),
                ),
            )
    }

    /// Launch knobs shown for a Custom agent: interactive vs headless, and how
    /// the prompt is delivered. Writes `agent_form_interactive`/`agent_form_prompt`.
    fn render_custom_launch_knobs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let interactive = self.state.agent_form_interactive;
        let seg = |id: &'static str,
                   label: &'static str,
                   active: bool,
                   set: bool,
                   cx: &mut Context<Self>| {
            div()
                .id(id)
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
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
                    this.state.agent_form_interactive = set;
                    cx.notify();
                }))
                .child(label)
        };

        let cur = self.state.agent_form_prompt.clone();
        let opts: [(&'static str, &'static str, PromptDelivery); 4] = [
            ("pd-pos", "Positional", PromptDelivery::Positional),
            ("pd-flag", "Flag (-p)", PromptDelivery::Flag("-p".into())),
            ("pd-stdin", "Stdin", PromptDelivery::Stdin),
            ("pd-env", "Env only", PromptDelivery::EnvOnly),
        ];
        let prompt_pills = opts
            .into_iter()
            .map(|(id, label, pd)| {
                let active = std::mem::discriminant(&cur) == std::mem::discriminant(&pd);
                div()
                    .id(id)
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
                        this.state.agent_form_prompt = pd.clone();
                        cx.notify();
                    }))
                    .child(label)
            })
            .collect::<Vec<_>>();

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(faint("Launch"))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .p(px(2.))
                            .rounded_md()
                            .bg(rgb(theme::PANEL))
                            .border_1()
                            .border_color(rgb(theme::BORDER))
                            .child(seg("ag-interactive", "Interactive", interactive, true, cx))
                            .child(seg("ag-headless", "Headless", !interactive, false, cx)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(faint("Prompt delivery"))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .children(prompt_pills),
                    ),
            )
    }

    /// Inline editor for an agent's name + command, rendered under its card
    /// while it is being edited. The id and kind are immutable.
    fn render_agent_edit_form(
        &self,
        id: String,
        ix: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_custom = self
            .state
            .agents
            .iter()
            .any(|a| a.id == id && a.kind == AgentKind::Custom);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .mt_1()
            .child(field("Name", &self.edit_agent_name))
            .child(field("Command", &self.edit_agent_command))
            .children(is_custom.then(|| self.render_custom_launch_knobs(cx)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        button(("ag-save", ix), "Save", theme::OK, theme::ON_ACCENT).on_click(
                            cx.listener(move |this, _, _, cx| {
                                let name = this.edit_agent_name.read(cx).content();
                                let command = this.edit_agent_command.read(cx).content();
                                this.state.update_agent(id.clone(), name, command);
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ghost(("ag-edit-cancel", ix), "Cancel", theme::MUTED).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.state.cancel_edit_agent();
                                cx.notify();
                            }),
                        ),
                    ),
            )
    }

    // ---- Approvals ------------------------------------------------------

    fn render_approvals(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let editing = self.state.editing_draft_id.clone();
        let query = self.appr_search.read(cx).content();
        let status_filter = &self.state.approval_status_filter;
        let rows = self
            .state
            .approvals
            .iter()
            .filter(|a| status_filter.is_empty() || status_filter.contains(&a.state))
            .filter(|a| {
                matches_query(
                    &query,
                    &[
                        &a.actuator,
                        a.reason.as_deref().unwrap_or(""),
                        a.source.as_deref().unwrap_or(""),
                        a.draft.as_deref().unwrap_or(""),
                        &format::payload_summary(a),
                        &a.id,
                        &format!("{:?}", a.state),
                    ],
                )
            })
            .enumerate()
            .map(|(ix, a)| {
                let outward = is_outward(&a.actuator);
                let pending = a.state == ApprovalState::Pending;
                let is_editing = editing.as_deref() == Some(a.id.as_str());

                let mut head: Vec<AnyElement> = vec![
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(sel(("appr-actuator", ix), a.actuator.clone()))
                        .into_any_element(),
                    chip(format!("{:?}", a.state), approval_state_color(a.state))
                        .into_any_element(),
                ];
                if outward {
                    head.push(chip("outward · always gated", theme::OUTWARD).into_any_element());
                }
                head.push(div().flex_1().into_any_element());
                head.push(faint(format::ago(a.created_at)).into_any_element());

                let mut body: Vec<AnyElement> = Vec::new();
                if let Some(reason) = &a.reason {
                    body.push(
                        sel_muted(("appr-why", ix), format!("why: {reason}")).into_any_element(),
                    );
                }
                if let Some(src) = &a.source {
                    body.push(
                        sel_faint(("appr-from", ix), format!("from: {src}")).into_any_element(),
                    );
                }
                let summary = format::payload_summary(a);
                if !summary.is_empty() {
                    body.push(sel_muted(("appr-summary", ix), summary).into_any_element());
                }

                // Draft + actions.
                let mut actions: Vec<AnyElement> = Vec::new();
                if outward {
                    if is_editing {
                        body.push(self.draft_editor.clone().into_any_element());
                        let id = a.id.clone();
                        actions.push(
                            button(("send", ix), "Send", theme::OK, theme::ON_ACCENT)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let text = this.draft_editor.read(cx).content();
                                    this.state.approve(id.clone(), Some(text));
                                    cx.notify();
                                }))
                                .into_any_element(),
                        );
                        let save_id = a.id.clone();
                        actions.push(
                            button(("save-draft", ix), "Save", theme::ACCENT, theme::ON_ACCENT)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let text = this.draft_editor.read(cx).content();
                                    this.state.save_draft_edit(save_id.clone(), text);
                                    cx.notify();
                                }))
                                .into_any_element(),
                        );
                        actions.push(
                            icon_ghost(("cancel-edit", ix), "icons/x.svg", theme::MUTED)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.cancel_edit_draft();
                                    cx.notify();
                                }))
                                .into_any_element(),
                        );
                    } else {
                        if let Some(d) = &a.draft {
                            body.push(
                                div()
                                    .p_2()
                                    .rounded_md()
                                    .bg(rgb(theme::BG))
                                    .text_color(rgb(theme::TEXT))
                                    .child(sel(("draft-view", ix), d.clone()))
                                    .into_any_element(),
                            );
                        }
                        if pending {
                            let edit_id = a.id.clone();
                            actions.push(
                                icon_ghost(("edit", ix), "icons/pencil.svg", theme::ACCENT)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        let draft = this
                                            .state
                                            .approvals
                                            .iter()
                                            .find(|x| x.id == edit_id)
                                            .and_then(|x| x.draft.clone())
                                            .unwrap_or_default();
                                        this.state.begin_edit_draft(edit_id.clone());
                                        this.draft_editor
                                            .update(cx, |i, cx| i.set_content(draft, cx));
                                        let h = this.draft_editor.read(cx).focus_handle(cx);
                                        window.focus(&h);
                                        cx.notify();
                                    }))
                                    .into_any_element(),
                            );
                        }
                    }
                }
                if pending && !is_editing {
                    let approve_id = a.id.clone();
                    actions.push(
                        icon_button(
                            ("approve", ix),
                            "icons/check.svg",
                            theme::OK,
                            theme::ON_ACCENT,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.approve(approve_id.clone(), None);
                            cx.notify();
                        }))
                        .into_any_element(),
                    );
                    let reject_id = a.id.clone();
                    actions.push(
                        icon_button(
                            ("reject", ix),
                            "icons/x.svg",
                            theme::DANGER,
                            theme::ON_ACCENT,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.reject(reject_id.clone());
                            cx.notify();
                        }))
                        .into_any_element(),
                    );
                }

                card()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .children(head),
                    )
                    .children(body)
                    .children(if actions.is_empty() {
                        None
                    } else {
                        Some(div().flex().flex_row().gap_2().mt_1().children(actions))
                    })
            })
            .collect::<Vec<_>>();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_title("Approval queue — the safety gate"))
            .child(muted(
                "Outward sends (*.send) always require your approval and can never be silent.",
            ))
            .child(search_box(&self.appr_search))
            .child(self.render_approval_status_filter(cx))
            .children(if rows.is_empty() {
                Some(card().child(muted(if self.state.approvals.is_empty() {
                    "Queue empty — nothing waiting on you."
                } else {
                    "No approvals match the filter."
                })))
            } else {
                None
            })
            .children(rows)
    }

    // ---- Tasks ----------------------------------------------------------

    fn render_tasks(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.task_search.read(cx).content();
        let status_filter = &self.state.task_status_filter;
        let rows = self
            .state
            .tasks
            .iter()
            .filter(|t| status_filter.is_empty() || status_filter.contains(&t.state))
            .filter(|t| matches_query(&query, &[&t.title, &t.detail, &t.id]))
            .enumerate()
            .map(|(ix, t)| {
                let trust_color = if t.auto { theme::MUTED } else { theme::GATE };
                let trust_label = if t.auto { "auto" } else { "checkpoint" };

                // State transition buttons.
                let mut actions: Vec<AnyElement> = Vec::new();
                let states = [
                    ("Open", TaskState::Open),
                    ("Doing", TaskState::InProgress),
                    ("Done", TaskState::Done),
                    ("Drop", TaskState::Dropped),
                ];
                for (si, (label, st)) in states.into_iter().enumerate() {
                    let current = t.state == st;
                    let id = t.id.clone();
                    actions.push(
                        ghost(
                            ("ts", ix * 10 + si),
                            label,
                            if current { theme::ACCENT } else { theme::MUTED },
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.set_task_state(id.clone(), st);
                            cx.notify();
                        }))
                        .into_any_element(),
                    );
                }
                let id = t.id.clone();
                let next_auto = !t.auto;
                actions.push(
                    ghost(
                        ("trust", ix),
                        if t.auto { "→ checkpoint" } else { "→ auto" },
                        theme::GATE,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.set_task_auto(id.clone(), next_auto);
                        cx.notify();
                    }))
                    .into_any_element(),
                );
                let id = t.id.clone();
                actions.push(
                    ghost(("task-del", ix), "Delete", theme::DANGER)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.delete_task(id.clone());
                            cx.notify();
                        }))
                        .into_any_element(),
                );

                // Detail renders as markdown, collapsed by default; a borderless
                // chevron beside the id toggles full text (task id in
                // `expanded_tasks`). Short details show whole, no chevron.
                const DETAIL_LIMIT: usize = 180;
                let expanded = self.state.expanded_tasks.contains(&t.id);
                let has_detail = !t.detail.is_empty();
                let long = has_detail && markdown::has_more(&t.detail, DETAIL_LIMIT);
                let md_key = format!("task:{}", t.id);
                let raw = self.state.raw_markdown.contains(&md_key);

                let mut head: Vec<AnyElement> = vec![
                    chip(format!("{:?}", t.state), theme::task_state_color(t.state))
                        .into_any_element(),
                    chip(trust_label, trust_color).into_any_element(),
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .child(sel(("task-title", ix), t.title.clone()))
                        .into_any_element(),
                    div().flex_1().into_any_element(),
                    sel_faint(("task-id", ix), t.id.clone()).into_any_element(),
                ];
                if has_detail {
                    head.push(
                        markdown_mode_toggle(("task-md-mode", ix), md_key.clone(), raw, cx)
                            .into_any_element(),
                    );
                }
                if long {
                    let id = t.id.clone();
                    head.push(
                        icon_plain(
                            ("task-expand", ix),
                            if expanded {
                                "icons/chevron-up.svg"
                            } else {
                                "icons/chevron-down.svg"
                            },
                            theme::MUTED,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.toggle_task_expanded(id.clone());
                            cx.notify();
                        }))
                        .into_any_element(),
                    );
                }

                let detail = has_detail.then(|| {
                    markdown_view(
                        ix,
                        &t.detail,
                        raw,
                        expanded,
                        DETAIL_LIMIT,
                        self.state.raw_markdown_diagrams.clone(),
                        cx,
                    )
                });

                card()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .children(head.drain(..)),
                    )
                    .children(detail)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_1()
                            .children(actions),
                    )
            })
            .collect::<Vec<_>>();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(section_title("Tasks"))
                    .child(
                        ghost(
                            "task-add-toggle",
                            if self.state.task_form_open {
                                "− New task"
                            } else {
                                "+ New task"
                            },
                            theme::ACCENT,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.task_form_open = !this.state.task_form_open;
                            cx.notify();
                        })),
                    ),
            )
            .children(if self.state.task_form_open {
                Some(self.render_task_form(cx))
            } else {
                None
            })
            // .child(self.render_agent_box(cx))
            .child(search_box(&self.task_search))
            .child(self.render_task_status_filter(cx))
            .children(if rows.is_empty() {
                Some(card().child(muted(if self.state.tasks.is_empty() {
                    "No tasks yet."
                } else {
                    "No tasks match the current filter."
                })))
            } else {
                None
            })
            .children(rows)
    }

    /// Status-filter pills for the Tasks pane (All + one per task state).
    fn render_task_status_filter(&self, cx: &mut Context<Self>) -> impl IntoElement {
        status_filter_row(
            "task-filter",
            &self.state.task_status_filter,
            &[
                ("Open", TaskState::Open),
                ("Doing", TaskState::InProgress),
                ("Done", TaskState::Done),
                ("Dropped", TaskState::Dropped),
            ],
            |this, st, _| toggle_filter(&mut this.state.task_status_filter, st),
            cx,
        )
    }

    /// Status-filter pills for the Approvals pane (All + one per approval state).
    fn render_approval_status_filter(&self, cx: &mut Context<Self>) -> impl IntoElement {
        status_filter_row(
            "appr-filter",
            &self.state.approval_status_filter,
            &[
                ("Pending", ApprovalState::Pending),
                ("Approved", ApprovalState::Approved),
                ("Executed", ApprovalState::Executed),
                ("Rejected", ApprovalState::Rejected),
                ("Forbidden", ApprovalState::Forbidden),
            ],
            |this, st, _| toggle_filter(&mut this.state.approval_status_filter, st),
            cx,
        )
    }

    /// Read/unread filter pills for the Feed pane (All + Read + Unread).
    fn render_feed_read_filter(&self, cx: &mut Context<Self>) -> impl IntoElement {
        status_filter_row(
            "feed-filter",
            &self.state.feed_read_filter,
            &[
                ("Unread", FeedReadFilter::Unread),
                ("Read", FeedReadFilter::Read),
            ],
            |this, f, _| toggle_filter(&mut this.state.feed_read_filter, f),
            cx,
        )
    }

    fn render_task_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let checkpoint = self.state.task_checkpoint;
        card()
            .child(section_title("New task"))
            .child(field("Title", &self.task_title))
            .child(field("Detail", &self.task_detail))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        ghost(
                            "task-trust",
                            if checkpoint {
                                "trust: checkpoint"
                            } else {
                                "trust: auto"
                            },
                            if checkpoint {
                                theme::GATE
                            } else {
                                theme::MUTED
                            },
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.task_checkpoint = !this.state.task_checkpoint;
                            cx.notify();
                        })),
                    )
                    .child(faint(
                        "checkpoint = this task's internal actions gate for approval",
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        button("task-create", "Create", theme::ACCENT, theme::ON_ACCENT).on_click(
                            cx.listener(|this, _, _, cx| {
                                let title = this.task_title.read(cx).content();
                                let detail = this.task_detail.read(cx).content();
                                let cp = this.state.task_checkpoint;
                                this.state.add_task(title, detail, cp);
                                if !this.state.status_is_error {
                                    this.task_title.update(cx, |i, cx| i.clear(cx));
                                    this.task_detail.update(cx, |i, cx| i.clear(cx));
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ghost("task-cancel", "Cancel", theme::MUTED).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.state.task_form_open = false;
                                cx.notify();
                            },
                        )),
                    ),
            )
    }

    #[allow(dead_code)]
    fn render_agent_box(&self, cx: &mut Context<Self>) -> Div {
        let open = self.state.agent_box_open;
        // Clickable header toggles the expanded body. Always shown.
        let header = div()
            .id("agent-box-toggle")
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.state.agent_box_open = !this.state.agent_box_open;
                cx.notify();
            }))
            .child(faint(if open { "▾" } else { "▸" }))
            .child(section_title("Talk to warren (interactive)"));

        if !open {
            return card().child(header);
        }

        let Some((path, command)) = self.state.workspace_launch() else {
            return card()
                .child(header)
                .child(muted("Select a workspace first."));
        };
        let path_copy = path.clone();
        let cmd_copy = command.clone();
        card()
            .child(header)
            .child(faint(
                "Open a terminal in the workspace folder and launch the agent yourself — \
                 you get a full interactive session (the .agent/ contract loads from cwd).",
            ))
            .child(faint("workspace folder"))
            .child(sel_muted("ws-launch-path", path.clone()))
            .child(faint("launch command (no -p flag = interactive)"))
            .child(sel_muted("ws-launch-cmd", command.clone()))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        button(
                            "ws-reveal",
                            "Reveal in file manager",
                            theme::ACCENT,
                            theme::ON_ACCENT,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.reveal_workspace();
                            cx.notify();
                        })),
                    )
                    .child(
                        ghost("ws-copy-cmd", "Copy command", theme::ACCENT).on_click(cx.listener(
                            move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(cmd_copy.clone()));
                                this.state.note("Launch command copied to clipboard");
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        ghost("ws-copy-path", "Copy path", theme::MUTED).on_click(cx.listener(
                            move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(path_copy.clone()));
                                this.state.note("Workspace path copied to clipboard");
                                cx.notify();
                            },
                        )),
                    ),
            )
    }

    // ---- Feed (read-only briefs) ---------------------------------------

    fn render_feed(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.feed_search.read(cx).content();
        let read_filter = &self.state.feed_read_filter;
        let rows =
            self.state
                .briefs
                .iter()
                .filter(|b| {
                    read_filter.is_empty()
                        || read_filter.iter().any(|f| match f {
                            FeedReadFilter::Read => b.read_at.is_some(),
                            FeedReadFilter::Unread => b.read_at.is_none(),
                        })
                })
                .filter(|b| matches_query(&query, &[&b.title, &b.body, &b.tags.join(" "), &b.id]))
                .enumerate()
                .map(|(ix, b)| {
                    let unread = b.read_at.is_none();

                    // Head: unread dot, title, tags, age, id, expand chevron.
                    let mut head: Vec<AnyElement> = Vec::new();
                    if unread {
                        head.push(chip("unread", theme::GATE).into_any_element());
                    }
                    head.push(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(sel(("brief-title", ix), b.title.clone()))
                            .into_any_element(),
                    );
                    for (ti, tag) in b.tags.iter().enumerate() {
                        head.push(
                            sel_chip(("brief-tag", ix * 100 + ti), tag.clone(), theme::ACCENT)
                                .into_any_element(),
                        );
                    }
                    head.push(div().flex_1().into_any_element());
                    head.push(faint(format::ago(b.created_at)).into_any_element());
                    head.push(sel_faint(("brief-id", ix), b.id.clone()).into_any_element());

                    // Body renders as markdown; collapsed by default with a
                    // chevron that toggles full text. Truncation is block-granular
                    // (see `markdown::render`) so it never cuts mid-syntax.
                    const BODY_LIMIT: usize = 240;
                    let expanded = self.state.expanded_briefs.contains(&b.id);
                    let body_has_more = markdown::has_more(&b.body, BODY_LIMIT);
                    let md_key = format!("brief:{}", b.id);
                    let raw = self.state.raw_markdown.contains(&md_key);
                    head.push(
                        markdown_mode_toggle(("brief-md-mode", ix), md_key.clone(), raw, cx)
                            .into_any_element(),
                    );
                    if body_has_more {
                        let id = b.id.clone();
                        head.push(
                            icon_plain(
                                ("brief-expand", ix),
                                if expanded {
                                    "icons/chevron-up.svg"
                                } else {
                                    "icons/chevron-down.svg"
                                },
                                theme::MUTED,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state.toggle_brief_expanded(id.clone());
                                cx.notify();
                            }))
                            .into_any_element(),
                        );
                    }

                    // Actions: mark read/unread toggle + two-step delete.
                    let read_id = b.id.clone();
                    let mut actions = div().flex().flex_row().items_center().gap_2().child(
                        ghost(
                            ("brief-read", ix),
                            if unread { "Mark read" } else { "Mark unread" },
                            theme::MUTED,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.set_brief_read(read_id.clone(), unread);
                            cx.notify();
                        })),
                    );
                    let armed = self.state.confirm_remove_brief.as_deref() == Some(b.id.as_str());
                    let arm_id = b.id.clone();
                    let cancel_id = b.id.clone();
                    let rm_id = b.id.clone();
                    if armed {
                        actions = actions
                            .child(faint("Remove?"))
                            .child(
                                icon_ghost(("brief-rm-ok", ix), "icons/check.svg", theme::DANGER)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.state.delete_brief(rm_id.clone());
                                        this.state.confirm_remove_brief = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                icon_ghost(("brief-rm-no", ix), "icons/x.svg", theme::MUTED)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.state.confirm_remove_brief.as_deref()
                                            == Some(cancel_id.as_str())
                                        {
                                            this.state.confirm_remove_brief = None;
                                        }
                                        cx.notify();
                                    })),
                            );
                    } else {
                        actions = actions.child(
                            icon_ghost(("brief-rm", ix), "icons/trash.svg", theme::DANGER)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state.confirm_remove_brief = Some(arm_id.clone());
                                    cx.notify();
                                })),
                        );
                    }

                    card()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .children(head),
                        )
                        .child(markdown_view(
                            ix,
                            &b.body,
                            raw,
                            expanded,
                            BODY_LIMIT,
                            self.state.raw_markdown_diagrams.clone(),
                            cx,
                        ))
                        .child(actions)
                })
                .collect::<Vec<_>>();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_title("Feed"))
            .child(muted(
                "Read-only briefs the agent posts for you — recaps, metrics summaries, digests. \
                 Nothing here acts; it is just for you to read.",
            ))
            .child(self.render_feed_read_filter(cx))
            .child(search_box(&self.feed_search))
            .children(if rows.is_empty() {
                Some(card().child(muted(if self.state.briefs.is_empty() {
                    "No briefs yet."
                } else {
                    "No briefs match the filter."
                })))
            } else {
                None
            })
            .children(rows)
    }

    // ---- Workflows ------------------------------------------------------

    fn render_workflows(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.wf_search.read(cx).content();
        let rows = self
            .state
            .workflows
            .iter()
            .filter(|w| matches_query(&query, &[&w.name, &w.command, &w.args.join(" "), &w.id]))
            .enumerate()
            .map(|(ix, w)| {
                // Editing this one? Swap the row for the inline edit form.
                if self.state.editing_workflow_id.as_deref() == Some(w.id.as_str()) {
                    return self.render_workflow_edit_form(cx).into_any_element();
                }
                let run_id = w.id.clone();
                let edit_id = w.id.clone();
                let edit_name = w.name.clone();
                let edit_cmd = w.command.clone();
                let edit_args = w.args.join(" ");
                let edit_agent = w.agent_ref.clone();
                let rm_id = w.id.clone();
                let armed = self.state.confirm_remove_workflow.as_deref() == Some(w.id.as_str());
                let arm_id = w.id.clone();
                let cancel_id = w.id.clone();
                let mut buttons =
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(ghost(("wf-run", ix), "Run now", theme::ACCENT).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.state.run_workflow(run_id.clone());
                                cx.notify();
                            }),
                        ))
                        .child(
                            icon_ghost(("wf-edit", ix), "icons/pencil.svg", theme::ACCENT)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state.editing_workflow_id = Some(edit_id.clone());
                                    this.state.edit_wf_agent = edit_agent.clone();
                                    this.edit_wf_name
                                        .update(cx, |i, cx| i.set_content(edit_name.clone(), cx));
                                    this.edit_wf_command
                                        .update(cx, |i, cx| i.set_content(edit_cmd.clone(), cx));
                                    this.edit_wf_args
                                        .update(cx, |i, cx| i.set_content(edit_args.clone(), cx));
                                    cx.notify();
                                })),
                        );
                if armed {
                    buttons = buttons
                        .child(faint("Remove?"))
                        .child(
                            icon_ghost(("wf-rm-ok", ix), "icons/check.svg", theme::DANGER)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state.remove_workflow(rm_id.clone());
                                    this.state.confirm_remove_workflow = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            icon_ghost(("wf-rm-no", ix), "icons/x.svg", theme::MUTED).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    if this.state.confirm_remove_workflow.as_deref()
                                        == Some(cancel_id.as_str())
                                    {
                                        this.state.confirm_remove_workflow = None;
                                    }
                                    cx.notify();
                                }),
                            ),
                        );
                } else {
                    buttons = buttons.child(
                        icon_ghost(("wf-rm", ix), "icons/trash.svg", theme::DANGER).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.state.confirm_remove_workflow = Some(arm_id.clone());
                                cx.notify();
                            }),
                        ),
                    );
                }
                // Prompt renders as markdown, collapsed by default; a chevron
                // beside the id toggles full text (workflow id in
                // `expanded_workflows`).
                const PROMPT_LIMIT: usize = 160;
                let expanded = self.state.expanded_workflows.contains(&w.id);
                let prompt_has_more = markdown::has_more(&w.command, PROMPT_LIMIT);
                let md_key = format!("workflow:{}", w.id);
                let raw = self.state.raw_markdown.contains(&md_key);
                let chevron = prompt_has_more.then(|| {
                    let id = w.id.clone();
                    icon_plain(
                        ("wf-expand", ix),
                        if expanded {
                            "icons/chevron-up.svg"
                        } else {
                            "icons/chevron-down.svg"
                        },
                        theme::MUTED,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.toggle_workflow_expanded(id.clone());
                        cx.notify();
                    }))
                });
                card()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(sel(("wf-name", ix), w.name.clone())),
                            )
                            .children(if w.args.is_empty() {
                                None
                            } else {
                                Some(sel_chip(("wf-args", ix), w.args.join(" "), theme::MUTED))
                            })
                            .children(
                                w.agent_ref
                                    .as_deref()
                                    .map(|a| chip(format!("agent: {a}"), theme::ACCENT)),
                            )
                            .child(div().flex_1())
                            .child(sel_faint(("wf-id", ix), w.id.clone()))
                            .child(markdown_mode_toggle(
                                ("workflow-md-mode", ix),
                                md_key.clone(),
                                raw,
                                cx,
                            ))
                            .children(chevron),
                    )
                    .child(markdown_view(
                        ix,
                        &w.command,
                        raw,
                        expanded,
                        PROMPT_LIMIT,
                        self.state.raw_markdown_diagrams.clone(),
                        cx,
                    ))
                    .child(buttons)
                    .into_any_element()
            })
            .collect::<Vec<_>>();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(section_title("Workflows"))
                    .child(
                        ghost(
                            "wf-add-toggle",
                            if self.state.workflow_form_open {
                                "−"
                            } else {
                                "+ Add"
                            },
                            theme::ACCENT,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.workflow_form_open = !this.state.workflow_form_open;
                            cx.notify();
                        })),
                    ),
            )
            .children(if self.state.workflow_form_open {
                Some(self.render_workflow_form(cx))
            } else {
                None
            })
            .child(search_box(&self.wf_search))
            .children(if rows.is_empty() {
                Some(card().child(muted(if self.state.workflows.is_empty() {
                    "No workflows."
                } else {
                    "No workflows match the search."
                })))
            } else {
                None
            })
            .children(rows)
    }

    fn render_workflow_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        card()
            .child(section_title("New workflow"))
            .child(field("Name", &self.wf_name))
            .child(field("Command", &self.wf_command))
            .child(field("Agent flags", &self.wf_args))
            .child(self.render_agent_override_picker(
                AgentTarget::WorkflowForm,
                "Workspace default",
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        button("wf-create", "Add", theme::ACCENT, theme::ON_ACCENT).on_click(
                            cx.listener(|this, _, _, cx| {
                                let name = this.wf_name.read(cx).content();
                                let command = this.wf_command.read(cx).content();
                                let args = this.wf_args.read(cx).content();
                                this.state.add_workflow(name, command, args);
                                if !this.state.status_is_error {
                                    this.wf_name.update(cx, |i, cx| i.clear(cx));
                                    this.wf_command.update(cx, |i, cx| i.clear(cx));
                                    this.wf_args.update(cx, |i, cx| i.clear(cx));
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ghost("wf-cancel", "Cancel", theme::MUTED).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.state.workflow_form_open = false;
                                cx.notify();
                            },
                        )),
                    ),
            )
    }

    fn render_workflow_edit_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        card()
            .child(section_title("Edit workflow"))
            .child(field("Name", &self.edit_wf_name))
            .child(field("Command", &self.edit_wf_command))
            .child(field("Agent flags", &self.edit_wf_args))
            .child(self.render_agent_override_picker(
                AgentTarget::EditWorkflow,
                "Workspace default",
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        button("wf-save", "Save", theme::ACCENT, theme::ON_ACCENT).on_click(
                            cx.listener(|this, _, _, cx| {
                                let Some(id) = this.state.editing_workflow_id.clone() else {
                                    return;
                                };
                                let name = this.edit_wf_name.read(cx).content();
                                let command = this.edit_wf_command.read(cx).content();
                                let args = this.edit_wf_args.read(cx).content();
                                this.state.update_workflow(id, name, command, args);
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ghost("wf-edit-cancel", "Cancel", theme::MUTED).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.state.editing_workflow_id = None;
                                cx.notify();
                            },
                        )),
                    ),
            )
    }

    // ---- Schedules ------------------------------------------------------

    fn render_schedules(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.sched_search.read(cx).content();
        let rows = self
            .state
            .schedules
            .iter()
            .filter(|s| {
                let wf = self.state.workflow_name(&s.workflow_id);
                let spec = format::spec_label(&s.spec);
                matches_query(&query, &[&s.name, &wf, &s.id, &spec])
            })
            .enumerate()
            .map(|(ix, s)| {
                let id = s.id.clone();
                let run_id = s.id.clone();
                let toggle_id = s.id.clone();
                let wake_id = s.id.clone();
                let enabled = s.enabled;
                let wake = s.wake;
                card()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(sel(("sched-name", ix), s.name.clone())),
                            )
                            .child(sel_chip(
                                ("sched-period", ix),
                                format::spec_label(&s.spec),
                                theme::ACCENT,
                            ))
                            .child(chip(
                                format!("next {}", format::next_run_label(s)),
                                theme::MUTED,
                            ))
                            .children(if !enabled {
                                Some(chip("paused", theme::GATE))
                            } else {
                                None
                            })
                            .children(
                                s.agent_ref
                                    .as_deref()
                                    .map(|a| chip(format!("agent: {a}"), theme::ACCENT)),
                            )
                            .children(if wake {
                                Some(chip("wake", theme::ACCENT))
                            } else {
                                None
                            })
                            .child(div().flex_1())
                            .child(sel_faint(("sched-id", ix), s.id.clone())),
                    )
                    .child(sel_muted(
                        ("sched-cmd", ix),
                        format!("▶ {}", self.state.workflow_name(&s.workflow_id)),
                    ))
                    .child(self.render_schedule_agent_row(&s.id, s.agent_ref.as_deref(), ix, cx))
                    .child({
                        // Remove is two-step: the trash icon arms a confirmation
                        // (state.confirm_remove_schedule), which swaps in a
                        // check/cancel pair. Pause/resume/remove are icon-only.
                        let armed =
                            self.state.confirm_remove_schedule.as_deref() == Some(s.id.as_str());
                        let arm_id = s.id.clone();
                        let cancel_id = s.id.clone();
                        let mut row = div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(ghost(("sched-run", ix), "Run now", theme::ACCENT).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.state.run_schedule(run_id.clone());
                                    cx.notify();
                                }),
                            ))
                            .child(
                                icon_ghost(
                                    ("sched-toggle", ix),
                                    if enabled {
                                        "icons/pause.svg"
                                    } else {
                                        "icons/play.svg"
                                    },
                                    theme::GATE,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.state
                                            .set_schedule_enabled(toggle_id.clone(), !enabled);
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                ghost(
                                    ("sched-wake", ix),
                                    if wake { "Wake: on" } else { "Wake: off" },
                                    if wake { theme::ACCENT } else { theme::MUTED },
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.state.set_schedule_wake(wake_id.clone(), !wake);
                                        cx.notify();
                                    },
                                )),
                            );
                        if armed {
                            row = row
                                .child(faint("Remove?"))
                                .child(
                                    icon_ghost(
                                        ("sched-rm-ok", ix),
                                        "icons/check.svg",
                                        theme::DANGER,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            this.state.remove_schedule(id.clone());
                                            this.state.confirm_remove_schedule = None;
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    icon_ghost(("sched-rm-no", ix), "icons/x.svg", theme::MUTED)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if this.state.confirm_remove_schedule.as_deref()
                                                == Some(cancel_id.as_str())
                                            {
                                                this.state.confirm_remove_schedule = None;
                                            }
                                            cx.notify();
                                        })),
                                );
                        } else {
                            row = row.child(
                                icon_ghost(("sched-rm", ix), "icons/trash.svg", theme::DANGER)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.state.confirm_remove_schedule = Some(arm_id.clone());
                                        cx.notify();
                                    })),
                            );
                        }
                        row
                    })
            })
            .collect::<Vec<_>>();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(section_title("Schedules"))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(ghost("tick-now", "Tick now", theme::ACCENT).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.state.tick();
                                    cx.notify();
                                }),
                            ))
                            .child(
                                ghost(
                                    "sched-add-toggle",
                                    if self.state.schedule_form_open {
                                        "−"
                                    } else {
                                        "+ Add"
                                    },
                                    theme::ACCENT,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.state.schedule_form_open =
                                            !this.state.schedule_form_open;
                                        cx.notify();
                                    },
                                )),
                            ),
                    ),
            )
            .children(if self.state.schedule_form_open {
                Some(self.render_schedule_form(cx))
            } else {
                None
            })
            .child(search_box(&self.sched_search))
            .children(if rows.is_empty() {
                Some(card().child(muted(if self.state.schedules.is_empty() {
                    "No schedules."
                } else {
                    "No schedules match the search."
                })))
            } else {
                None
            })
            .children(rows)
    }

    fn render_schedule_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        card()
            .child(section_title("New schedule"))
            .child(field("Name", &self.sched_name))
            .child(self.render_workflow_picker(cx))
            .child(self.render_agent_override_picker(
                AgentTarget::ScheduleForm,
                "Workflow's agent",
                cx,
            ))
            .child(self.render_cron_builder(cx))
            .child(self.render_wake_toggle(cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        button("sched-create", "Add", theme::ACCENT, theme::ON_ACCENT).on_click(
                            cx.listener(|this, _, _, cx| {
                                let name = this.sched_name.read(cx).content();
                                let workflow_id = this.state.schedule_workflow_id.clone();
                                let cron = this.effective_cron(cx);
                                let wake = this.state.schedule_wake;
                                this.state.add_schedule(name, workflow_id, cron, wake);
                                if !this.state.status_is_error {
                                    this.sched_name.update(cx, |i, cx| i.clear(cx));
                                    this.sched_cron.update(cx, |i, cx| i.clear(cx));
                                    this.state.schedule_wake = false;
                                    this.state.cron_builder = state::CronBuilder::default();
                                    this.state.schedule_workflow_id = None;
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ghost("sched-cancel", "Cancel", theme::MUTED).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.state.schedule_form_open = false;
                                cx.notify();
                            },
                        )),
                    ),
            )
    }

    /// Agent-override picker for the workflow/schedule forms. The first pill is
    /// the inherit default (None); the rest are one per registered agent. Writes
    /// the chosen `Option<agent id>` to the form field named by `target`.
    fn render_agent_override_picker(
        &self,
        target: AgentTarget,
        default_label: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let selected = match target {
            AgentTarget::WorkflowForm => self.state.wf_form_agent.clone(),
            AgentTarget::EditWorkflow => self.state.edit_wf_agent.clone(),
            AgentTarget::ScheduleForm => self.state.schedule_agent.clone(),
        };

        let set = move |this: &mut Self, value: Option<String>| match target {
            AgentTarget::WorkflowForm => this.state.wf_form_agent = value,
            AgentTarget::EditWorkflow => this.state.edit_wf_agent = value,
            AgentTarget::ScheduleForm => this.state.schedule_agent = value,
        };

        let pill = |id: ElementId,
                    label: AnyElement,
                    active: bool,
                    icon: Option<AnyElement>,
                    cx: &mut Context<Self>,
                    on_pick: Option<String>| {
            div()
                .id(id)
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .px_3()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .border_1()
                .border_color(rgb(if active { theme::ACCENT } else { theme::BORDER }))
                .bg(rgb(if active {
                    theme::PANEL_HOVER
                } else {
                    theme::PANEL
                }))
                .hover(|s| s.bg(rgb(theme::PANEL_HOVER)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    set(this, on_pick.clone());
                    cx.notify();
                }))
                .children(icon)
                .child(label)
        };

        let mut pills: Vec<AnyElement> = Vec::new();
        pills.push(
            pill(
                ("agov-default", 0usize).into(),
                div().text_sm().child(default_label).into_any_element(),
                selected.is_none(),
                None,
                cx,
                None,
            )
            .into_any_element(),
        );
        for (ix, a) in self.state.agents.iter().enumerate() {
            let active = selected.as_deref() == Some(a.id.as_str());
            pills.push(
                pill(
                    ("agov", ix + 1).into(),
                    div()
                        .text_sm()
                        .child(a.display_name.clone())
                        .into_any_element(),
                    active,
                    Some(agent_icon(a.kind, 16.).into_any_element()),
                    cx,
                    Some(a.id.clone()),
                )
                .into_any_element(),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(faint("Agent"))
            .child(div().flex().flex_row().flex_wrap().gap_2().children(pills))
    }

    /// Inline agent-override picker on a schedule row: picking a pill persists
    /// the change immediately via [`AppState::set_schedule_agent`]. The first
    /// pill clears the override (run with the workflow's agent).
    fn render_schedule_agent_row(
        &self,
        sched_id: &str,
        agent_ref: Option<&str>,
        ix: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut pills: Vec<AnyElement> = Vec::new();
        let cell = |id: ElementId,
                    label: AnyElement,
                    icon: Option<AnyElement>,
                    active: bool,
                    sched: String,
                    value: Option<String>,
                    cx: &mut Context<Self>| {
            div()
                .id(id)
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .px_2()
                .py(px(2.))
                .rounded_md()
                .cursor_pointer()
                .border_1()
                .border_color(rgb(if active { theme::ACCENT } else { theme::BORDER }))
                .bg(rgb(if active {
                    theme::PANEL_HOVER
                } else {
                    theme::PANEL
                }))
                .hover(|s| s.bg(rgb(theme::PANEL_HOVER)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state.set_schedule_agent(sched.clone(), value.clone());
                    cx.notify();
                }))
                .children(icon)
                .child(div().text_xs().child(label))
        };
        pills.push(
            cell(
                ("sched-ag-def", ix).into(),
                div().child("workflow's agent").into_any_element(),
                None,
                agent_ref.is_none(),
                sched_id.to_string(),
                None,
                cx,
            )
            .into_any_element(),
        );
        for (ai, a) in self.state.agents.iter().enumerate() {
            let active = agent_ref == Some(a.id.as_str());
            pills.push(
                cell(
                    ("sched-ag", ix * 100 + ai).into(),
                    div().child(a.display_name.clone()).into_any_element(),
                    Some(agent_icon(a.kind, 14.).into_any_element()),
                    active,
                    sched_id.to_string(),
                    Some(a.id.clone()),
                    cx,
                )
                .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_row()
            .items_center()
            .flex_wrap()
            .gap_1()
            .child(faint("agent"))
            .children(pills)
    }

    /// Workflow chooser for the schedule form: one selectable pill per workflow.
    fn render_workflow_picker(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.state.schedule_workflow_id.clone();
        let pills = self
            .state
            .workflows
            .iter()
            .enumerate()
            .map(|(ix, w)| {
                let active = selected.as_deref() == Some(w.id.as_str());
                let pick = w.id.clone();
                div()
                    .id(("wf-pick", ix))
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
                    .child(w.name.clone())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.schedule_workflow_id = Some(pick.clone());
                        cx.notify();
                    }))
            })
            .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(faint("Workflow"))
            .children(if self.state.workflows.is_empty() {
                Some(muted("No workflows yet — add one in the Workflows pane."))
            } else {
                None
            })
            .child(div().flex().flex_row().flex_wrap().gap_2().children(pills))
    }

    /// The cadence builder for the add-schedule form: a frequency picker plus
    /// the knobs that frequency reads, a plain-English summary, and a preview of
    /// the next real fire times — so a user never has to write cron by hand.
    /// `Custom` mode falls back to the raw cron text field for power users.
    fn render_cron_builder(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.state.cron_builder.mode;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(faint("Frequency"))
            .child(self.cron_mode_pills(cx))
            .child(self.cron_mode_controls(mode, cx))
            .child(self.cron_preview(cx))
    }

    /// The frequency-mode segmented pills (Every N min / Hourly / … / Custom).
    fn cron_mode_pills(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let modes = [
            (CronMode::Minutes, "Every N min"),
            (CronMode::Hourly, "Hourly"),
            (CronMode::Daily, "Daily"),
            (CronMode::Weekly, "Weekly"),
            (CronMode::Monthly, "Monthly"),
            (CronMode::Custom, "Custom"),
        ];
        let active = self.state.cron_builder.mode;
        let mut row = div().flex().flex_row().flex_wrap().gap_2();
        for (ix, (m, label)) in modes.into_iter().enumerate() {
            let on = active == m;
            row = row.child(
                div()
                    .id(("cron-mode", ix))
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .text_sm()
                    .border_1()
                    .border_color(rgb(if on { theme::ACCENT } else { theme::BORDER }))
                    .bg(rgb(if on { theme::PANEL_HOVER } else { theme::PANEL }))
                    .text_color(rgb(if on { theme::TEXT } else { theme::MUTED }))
                    .when(!on, |s| s.hover(|s| s.bg(rgb(theme::PANEL_HOVER))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.cron_builder.mode = m;
                        cx.notify();
                    }))
                    .child(label),
            );
        }
        row
    }

    /// The per-mode knobs: numeric steppers and (for Weekly) the day picker.
    /// `Custom` shows the raw cron field instead.
    fn cron_mode_controls(&self, mode: CronMode, cx: &mut Context<Self>) -> AnyElement {
        let row = || div().flex().flex_row().flex_wrap().gap_3().items_center();
        match mode {
            CronMode::Minutes => row()
                .child(self.cron_stepper(CronField::Interval, "Every N minutes", cx))
                .into_any_element(),
            CronMode::Hourly => row()
                .child(self.cron_stepper(CronField::Minute, "Minute", cx))
                .into_any_element(),
            CronMode::Daily => row()
                .child(self.cron_stepper(CronField::Hour, "Hour (UTC)", cx))
                .child(self.cron_stepper(CronField::Minute, "Minute", cx))
                .into_any_element(),
            CronMode::Weekly => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(self.cron_weekday_picker(cx))
                .child(
                    row()
                        .child(self.cron_stepper(CronField::Hour, "Hour (UTC)", cx))
                        .child(self.cron_stepper(CronField::Minute, "Minute", cx)),
                )
                .into_any_element(),
            CronMode::Monthly => row()
                .child(self.cron_stepper(CronField::Dom, "Day of month", cx))
                .child(self.cron_stepper(CronField::Hour, "Hour (UTC)", cx))
                .child(self.cron_stepper(CronField::Minute, "Minute", cx))
                .into_any_element(),
            CronMode::Custom => field("Cron (UTC)", &self.sched_cron).into_any_element(),
        }
    }

    /// A `− value +` numeric stepper bound to one [`CronField`], clamped to that
    /// field's range. Friendlier than free-typing numbers for a non-expert.
    fn cron_stepper(
        &self,
        cron_field: CronField,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let val = self.state.cron_builder.value(cron_field);
        let display = match cron_field {
            CronField::Hour | CronField::Minute => format!("{val:02}"),
            _ => val.to_string(),
        };
        let idx = cron_field as usize;
        div().flex().flex_col().gap_1().child(faint(label)).child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    ghost(("cron-dec", idx), "−", theme::TEXT).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.state.cron_builder.adjust(cron_field, -1);
                            cx.notify();
                        },
                    )),
                )
                .child(
                    div()
                        .w(px(36.))
                        .flex()
                        .justify_center()
                        .text_sm()
                        .text_color(rgb(theme::TEXT))
                        .child(display),
                )
                .child(
                    ghost(("cron-inc", idx), "+", theme::TEXT).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.state.cron_builder.adjust(cron_field, 1);
                            cx.notify();
                        },
                    )),
                ),
        )
    }

    /// Seven toggle pills (Sun…Sat) for Weekly mode; selecting none means daily.
    fn cron_weekday_picker(&self, cx: &mut Context<Self>) -> impl IntoElement {
        const NAMES: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        let mut pills = div().flex().flex_row().flex_wrap().gap_1();
        for (i, name) in NAMES.into_iter().enumerate() {
            let on = self.state.cron_builder.weekdays.contains(&(i as u32));
            let day = i as u32;
            pills = pills.child(
                div()
                    .id(("cron-dow", i))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .text_xs()
                    .border_1()
                    .border_color(rgb(if on { theme::ACCENT } else { theme::BORDER }))
                    .bg(rgb(if on { theme::PANEL_HOVER } else { theme::PANEL }))
                    .text_color(rgb(if on { theme::TEXT } else { theme::MUTED }))
                    .when(!on, |s| s.hover(|s| s.bg(rgb(theme::PANEL_HOVER))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        toggle_filter(&mut this.state.cron_builder.weekdays, Some(day));
                        cx.notify();
                    }))
                    .child(name),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(faint("Days"))
            .child(pills)
    }

    /// The effective cron expression the form will submit: the builder's
    /// rendering, or the raw field's text in `Custom` mode.
    fn effective_cron(&self, cx: &mut Context<Self>) -> String {
        match self.state.cron_builder.mode {
            CronMode::Custom => self.sched_cron.read(cx).content(),
            _ => self.state.cron_builder.to_cron(),
        }
    }

    /// Live confirmation of the chosen cadence: a plain-English summary plus the
    /// next few real fire times (computed by the `cron` crate — the same engine
    /// that actually schedules), so the user sees exactly what they configured.
    fn cron_preview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.state.cron_builder.mode;
        let expr = self.effective_cron(cx);
        let trimmed = expr.trim();
        let desc = if mode == CronMode::Custom {
            if trimmed.is_empty() {
                "Enter a cron expression".to_string()
            } else {
                format!("Custom: {trimmed}")
            }
        } else {
            self.state.cron_builder.describe()
        };
        let runs = if trimmed.is_empty() {
            Vec::new()
        } else {
            warren_core::scheduler::upcoming_labels(
                &ScheduleSpec::new(trimmed),
                format::now_secs(),
                3,
            )
        };
        let mut col = div().flex().flex_col().gap_1().child(muted(desc));
        if !trimmed.is_empty() && runs.is_empty() {
            col = col.child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::DANGER))
                    .child("Invalid cron expression"),
            );
        } else if !runs.is_empty() {
            col = col.child(faint(format!("Next: {}", runs.join("  ·  "))));
        }
        col
    }

    /// Wake-from-suspend toggle pill for the add-schedule form. When on, the
    /// run gets armed by an RTC-wake system unit (`warren timer wake-sync`).
    fn render_wake_toggle(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let on = self.state.schedule_wake;
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(faint("Wake machine from suspend"))
            .child(
                div()
                    .id("sched-wake")
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .text_sm()
                    .bg(rgb(if on { theme::ACCENT } else { theme::PANEL }))
                    .text_color(rgb(if on { theme::ON_ACCENT } else { theme::MUTED }))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .when(!on, |s| s.hover(|s| s.bg(rgb(theme::PANEL_HOVER))))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.schedule_wake = !this.state.schedule_wake;
                        cx.notify();
                    }))
                    .child(if on { "Wake: on" } else { "Wake: off" }),
            )
            .child(muted(
                "Needs `warren timer wake-sync` (sudo). Wakes from suspend only.",
            ))
    }

    // ---- MCP servers (the proxy gate) ----------------------------------

    fn render_mcp(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<AnyElement> = self
            .state
            .mcp_servers
            .iter()
            .map(|s| {
                let id = s.id.clone();
                let gated = if s.wrap.approval_tools.is_empty() {
                    "no gated tools — classify outward tools!".to_string()
                } else {
                    format!("gated: {}", s.wrap.approval_tools.join(", "))
                };
                card()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(chip(s.id.clone(), theme::ACCENT))
                            .child(muted(format!("$ {}", s.command)))
                            .child(div().flex_1())
                            .child(
                                ghost(
                                    SharedString::from(format!("mcp-rm-{}", s.id)),
                                    "Remove",
                                    theme::DANGER,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.state.remove_mcp_server(id.clone());
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(faint(gated))
                    .into_any_element()
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(section_title("MCP servers — wrapped comms (proxy gate)"))
                    .child(
                        ghost(
                            "mcp-add-toggle",
                            if self.state.mcp_form_open { "−" } else { "+ Add" },
                            theme::ACCENT,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.mcp_form_open = !this.state.mcp_form_open;
                            cx.notify();
                        })),
                    ),
            )
            .child(muted(
                "Warren fronts each upstream comms MCP through a proxy: read tools observe within scope; \
                 gated tools become approvals. The agent reaches them only through warren.",
            ))
            .children(if self.state.mcp_form_open {
                Some(self.render_mcp_form(cx))
            } else {
                None
            })
            .children(if self.state.mcp_servers.is_empty() {
                Some(card().child(muted("No MCP servers registered.")))
            } else {
                None
            })
            .children(rows)
    }

    fn render_mcp_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        card()
            .child(field("Server id", &self.mcp_id))
            .child(field("Launch command", &self.mcp_command))
            .child(field("Gated tools (comma-separated)", &self.mcp_tools))
            .child(faint(
                "Fail closed: list every outward/destructive tool here. Args/env via the CLI (`warren mcp add`).",
            ))
            .child(
                div().flex().flex_row().gap_2().child(
                    button("mcp-create", "Add", theme::ACCENT, theme::ON_ACCENT).on_click(
                        cx.listener(|this, _, _, cx| {
                            let id = this.mcp_id.read(cx).content();
                            let command = this.mcp_command.read(cx).content();
                            let tools = this.mcp_tools.read(cx).content();
                            this.state.add_mcp_server(id, command, tools);
                            if !this.state.status_is_error {
                                this.mcp_id.update(cx, |i, cx| i.clear(cx));
                                this.mcp_command.update(cx, |i, cx| i.clear(cx));
                                this.mcp_tools.update(cx, |i, cx| i.clear(cx));
                            }
                            cx.notify();
                        }),
                    ),
                ),
            )
    }

    // ---- Doctor (workspace health) -------------------------------------

    fn render_integrations(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<AnyElement> = if self.state.integration_health.is_empty() {
            vec![card()
                .child(muted(
                    "No integrations probed. Declare one in integrations/<id>/integration.toml \
                     and click Refresh. See docs/engineering/integrations.md.",
                ))
                .into_any_element()]
        } else {
            self.state
                .integration_health
                .iter()
                .map(|h| {
                    let id = h.id.clone();
                    let dot = if h.healthy { theme::OK } else { theme::DANGER };
                    let is_bridge = h.kind == warren_types::IntegrationKind::Bridge;
                    // Which op (if any) is mid-flight on this row, so its button
                    // shows a spinner and the rest dim out.
                    let inflight = self.state.inflight_integrations.get(&id).copied();
                    let mut controls = div().flex().flex_row().gap_2();
                    if is_bridge {
                        // Up/Down create vs. remove the container; Start/Stop
                        // resume vs. suspend it (keeping the live session).
                        controls = controls
                            .child(self.int_button(
                                cx,
                                &id,
                                LifecycleOp::Up,
                                "Up",
                                false,
                                theme::OK,
                                theme::ON_ACCENT,
                                inflight,
                            ))
                            .child(self.int_button(
                                cx,
                                &id,
                                LifecycleOp::Down,
                                "Down",
                                false,
                                theme::DANGER,
                                theme::ON_ACCENT,
                                inflight,
                            ))
                            .child(self.int_button(
                                cx,
                                &id,
                                LifecycleOp::Start,
                                "Start",
                                true,
                                0,
                                theme::OK,
                                inflight,
                            ))
                            .child(self.int_button(
                                cx,
                                &id,
                                LifecycleOp::Stop,
                                "Stop",
                                true,
                                0,
                                theme::GATE,
                                inflight,
                            ))
                            .child(self.int_button(
                                cx,
                                &id,
                                LifecycleOp::Restart,
                                "Restart",
                                true,
                                0,
                                theme::GATE,
                                inflight,
                            ));
                    }
                    controls = controls.child(self.int_button(
                        cx,
                        &id,
                        LifecycleOp::Status,
                        "Probe",
                        true,
                        0,
                        theme::TEXT,
                        inflight,
                    ));
                    card()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div().w(px(8.)).h(px(8.)).rounded_full().bg(rgb(dot)),
                                        )
                                        .child(sel(
                                            SharedString::from(format!("int-id-{id}")),
                                            id.clone(),
                                        ))
                                        .child(sel_chip(
                                            SharedString::from(format!("int-kind-{id}")),
                                            h.kind.label(),
                                            theme::MUTED,
                                        )),
                                )
                                .child(controls),
                        )
                        .child(sel_muted(
                            SharedString::from(format!("int-detail-{id}")),
                            h.detail.clone(),
                        ))
                        .into_any_element()
                })
                .collect()
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(section_title("Integrations — declared adapters + health"))
                    .child(
                        button("int-refresh", "Refresh", theme::ACCENT, theme::ON_ACCENT).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.state.refresh_integrations();
                                cx.notify();
                            }),
                        ),
                    ),
            )
            .child(faint(
                "Spawn + health-check integrations. Bridges supervise a docker compose; \
                 direct integrations are per-call MCPs.",
            ))
            .children(rows)
    }

    fn render_doctor(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<AnyElement> = match &self.state.doctor_report {
            None => vec![card()
                .child(muted("Run doctor to check this workspace is well-formed."))
                .into_any_element()],
            Some(report) => report
                .checks
                .iter()
                .map(|c| self.render_doctor_check(c, cx).into_any_element())
                .collect(),
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(section_title("Doctor — workspace health"))
                    .child(
                        button("doctor-run", "Run doctor", theme::ACCENT, theme::ON_ACCENT)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.run_doctor();
                                cx.notify();
                            })),
                    ),
            )
            .children(rows)
    }

    fn render_doctor_check(
        &self,
        c: &warren_types::DoctorCheck,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        use warren_types::{CheckStatus, Fix};
        let (mark, color) = match c.status {
            CheckStatus::Ok => ("✔", theme::OK),
            CheckStatus::Warn => ("⚠", theme::GATE),
            CheckStatus::Fail => ("✖", theme::DANGER),
        };
        let mut body = card()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().text_color(rgb(color)).child(mark))
                    .child(div().font_weight(FontWeight::MEDIUM).child(sel(
                        SharedString::from(format!("doctor-title-{}", c.id)),
                        c.title.clone(),
                    )))
                    .child(div().flex_1())
                    .child(sel_faint(
                        SharedString::from(format!("doctor-id-{}", c.id)),
                        c.id.clone(),
                    )),
            )
            .child(sel_muted(
                SharedString::from(format!("doctor-detail-{}", c.id)),
                c.detail.clone(),
            ));

        match &c.fix {
            Fix::Deterministic => {
                let id = c.id.clone();
                body = body.child(
                    button(
                        SharedString::from(format!("doctor-fix-{}", c.id)),
                        "Fix",
                        theme::ACCENT,
                        theme::ON_ACCENT,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.doctor_fix(id.clone());
                        cx.notify();
                    })),
                );
            }
            Fix::AgentPrompt(prompt) => {
                body = body
                    .child(faint(
                        "Not auto-fixable — copy this to the workspace agent:",
                    ))
                    .child(self.copy_block(&format!("doctor-copy-{}", c.id), prompt.clone(), cx));
            }
            Fix::None => {}
        }
        body
    }

    /// A selectable monospace block + copy button (Zed/github-style) for prompts
    /// and commands the user runs elsewhere. See memory `zed-style-copy-block`.
    fn copy_block(&self, id: &str, text: String, cx: &mut Context<Self>) -> impl IntoElement {
        let to_copy = text.clone();
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .id(SharedString::from(id.to_string()))
                    .p_2()
                    .rounded_md()
                    .bg(rgb(theme::PANEL))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .text_xs()
                    .text_color(rgb(theme::TEXT))
                    .child(sel(SharedString::from(format!("{id}-sel")), text)),
            )
            .child(
                div().flex().flex_row().child(
                    ghost(
                        SharedString::from(format!("{id}-btn")),
                        "Copy",
                        theme::ACCENT,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(to_copy.clone()));
                        this.state.note("Copied to clipboard");
                        cx.notify();
                    })),
                ),
            )
    }

    // ---- Sensors --------------------------------------------------------

    fn render_sensors(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.state.sensors.iter().enumerate().map(|(ix, s)| {
            let scope = s
                .scope
                .get("scope_key")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| s.scope.to_string());
            card().child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(chip(s.kind.as_str().to_string(), theme::ACCENT))
                    .child(div().child(scope))
                    .child(div().flex_1())
                    .child(faint(format!("#{}", ix + 1))),
            )
        });

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(section_title("Sensors — what warren may observe"))
                    .child(
                        ghost("sensor-add-toggle", if self.state.sensor_form_open { "−" } else { "+ Bind" }, theme::ACCENT)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.sensor_form_open = !this.state.sensor_form_open;
                                cx.notify();
                            })),
                    ),
            )
            .child(muted("Until a sensor is bound, the agent observes nothing. It reads only the bound channels — never anything else."))
            .children(if self.state.sensor_form_open {
                Some(self.render_sensor_form(cx))
            } else {
                None
            })
            .children(if self.state.sensors.is_empty() {
                Some(card().child(muted("No sensors bound.")))
            } else {
                None
            })
            .children(rows)
    }

    fn render_sensor_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let kinds = [
            ("Discord", SensorKind::Discord),
            ("WhatsApp", SensorKind::WhatsApp),
            ("Jira", SensorKind::Jira),
        ];
        let selected = self.state.sensor_kind.clone();
        let kind_buttons = kinds.into_iter().map(|(label, k)| {
            let is_sel = selected == k;
            ghost(
                label,
                label,
                if is_sel { theme::ACCENT } else { theme::MUTED },
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.state.sensor_kind = k.clone();
                cx.notify();
            }))
        });

        card()
            .child(section_title("Bind sensor"))
            .child(div().flex().flex_row().gap_2().children(kind_buttons))
            .child(field("Scope", &self.sensor_scope))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        button("sensor-bind", "Bind", theme::ACCENT, theme::ON_ACCENT).on_click(
                            cx.listener(|this, _, _, cx| {
                                let kind = this.state.sensor_kind.clone();
                                let scope = this.sensor_scope.read(cx).content();
                                this.state.bind_sensor(kind, scope);
                                if !this.state.status_is_error {
                                    this.sensor_scope.update(cx, |i, cx| i.clear(cx));
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ghost("sensor-cancel", "Cancel", theme::MUTED).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.state.sensor_form_open = false;
                                cx.notify();
                            },
                        )),
                    ),
            )
    }

    // ---- Sync & Health --------------------------------------------------

    fn render_health(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.state.sync_status();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_title("Git sync"))
            .child(
                card()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(
                                button("sync-commit", "Commit", theme::ACCENT, theme::ON_ACCENT)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.state.commit();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                ghost("sync-push", "Push", theme::TEXT).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.state.push();
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                ghost("sync-pull", "Pull", theme::TEXT).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.state.pull();
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(faint("git status"))
                    .child(
                        div()
                            .p_2()
                            .rounded_md()
                            .bg(rgb(theme::BG))
                            .text_xs()
                            .text_color(rgb(theme::MUTED))
                            .child(sel(
                                "git-status",
                                if status.trim().is_empty() {
                                    "clean".to_string()
                                } else {
                                    status
                                },
                            )),
                    ),
            )
    }

    // ---- Status bar -----------------------------------------------------

    fn render_status_bar(&self) -> impl IntoElement {
        let color = if self.state.status_is_error {
            theme::DANGER
        } else {
            theme::MUTED
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .h(px(28.))
            .px_4()
            .bg(rgb(theme::SURFACE))
            .border_t_1()
            .border_color(rgb(theme::BORDER))
            .text_xs()
            .text_color(rgb(color))
            .child(sel("status-bar", format::truncate(&self.state.status, 200)))
    }
}
