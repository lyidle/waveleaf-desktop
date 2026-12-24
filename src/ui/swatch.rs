//! One native popover per open swatch. The main theme and the popover
//! share the spectrum, pointer capture, and opaque color conversions.
use super::*;
use crate::domain::color::Hsb;
use crate::ui::popup::MenuHint as _;
use gpui_kit::{
    base::Button,
    component::{
        input::{InputEvent, InputState},
        popover::Popover,
    },
};

mod fields;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Slot {
    Theme(usize),
    Caption(usize, usize),
    Background,
}

pub(super) struct Picker {
    slot: Slot,
    dark: bool,
    color: Hsb,
    format: u8,
    fields: Vec<(Entity<InputState>, Subscription)>,
    invalid: Option<usize>,
    menu: bool,
    above: bool,
}

/// A theme swatch and its trigger occupy the same slot, including when
/// the card and the selected fill have identical colors.
pub(super) fn band(n: usize, name: &'static str, color: u32, paper: u32) -> Button {
    let on = crate::domain::tones::on_color(color);
    let faint = crate::domain::tones::contrast(color, paper) < 1.4;
    let edge = crate::domain::color::blend(color, on, if faint { 18 } else { 4 });
    let id = SharedString::from(format!("preview-color-{n}"));
    Button::new(SharedString::from(format!("trigger-{id}")))
        .size_full()
        .accessibility_label(format!("{name} #{color:06X}"))
        .child(
            div()
                .control(id.clone())
                .size_full()
                .bg(rgb(color))
                .flex()
                .items_center()
                .justify_center()
                .border_1()
                .border_color(rgb(edge))
                .rounded(px(6.))
                .cursor_pointer()
                .group(id.clone())
                .hover(move |s| s.border_color(rgb(on)))
                .child(
                    svg()
                        .path("icons/pencil.svg")
                        .size(px(14.))
                        .text_color(rgb(on))
                        .invisible()
                        .group_hover(id, |v| v.visible()),
                )
                .menu_hint(move |w, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(format!("{name}  #{color:06X}"))
                        .build(w, cx)
                }),
        )
}

fn sample(color: u32, size: f32, i: Ink) -> Div {
    div()
        .size(px(size))
        .rounded(px(4.))
        .bg(rgb(color))
        .border_1()
        .border_color(rgb(i.border))
}

impl Center {
    pub(super) fn open_color(&mut self, slot: Slot, color: u32, w: &mut Window, cx: &mut Cx) {
        self.close_color(cx);
        let mut picker = Picker {
            slot,
            dark: self.i.dark,
            color: Hsb::from_rgb(color),
            format: 0,
            fields: Vec::new(),
            invalid: None,
            menu: false,
            above: w.mouse_position().y > w.viewport_size().height / 2.,
        };
        picker.set_format(0, w, cx);
        self.studio.picker = Some(Box::new(picker));
        cx.notify();
    }

    pub(super) fn close_color(&mut self, cx: &mut Cx) {
        let Some(p) = self.studio.picker.take() else {
            return;
        };
        self.studio.drag.set(None);
        if p.slot == Slot::Background && self.c.desktop.background != p.color.rgb() {
            self.preference(cx, |c| c.desktop.background = p.color.rgb());
        }
        cx.notify();
    }

    pub(super) fn dismiss_color(&mut self, w: &mut Window, cx: &mut Cx) -> bool {
        let Some(p) = &mut self.studio.picker else {
            return false;
        };
        if p.menu {
            p.menu = false;
            cx.notify();
        } else {
            self.close_color(cx);
            self.focus.focus(w, cx);
        }
        true
    }

    fn edit_color(
        &mut self,
        w: &mut Window,
        cx: &mut Cx,
        edit: impl FnOnce(&mut Picker, &mut Window, &mut Cx),
    ) {
        let Some(p) = &mut self.studio.picker else {
            return;
        };
        let before = p.color.rgb();
        edit(p, w, cx);
        let color = p.color.rgb();
        if before != color {
            match p.slot {
                Slot::Theme(n) => {
                    self.studio.draft.tune.overrides[usize::from(p.dark)][n] = Some(color);
                    self.preview(w, cx, false);
                }
                Slot::Caption(n, mode) => {
                    if let Some(draft) = &mut self.captions.draft {
                        draft.set_color(n, mode, color);
                    }
                }
                Slot::Background => {}
            }
        }
        cx.notify();
    }

