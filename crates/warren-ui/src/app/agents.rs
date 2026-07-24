use super::*;

impl Warren {
    // ---- Agents ---------------------------------------------------------

    pub(super) fn render_agents(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
}
