use super::*;

impl Warren {
    // ---- Schedules ------------------------------------------------------

    pub(super) fn render_schedules(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
    pub(super) fn render_agent_override_picker(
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
}