    pub(super) fn pick_color(&mut self, plane: bool, x: f32, y: f32, w: &mut Window, cx: &mut Cx) {
        self.edit_color(w, cx, |p, w, cx| {
            if plane {
                p.color.s = x;
                p.color.b = 1. - y;
            } else {
                p.color.h = x * 360.;
            }
            p.sync_fields(w, cx);
        });
    }

    /// The background is committed once the popover closes. Dragging a
    /// color channel must not create a database write for each mouse move.
    pub(super) fn preview_background(&self) -> u32 {
        self.studio
            .picker
            .as_ref()
            .filter(|p| matches!(p.slot, Slot::Background))
            .map_or(self.c.desktop.background, |p| p.color.rgb())
    }

    pub(super) fn color_field(
        &self,
        slot: Slot,
        label: &'static str,
        color: u32,
        cx: &Cx,
    ) -> Popover {
        let i = self.i;
        let active = self.studio.picker.as_ref().is_some_and(|p| p.slot == slot);
        let id = match slot {
            Slot::Caption(n, _) => format!("ink-{n}"),
            Slot::Background => "caption-background".to_string(),
            Slot::Theme(_) => unreachable!(),
        };
        let trigger = Button::new(SharedString::from(format!("trigger-{id}")))
            .accessibility_label(format!("{label} #{color:06X}"))
            .child(
                row()
                    .control(id)
                    .w(px(116.))
                    .h(px(32.))
                    .pl(px(5.))
                    .gap(px(8.))
                    .cursor_pointer()
                    .rounded(px(7.))
                    .border_1()
                    .border_color(rgb(if active { i.accent } else { i.border }))
                    .hover(move |s| s.border_color(rgb(i.accent)))
                    .child(sample(color, 21., i))
                    .child(text(format!("#{color:06X}"), 14., i.ink)),
            );
        self.color_popover(slot, color, trigger, cx)
    }
    pub(super) fn color_popover(
        &self,
        slot: Slot,
        color: u32,
        trigger: Button,
        cx: &Cx,
    ) -> Popover {
        let i = self.i;
        let active = self.studio.picker.as_ref().filter(|p| p.slot == slot);
        // Keep the middle of the preview visible, including on a short window.
        let anchor = match slot {
            Slot::Caption(0 | 2, _) => Anchor::RightCenter,
            Slot::Caption(..) => Anchor::BottomRight,
            _ if active.is_some_and(|p| p.above) => Anchor::BottomCenter,
            _ => Anchor::TopCenter,
        };
        let mut popup = Popover::new(SharedString::from(format!("palette-{slot:?}")))
            .trigger(trigger)
            .open(active.is_some())
            .anchor(anchor)
            .arrow(true)
            .offset(px(4.))
            .appearance(false)
            .bg(rgb(i.card))
            .border_1()
            .border_color(rgb(i.border))
            .shadow_lg()
            .rounded(px(10.))
            .p(px(12.))
            .w(px(266.))
            .on_open_change(cx.listener(move |s, open: &bool, w, cx| {
                if *open {
                    s.open_color(slot, color, w, cx);
                } else if s.studio.picker.as_ref().is_some_and(|p| p.slot == slot) {
                    s.close_color(cx);
                }
            }));
        if let Some(p) = active {
            let value = p.color.rgb();
            let copy = div()
                .id("color-copy")
                .debug_selector(|| "color-copy".into())
                .cursor_pointer()
                .aria_label(tr("复制颜色值"))
                .menu_hint(|w, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(tr("复制颜色值")).build(w, cx)
                })
                .child(sample(value, 26., i))
                .on_click(cx.listener(move |s, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(format!("#{value:06X}")));
                    s.report(Ok(()), tr("已复制当前颜色"));
                    cx.notify();
                }));
            let (field, hue) = self.color_tracks(p.color, true, cx);
            let panel = col()
                .w_full()
                .gap(px(10.))
                .child(field)
                .child(
                    row()
                        .w_full()
                        .gap(px(13.))
                        .child(grow().child(hue))
                        .child(copy),
                )
                .child(p.inputs(i, cx))
                .when(self.studio.editing.is_none(), |d| {
                    d.child(self.color_capture(cx))
                })
                .on_scroll(|_, _, cx| cx.stop_propagation());
            popup = popup.child(panel);
        }
        popup
    }
}
