//! Drag handles edit personal gains. The line includes the headphone response
//! and is computed once per configuration and source rate, never on a timer.
use super::*;
use equalizer::FREQUENCIES;

const SAMPLES: usize = 224;
pub(super) struct Response {
    key: Arc<Equalizer>,
    rate: u32,
    y: Rc<Vec<f32>>,
    compensated: f64,
}
impl Response {
    pub(super) fn new(eq: &Arc<Equalizer>, rate: u32) -> Self {
        let c = &eq.session.current;
        let program = Program::calculate(
            c,
            c.headphone.as_ref().and_then(|n| eq.headphones.get(n)),
            rate,
        );
        let points = (0..=SAMPLES)
            .map(|n| {
                let freq = 20. * 1000f64.powf(n as f64 / SAMPLES as f64);
                y(program.response_db(freq, rate))
            })
            .collect();
        Self {
            key: eq.clone(),
            rate,
            y: Rc::new(points),
            compensated: program.preamp_db(),
        }
    }
    pub(super) fn matches(&self, eq: &Arc<Equalizer>, rate: u32) -> bool {
        self.rate == rate && Arc::ptr_eq(&self.key, eq)
    }
}
fn x(hz: f64) -> f32 {
    ((hz / 20.).log10() / 3.) as f32
}
fn y(db: f64) -> f32 {
    (0.5 - db / 24.).clamp(0., 1.) as f32
}

