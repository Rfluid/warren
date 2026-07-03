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
                .filter(|b| {
                    read_filter.is_empty()
                        || read_filter.iter().any(|f| match f {
                            FeedReadFilter::Read => b.read_at.is_some(),
                            FeedReadFilter::Unread => b.read_at.is_none(),
                        })
                })
                .filter(|b| matches_query(&query, &[&b.title, &b.body, &b.tags.join(" "), &b.id]))
                .enumerate()
                .map(|(ix, b)| {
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
                    for (ti, tag) in b.tags.iter().enumerate() {
                        head.push(
                            sel_chip(("brief-tag", ix * 100 + ti), tag.clone(), theme::ACCENT)
                                .into_any_element(),
                        );
                    }
                    head.push(div().flex_1().into_any_element());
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

                    // Actions: mark read/unread toggle + two-step delete.
                    let read_id = b.id.clone();
                    let mut actions = div().flex().flex_row().items_center().gap_2().child(
                        ghost(
                            ("brief-read", ix),
                            if unread { "Mark read" } else { "Mark unread" },
                            theme::MUTED,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.set_brief_read(read_id.clone(), unread);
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
                            cx,
                        ))
                        .child(actions)
                })
                .collect::<Vec<_>>();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_title("Feed"))
            .child(muted(
                "Read-only briefs the agent posts for you — recaps, metrics summaries, digests. \
                 Nothing here acts; it is just for you to read.",
            ))
            .child(self.render_feed_read_filter(cx))
            .child(search_box(&self.feed_search))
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
}
