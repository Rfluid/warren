use super::*;

impl Warren {
    // ---- Workflows ------------------------------------------------------

    pub(super) fn render_workflows(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.wf_search.read(cx).content();
        let rows = self
            .state
            .workflows
            .iter()
            .filter(|w| workflow_matches(w, &query))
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
                        self.main_scroll.clone(),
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
}
