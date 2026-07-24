use super::*;

const COPIED_STATE_DURATION: Duration = Duration::from_secs(2);

struct CodeCopyState {
    copied_at: Option<Instant>,
}

impl CodeCopyState {
    fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self { copied_at: None }
    }

    fn is_copied(&self) -> bool {
        self.copied_at
            .is_some_and(|copied_at| copied_at.elapsed() < COPIED_STATE_DURATION)
    }
}

#[derive(IntoElement)]
struct CodeCopyButton {
    id: ElementId,
    code: SharedString,
    visible_on_hover: bool,
}

pub(super) fn code_copy_button(
    id: impl Into<ElementId>,
    code: impl Into<SharedString>,
    visible_on_hover: bool,
) -> AnyElement {
    CodeCopyButton {
        id: id.into(),
        code: code.into(),
        visible_on_hover,
    }
    .into_any_element()
}

impl RenderOnce for CodeCopyButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state: Entity<CodeCopyState> =
            window.use_keyed_state(self.id.clone(), cx, CodeCopyState::new);
        let is_copied = state.read(cx).is_copied();
        let icon = if is_copied {
            "icons/check.svg"
        } else {
            "icons/copy.svg"
        };
        let color = if is_copied { theme::OK } else { theme::MUTED };
        let code = self.code.clone();
        let state_for_click = state.clone();

        let mut button = div()
            .id(self.id)
            .flex()
            .items_center()
            .justify_center()
            .size(px(20.))
            .rounded_md()
            .cursor_pointer()
            // Match the Preview/Code toggle pill: `PANEL_HOVER` bg stands out from
            // the `SURFACE` card (a `SURFACE` bg here read as an empty checkbox).
            .bg(rgb(theme::PANEL_HOVER))
            .border_1()
            .border_color(rgb(theme::BORDER))
            .hover(|s| s.border_color(rgb(theme::MUTED)))
            .child(
                svg()
                    .path(icon)
                    .size(px(13.))
                    .text_color(rgb(color))
                    .flex_shrink_0(),
            )
            .on_click(move |_, _window, cx| {
                state_for_click.update(cx, |state, _cx| {
                    state.copied_at = Some(Instant::now());
                });
                cx.stop_propagation();
                cx.write_to_clipboard(ClipboardItem::new_string(code.to_string()));

                let state_id = state_for_click.entity_id();
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(COPIED_STATE_DURATION).await;
                    cx.update(|cx| cx.notify(state_id)).ok();
                })
                .detach();
            });

        if self.visible_on_hover && !is_copied {
            button = button
                .opacity(0.0)
                .group_hover("code_block", |s| s.opacity(1.0));
        }

        button
    }
}
