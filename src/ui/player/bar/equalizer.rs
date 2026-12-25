//! Live audition. The plot uses the actual filter response at the source
//! rate. Changes share the coalescing playback writer with the volume slider.
use super::*;
use crate::{
    audio::tone::Program,
    domain::equalizer::{self, Band, Curve, Equalizer, Kind, MAX_FILTERS, PRESETS, Preset},
};
use gpui_kit::component::input::InputState;
use std::sync::Arc;
mod plot;
mod profiles;

#[derive(Default)]
pub(super) struct Panel {
    tab: usize,
    selected: usize,
    hover: Option<usize>,
    drag: Option<Adjust>,
    chart: HitArea,
    gain: HitArea,
    plot: Option<plot::Response>,
    comparison: Option<crate::audio::Comparison>,
    search: Option<Entity<InputState>>,
}
#[derive(Clone, Copy)]
enum Adjust {
    Band(usize),
    Preamp,
}
impl Panel {
    pub(super) fn search_focused(&self, w: &Window, cx: &App) -> bool {
        self.tab == 1
            && self
                .search
                .as_ref()
                .is_some_and(|v| v.focus_handle(cx).is_focused(w))
    }
    pub(super) fn cancel(&mut self) {
        self.comparison = None;
        self.hover = None;
        self.drag = None;
    }
}

fn hz(v: f64) -> String {
    if v >= 1000. {
        format!("{:.1}k", v / 1000.).replace(".0k", "k")
    } else {
        format!("{v:.0}")
    }
}
fn db(v: f64) -> String {
    format!("{v:+.1} dB")
}
fn selected_name(eq: &Equalizer) -> String {
    let c = &eq.session.current;
    if !c.enabled {
        return tr("原声").to_owned();
    }
    let custom = eq
        .saved
        .iter()
        .find(|(_, p)| **p == c.personal)
        .map(|(n, _)| n.as_str());
    let name = custom.unwrap_or_else(|| match c.personal.preset_id() {
        Some(0) => tr("平直"),
        Some(k) => tr(PRESETS[k].0),
        None => tr("自定义"),
    });
    c.headphone
        .as_ref()
        .map_or_else(|| name.to_owned(), |h| format!("{name}  ·  {h}"))
}

