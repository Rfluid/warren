//! GPUI desktop app — the real warren surface.
//!
//! Thin client over [`warren_core::Engine`]: the root [`Warren`] view holds an
//! [`AppState`] (which owns the engine) plus the `TextInput` entities that carry
//! typed text. Rendering reads `AppState`; clicks call its action methods and
//! `cx.notify()`. Layout: a workspace switcher sidebar, a tabbed main area
//! (Approvals / Tasks / Schedules / Sensors / Sync & Health), and a status bar.

mod agents;
mod approvals;
mod cron;
mod doctor;
mod feed;
mod format;
mod health;
mod markdown;
mod mcp;
mod ops;
mod schedules;
mod scrollbar;
mod selectable_text;
mod sensors;
mod shell;
mod state;
mod tasks;
mod text_input;
mod theme;
mod widgets;
mod workflows;

use std::hash::{Hash, Hasher};
use std::time::Duration;

use gpui::{
    actions, div, prelude::*, px, radians, rgb, size, svg, Animation, AnimationExt, AnyElement,
    App, Application, Bounds, ClipboardItem, Context, CursorStyle, Div, ElementId, Entity,
    Focusable, FontWeight, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels,
    ScrollHandle, SharedString, Stateful, Svg, TitlebarOptions, Transformation, Window,
    WindowBounds, WindowOptions,
};

use crate::updater::{self, UpdateInfo};
use scrollbar::ScrollDrag;
use selectable_text::{sel, sel_ident, AutoscrollScope};
use state::{AppState, CronField, CronMode, FeedReadFilter, LifecycleOp, Pane};
use text_input::{register_keybindings, TextInput};
use warren_types::{
    is_outward, AgentKind, ApprovalState, PromptDelivery, ScheduleSpec, SensorKind, TaskState,
};
use widgets::*;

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
        // Selection theme + the focus-free Ctrl+C / Ctrl+A / Escape bridge for
        // read-only text (see app/selectable_text.rs).
        selectable_text::install(cx);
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

    // Add-brief form + edit-brief form.
    brief_title: Entity<TextInput>,
    brief_body: Entity<TextInput>,
    brief_tags: Entity<TextInput>,
    edit_brief_title: Entity<TextInput>,
    edit_brief_body: Entity<TextInput>,
    edit_brief_tags: Entity<TextInput>,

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

    // Scroll handles for the two scrollable regions (sidebar workspace list,
    // main pane), tracked so `scrollbar::v_scrollbar` can draw a thumb for
    // each. See `scrollbar.rs`.
    sidebar_scroll: ScrollHandle,
    main_scroll: ScrollHandle,
    /// Set while the user is dragging a scrollbar thumb; driven by the root
    /// mouse-move/mouse-up handlers below, mirroring `sidebar_resizing`.
    scroll_drag: Option<ScrollDrag>,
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
            brief_title: mk(cx, "brief title"),
            brief_body: mk_multi(cx, "markdown body", 3, 10),
            brief_tags: mk(cx, "tags, space-separated (optional)"),
            edit_brief_title: mk(cx, "brief title"),
            edit_brief_body: mk_multi(cx, "markdown body", 3, 10),
            edit_brief_tags: mk(cx, "tags, space-separated (optional)"),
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
            sidebar_scroll: ScrollHandle::new(),
            main_scroll: ScrollHandle::new(),
            scroll_drag: None,
        }
    }
}

impl Render for Warren {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let resizing = self.state.sidebar_resizing;
        let scroll_dragging = self.scroll_drag.is_some();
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
            .when(scroll_dragging, |d| {
                d.on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                    if let Some(drag) = &this.scroll_drag {
                        drag.drag_to(ev.position.y);
                        cx.notify();
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.scroll_drag = None;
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
            .child(self.render_status_bar(cx))
    }
}
