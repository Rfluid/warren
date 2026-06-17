//! GPUI desktop app — the real warren surface.
//!
//! Thin client over [`warren_core::Engine`]: the root [`Warren`] view holds an
//! [`AppState`] (which owns the engine) plus the `TextInput` entities that carry
//! typed text. Rendering reads `AppState`; clicks call its action methods and
//! `cx.notify()`. Layout: a workspace switcher sidebar, a tabbed main area
//! (Approvals / Tasks / Schedules / Sensors / Sync & Health), and a status bar.

mod format;
mod state;
mod text_input;
mod theme;

use gpui::{
    actions, div, prelude::*, px, rgb, size, AnyElement, App, Application, Bounds, Context, Div,
    ElementId, Entity, Focusable, FontWeight, KeyBinding, SharedString, Stateful, Window,
    WindowBounds, WindowOptions,
};

use state::{AppState, Cadence, DockerOp, Pane};
use text_input::{register_keybindings, TextInput};
use warren_types::{is_outward, ApprovalState, SensorKind, TaskState};

actions!(warren, [Quit]);

/// Launch the desktop app. Validates the engine opens first (clean error rather
/// than a window-thread panic), then runs the GPUI event loop.
pub fn run() -> anyhow::Result<()> {
    // Surface engine-open errors here instead of inside the render thread.
    drop(warren_core::Engine::open_default()?);

    Application::new().run(|cx: &mut App| {
        register_keybindings(cx);
        cx.bind_keys([KeyBinding::new("ctrl-q", Quit, None)]);
        cx.on_action(|_: &Quit, cx: &mut App| cx.quit());
        cx.activate(true);

        let bounds = Bounds::centered(None, size(px(1180.), px(780.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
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

    // Add-workspace form.
    ws_id: Entity<TextInput>,
    ws_path: Entity<TextInput>,
    ws_cred: Entity<TextInput>,
    ws_name: Entity<TextInput>,
    ws_remote: Entity<TextInput>,

    // Add-task form + ad-hoc agent prompt.
    task_title: Entity<TextInput>,
    task_detail: Entity<TextInput>,
    agent_prompt: Entity<TextInput>,

    // Add-schedule form.
    sched_name: Entity<TextInput>,
    sched_command: Entity<TextInput>,
    sched_every: Entity<TextInput>,
    sched_daily: Entity<TextInput>,

    // Bind-sensor form + docker compose path.
    sensor_scope: Entity<TextInput>,
    compose_path: Entity<TextInput>,

    // Shared editor for the approval draft currently being edited.
    draft_editor: Entity<TextInput>,
}

impl Warren {
    fn new(cx: &mut Context<Self>) -> Self {
        let mk = |cx: &mut Context<Self>, ph: &'static str| cx.new(|cx| TextInput::new(cx, ph));
        Warren {
            state: AppState::new().expect("open warren engine"),
            ws_id: mk(cx, "id (e.g. work)"),
            ws_path: mk(cx, "/path/to/workspace/repo"),
            ws_cred: mk(cx, "credential / subscription name"),
            ws_name: mk(cx, "display name (optional)"),
            ws_remote: mk(cx, "git remote url (optional)"),
            task_title: mk(cx, "task title"),
            task_detail: mk(cx, "detail (optional)"),
            agent_prompt: mk(cx, "ask warren to do something…"),
            sched_name: mk(cx, "name (e.g. nightly dep update)"),
            sched_command: mk(cx, "prompt/command for the agent"),
            sched_every: mk(cx, "minutes"),
            sched_daily: mk(cx, "HH:MM"),
            sensor_scope: mk(cx, "channel id / chat jid / JQL"),
            compose_path: mk(cx, "/path/to/compose.yml"),
            draft_editor: mk(cx, "edit the outgoing message…"),
        }
    }
}

// ---- small element helpers ---------------------------------------------------

/// A filled, clickable button base (caller attaches `.on_click`).
fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, fill: u32, fg: u32) -> Stateful<Div> {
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

fn section_title(label: impl Into<SharedString>) -> Div {
    div()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(theme::TEXT))
        .child(label.into())
}

fn faint(label: impl Into<SharedString>) -> Div {
    div().text_xs().text_color(rgb(theme::FAINT)).child(label.into())
}

fn muted(label: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(rgb(theme::MUTED)).child(label.into())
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
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(theme::BG))
            .text_color(rgb(theme::TEXT))
            .text_sm()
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
    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
                                .child(div().font_weight(FontWeight::MEDIUM).child(w.display_name.clone()))
                                .child(faint(format!("{} · {}", w.id, w.credential_ref.name))),
                        ),
                )
                .child(
                    ghost(("ws-rm", ix), "×", theme::DANGER).on_click(cx.listener(move |this, _, _, cx| {
                        this.state.remove_workspace(id_for_remove.clone());
                        cx.notify();
                    })),
                )
        });

        div()
            .flex()
            .flex_col()
            .w(px(248.))
            .flex_shrink_0()
            .h_full()
            .bg(rgb(theme::SURFACE))
            .border_r_1()
            .border_color(rgb(theme::BORDER))
            .child(
                div()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xl().font_weight(FontWeight::BOLD).child("warren"))
                    .child(faint("local-first agent orchestrator")),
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
                        ghost("ws-add-toggle", if self.state.workspace_form_open { "−" } else { "+" }, theme::ACCENT)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.workspace_form_open = !this.state.workspace_form_open;
                                cx.notify();
                            })),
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
                        Some(div().p_2().child(muted("No workspaces yet. Click + to add one.")))
                    } else {
                        None
                    }),
            )
            .children(if self.state.workspace_form_open {
                Some(self.render_workspace_form(cx))
            } else {
                None
            })
    }

    fn render_workspace_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        card()
            .m_2()
            .child(section_title("Add workspace"))
            .child(field("Id", &self.ws_id))
            .child(field("Folder", &self.ws_path))
            .child(field("Credential", &self.ws_cred))
            .child(field("Name", &self.ws_name))
            .child(field("Git remote", &self.ws_remote))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(button("ws-create", "Create", theme::ACCENT, theme::ON_ACCENT).on_click(
                        cx.listener(|this, _, _, cx| {
                            let id = this.ws_id.read(cx).content();
                            let path = this.ws_path.read(cx).content();
                            let cred = this.ws_cred.read(cx).content();
                            let name = this.ws_name.read(cx).content();
                            let remote = this.ws_remote.read(cx).content();
                            this.state.add_workspace(id, path, cred, name, remote);
                            if !this.state.status_is_error {
                                for f in [&this.ws_id, &this.ws_path, &this.ws_cred, &this.ws_name, &this.ws_remote] {
                                    f.update(cx, |i, cx| i.clear(cx));
                                }
                            }
                            cx.notify();
                        }),
                    ))
                    .child(ghost("ws-cancel", "Cancel", theme::MUTED).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.state.workspace_form_open = false;
                            cx.notify();
                        },
                    ))),
            )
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
                .child(div().font_weight(FontWeight::SEMIBOLD).child(w.display_name.clone()))
                .child(faint(format!(
                    "{} · cred {} · {}",
                    w.repo_path,
                    w.credential_ref.name,
                    w.git_remote.clone().unwrap_or_else(|| "no remote".into())
                ))),
            None => div().child(muted("No workspace selected")),
        };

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
                .px_3()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .text_sm()
                .bg(rgb(if selected { theme::PANEL } else { theme::SURFACE }))
                .text_color(rgb(if selected { theme::ACCENT } else { theme::MUTED }))
                .hover(|s| s.bg(rgb(theme::PANEL_HOVER)))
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
            .py_3()
            .bg(rgb(theme::SURFACE))
            .border_b_1()
            .border_color(rgb(theme::BORDER))
            .child(header)
            .child(div().flex().flex_row().gap_2().children(tabs))
    }

    /// Optional count badge for a pane tab.
    fn pane_badge(&self, p: Pane) -> Option<usize> {
        let n = match p {
            Pane::Approvals => self.state.approvals.iter().filter(|a| a.state == ApprovalState::Pending).count(),
            Pane::Tasks => self.state.tasks.len(),
            Pane::Schedules => self.state.schedules.len(),
            Pane::Sensors => self.state.sensors.len(),
            Pane::Health => 0,
        };
        (n > 0).then_some(n)
    }

    fn render_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.state.has_workspaces() {
            return card()
                .child(section_title("Welcome to warren"))
                .child(muted("Add a workspace from the sidebar (click +) to begin. A workspace is the isolation boundary: its own folder, credential, sensors, and approval policy."))
                .into_any_element();
        }
        match self.state.pane {
            Pane::Approvals => self.render_approvals(cx).into_any_element(),
            Pane::Tasks => self.render_tasks(cx).into_any_element(),
            Pane::Schedules => self.render_schedules(cx).into_any_element(),
            Pane::Sensors => self.render_sensors(cx).into_any_element(),
            Pane::Health => self.render_health(cx).into_any_element(),
        }
    }

    // ---- Approvals ------------------------------------------------------

    fn render_approvals(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let editing = self.state.editing_draft_id.clone();
        let rows = self.state.approvals.iter().enumerate().map(|(ix, a)| {
            let outward = is_outward(&a.actuator);
            let pending = a.state == ApprovalState::Pending;
            let is_editing = editing.as_deref() == Some(a.id.as_str());

            let mut head: Vec<AnyElement> = vec![
                div().font_weight(FontWeight::SEMIBOLD).child(a.actuator.clone()).into_any_element(),
                chip(format!("{:?}", a.state), approval_state_color(a.state)).into_any_element(),
            ];
            if outward {
                head.push(chip("outward · always gated", theme::OUTWARD).into_any_element());
            }
            head.push(div().flex_1().into_any_element());
            head.push(faint(format::ago(a.created_at)).into_any_element());

            let mut body: Vec<AnyElement> = Vec::new();
            if let Some(reason) = &a.reason {
                body.push(muted(format!("why: {reason}")).into_any_element());
            }
            if let Some(src) = &a.source {
                body.push(faint(format!("from: {src}")).into_any_element());
            }
            let summary = format::payload_summary(a);
            if !summary.is_empty() {
                body.push(muted(summary).into_any_element());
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
                    actions.push(
                        ghost(("cancel-edit", ix), "Cancel", theme::MUTED)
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
                                .child(d.clone())
                                .into_any_element(),
                        );
                    }
                    if pending {
                        let edit_id = a.id.clone();
                        actions.push(
                            ghost(("edit", ix), "Edit", theme::ACCENT)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    let draft = this
                                        .state
                                        .approvals
                                        .iter()
                                        .find(|x| x.id == edit_id)
                                        .and_then(|x| x.draft.clone())
                                        .unwrap_or_default();
                                    this.state.begin_edit_draft(edit_id.clone());
                                    this.draft_editor.update(cx, |i, cx| i.set_content(draft, cx));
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
                    button(("approve", ix), "Approve", theme::OK, theme::ON_ACCENT)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.approve(approve_id.clone(), None);
                            cx.notify();
                        }))
                        .into_any_element(),
                );
                let reject_id = a.id.clone();
                actions.push(
                    button(("reject", ix), "Reject", theme::DANGER, theme::ON_ACCENT)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.reject(reject_id.clone());
                            cx.notify();
                        }))
                        .into_any_element(),
                );
            }

            card()
                .child(div().flex().flex_row().items_center().gap_2().children(head))
                .children(body)
                .children(if actions.is_empty() {
                    None
                } else {
                    Some(div().flex().flex_row().gap_2().mt_1().children(actions))
                })
        });

        let toggle_label = if self.state.show_all_approvals {
            "Show pending only"
        } else {
            "Show all"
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
                    .child(section_title("Approval queue — the safety gate"))
                    .child(ghost("appr-toggle", toggle_label, theme::MUTED).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.state.toggle_show_all_approvals();
                            cx.notify();
                        },
                    ))),
            )
            .child(muted(
                "Outward sends (*.send) always require your approval and can never be silent.",
            ))
            .children(if self.state.approvals.is_empty() {
                Some(card().child(muted("Queue empty — nothing waiting on you.")))
            } else {
                None
            })
            .children(rows)
    }

    // ---- Tasks ----------------------------------------------------------

    fn render_tasks(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.state.tasks.iter().enumerate().map(|(ix, t)| {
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
                    ghost(("ts", ix * 10 + si), label, if current { theme::ACCENT } else { theme::MUTED })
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
                ghost(("trust", ix), if t.auto { "→ checkpoint" } else { "→ auto" }, theme::GATE)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.set_task_auto(id.clone(), next_auto);
                        cx.notify();
                    }))
                    .into_any_element(),
            );

            let mut head: Vec<AnyElement> = vec![
                chip(format!("{:?}", t.state), theme::task_state_color(t.state)).into_any_element(),
                chip(trust_label, trust_color).into_any_element(),
                div().font_weight(FontWeight::MEDIUM).child(t.title.clone()).into_any_element(),
                div().flex_1().into_any_element(),
                faint(t.id.clone()).into_any_element(),
            ];
            let detail = (!t.detail.is_empty()).then(|| muted(t.detail.clone()));

            card()
                .child(div().flex().flex_row().items_center().gap_2().children(head.drain(..)))
                .children(detail)
                .child(div().flex().flex_row().flex_wrap().gap_1().children(actions))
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
                        ghost("task-add-toggle", if self.state.task_form_open { "− New task" } else { "+ New task" }, theme::ACCENT)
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
            .child(self.render_agent_box(cx))
            .children(if self.state.tasks.is_empty() {
                Some(card().child(muted("No tasks yet.")))
            } else {
                None
            })
            .children(rows)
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
                        ghost("task-trust", if checkpoint { "trust: checkpoint" } else { "trust: auto" }, if checkpoint { theme::GATE } else { theme::MUTED })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.task_checkpoint = !this.state.task_checkpoint;
                                cx.notify();
                            })),
                    )
                    .child(faint("checkpoint = this task's internal actions gate for approval")),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(button("task-create", "Create", theme::ACCENT, theme::ON_ACCENT).on_click(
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
                    ))
                    .child(ghost("task-cancel", "Cancel", theme::MUTED).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.state.task_form_open = false;
                            cx.notify();
                        },
                    ))),
            )
    }

    fn render_agent_box(&self, cx: &mut Context<Self>) -> impl IntoElement {
        card()
            .child(section_title("Talk to warren (run the agent once)"))
            .child(self.agent_prompt.clone())
            .child(
                button("agent-run", "Run agent", theme::ACCENT, theme::ON_ACCENT).on_click(cx.listener(
                    |this, _, _, cx| {
                        let prompt = this.agent_prompt.read(cx).content();
                        this.state.run_agent(prompt);
                        if !this.state.status_is_error {
                            this.agent_prompt.update(cx, |i, cx| i.clear(cx));
                        }
                        cx.notify();
                    },
                )),
            )
    }

    // ---- Schedules ------------------------------------------------------

    fn render_schedules(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.state.schedules.iter().enumerate().map(|(ix, s)| {
            let id = s.id.clone();
            card()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(div().font_weight(FontWeight::MEDIUM).child(s.name.clone()))
                        .child(chip(format::spec_label(&s.spec), theme::ACCENT))
                        .child(chip(format!("next {}", format::next_run_label(s)), theme::MUTED))
                        .child(div().flex_1())
                        .child(faint(s.id.clone())),
                )
                .child(muted(format!("$ {}", format::truncate(&s.command, 160))))
                .child(
                    div().flex().flex_row().gap_2().child(
                        ghost(("sched-rm", ix), "Remove", theme::DANGER).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.state.remove_schedule(id.clone());
                                cx.notify();
                            },
                        )),
                    ),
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
                    .child(section_title("Schedules"))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(ghost("tick-now", "Tick now", theme::ACCENT).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.state.tick();
                                    cx.notify();
                                },
                            )))
                            .child(
                                ghost("sched-add-toggle", if self.state.schedule_form_open { "−" } else { "+ Add" }, theme::ACCENT)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.state.schedule_form_open = !this.state.schedule_form_open;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .children(if self.state.schedule_form_open {
                Some(self.render_schedule_form(cx))
            } else {
                None
            })
            .children(if self.state.schedules.is_empty() {
                Some(card().child(muted("No schedules.")))
            } else {
                None
            })
            .children(rows)
    }

    fn render_schedule_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let every = self.state.schedule_cadence == Cadence::EveryMinutes;
        card()
            .child(section_title("New schedule"))
            .child(field("Name", &self.sched_name))
            .child(field("Command", &self.sched_command))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        ghost("cad-every", "Every N minutes", if every { theme::ACCENT } else { theme::MUTED })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.schedule_cadence = Cadence::EveryMinutes;
                                cx.notify();
                            })),
                    )
                    .child(
                        ghost("cad-daily", "Daily at", if every { theme::MUTED } else { theme::ACCENT })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.schedule_cadence = Cadence::DailyAt;
                                cx.notify();
                            })),
                    )
                    .child(if every {
                        field("Minutes", &self.sched_every)
                    } else {
                        field("HH:MM (UTC)", &self.sched_daily)
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(button("sched-create", "Add", theme::ACCENT, theme::ON_ACCENT).on_click(
                        cx.listener(|this, _, _, cx| {
                            let name = this.sched_name.read(cx).content();
                            let command = this.sched_command.read(cx).content();
                            let cadence = this.state.schedule_cadence;
                            let every = this.sched_every.read(cx).content();
                            let daily = this.sched_daily.read(cx).content();
                            this.state.add_schedule(name, command, cadence, every, daily);
                            if !this.state.status_is_error {
                                this.sched_name.update(cx, |i, cx| i.clear(cx));
                                this.sched_command.update(cx, |i, cx| i.clear(cx));
                            }
                            cx.notify();
                        }),
                    ))
                    .child(ghost("sched-cancel", "Cancel", theme::MUTED).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.state.schedule_form_open = false;
                            cx.notify();
                        },
                    ))),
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
            ghost(label, label, if is_sel { theme::ACCENT } else { theme::MUTED }).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.state.sensor_kind = k.clone();
                    cx.notify();
                },
            ))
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
                    .child(button("sensor-bind", "Bind", theme::ACCENT, theme::ON_ACCENT).on_click(
                        cx.listener(|this, _, _, cx| {
                            let kind = this.state.sensor_kind.clone();
                            let scope = this.sensor_scope.read(cx).content();
                            this.state.bind_sensor(kind, scope);
                            if !this.state.status_is_error {
                                this.sensor_scope.update(cx, |i, cx| i.clear(cx));
                            }
                            cx.notify();
                        }),
                    ))
                    .child(ghost("sensor-cancel", "Cancel", theme::MUTED).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.state.sensor_form_open = false;
                            cx.notify();
                        },
                    ))),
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
                            .child(button("sync-commit", "Commit", theme::ACCENT, theme::ON_ACCENT).on_click(cx.listener(|this, _, _, cx| {
                                this.state.commit();
                                cx.notify();
                            })))
                            .child(ghost("sync-push", "Push", theme::TEXT).on_click(cx.listener(|this, _, _, cx| {
                                this.state.push();
                                cx.notify();
                            })))
                            .child(ghost("sync-pull", "Pull", theme::TEXT).on_click(cx.listener(|this, _, _, cx| {
                                this.state.pull();
                                cx.notify();
                            }))),
                    )
                    .child(faint("git status"))
                    .child(
                        div()
                            .p_2()
                            .rounded_md()
                            .bg(rgb(theme::BG))
                            .text_xs()
                            .text_color(rgb(theme::MUTED))
                            .child(if status.trim().is_empty() {
                                "clean".to_string()
                            } else {
                                status
                            }),
                    ),
            )
            .child(section_title("Docker sidecar (e.g. WhatsApp bridge)"))
            .child(
                card()
                    .child(field("Compose file", &self.compose_path))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(self.docker_btn("dk-up", "Up", DockerOp::Up, theme::OK, cx))
                            .child(self.docker_btn("dk-down", "Down", DockerOp::Down, theme::DANGER, cx))
                            .child(self.docker_btn("dk-restart", "Restart", DockerOp::Restart, theme::GATE, cx))
                            .child(self.docker_btn("dk-status", "Status", DockerOp::Status, theme::TEXT, cx)),
                    )
                    .child(faint("status output appears in the status bar")),
            )
    }

    fn docker_btn(
        &self,
        id: &'static str,
        label: &'static str,
        op: DockerOp,
        color: u32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        ghost(id, label, color).on_click(cx.listener(move |this, _, _, cx| {
            let path = this.compose_path.read(cx).content();
            this.state.docker(op, path);
            cx.notify();
        }))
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
            .child(format::truncate(&self.state.status, 200))
    }
}
