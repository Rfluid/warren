use super::*;

impl Warren {
    /// Kick off a manual refresh with visible feedback: flip `refreshing` so the
    /// button shows a spinner this frame, then run the (synchronous) reload from
    /// a spawned task with a small floor so the spinner is actually perceptible.
    pub(super) fn start_refresh(&mut self, cx: &mut Context<Self>) {
        if self.state.refreshing {
            return;
        }
        self.state.refreshing = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(400))
                .await;
            this.update(cx, |this, cx| {
                this.state.refresh();
                this.state.refreshing = false;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Kick off an integration lifecycle op with the same visible feedback the
    /// Refresh button gets: mark the op in-flight so its button shows a spinner
    /// this frame, then run the (blocking) op from a spawned task with a small
    /// floor so the spinner is perceptible. Re-clicks while busy are ignored.
    fn start_integration_op(&mut self, op: LifecycleOp, id: String, cx: &mut Context<Self>) {
        if self.state.inflight_integrations.contains_key(&id) {
            return;
        }
        self.state.inflight_integrations.insert(id.clone(), op);
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(400))
                .await;
            this.update(cx, |this, cx| {
                this.state.integration_op(op, id.clone());
                this.state.inflight_integrations.remove(&id);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// One integration lifecycle button with refresh-style in-flight feedback.
    /// While an op runs on this integration, the active op's button swaps in a
    /// spinner beside its label and the row's other buttons dim to inert — so
    /// every press lands with immediate, unambiguous feedback (cf. the Refresh
    /// button swapping its glyph for a spinner). `fill` is ignored when `ghosted`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn int_button(
        &self,
        cx: &mut Context<Self>,
        id: &str,
        op: LifecycleOp,
        label: &'static str,
        ghosted: bool,
        fill: u32,
        fg: u32,
        inflight: Option<LifecycleOp>,
    ) -> AnyElement {
        let elem = SharedString::from(format!("int-{}-{}", op.slug(), id));
        let base = if ghosted {
            ghost(elem, label, fg)
        } else {
            button(elem, label, fill, fg)
        };
        match inflight {
            // This very op is running: keep the label, add a spinner, no click.
            Some(running) if running == op => base
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .child(spinner(
                    SharedString::from(format!("int-{}-{}-spin", op.slug(), id)),
                    fg,
                ))
                .into_any_element(),
            // Another op on this row is running: dim out and ignore clicks.
            Some(_) => base.opacity(0.4).cursor_default().into_any_element(),
            // Idle: wire the click through the spinner-aware launcher.
            None => {
                let id = id.to_string();
                base.on_click(cx.listener(move |this, _, _, cx| {
                    this.start_integration_op(op, id.clone(), cx);
                }))
                .into_any_element()
            }
        }
    }

    /// Whether the "Update available" header chip should render: there is
    /// fetched release info, the user hasn't muted updates, and they haven't
    /// already dismissed *this exact* version.
    pub(super) fn show_update_button(&self) -> bool {
        let Some(info) = &self.update else {
            return false;
        };
        if self.state.update_dismiss_all() {
            return false;
        }
        !matches!(self.state.update_dismissed_version(), Some(v) if v == info.latest.to_string())
    }

    /// Persist a per-version dismissal so the chip stays hidden across relaunches
    /// for this release. A newer release re-shows it (the predicate compares
    /// strings). The `update` field is left set so the chip vanishes without a
    /// re-fetch this session.
    fn dismiss_update(&mut self, cx: &mut Context<Self>) {
        if let Some(info) = &self.update {
            let version = info.latest.to_string();
            self.state.dismiss_update(&version);
            cx.notify();
        }
    }

    /// The "Update available · vX.Y.Z | ×" chip in the header. A rounded
    /// container with two click targets split by a divider: the label opens the
    /// README's updating section, the trailing `×` dismisses this version.
    pub(super) fn render_update_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(info) = &self.update else {
            return div().into_any_element();
        };
        let label = format!("Update available · v{}", info.latest);

        let label_btn = div()
            .id("update-open")
            .flex()
            .flex_row()
            .items_center()
            .px_2()
            .py_0p5()
            .rounded_l_md()
            .text_xs()
            .text_color(rgb(theme::TEXT))
            .hover(|d| d.bg(rgb(theme::PANEL_HOVER)))
            .child(SharedString::from(label))
            .on_click(
                cx.listener(|this, _, _, _| this.state.open_url(updater::UPDATE_INSTRUCTIONS_URL)),
            );

        let divider = div().w(px(1.)).h(px(14.)).bg(rgb(theme::BORDER));

        let dismiss_btn = div()
            .id("update-dismiss")
            .flex()
            .items_center()
            .justify_center()
            .h_full()
            .w(px(20.))
            .rounded_r_md()
            .text_xs()
            .text_color(rgb(theme::MUTED))
            .hover(|d| d.bg(rgb(theme::PANEL_HOVER)).text_color(rgb(theme::TEXT)))
            .child("×")
            .on_click(cx.listener(|this, _, _, cx| this.dismiss_update(cx)));

        div()
            .flex()
            .flex_row()
            .items_center()
            .rounded_md()
            .border_1()
            .border_color(rgb(theme::ACCENT))
            .bg(rgb(theme::PANEL))
            .child(label_btn)
            .child(divider)
            .child(dismiss_btn)
            .into_any_element()
    }
}
