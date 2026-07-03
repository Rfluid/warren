use super::*;

impl Warren {
    // ---- Sensors --------------------------------------------------------

    pub(super) fn render_sensors(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
}
