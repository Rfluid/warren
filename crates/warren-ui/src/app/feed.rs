use super::*;

impl Warren {
    // ---- Feed (read-only briefs) ---------------------------------------

    pub(super) fn render_feed(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.feed_search.read(cx).content();
        let read_filter = &self.state.feed_read_filter;
        let rows =
            self.state
                .briefs
                .iter()
                .filter(|b| brief_matches(b, read_filter, &query))
                .enumerate()
                .map(|(ix, b)| {
                    // Editing this one? Swap the row for the inline edit form.
                    if self.state.editing_brief_id.as_deref() == Some(b.id.as_str()) {
                        return self.render_brief_edit_form(cx).into_any_element();
                    }
                    let unread = b.read_at.is_none();

                    // Head: unread dot, title, tags, age, id, expand chevron.
                    let mut head: Vec<AnyElement> = Vec::new();
                    if unread {
                        head.push(chip("unread", theme::GATE).into_any_element());
                    }
                    head.push(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child(sel(("brief-title", ix), b.title.clone()))
                            .into_any_element(),
                    );
                    let tags: Vec<AnyElement> = b
                        .tags
                        .iter()
                        .enumerate()
                        .map(|(ti, tag)| {
                            sel_chip(("brief-tag", ix * 100 + ti), tag.clone(), theme::ACCENT)
                                .into_any_element()
                        })
                        .collect();
                    head.push(
                        div()
                            .id(("brief-tags", ix))
                            .flex()
                            .flex_row()
                            .flex_1()
                            .min_w_0()
                            .gap_2()
                            .overflow_x_scroll()
                            .children(tags)
                            .into_any_element(),
                    );
                    head.push(faint(format::ago(b.created_at)).into_any_element());
                    head.push(sel_faint(("brief-id", ix), b.id.clone()).into_any_element());

                    // Body renders as markdown; collapsed by default with a
                    // chevron that toggles full text. Truncation is block-granular
                    // (see `markdown::render`) so it never cuts mid-syntax.
                    const BODY_LIMIT: usize = 240;
                    let expanded = self.state.expanded_briefs.contains(&b.id);
                    let body_has_more = markdown::has_more(&b.body, BODY_LIMIT);
                    let md_key = format!("brief:{}", b.id);
                    let raw = self.state.raw_markdown.contains(&md_key);
                    head.push(
                        markdown_mode_toggle(("brief-md-mode", ix), md_key.clone(), raw, cx)
                            .into_any_element(),
                    );
                    if body_has_more {
                        let id = b.id.clone();
                        head.push(
                            icon_plain(
                                ("brief-expand", ix),
                                if expanded {
                                    "icons/chevron-up.svg"
                                } else {
                                    "icons/chevron-down.svg"
                                },
                                theme::MUTED,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.state.toggle_brief_expanded(id.clone());
                                cx.notify();
                            }))
                            .into_any_element(),
                        );
                    }

                    // Actions: mark read/unread toggle + edit + two-step delete.
                    let read_id = b.id.clone();
                    let edit_id = b.id.clone();
                    let (edit_title, edit_body, edit_tags) =
                        (b.title.clone(), b.body.clone(), b.tags.join(" "));
                    let mut actions = div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            ghost(
                                ("brief-read", ix),
                                if unread { "Mark read" } else { "Mark unread" },
                                theme::MUTED,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.state.set_brief_read(read_id.clone(), unread);
                                    cx.notify();
                                },
                            )),
                        )
                        .child(
                            icon_ghost(("brief-edit", ix), "icons/pencil.svg", theme::ACCENT)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state.editing_brief_id = Some(edit_id.clone());
                                    this.edit_brief_title
                                        .update(cx, |i, cx| i.set_content(edit_title.clone(), cx));
                                    this.edit_brief_body
                                        .update(cx, |i, cx| i.set_content(edit_body.clone(), cx));
                                    this.edit_brief_tags
                                        .update(cx, |i, cx| i.set_content(edit_tags.clone(), cx));
                                    cx.notify();
                                })),
                        );
                    let armed = self.state.confirm_remove_brief.as_deref() == Some(b.id.as_str());
                    let arm_id = b.id.clone();
                    let cancel_id = b.id.clone();
                    let rm_id = b.id.clone();
                    if armed {
                        actions = actions
                            .child(faint("Remove?"))
                            .child(
                                icon_ghost(("brief-rm-ok", ix), "icons/check.svg", theme::DANGER)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.state.delete_brief(rm_id.clone());
                                        this.state.confirm_remove_brief = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                icon_ghost(("brief-rm-no", ix), "icons/x.svg", theme::MUTED)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.state.confirm_remove_brief.as_deref()
                                            == Some(cancel_id.as_str())
                                        {
                                            this.state.confirm_remove_brief = None;
                                        }
                                        cx.notify();
                                    })),
                            );
                    } else {
                        actions = actions.child(
                            icon_ghost(("brief-rm", ix), "icons/trash.svg", theme::DANGER)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.state.confirm_remove_brief = Some(arm_id.clone());
                                    cx.notify();
                                })),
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
                        .child(markdown_view(
                            ix,
                            &b.body,
                            raw,
                            expanded,
                            BODY_LIMIT,
                            self.state.raw_markdown_diagrams.clone(),
                            self.main_scroll.clone(),
                            cx,
                        ))
                        .child(actions)
                        .into_any_element()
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
                    .child(section_title("Feed"))
                    .child(
                        ghost(
                            "brief-add-toggle",
                            if self.state.brief_form_open {
                                "− New brief"
                            } else {
                                "+ New brief"
                            },
                            theme::ACCENT,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state.brief_form_open = !this.state.brief_form_open;
                            cx.notify();
                        })),
                    ),
            )
            .child(muted(
                "Read-only briefs the agent posts for you — recaps, metrics summaries, digests. \
                 Nothing here acts; it is just for you to read.",
            ))
            .children(if self.state.brief_form_open {
                Some(self.render_brief_form(cx))
            } else {
                None
            })
            .child(search_box(&self.feed_search))
            .child(self.render_feed_read_filter(cx))
            .children(if rows.is_empty() {
                Some(card().child(muted(if self.state.briefs.is_empty() {
                    "No briefs yet."
                } else {
                    "No briefs match the filter."
                })))
            } else {
                None
            })
            .children(rows)
    }

    fn render_brief_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        card()
            .child(section_title("New brief"))
            .child(field("Title", &self.brief_title))
            .child(field("Body", &self.brief_body))
            .child(field("Tags", &self.brief_tags))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        button("brief-create", "Create", theme::ACCENT, theme::ON_ACCENT).on_click(
                            cx.listener(|this, _, _, cx| {
                                let title = this.brief_title.read(cx).content();
                                let body = this.brief_body.read(cx).content();
                                let tags = this.brief_tags.read(cx).content();
                                this.state.add_brief(title, body, tags);
                                if !this.state.status_is_error {
                                    this.brief_title.update(cx, |i, cx| i.clear(cx));
                                    this.brief_body.update(cx, |i, cx| i.clear(cx));
                                    this.brief_tags.update(cx, |i, cx| i.clear(cx));
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        ghost("brief-cancel", "Cancel", theme::MUTED).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.state.brief_form_open = false;
                                cx.notify();
                            },
                        )),
                    ),
            )
    }

    fn render_brief_edit_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        card()
            .child(section_title("Edit brief"))
            .child(field("Title", &self.edit_brief_title))
            .child(field("Body", &self.edit_brief_body))
            .child(field("Tags", &self.edit_brief_tags))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        button("brief-save", "Save", theme::ACCENT, theme::ON_ACCENT).on_click(
                            cx.listener(|this, _, _, cx| {
                                let Some(id) = this.state.editing_brief_id.clone() else {
                                    return;
                                };
                                let title = this.edit_brief_title.read(cx).content();
                                let body = this.edit_brief_body.read(cx).content();
                                let tags = this.edit_brief_tags.read(cx).content();
                                this.state.update_brief(id, title, body, tags);
                                cx.notify();
                            }),
                        ),
                    )
                    .child(ghost("brief-edit-cancel", "Cancel", theme::MUTED).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.state.editing_brief_id = None;
                            cx.notify();
                        }),
                    )),
            )
    }
}