impl Center {
    fn tune(&mut self, cx: &mut Cx, change: impl FnOnce(&mut Equalizer)) {
        self.bar.eq.comparison = None;
        let eq = Arc::make_mut(&mut self.c.eq);
        change(eq);
        eq.remember();
        self.transport.audio.equalize(self.c.eq.clone(), false);
        self.save();
        cx.notify();
    }
    pub(in crate::ui) fn eq_power(&mut self, cx: &mut Cx) {
        self.tune(cx, |eq| eq.session.current.enabled ^= true);
    }
    pub(super) fn eq_header(&self, i: Ink, cx: &Cx) -> Div {
        let enabled = self.c.eq.session.current.enabled;
        row()
            .gap(px(10.))
            .child(
                button(
                    "eq-compare",
                    tr("按住听原声"),
                    "",
                    i,
                    self.bar.eq.comparison.is_some(),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        if s.c.eq.session.current.enabled {
                            s.bar.eq.comparison = Some(s.transport.audio.original(s.c.eq.clone()));
                            cx.notify();
                        }
                    }),
                ),
            )
            .child(
                switch_hit("eq-power")
                    .aria_label(tr("均衡器"))
                    .child(toggle(enabled, i))
                    .on_click(cx.listener(|s, _, _, cx| s.eq_power(cx))),
            )
    }
    pub(super) fn eq_body(&mut self, i: Ink, w: &mut Window, cx: &mut Cx) -> Div {
        if self.bar.eq.search.is_none() {
            let field =
                cx.new(|cx| InputState::new(w, cx).placeholder(tr("搜索已导入的品牌或型号")));
            cx.subscribe(&field, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify()
                }
            })
            .detach();
            cx.observe_window_activation(w, |s, w, cx| {
                if !w.is_window_active() {
                    s.eq_release(cx)
                }
            })
            .detach();
            self.bar.eq.search = Some(field);
        }
        let eq = &self.c.eq;
        let state = &mut self.bar.eq;
        if let Some(input) = &state.search {
            let hint = tr("搜索已导入的品牌或型号");
            if input.read(cx).presentation().placeholder().as_ref() != hint {
                input.update(cx, |v, cx| v.set_placeholder(hint, w, cx));
            }
        }
        let chain = &eq.session.current;
        let bands = &chain.personal.bands;
        state.selected = state.selected.min(bands.len() - 1);
        let rate = self
            .transport
            .current
            .and_then(|n| self.library.tracks.get(n))
            .map(|t| t.tags.rate)
            .filter(|v| *v > 0)
            .unwrap_or(48000);
        if !state.plot.as_ref().is_some_and(|p| p.matches(eq, rate)) {
            state.plot = Some(plot::Response::new(eq, rate))
        }
        let hovering = state.hover.and_then(|n| bands.get(n));
        let name = if state.comparison.is_some() {
            tr("原声").to_owned()
        } else if let Some(b) = hovering {
            format!("{} Hz   ·   {}   ·   Q {:.2}", b.hz, db(b.gain), b.q)
        } else {
            selected_name(eq)
        };
        let upper = row()
            .w_full()
            .gap(px(5.))
            .h(px(28.))
            .flex_shrink_0()
            .child(glyph("audio-waveform", 16., i.accent))
            .child(title(name, 14., i.accent).min_w_0().truncate())
            .child(grow())
            .child(
                tool("eq-reset", "rotate-ccw", tr("重置个人调音"), i).on_click(cx.listener(
                    |s, _, _, cx| {
                        s.tune(cx, |eq| {
                            eq.session.current.personal = Curve::default();
                            eq.session.current.automatic = true;
                            eq.session.current.limiter = true;
                        })
                    },
                )),
            )
            .child(
                tool("eq-import", "upload", tr("导入调音预设或 AutoEq"), i)
                    .on_click(cx.listener(|s, _, w, cx| s.import_curve(w, cx))),
            )
            .child(
                tool("eq-export", "download", tr("导出个人调音"), i).on_click(cx.listener(
                    |s, _, w, cx| {
                        let eq = &s.c.eq;
                        let name = eq
                            .saved
                            .iter()
                            .find(|(_, p)| **p == eq.session.current.personal)
                            .map(|(n, _)| n.clone())
                            .unwrap_or_else(|| tr("个人调音").to_owned());
                        s.share_curve(
                            Preset::new(name, false, eq.session.current.personal.clone()),
                            w,
                            cx,
                        )
                    },
                )),
            )
            .child(
                button("eq-save", tr("保存预设"), "plus", i, true)
                    .on_click(cx.listener(|s, _, w, cx| s.save_curve(w, cx))),
            );
        let available = f32::from(w.viewport_size().height);
        let height = ((available - 400.) * 0.42).clamp(78., 160.);
        let list_height =
            (available - height - 384.).clamp(120., if state.tab == 3 { 131. } else { 215. });
        let tab = state.tab;
        let mut nav = segments("eq-tabs", i).w_full();
        for (n, label) in [tr("通用音效"), tr("耳机适配"), tr("自定义"), tr("高级")]
            .into_iter()
            .enumerate()
        {
            nav = nav.item(
                tab == n,
                choice(format!("eq-tab-{n}"), label, "", i, tab == n)
                    .flex_1()
                    .min_w_0()
                    .justify_center()
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.bar.eq.tab = n;
                        s.focus.focus(w, cx);
                        cx.notify()
                    })),
            );
        }
        let lower = match tab {
            0 => self.builtins(i, cx),
            1 => self.profiles(true, i, cx),
            2 => self.profiles(false, i, cx),
            _ => self.advanced(i, cx),
        };
        col()
            .gap(px(9.))
            .w_full()
            .min_w_0()
            .child(upper)
            .child(self.eq_plot(height, i, cx))
            .child(self.preamp(i, cx))
            .child(nav)
            .child(
                scroll_pane(
                    "eq-scrollbar",
                    i,
                    col()
                        .id(format!("eq-scroll-{tab}"))
                        .size_full()
                        .pr(px(RAIL + 2.))
                        .child(lower),
                )
                .h(px(list_height))
                .mr(-px(15.)),
            )
    }

    fn builtins(&self, i: Ink, cx: &Cx) -> Div {
        let c = &self.c.eq.session.current;
        let chosen = if !c.enabled {
            Some(0)
        } else {
            c.personal.preset_id().filter(|n| *n != 0)
        };
        let mut content = col().gap(px(4.)).w_full().flex_shrink_0();
        for group in (0..PRESETS.len()).step_by(3) {
            let mut strip = row().w_full().gap(px(5.)).flex_shrink_0();
            for n in group..group + 3 {
                let Some((key, _)) = PRESETS.get(n) else {
                    strip = strip.child(grow());
                    continue;
                };
                let on = chosen == Some(n);
                strip = strip.child(
                    row()
                        .control(format!("eq-factory-{n}"))
                        .flex_1()
                        .min_w_0()
                        .gap(px(6.))
                        .px(px(10.))
                        .h(px(32.))
                        .cursor_pointer()
                        .rounded(px(7.))
                        .bg(rgb(if on { i.tint } else { i.card }))
                        .hover(move |s| s.bg(rgb(if on { i.tint } else { i.bg })))
                        .child(text(tr(key), 13., if on { i.accent } else { i.ink }).truncate())
                        .when(on, |x| x.child(grow()).child(glyph("check", 14., i.accent)))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.tune(cx, |eq| {
                                let c = &mut eq.session.current;
                                c.enabled = n != 0;
                                if n != 0 {
                                    c.personal = Curve::preset(n);
                                }
                            })
                        })),
                );
            }
            content = content.child(strip);
        }
        content
    }
    fn advanced(&self, i: Ink, cx: &Cx) -> Div {
        let c = &self.c.eq.session.current;
        let n = self.bar.eq.selected;
        let bands = &c.personal.bands;
        let b = bands[n];
        let first = row()
            .w_full()
            .gap(px(5.))
            .child(
                tool("eq-previous-band", "chevron-left", tr("上一频段"), i)
                    .on_click(cx.listener(|s, _, _, cx| s.select_band(-1, cx))),
            )
            .child(text(format!("{} / {}", n + 1, bands.len()), 13., i.ink))
            .child(
                tool("eq-next-band", "chevron-right", tr("下一频段"), i)
                    .on_click(cx.listener(|s, _, _, cx| s.select_band(1, cx))),
            )
            .when(bands.len() < MAX_FILTERS, |r| {
                r.child(
                    tool("eq-add-band", "plus", tr("添加频段"), i)
                        .on_click(cx.listener(|s, _, _, cx| s.add_band(cx))),
                )
            })
            .when(bands.len() > 1, |r| {
                r.child(
                    tool("eq-rm-band", "minus", tr("删除频段"), i).on_click(cx.listener(
                        move |s, _, _, cx| {
                            s.tune(cx, |eq| {
                                if eq.session.current.personal.bands.len() > 1 {
                                    eq.session.current.personal.bands.remove(n);
                                }
                            })
                        },
                    )),
                )
            })
            .child(grow())
            .child(text(tr("防削波限幅"), 13., i.sub))
            .child(
                switch_hit("eq-limit")
                    .aria_label(tr("防削波限幅"))
                    .child(toggle(c.limiter, i))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.tune(cx, |eq| eq.session.current.limiter ^= true)
                    })),
            );
        let mut types = segments("eq-kind", i).w_full();
        for (k, kind, label) in [
            (0, Kind::Peak, tr("峰值")),
            (1, Kind::LowShelf, tr("低架")),
            (2, Kind::HighShelf, tr("高架")),
        ] {
            types = types.item(
                b.kind == kind,
                choice(format!("filter-{k}"), label, "", i, b.kind == kind)
                    .flex_1()
                    .justify_center()
                    .on_click(
                        cx.listener(move |s, _, _, cx| s.edit_band(n, cx, |b| b.kind = kind)),
                    ),
            );
        }
        let mut params = row().gap(px(6.));
        for (k, label, val, min, max) in [
            (0, tr("频率"), b.hz, 20., 20000.),
            (1, tr("增益"), b.gain, -12., 12.),
            (2, "Q", b.q, 0.1, 18.),
        ] {
            let display = match k {
                0 => format!("{} Hz", b.hz),
                1 => db(val),
                _ => format!("{val:.2}"),
            };
            params = params.child(
                row()
                    .control(format!("eq-param-{k}"))
                    .flex_1()
                    .h(px(38.))
                    .justify_center()
                    .gap(px(7.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(i.border))
                    .cursor_pointer()
                    .hover(move |x| x.bg(rgb(i.bg)))
                    .child(text(label, 12., i.sub))
                    .child(title(display, 13., i.ink))
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.name_dialog(
                            label,
                            match k {
                                0 => "20 – 20000 Hz",
                                1 => "−12 – +12 dB",
                                _ => "0.1 – 18",
                            },
                            tr("确认"),
                            w,
                            cx,
                            move |s, raw, cx| {
                                let value = raw
                                    .trim()
                                    .parse::<f64>()
                                    .ok()
                                    .filter(|v| (min..=max).contains(v));
                                let Some(value) = value else {
                                    anyhow::bail!(tf("请输入 {0} 到 {1} 之间的数值", &[&min, &max]))
                                };
                                s.edit_band(n, cx, |band| match k {
                                    0 => band.hz = value.round(),
                                    1 => band.gain = (value * 10.).round() / 10.,
                                    _ => band.q = (value * 100.).round() / 100.,
                                });
                                Ok(true)
                            },
                        )
                    })),
            );
        }
        col()
            .w_full()
            .flex_shrink_0()
            .gap(px(7.))
            .child(first)
            .child(types)
            .child(params)
    }
    fn edit_band(&mut self, n: usize, cx: &mut Cx, change: impl FnOnce(&mut Band)) {
        self.tune(cx, |eq| {
            let c = &mut eq.session.current;
            if let Some(b) = c.personal.bands.get_mut(n) {
                c.enabled = true;
                change(b)
            }
        })
    }
    fn select_band(&mut self, step: i32, cx: &mut Cx) {
        let count = self.c.eq.session.current.personal.bands.len();
        let state = &mut self.bar.eq;
        state.selected = (state.selected as i32 + step).rem_euclid(count as i32) as usize;
        cx.notify()
    }
    fn add_band(&mut self, cx: &mut Cx) {
        let bands = &self.c.eq.session.current.personal.bands;
        if bands.len() >= MAX_FILTERS {
            return;
        }
        // Prefer the widest open interval on the logarithmic axis.
        let mut points = vec![20., 20000.];
        points.extend(bands.iter().map(|b| b.hz));
        points.sort_by(f64::total_cmp);
        let gap = points
            .windows(2)
            .max_by(|a, b| (a[1] / a[0]).total_cmp(&(b[1] / b[0])))
            .unwrap();
        let hz = (gap[0] * gap[1]).sqrt().round();
        self.bar.eq.selected = bands.len();
        self.tune(cx, |eq| {
            eq.session.current.personal.bands.push(Band::peak(hz, 0.))
        })
    }
}
