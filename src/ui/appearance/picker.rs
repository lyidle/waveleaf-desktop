use super::*;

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
                    v.studio.drag = Some(index);
                    v.pick_at(index, e.position, w, cx)
                }),
            )
            .on_mouse_move(cx.listener(move |v, e: &MouseMoveEvent, w, cx| {
                if v.studio.drag == Some(index) && e.pressed_button == Some(MouseButton::Left) {
                    v.pick_at(index, e.position, w, cx)
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|v, _, _, _| v.studio.drag = None),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|v, _, _, _| v.studio.drag = None),
            )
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
                    .child(TextField::new(&self.studio.fields[n])),
            );
        }
        let mut swatches = row().justify_between();
        for (n, c) in [
            0x5264dc, 0x1677ff, 0x0891b2, 0x059669, 0xe48c20, 0xe55754, 0xd34a97, 0x8952d9,
            0x525b70,
        ]
        .into_iter()
        .enumerate()
        {
            let mut dot = clickable(format!("quick-{n}"), c, c)
                .size(px(25.))
                .rounded_full()
                .justify_center();
            if c == hsb.rgb() {
                dot = dot.child(glyph("check", 15., 0xffffff))
            }
            swatches = swatches.child(dot.on_click(cx.listener(move |v, _, w, cx| {
                if c != v.studio.draft.seed.rgb() {
                    v.studio.draft.seed = Hsb::from_rgb(c);
                    v.preview(w, cx, true)
                }
            })));
        }
        let note = if self.studio.invalid {
            tr("请检查颜色数值和范围")
        } else {
            match d.tune.format {
                1 => tr("色相 0–360°，饱和度与亮度 0–100%"),
                2 => tr("各通道范围 0–255"),
                _ => tr("输入六位色值，可包含 #"),
            }
        };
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
            .child(text(
                note,
                12.,
                if self.studio.invalid { i.red } else { i.sub },
            ))
            .child(swatches)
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
                    .on_click(cx.listener(move |v, _, w, cx| v.select_mode(k as u8, w, cx))),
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
                            v.preview(w, cx, false)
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
            div().child(TextField::new(&self.studio.name))
        };
        let mut bar = row().h(px(34.)).w_full().gap(px(3.));
        for (n, c) in [i.ink, i.accent, d.seed.themed(d.tune).rgb(), i.tint, i.bg]
            .into_iter()
            .enumerate()
        {
            let band = div().h_full().flex_1().bg(rgb(c));
            bar = bar.child(match n {
                0 => band.rounded_l(px(7.)),
                4 => band.rounded_r(px(7.)),
                _ => band,
            })
        }
        let sample = col()
            .gap(px(10.))
            .child(
                row()
                    .gap(px(12.))
                    .child(text(tr("实时预览"), 13., i.sub))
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
                clickable("reverse-hue", i.card, i.bg)
                    .h(px(36.))
                    .justify_between()
                    .child(title(tr("反转色相"), 14., i.ink))
                    .child(toggle(d.tune.flip, i))
                    .on_click(cx.listener(|v, _, w, cx| {
                        v.studio.draft.tune.flip = !v.studio.draft.tune.flip;
                        v.preview(w, cx, false)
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
