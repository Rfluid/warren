use super::*;

impl Warren {
    // ---- Approvals ------------------------------------------------------

    pub(super) fn render_approvals(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let editing = self.state.editing_draft_id.clone();
        let query = self.appr_search.read(cx).content();
        let status_filter = &self.state.approval_status_filter;
        let rows = self
            .state
            .approvals
            .iter()
            .filter(|a| status_filter.is_empty() || status_filter.contains(&a.state))
            .filter(|a| {
                matches_query(
                    &query,
                    &[
                        &a.actuator,
                        a.reason.as_deref().unwrap_or(""),
                        a.source.as_deref().unwrap_or(""),
                        a.draft.as_deref().unwrap_or(""),
                        &format::payload_summary(a),
                        &a.id,
                        &format!("{:?}", a.state),
                    ],
                )
            })
            .enumerate()
            .map(|(ix, a)| {
                let outward = is_outward(&a.actuator);
                let pending = a.state == ApprovalState::Pending;
                let is_editing = editing.as_deref() == Some(a.id.as_str());

                let mut head: Vec<AnyElement> = vec![
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(sel(("appr-actuator", ix), a.actuator.clone()))
                        .into_any_element(),
                    chip(format!("{:?}", a.state), approval_state_color(a.state))
                        .into_any_element(),
                ];
                if outward {
                    head.push(chip("outward · always gated", theme::OUTWARD).into_any_element());
                }
                head.push(div().flex_1().into_any_element());
                head.push(faint(format::ago(a.created_at)).into_any_element());

                let mut body: Vec<AnyElement> = Vec::new();
                if let Some(reason) = &a.reason {
                    body.push(
                        sel_muted(("appr-why", ix), format!("why: {reason}")).into_any_element(),
                    );
                }
                if let Some(src) = &a.source {
                    body.push(
                        sel_faint(("appr-from", ix), format!("from: {src}")).into_any_element(),
                    );
                }
                let summary = format::payload_summary(a);
                if !summary.is_empty() {
                    body.push(sel_muted(("appr-summary", ix), summary).into_any_element());
                }

                // Draft + actions.
                let mut actions: Vec<AnyElement> = Vec::new();
                if outward {
                    if is_editing {
                        body.push(self.draft_editor.clone().into_any_element());
                        let id = a.id.clone();
                        actions.push(
                            button(("send", ix), "Send", theme::OK, theme::ON_ACCENT)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let text = this.draft_editor.read(cx).content();
                                    this.state.approve(id.clone(), Some(text));
                                    cx.notify();
                                }))
                                .into_any_element(),
                        );
                        let save_id = a.id.clone();
                        actions.push(
                            button(("save-draft", ix), "Save", theme::ACCENT, theme::ON_ACCENT)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let text = this.draft_editor.read(cx).content();
                                    this.state.save_draft_edit(save_id.clone(), text);
                                    cx.notify();
                                }))
                                .into_any_element(),
                        );
                        actions.push(
                            icon_ghost(("cancel-edit", ix), "icons/x.svg", theme::MUTED)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.cancel_edit_draft();
                                    cx.notify();
                                }))
                                .into_any_element(),
                        );
                    } else {
                        if let Some(d) = &a.draft {
                            body.push(
                                div()
                                    .p_2()
                                    .rounded_md()
                                    .bg(rgb(theme::BG))
                                    .text_color(rgb(theme::TEXT))
                                    .child(sel(("draft-view", ix), d.clone()))
                                    .into_any_element(),
                            );
                        }
                        if pending {
                            let edit_id = a.id.clone();
                            actions.push(
                                icon_ghost(("edit", ix), "icons/pencil.svg", theme::ACCENT)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        let draft = this
                                            .state
                                            .approvals
                                            .iter()
                                            .find(|x| x.id == edit_id)
                                            .and_then(|x| x.draft.clone())
                                            .unwrap_or_default();
                                        this.state.begin_edit_draft(edit_id.clone());
                                        this.draft_editor
                                            .update(cx, |i, cx| i.set_content(draft, cx));
                                        let h = this.draft_editor.read(cx).focus_handle(cx);
                                        window.focus(&h);
                                        cx.notify();
                                    }))
                                    .into_any_element(),
                            );
                        }
                    }
                }
                if pending && !is_editing {
                    let approve_id = a.id.clone();
                    actions.push(
                        icon_button(
                            ("approve", ix),
                            "icons/check.svg",
                            theme::OK,
                            theme::ON_ACCENT,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.approve(approve_id.clone(), None);
                            cx.notify();
                        }))
                        .into_any_element(),
                    );
                    let reject_id = a.id.clone();
                    actions.push(
                        icon_button(
                            ("reject", ix),
                            "icons/x.svg",
                            theme::DANGER,
                            theme::ON_ACCENT,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.reject(reject_id.clone());
                            cx.notify();
                        }))
                        .into_any_element(),
                    );
                }

                card()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .children(head),
                    )
                    .children(body)
                    .children(if actions.is_empty() {
                        None
                    } else {
                        Some(div().flex().flex_row().gap_2().mt_1().children(actions))
                    })
            })
            .collect::<Vec<_>>();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_title("Approval queue — the safety gate"))
            .child(muted(
                "Outward sends (*.send) always require your approval and can never be silent.",
            ))
            .child(search_box(&self.appr_search))
            .child(self.render_approval_status_filter(cx))
            .children(if rows.is_empty() {
                Some(card().child(muted(if self.state.approvals.is_empty() {
                    "Queue empty — nothing waiting on you."
                } else {
                    "No approvals match the filter."
                })))
            } else {
                None
            })
            .children(rows)
    }
}
