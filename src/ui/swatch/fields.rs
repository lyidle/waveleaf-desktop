use super::*;
use gpui_kit::component::Sizable;

const FORMATS: [&str; 3] = ["HEX", "HSB", "RGB"];
const CHANNELS: [&[&str]; 3] = [&["HEX"], &["H", "S", "B"], &["R", "G", "B"]];

impl Picker {
    pub(super) fn set_format(&mut self, format: u8, w: &mut Window, cx: &mut Cx) {
        self.menu = false;
        self.format = format;
        self.invalid = None;
        self.fields.clear();
        let values = self.color.values(format);
        for value in values.into_iter().take(CHANNELS[format as usize].len()) {
            let field = cx.new(|cx| InputState::new(w, cx).default_value(value));
            let sub = cx.subscribe_in(&field, w, Center::color_input);
            self.fields.push((field, sub));
        }
    }

    pub(super) fn sync_fields(&mut self, w: &mut Window, cx: &mut Cx) {
        self.invalid = None;
        for ((field, _), value) in self.fields.iter().zip(self.color.values(self.format)) {
            if field.read(cx).value().as_ref() != value {
                field.update(cx, |f, cx| f.set_value(value, w, cx));
            }
        }
    }

    fn formats(&self, i: Ink, cx: &Cx) -> Popover {
        let trigger = Button::new("channel-format")
            .accessibility_label(tr("颜色格式"))
            .child(
                row()
                    .id("color-format")
                    .debug_selector(|| "color-format".into())
                    .h(px(30.))
                    .gap(px(4.))
                    .cursor_pointer()
                    .child(text(FORMATS[self.format as usize], 13., i.ink))
                    .child(glyph("chevron-down", 13., i.sub)),
            );
        let mut menu = Popover::new("color-formats")
            .open(self.menu)
            .on_open_change(cx.listener(|s, open: &bool, _, cx| {
                if let Some(p) = &mut s.studio.picker {
                    p.menu = *open;
                    cx.notify();
                }
            }))
            .anchor(Anchor::BottomLeft)
            .appearance(false)
            .bg(rgb(i.card))
            .border_1()
            .border_color(rgb(i.border))
            .rounded(px(8.))
            .shadow_md()
            .p(px(4.))
            .w(px(92.))
            .trigger(trigger);
        if self.menu {
            for (n, label) in FORMATS.into_iter().enumerate() {
                let active = n == self.format as usize;
                menu = menu.child(
                    clickable(
                        format!("color-{label}"),
                        if active { i.tint } else { i.card },
                        i.tint,
                    )
                    .debug_selector(|| format!("color-{label}"))
                    .h(px(28.))
                    .w_full()
                    .px(px(8.))
                    .justify_between()
                    .child(text(label, 13., if active { i.accent } else { i.ink }))
                    .when(active, |v| v.child(glyph("check", 13., i.accent)))
                    .on_click(cx.listener(move |s, _, w, cx| {
                        if let Some(p) = &mut s.studio.picker {
                            p.set_format(n as u8, w, cx);
                            cx.notify();
                        }
                    })),
                );
            }
        }
        menu
    }

    pub(super) fn inputs(&self, i: Ink, cx: &Cx) -> Div {
        let mut inputs = row().w_full().gap(px(5.)).child(self.formats(i, cx));
        for (n, ((field, _), &channel)) in self
            .fields
            .iter()
            .zip(CHANNELS[self.format as usize])
            .enumerate()
        {
            let hex = self.format == 0;
            let invalid = self.invalid == Some(n);
            let mut cell = row()
                .id(("swatch-input", n))
                .debug_selector(|| format!("color-value-{n}"))
                .flex_1()
                .min_w_0()
                .h(px(30.))
                .px(px(if hex { 8. } else { 5. }))
                .gap(px(3.))
                .rounded(px(6.))
                .border_1()
                .border_color(rgb(if invalid { i.red } else { i.border }))
                .in_focus(move |s| s.border_color(rgb(if invalid { i.red } else { i.accent })));
            if !hex {
                cell = cell.child(text(channel, 12., i.sub));
            }
            if invalid {
                cell = cell.menu_hint(|w, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(tr("颜色值超出范围或格式有误"))
                        .build(w, cx)
                });
            }
            let input = crate::ui::popup::field(field)
                .aria_label(if hex {
                    tr("六位十六进制颜色")
                } else {
                    channel
                })
                .small()
                .appearance(false)
                .bordered(false)
                .focus_bordered(false)
                .p_0()
                .text_size(px(14.))
                .text_color(rgb(i.ink));
            inputs = inputs.child(cell.child(grow().child(input)));
        }
        inputs
    }
}

impl Center {
    fn color_input(
        &mut self,
        field: &Entity<InputState>,
        event: &InputEvent,
        w: &mut Window,
        cx: &mut Cx,
    ) {
        let Some(p) = self.studio.picker.as_ref() else {
            return;
        };
        let Some(n) = p.fields.iter().position(|(f, _)| f == field) else {
            return;
        };
        match event {
            InputEvent::Change => {
                let text = field.read(cx).value();
                self.edit_color(w, cx, |p, _, _| {
                    let mut values = p.color.values(p.format);
                    // Ignore the synthetic change generated while syncing a drag.
                    if text.as_ref() == values[n] {
                        p.invalid = None;
                        return;
                    }
                    values[n] = text.to_string();
                    if let Some(mut next) = Hsb::read(p.format, values) {
                        if next.s == 0. && p.format != 1 {
                            next.h = p.color.h;
                        }
                        if p.format == 1 {
                            // Only edit the typed channel. The other labels are rounded for display.
                            match n {
                                0 => p.color.h = next.h,
                                1 => p.color.s = next.s,
                                _ => p.color.b = next.b,
                            }
                        } else {
                            p.color = next;
                        }
                        p.invalid = None;
                    } else {
                        p.invalid = Some(n);
                    }
                });
            }
            InputEvent::PressEnter { .. } if p.invalid.is_none() => {
                self.dismiss_color(w, cx);
            }
            InputEvent::Blur if p.invalid.is_some() => {
                self.edit_color(w, cx, |p, w, cx| p.sync_fields(w, cx))
            }
            _ => {}
        }
    }
}
