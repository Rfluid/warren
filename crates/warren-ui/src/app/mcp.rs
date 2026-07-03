use super::*;

impl Warren {
    // ---- MCP servers (the proxy gate) ----------------------------------

    pub(super) fn render_mcp(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
}
