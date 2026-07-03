use super::*;

impl Warren {
    // ---- Tasks ----------------------------------------------------------

    pub(super) fn render_tasks(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
    pub(super) fn render_approval_status_filter(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
    pub(super) fn render_feed_read_filter(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
}
