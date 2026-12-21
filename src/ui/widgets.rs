//! Shared layouts for collections and switches between peer views.
use super::*;
use gpui_kit::component::{
    Sizable,
    tab::{Tab, TabBar},
};

pub(super) fn tabs(
    id: &'static str,
    items: impl IntoIterator<Item = (String, String)>,
    selected: usize,
    cx: &mut Cx,
    on_select: impl Fn(&mut Center, usize, &mut Window, &mut Cx) + 'static,
) -> TabBar {
    let children = items.into_iter().map(|(key, label)| {
        Tab::new()
            .cursor_pointer()
            .label(label)
            .debug_selector(|| key)
    });
    // Underline paints both the baseline and the moving indicator. Keep extra
    // controls in the suffix so this single line spans the entire toolbar.
    TabBar::new(id)
        .underline()
        .small()
        .max_width(px(185.))
        .w_full()
        .min_w_0()
        .flex_shrink_0()
        .children(children)
        .selected_index(selected)
        .on_click(cx.listener(move |v, index: &usize, w, cx| {
            on_select(v, *index, w, cx);
            cx.notify();
        }))
}

pub(super) fn list_card(i: Ink) -> Div {
    surface(i).min_w_0().p(px(9.)).gap(px(2.)).flex_shrink_0()
}
pub(super) fn list_title(label: impl Into<SharedString>, count: usize, i: Ink) -> Div {
    row()
        .px(px(13.))
        .h(px(34.))
        .min_w_0()
        .gap(px(9.))
        .flex_shrink_0()
        .child(title(label, 14., i.accent).min_w_0().truncate())
        .child(text(count.to_string(), 12., i.sub).flex_shrink_0())
        .child(grow())
}
pub(super) fn list_item(id: impl Into<ElementId>, i: Ink, selected: bool) -> Stateful<Div> {
    row()
        .id(id)
        .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
        .on_hover(|_, w, _| w.refresh())
        .min_w_0()
        .w_full()
        .h(px(56.))
        .px(px(12.))
        .rounded(px(9.))
        .gap(px(6.))
        .flex_shrink_0()
        .bg(rgb(if selected { i.tint } else { i.card }))
        .hover(move |v| {
            v.bg(rgb(if selected {
                blend(i.tint, i.accent, 8)
            } else {
                i.bg
            }))
        })
}

use gpui_kit::component::input::InputState;
/// Share the same outside-click and activation behavior in the workspace
/// and the installer. Capture only for the active field, before another
/// control (e.g. the draggable title bar) can consume the pointer press.
#[derive(IntoElement)]
pub(super) struct TextField {
    state: Entity<InputState>,
    search: bool,
    path: Option<(&'static str, bool)>,
}

impl TextField {
    pub(super) fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
            search: false,
            path: None,
        }
    }
    pub(super) fn search(state: &Entity<InputState>) -> Self {
        Self {
            search: true,
            ..Self::new(state)
        }
    }
    pub(super) fn path(state: &Entity<InputState>, label: &'static str, readonly: bool) -> Self {
        Self {
            path: Some((label, readonly)),
            ..Self::new(state)
        }
    }
}

impl RenderOnce for TextField {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = self.state.focus_handle(cx);
        let mut field = div().w_full().min_w_0();
        if self.path.is_some() || focus.is_focused(w) {
            field = field.on_mouse_down_out(move |event, w, cx| {
                if event.button == MouseButton::Left && focus.is_focused(w) {
                    w.blur(cx);
                }
            });
        }
        let input = crate::ui::popup::field(&self.state)
            .cleanable(self.search)
            .focus_bordered(w.is_window_active());
        let input = if let Some((label, readonly)) = self.path {
            input.aria_label(label).readonly(readonly)
        } else if self.search {
            input.prefix(glyph(
                "search",
                15.,
                if component::Theme::global(cx).is_dark() {
                    0xa5adbf
                } else {
                    0x717b92
                },
            ))
        } else {
            input
        };
        field.child(input)
    }
}

impl Center {
    pub(super) fn head(&self, label: &str, sub: &str) -> Div {
        row().h(px(62.)).flex_shrink_0().gap(px(10.)).child(
            col()
                .flex_1()
                .min_w_0()
                .gap(px(4.))
                .child(title(label.to_string(), 23., self.i.ink))
                .child(text(sub.to_string(), 12., self.i.sub)),
        )
    }
}
