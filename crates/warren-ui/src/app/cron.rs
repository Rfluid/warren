use super::*;

impl Warren {
    /// The cadence builder for the add-schedule form: a frequency picker plus
    /// the knobs that frequency reads, a plain-English summary, and a preview of
    /// the next real fire times — so a user never has to write cron by hand.
    /// `Custom` mode falls back to the raw cron text field for power users.
    pub(super) fn render_cron_builder(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.state.cron_builder.mode;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(faint("Frequency"))
            .child(self.cron_mode_pills(cx))
            .child(self.cron_mode_controls(mode, cx))
            .child(self.cron_preview(cx))
    }

    /// The frequency-mode segmented pills (Every N min / Hourly / … / Custom).
    fn cron_mode_pills(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let modes = [
            (CronMode::Minutes, "Every N min"),
            (CronMode::Hourly, "Hourly"),
            (CronMode::Daily, "Daily"),
            (CronMode::Weekly, "Weekly"),
            (CronMode::Monthly, "Monthly"),
            (CronMode::Custom, "Custom"),
        ];
        let active = self.state.cron_builder.mode;
        let mut row = div().flex().flex_row().flex_wrap().gap_2();
        for (ix, (m, label)) in modes.into_iter().enumerate() {
            let on = active == m;
            row = row.child(
                div()
                    .id(("cron-mode", ix))
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .text_sm()
                    .border_1()
                    .border_color(rgb(if on { theme::ACCENT } else { theme::BORDER }))
                    .bg(rgb(if on { theme::PANEL_HOVER } else { theme::PANEL }))
                    .text_color(rgb(if on { theme::TEXT } else { theme::MUTED }))
                    .when(!on, |s| s.hover(|s| s.bg(rgb(theme::PANEL_HOVER))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.cron_builder.mode = m;
                        cx.notify();
                    }))
                    .child(label),
            );
        }
        row
    }

    /// The per-mode knobs: numeric steppers and (for Weekly) the day picker.
    /// `Custom` shows the raw cron field instead.
    fn cron_mode_controls(&self, mode: CronMode, cx: &mut Context<Self>) -> AnyElement {
        let row = || div().flex().flex_row().flex_wrap().gap_3().items_center();
        match mode {
            CronMode::Minutes => row()
                .child(self.cron_stepper(CronField::Interval, "Every N minutes", cx))
                .into_any_element(),
            CronMode::Hourly => row()
                .child(self.cron_stepper(CronField::Minute, "Minute", cx))
                .into_any_element(),
            CronMode::Daily => row()
                .child(self.cron_stepper(CronField::Hour, "Hour (UTC)", cx))
                .child(self.cron_stepper(CronField::Minute, "Minute", cx))
                .into_any_element(),
            CronMode::Weekly => div()
                .flex()
                .flex_col()
                .gap_2()
                .child(self.cron_weekday_picker(cx))
                .child(
                    row()
                        .child(self.cron_stepper(CronField::Hour, "Hour (UTC)", cx))
                        .child(self.cron_stepper(CronField::Minute, "Minute", cx)),
                )
                .into_any_element(),
            CronMode::Monthly => row()
                .child(self.cron_stepper(CronField::Dom, "Day of month", cx))
                .child(self.cron_stepper(CronField::Hour, "Hour (UTC)", cx))
                .child(self.cron_stepper(CronField::Minute, "Minute", cx))
                .into_any_element(),
            CronMode::Custom => field("Cron (UTC)", &self.sched_cron).into_any_element(),
        }
    }

    /// A `− value +` numeric stepper bound to one [`CronField`], clamped to that
    /// field's range. Friendlier than free-typing numbers for a non-expert.
    fn cron_stepper(
        &self,
        cron_field: CronField,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let val = self.state.cron_builder.value(cron_field);
        let display = match cron_field {
            CronField::Hour | CronField::Minute => format!("{val:02}"),
            _ => val.to_string(),
        };
        let idx = cron_field as usize;
        div().flex().flex_col().gap_1().child(faint(label)).child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    ghost(("cron-dec", idx), "−", theme::TEXT).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.state.cron_builder.adjust(cron_field, -1);
                            cx.notify();
                        },
                    )),
                )
                .child(
                    div()
                        .w(px(36.))
                        .flex()
                        .justify_center()
                        .text_sm()
                        .text_color(rgb(theme::TEXT))
                        .child(display),
                )
                .child(
                    ghost(("cron-inc", idx), "+", theme::TEXT).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.state.cron_builder.adjust(cron_field, 1);
                            cx.notify();
                        },
                    )),
                ),
        )
    }

    /// Seven toggle pills (Sun…Sat) for Weekly mode; selecting none means daily.
    fn cron_weekday_picker(&self, cx: &mut Context<Self>) -> impl IntoElement {
        const NAMES: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        let mut pills = div().flex().flex_row().flex_wrap().gap_1();
        for (i, name) in NAMES.into_iter().enumerate() {
            let on = self.state.cron_builder.weekdays.contains(&(i as u32));
            let day = i as u32;
            pills = pills.child(
                div()
                    .id(("cron-dow", i))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .text_xs()
                    .border_1()
                    .border_color(rgb(if on { theme::ACCENT } else { theme::BORDER }))
                    .bg(rgb(if on { theme::PANEL_HOVER } else { theme::PANEL }))
                    .text_color(rgb(if on { theme::TEXT } else { theme::MUTED }))
                    .when(!on, |s| s.hover(|s| s.bg(rgb(theme::PANEL_HOVER))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        toggle_filter(&mut this.state.cron_builder.weekdays, Some(day));
                        cx.notify();
                    }))
                    .child(name),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(faint("Days"))
            .child(pills)
    }

    /// The effective cron expression the form will submit: the builder's
    /// rendering, or the raw field's text in `Custom` mode.
    pub(super) fn effective_cron(&self, cx: &mut Context<Self>) -> String {
        match self.state.cron_builder.mode {
            CronMode::Custom => self.sched_cron.read(cx).content(),
            _ => self.state.cron_builder.to_cron(),
        }
    }

    /// Live confirmation of the chosen cadence: a plain-English summary plus the
    /// next few real fire times (computed by the `cron` crate — the same engine
    /// that actually schedules), so the user sees exactly what they configured.
    fn cron_preview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.state.cron_builder.mode;
        let expr = self.effective_cron(cx);
        let trimmed = expr.trim();
        let desc = if mode == CronMode::Custom {
            if trimmed.is_empty() {
                "Enter a cron expression".to_string()
            } else {
                format!("Custom: {trimmed}")
            }
        } else {
            self.state.cron_builder.describe()
        };
        let runs = if trimmed.is_empty() {
            Vec::new()
        } else {
            warren_core::scheduler::upcoming_labels(
                &ScheduleSpec::new(trimmed),
                format::now_secs(),
                3,
            )
        };
        let mut col = div().flex().flex_col().gap_1().child(muted(desc));
        if !trimmed.is_empty() && runs.is_empty() {
            col = col.child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::DANGER))
                    .child("Invalid cron expression"),
            );
        } else if !runs.is_empty() {
            col = col.child(faint(format!("Next: {}", runs.join("  ·  "))));
        }
        col
    }

    /// Wake-from-suspend toggle pill for the add-schedule form. When on, the
    /// run gets armed by an RTC-wake system unit (`warren timer wake-sync`).
    pub(super) fn render_wake_toggle(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let on = self.state.schedule_wake;
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(faint("Wake machine from suspend"))
            .child(
                div()
                    .id("sched-wake")
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .text_sm()
                    .bg(rgb(if on { theme::ACCENT } else { theme::PANEL }))
                    .text_color(rgb(if on { theme::ON_ACCENT } else { theme::MUTED }))
                    .border_1()
                    .border_color(rgb(theme::BORDER))
                    .when(!on, |s| s.hover(|s| s.bg(rgb(theme::PANEL_HOVER))))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.schedule_wake = !this.state.schedule_wake;
                        cx.notify();
                    }))
                    .child(if on { "Wake: on" } else { "Wake: off" }),
            )
            .child(muted(
                "Needs `warren timer wake-sync` (sudo). Wakes from suspend only.",
            ))
    }
}
