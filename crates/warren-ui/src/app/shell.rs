use super::*;

impl Warren {
    pub(super) fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("ws-list")
                            .absolute()
                            .top_0()
                            .right_0()
                            .bottom_0()
                            .left_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.sidebar_scroll)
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
                    .child(scrollbar::v_scrollbar(self.sidebar_scroll.clone(), cx)),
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

    pub(super) fn render_main(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(self.render_topbar(cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("pane")
                            .absolute()
                            .top_0()
                            .right_0()
                            .bottom_0()
                            .left_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.main_scroll)
                            .p_4()
                            .child(self.render_pane(cx)),
                    )
                    .child(scrollbar::v_scrollbar(self.main_scroll.clone(), cx)),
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

        // Build the update chip before `tabs` so its listeners do not overlap
        // the context reads used to calculate live badge counts.
        let update_chip = self
            .show_update_button()
            .then(|| self.render_update_button(cx));

        let tabs = Pane::ALL
            .iter()
            .map(|p| {
                let p = *p;
                let selected = self.state.pane == p;
                let count = self.pane_badge(p, cx);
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
            })
            .collect::<Vec<_>>();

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

    /// Count badge for a pane tab. Searchable panes use the same predicates as
    /// their row renderers, so the count cannot diverge from the visible list.
    fn pane_badge(&self, pane: Pane, cx: &mut Context<Self>) -> Option<usize> {
        let count = match pane {
            Pane::Approvals => {
                let query = self.appr_search.read(cx).content();
                self.state
                    .approvals
                    .iter()
                    .filter(|approval| {
                        approval_matches(approval, &self.state.approval_status_filter, &query)
                    })
                    .count()
            }
            Pane::Tasks => {
                let query = self.task_search.read(cx).content();
                self.state
                    .tasks
                    .iter()
                    .filter(|task| task_matches(task, &self.state.task_status_filter, &query))
                    .count()
            }
            Pane::Feed => {
                let query = self.feed_search.read(cx).content();
                self.state
                    .briefs
                    .iter()
                    .filter(|brief| brief_matches(brief, &self.state.feed_read_filter, &query))
                    .count()
            }
            Pane::Workflows => {
                let query = self.wf_search.read(cx).content();
                self.state
                    .workflows
                    .iter()
                    .filter(|workflow| workflow_matches(workflow, &query))
                    .count()
            }
            Pane::Schedules => {
                let query = self.sched_search.read(cx).content();
                self.state
                    .schedules
                    .iter()
                    .filter(|schedule| {
                        let workflow = self.state.workflow_name(&schedule.workflow_id);
                        let spec = format::spec_label(&schedule.spec);
                        schedule_matches(schedule, &workflow, &spec, &query)
                    })
                    .count()
            }
            Pane::Mcp => self.state.mcp_servers.len(),
            Pane::Integrations => self
                .state
                .integration_health
                .iter()
                .filter(|health| !health.healthy)
                .count(),
            Pane::Doctor => self
                .state
                .doctor_report
                .as_ref()
                .map(|report| {
                    report
                        .checks
                        .iter()
                        .filter(|check| check.status != warren_types::CheckStatus::Ok)
                        .count()
                })
                .unwrap_or(0),
            Pane::Sensors => self.state.sensors.len(),
            Pane::Health => 0,
            Pane::Agents => self.state.agents.len(),
        };

        let filter_active = match pane {
            Pane::Approvals => {
                !self.state.approval_status_filter.is_empty()
                    || !self.appr_search.read(cx).content().trim().is_empty()
            }
            Pane::Tasks => {
                !self.state.task_status_filter.is_empty()
                    || !self.task_search.read(cx).content().trim().is_empty()
            }
            Pane::Feed => {
                !self.state.feed_read_filter.is_empty()
                    || !self.feed_search.read(cx).content().trim().is_empty()
            }
            Pane::Workflows => !self.wf_search.read(cx).content().trim().is_empty(),
            Pane::Schedules => !self.sched_search.read(cx).content().trim().is_empty(),
            _ => false,
        };

        (count > 0 || filter_active).then_some(count)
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
}
