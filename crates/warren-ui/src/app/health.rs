use super::*;

impl Warren {
    // ---- Sync & Health --------------------------------------------------

    pub(super) fn render_health(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let status = self.state.sync_status();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_title("Git sync"))
            .child(
                card()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(
                                button("sync-commit", "Commit", theme::ACCENT, theme::ON_ACCENT)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.state.commit();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                ghost("sync-push", "Push", theme::TEXT).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.state.push();
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                ghost("sync-pull", "Pull", theme::TEXT).on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.state.pull();
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(faint("git status"))
                    .child(
                        div()
                            .p_2()
                            .rounded_md()
                            .bg(rgb(theme::BG))
                            .text_xs()
                            .text_color(rgb(theme::MUTED))
                            .child(sel(
                                "git-status",
                                if status.trim().is_empty() {
                                    "clean".to_string()
                                } else {
                                    status
                                },
                            )),
                    ),
            )
    }

    // ---- Status bar -----------------------------------------------------

    pub(super) fn render_status_bar(&self, cx: &App) -> impl IntoElement {
        let color = if self.state.status_is_error {
            theme::DANGER
        } else {
            theme::MUTED
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .h(px(28.))
            .px_4()
            .bg(rgb(theme::SURFACE))
            .border_t_1()
            .border_color(rgb(theme::BORDER))
            .text_xs()
            .text_color(rgb(color))
            // A fresh notice from the selection layer (e.g. "Copied link: …")
            // takes the line for a few seconds, then the engine status returns.
            .child(sel(
                "status-bar",
                match selectable_text::notice(cx) {
                    Some(notice) => format::truncate(&notice, 200),
                    None => format::truncate(&self.state.status, 200),
                },
            ))
    }
}