impl Center {
    pub(super) fn eq_plot(&self, h: f32, i: Ink, cx: &Cx) -> Div {
        let state = &self.bar.eq;
        let c = &self.c.eq.session.current;
        let on = c.enabled && state.comparison.is_none();
        let accent = if on { i.accent } else { i.sub };
        let area = state.chart.clone();
        let plot = state.plot.as_ref().unwrap().y.clone();
        let compare = state.comparison.is_some();
        let mut graph = div()
            .control("eq-chart")
            .w_full()
            .relative()
            .h(px(h))
            .cursor_pointer()
            .on_prepaint(move |b, _, _| area.set(b))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e: &MouseDownEvent, _, cx| {
                    if let Some(n) = s.nearest(e.position) {
                        s.bar.eq.selected = n;
                        s.bar.eq.hover = Some(n);
                        if e.click_count >= 2 {
                            s.bar.eq.drag = None;
                            s.edit_band(n, cx, |b| b.gain = 0.);
                        } else {
                            s.bar.eq.drag = Some(Adjust::Band(n));
                            cx.notify()
                        }
                    }
                }),
            );
        for (line, label) in ["+12", "+6", "0", "−6", "−12"].into_iter().enumerate() {
            let offset = relative(line as f32 / 4.);
            graph = graph
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .w_full()
                        .h(px(1.))
                        .top(offset)
                        .bg(rgb(i.sub).opacity(if line == 2 { 0.4 } else { 0.14 })),
                )
                .child(
                    text(label, 10., i.sub)
                        .absolute()
                        .left(px(-31.))
                        .w(px(24.))
                        .text_right()
                        .top(offset)
                        .mt(px(-7.)),
                );
        }
        for v in FREQUENCIES {
            let f = x(v as f64);
            graph = graph
                .child(
                    div()
                        .absolute()
                        .left(relative(f))
                        .w(px(1.))
                        .h_full()
                        .bg(rgb(i.sub).opacity(0.12)),
                )
                .child(
                    text(hz(v as f64), 11., i.sub)
                        .absolute()
                        .w(px(38.))
                        .text_center()
                        .top(px(h + 6.))
                        .left(relative(f))
                        .ml(px(-19.)),
                );
        }
        graph = graph.child(
            canvas(
                |_, _, _| {},
                move |b, _, w, _| {
                    let mut stroke = PathBuilder::stroke(px(2.2));
                    let mut shade = PathBuilder::fill();
                    let mut last = b.origin;
                    for (n, v) in plot.iter().enumerate() {
                        let pt = point(
                            b.left() + b.size.width * (n as f32 / SAMPLES as f32),
                            b.top() + b.size.height * if compare { 0.5 } else { *v },
                        );
                        if n == 0 {
                            stroke.move_to(pt);
                            shade.move_to(point(b.left(), b.bottom()));
                            shade.line_to(pt);
                        } else {
                            stroke.line_to(pt);
                            shade.line_to(pt);
                        }
                        last = pt;
                    }
                    shade.line_to(point(last.x, b.bottom()));
                    shade.close();
                    if let Ok(path) = shade.build() {
                        w.paint_path(path, rgb(accent).opacity(0.065))
                    }
                    if let Ok(path) = stroke.build() {
                        w.paint_path(path, rgb(accent))
                    }
                },
            )
            .absolute()
            .inset_0(),
        );
        for (n, b) in c.personal.bands.iter().enumerate() {
            let hot = state.hover == Some(n) || (state.tab == 3 && n == state.selected);
            let radius = if hot { 7. } else { 5. };
            graph = graph.child(
                div()
                    .absolute()
                    .left(relative(x(b.hz)))
                    .top(relative(y(b.gain)))
                    .ml(px(-radius))
                    .mt(px(-radius))
                    .rounded_full()
                    .size(px(radius * 2.))
                    .bg(rgb(if hot { accent } else { i.card }))
                    .border_2()
                    .border_color(rgb(accent))
                    .when(hot, |d| d.shadow_sm()),
            );
        }
        div()
            .rounded(px(10.))
            .bg(rgb(i.bg))
            .w_full()
            .pt(px(11.))
            .pb(px(26.))
            .pl(px(37.))
            .pr(px(13.))
            .flex_shrink_0()
            .child(graph)
    }

    pub(super) fn preamp(&self, i: Ink, cx: &Cx) -> Div {
        let c = &self.c.eq.session.current;
        let a = &self.bar.eq;
        let area = a.gain.clone();
        let computed = a.plot.as_ref().unwrap().compensated;
        let gain = if c.automatic && c.enabled {
            computed
        } else {
            c.personal.preamp
        };
        let ratio = ((gain + 24.) / 36.).clamp(0., 1.) as f32;
        let fixed = if c.automatic { i.sub } else { i.accent };
        row()
            .w_full()
            .flex_shrink_0()
            .gap(px(8.))
            .child(text(tr("前置增益"), 13., i.sub))
            .child(
                row()
                    .control("eq-preamp")
                    .h(px(24.))
                    .flex_1()
                    .relative()
                    .cursor_pointer()
                    .on_prepaint(move |bounds, _, _| area.set(bounds))
                    .child(div().w_full().rounded_full().h(px(4.)).bg(rgb(i.border)))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .rounded_full()
                            .w(relative(ratio))
                            .h(px(4.))
                            .bg(rgb(fixed)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(relative(ratio))
                            .ml(px(-5.))
                            .size(px(10.))
                            .rounded_full()
                            .bg(rgb(fixed)),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|s, e: &MouseDownEvent, _, cx| {
                            if e.click_count > 1 {
                                s.bar.eq.drag = None;
                                s.tune(cx, |eq| {
                                    eq.session.current.personal.preamp = 0.;
                                    eq.session.current.automatic = true;
                                });
                            } else {
                                s.bar.eq.drag = Some(Adjust::Preamp);
                                s.eq_pointer(e.position, true, cx)
                            }
                        }),
                    ),
            )
            .child(text(db(gain), 13., i.ink).text_right().w(px(76.)))
            .child(
                button("eq-auto", tr("自动增益"), "", i, c.automatic).on_click(cx.listener(
                    |s, _, _, cx| {
                        s.tune(cx, |eq| {
                            eq.session.current.automatic ^= true;
                        })
                    },
                )),
            )
    }
    fn nearest(&self, pt: Point<Pixels>) -> Option<usize> {
        let area = self.bar.eq.chart.get();
        if !area.contains(&pt) {
            return None;
        }
        let distance = |b: &Band| {
            let dx = f32::from(pt.x - area.left()) - x(b.hz) * f32::from(area.size.width);
            let dy = f32::from(pt.y - area.top()) - y(b.gain) * f32::from(area.size.height);
            dx * dx + dy * dy
        };
        self.c
            .eq
            .session
            .current
            .personal
            .bands
            .iter()
            .enumerate()
            .filter(|(_, b)| distance(b) <= 20. * 20.)
            .min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b)))
            .map(|(k, _)| k)
    }
    pub(in crate::ui::player::bar) fn eq_pointer(
        &mut self,
        pt: Point<Pixels>,
        pressed: bool,
        cx: &mut Cx,
    ) {
        if !pressed {
            self.eq_release(cx)
        }
        let state = &self.bar.eq;
        match state.drag {
            Some(Adjust::Preamp) => {
                let area = state.gain.get();
                let ratio = f32::from(pt.x - area.left()) / f32::from(area.size.width).max(1.);
                let gain = ((ratio.clamp(0., 1.) as f64 * 36. - 24.) * 10.).round() / 10.;
                let c = &self.c.eq.session.current;
                if c.automatic || gain != c.personal.preamp {
                    self.tune(cx, |eq| {
                        let c = &mut eq.session.current;
                        c.enabled = true;
                        c.automatic = false;
                        c.personal.preamp = gain
                    })
                }
            }
            Some(Adjust::Band(n)) => {
                let area = state.chart.get();
                let ratio = f32::from(pt.y - area.top()) / f32::from(area.size.height).max(1.);
                let gain = ((12. - 24. * ratio.clamp(0., 1.) as f64) * 10.).round() / 10.;
                let horizontal = state.tab == 3;
                let x = f32::from(pt.x - area.left()) / f32::from(area.size.width).max(1.);
                let freq = (20. * 1000f64.powf(x.clamp(0., 1.) as f64)).round();
                if let Some(b) = self.c.eq.session.current.personal.bands.get(n)
                    && (b.gain != gain || (horizontal && b.hz != freq))
                {
                    self.edit_band(n, cx, |b| {
                        b.gain = gain;
                        if horizontal {
                            b.hz = freq
                        }
                    })
                }
            }
            None => {
                let hover = self.nearest(pt);
                if state.hover != hover {
                    self.bar.eq.hover = hover;
                    cx.notify()
                }
            }
        }
    }
    pub(in crate::ui::player::bar) fn eq_release(&mut self, cx: &mut Cx) {
        let state = &mut self.bar.eq;
        let drag = state.drag.take();
        if state.comparison.take().is_some() || drag.is_some() {
            cx.notify()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::{x, y};
    #[test]
    fn log_plot_aligns_octaves_and_gain_extremes() {
        assert_eq!(x(20.), 0.);
        assert_eq!(x(20000.), 1.);
        assert!((x(1000.) - x(500.) - x(500.) + x(250.)).abs() < 0.0001);
        assert_eq!([y(12.), y(0.), y(-12.)], [0., 0.5, 1.]);
    }
}
