use super::*;

impl Warren {
    // ---- Doctor (workspace health) -------------------------------------

    pub(super) fn render_integrations(&self, cx: &mut Context<Self>) -> impl IntoElement {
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

    pub(super) fn render_doctor(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
}
