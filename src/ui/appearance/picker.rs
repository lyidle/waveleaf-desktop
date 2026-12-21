use super::*;
use crate::ui::popup::MenuHint as _;

fn gradient(a: u32, b: u32) -> Background {
    linear_gradient(
        90.,
        linear_color_stop(rgb(a), 0.),
        linear_color_stop(rgb(b), 1.),
    )
}
fn thumb(color: u32) -> Div {
    div()
        .size(px(16.))
        .rounded_full()
        .border_2()
        .border_color(rgb(0xffffff))
        .bg(rgb(color))
        .shadow_md()
        .absolute()
}
impl Center {
    fn pick_at(&mut self, index: usize, point: Point<Pixels>, w: &mut Window, cx: &mut Cx) {
        let area = self.studio.areas[index].get();
        if area.size.width <= px(0.) || area.size.height <= px(0.) {
            return;
        }
        let x = ((point.x - area.origin.x) / area.size.width).clamp(0., 1.);
        let y = ((point.y - area.origin.y) / area.size.height).clamp(0., 1.);
        match index {
            0 => {
                self.studio.draft.seed.s = x;
                self.studio.draft.seed.b = 1. - y;
            }
            1 => self.studio.draft.seed.h = 360. * x,
            _ => self.studio.draft.tune.contrast = (x * 200. - 100.).round() as i16,
        }
        self.preview(w, cx, true)
    }
    fn interactive_bar(&self, index: usize, d: Div, cx: &mut Cx) -> Stateful<Div> {
        let bounds = self.studio.areas[index].clone();
        d.id(("color-field", index))
            .debug_selector(|| format!("theme-track-{index}"))
            .relative()
            .cursor_pointer()
            .child(
                canvas(move |rect, _, _| bounds.set(rect), |_, _, _, _| {})
                    .absolute()
                    .size_full()
                    .top_0()
                    .left_0(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |v, e: &MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    v.clear_reveal(w);
                    v.studio.drag.set(Some(index));
                    v.pick_at(index, e.position, w, cx);
                }),
            )
    }

    // Capture at the window, including the release outside the track. No
    // view update is scheduled for ordinary pointer movement.
    fn color_capture(&self, cx: &Cx) -> impl IntoElement + use<> {
        let view = cx.weak_entity();
        let gesture = self.studio.drag.clone();
        canvas(
            |_, _, _| {},
            move |_, _, w, _| {
                let drag = gesture.clone();
                let moved = view.clone();
                w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                    if !phase.capture() {
                        return;
                    }
                    let Some(index) = drag.get() else { return };
                    if e.pressed_button != Some(MouseButton::Left) {
                        drag.set(None);
                        return;
                    }
                    let _ = moved.update(cx, |v, cx| v.pick_at(index, e.position, w, cx));
                });
                w.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
                    if phase.capture()
                        && e.button == MouseButton::Left
                        && let Some(index) = gesture.take()
                    {
                        let _ = view.update(cx, |v, cx| v.pick_at(index, e.position, w, cx));
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }
    pub(super) fn spectrum(&self, cx: &mut Cx) -> Div {
        let d = self.studio.draft;
        let i = self.i;
        let hsb = d.seed;
        let field = div()
            .w_full()
            .h(px(176.))
            .rounded(px(10.))
            .bg(gradient(0xffffff, Hsb::hue(hsb.h).rgb()))
            .child(
                div()
                    .absolute()
                    .size_full()
                    .rounded(px(10.))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(rgba(0x00000000), 0.),
                        linear_color_stop(rgb(0), 1.),
                    )),
            )
            .child(
                thumb(hsb.rgb())
                    .left(relative(hsb.s))
                    .top(relative(1. - hsb.b))
                    .ml(px(-8.))
                    .mt(px(-8.)),
            );
        let mut spectrum = row().w_full().h(px(12.)).rounded_full().overflow_hidden();
        for n in 0..6 {
            let a = Hsb::hue(n as f32 * 60.).rgb();
            let b = Hsb::hue((n + 1) as f32 * 60.).rgb();
            let segment = div().h_full().flex_1().bg(gradient(a, b));
            spectrum = spectrum.child(match n {
                0 => segment.rounded_l(px(6.)),
                5 => segment.rounded_r(px(6.)),
                _ => segment,
            });
        }
        let band = row().h(px(26.)).w_full().child(spectrum).child(
            thumb(Hsb::hue(hsb.h).rgb())
                .left(relative(hsb.h / 360.))
                .ml(px(-8.))
                .top(px(5.)),
        );
        let mut formats = row().gap(px(4.)).flex_1();
        for (k, label) in ["HEX", "HSB", "RGB"].iter().enumerate() {
            let active = d.tune.format as usize == k;
            formats = formats.child(
                choice(format!("fmt-{k}"), *label, "", i, active)
                    .flex_1()
                    .h(px(32.))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        v.studio.draft.tune.format = k as u8;
                        v.studio.sync(w, cx);
                        cx.notify()
                    })),
            );
        }
        let mut fields = row().gap(px(10.)).w_full();
        let names: &[&str] = match d.tune.format {
            1 => &["H  °", "S  %", "B  %"],
            2 => &["R", "G", "B"],
            _ => &["十六进制"],
        };
        for (n, name) in names.iter().enumerate() {
            fields = fields.child(
                col()
                    .gap(px(5.))
                    .flex_1()
                    .min_w_0()
                    .debug_selector(|| format!("scheme-value-{n}"))
                    .child(text(tr(name), 12., i.sub))
                    .child(
                        TextField::new(&self.studio.fields[n]).invalid(i.red, self.studio.invalid),
                    ),
            );
        }
        surface(i)
            .flex_shrink_0()
            .w(px(362.))
            .p(px(21.))
            .gap(px(14.))
            .child(title(tr("主要颜色"), 16., i.ink))
            .child(self.interactive_bar(0, field, cx))
            .child(self.interactive_bar(1, band, cx))
            .child(row().gap(px(12.)).child(formats).child(
                button("copy-color", tr("复制"), "copy", i, false).on_click(cx.listener(
                    |v, _, _, cx| {
                        let d = v.studio.draft;
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            d.seed.formatted(d.tune.format),
                        ));
                        v.report(Ok(()), tr("已复制当前颜色"));
                        cx.notify()
                    },
                )),
            ))
            .child(fields)
            .children(
                self.studio
                    .invalid
                    .then(|| text(tr("请检查颜色数值和范围"), 12., i.red)),
            )
            .child(self.color_capture(cx))
    }
    pub(super) fn modes(&self, cx: &mut Cx) -> Div {
        let i = self.i;
        let d = self.studio.draft;
        let mut modes = row().gap(px(6.));
        for (k, (label, icon)) in MODES.into_iter().enumerate() {
            modes = modes.child(
                choice(format!("mode{k}"), tr(label), icon, i, k == d.mode as usize)
                    .flex_1()
                    .h(px(36.))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if v.studio.draft.mode != k as u8 {
                            v.select_mode(k as u8, w, cx);
                            v.dissolve(w, cx);
                        }
                    })),
            );
        }
        modes
    }
    pub(super) fn tuning(&self, cx: &mut Cx) -> Div {
        let i = self.i;
        let d = self.studio.draft;
        let mut tones = row().gap(px(6.));
        for (k, label) in [tr("原色"), tr("柔和"), tr("鲜明"), tr("单色")]
            .iter()
            .enumerate()
        {
            let on = d.tune.tone as usize == k;
            tones = tones.child(
                choice(format!("tone{k}"), tr(label), "", i, on)
                    .flex_1()
                    .h(px(36.))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if !on {
                            v.studio.draft.tune.tone = k as u8;
                            v.preview(w, cx, false);
                            v.dissolve(w, cx)
                        }
                    })),
            );
        }
        let pos = (d.tune.contrast as f32 + 100.) / 200.;
        let track = || {
            row()
                .w_full()
                .h(px(27.))
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(10.))
                        .rounded_full()
                        .bg(rgb(i.border))
                        .child(
                            div()
                                .h_full()
                                .w(relative(pos))
                                .rounded_full()
                                .bg(rgb(i.accent)),
                        ),
                )
                .child(thumb(i.accent).left(relative(pos)).ml(px(-8.)).top(px(5.)))
        };
        let mut contrast = row().gap(px(9.));
        for (dir, name) in [(-1, "minus"), (1, "plus")] {
            if dir == 1 {
                contrast = contrast.child(grow().child(self.interactive_bar(2, track(), cx)))
            }
            contrast = contrast.child(
                button(format!("contrast{dir}"), "", name, i, false).on_click(cx.listener(
                    move |v, _, w, cx| {
                        v.studio.draft.tune.contrast =
                            (v.studio.draft.tune.contrast + dir * 5).clamp(-100, 100);
                        v.preview(w, cx, false)
                    },
                )),
            );
        }
        let editing = self.studio.editing.as_deref().unwrap_or_default();
        let name = if themes::original(editing).is_some() {
            title(scheme_label(editing), 16., i.ink).truncate()
        } else {
            col()
                .gap(px(4.))
                .child(
                    row().gap(px(6.)).child(text("*", 14., i.red)).child(
                        grow().child(
                            TextField::new(&self.studio.name)
                                .invalid(i.red, self.studio.name_error.is_some()),
                        ),
                    ),
                )
                .children(self.studio.name_error.clone().map(|s| text(s, 12., i.red)))
        };
        let mut bar = row().h(px(34.)).w_full().gap(px(3.));
        for (n, c) in [i.ink, i.accent, i.sub, i.tint, i.bg, i.card]
            .into_iter()
            .enumerate()
        {
            let name = [
                tr("正文颜色"),
                tr("强调色"),
                tr("辅助文字"),
                tr("选中底色"),
                tr("页面背景"),
                tr("卡片背景"),
            ][n];
            // The last sample is the card itself. A subtle keyline keeps
            // matching colors visible without changing their actual fill.
            let on = crate::domain::tones::on_color(c);
            let faint = crate::domain::tones::contrast(c, i.card) < 1.4;
            let edge = crate::domain::color::blend(c, on, if faint { 18 } else { 4 });
            let group = SharedString::from(format!("preview-swatch-{n}"));
            let band = div()
                .h_full()
                .flex_1()
                .bg(rgb(c))
                .flex()
                .items_center()
                .justify_center()
                .border_1()
                .border_color(rgb(edge))
                .rounded(px(6.));
            bar = bar.child(
                band.control(format!("preview-color-{n}"))
                    .role(Role::Button)
                    .aria_label(name)
                    .cursor_pointer()
                    .group(group.clone())
                    .hover(move |s| s.border_color(rgb(on)))
                    .child(
                        svg()
                            .path("icons/pencil.svg")
                            .size(px(14.))
                            .text_color(rgb(on))
                            .invisible()
                            .group_hover(group, |v| v.visible()),
                    )
                    .menu_hint(move |w, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(format!("{name}  #{c:06X}"))
                            .build(w, cx)
                    })
                    .on_click(cx.listener(move |v, _, w, cx| v.refine_color(n, name, w, cx))),
            );
        }
        let sample = col()
            .gap(px(10.))
            .child(
                row()
                    .gap(px(12.))
                    .child(
                        action("refine-color", tr("实时预览"), "pencil", i.sub, i.accent)
                            .px_0()
                            .on_click(
                                cx.listener(|v, _, w, cx| v.refine_color(1, tr("强调色"), w, cx)),
                            ),
                    )
                    .child(grow().child(name)),
            )
            .child(bar);
        surface(i)
            .flex_1()
            .min_w_0()
            .p(px(21.))
            .gap(px(15.))
            .child(sample)
            .child(title(tr("外观模式"), 15., i.ink))
            .child(self.modes(cx))
            .child(title(tr("调色板风格"), 15., i.ink))
            .child(tones)
            .child(
                switch_hit("reverse-hue")
                    .aria_toggled(d.tune.flip.into())
                    .cursor_pointer()
                    .h(px(36.))
                    .justify_between()
                    .child(title(tr("反转色相"), 14., i.ink))
                    .child(toggle(d.tune.flip, i))
                    .on_click(cx.listener(|v, _, w, cx| {
                        v.studio.draft.tune.flip = !v.studio.draft.tune.flip;
                        v.preview(w, cx, false);
                        v.dissolve(w, cx)
                    })),
            )
            .child(
                row()
                    .justify_between()
                    .child(title(tr("对比度"), 14., i.ink))
                    .child(title(format!("{}%", d.tune.contrast), 13., i.accent)),
            )
            .child(contrast)
    }
}

impl Center {
    fn refine_color(&mut self, n: usize, title: &'static str, w: &mut Window, cx: &mut Cx) {
        let ink = self.i;
        let dark = ink.dark;
        let mut draft = self.studio.draft;
        draft.tune.overrides[dark as usize][n] = None;
        let natural = draft.ink(dark);
        let values = |i: Ink| [i.ink, i.accent, i.sub, i.tint, i.bg, i.card];
        let owner = cx.weak_entity();
        crate::ui::swatch::open(
            title,
            values(ink)[n],
            values(natural)[n],
            w,
            cx,
            move |value, w, cx| {
                let _ = owner.update(cx, |v, cx| {
                    let d = &mut v.studio.draft;
                    d.tune.overrides[dark as usize][n] = value;
                    v.preview(w, cx, false);
                    v.dissolve(w, cx);
                });
            },
        );
    }
}
