use super::*;
use crate::domain::lyrics::{Align, Layout};

pub(in crate::ui) struct Phrase {
    pub main: SharedString,
    pub highlight: usize,
    pub sub: Vec<SharedString>,
}

impl Center {
    pub(super) fn phrases(
        &self,
        layout: Layout,
        ms: u64,
        at: usize,
        previous: bool,
    ) -> Vec<Phrase> {
        let c = &self.c.desktop;
        let lines = &self.detail.lines;
        let first = at.saturating_sub(1);
        let before = usize::from(previous);
        let mut result = vec![];
        for (idx, (_, label)) in lines
            .timed
            .iter()
            .enumerate()
            .skip(first.saturating_sub(before))
            .take(before + if layout.double { 2 } else { 1 })
        {
            let mut sub = vec![];
            if let Some(extra) = lines.extra.get(idx) {
                if layout.translation
                    && let Some(label) = &extra.translation
                {
                    sub.push(label.clone());
                }
                if layout.roman
                    && let Some(label) = &extra.roman
                {
                    sub.push(label.clone());
                }
            }
            let highlight = if idx < first {
                label.len()
            } else if idx + 1 != at {
                0
            } else if c.progressive {
                lines.highlight(idx, ms, self.duration())
            } else {
                label.len()
            };
            result.push(Phrase {
                main: label.clone(),
                highlight,
                sub,
            });
        }
        if result.is_empty() {
            let name = lines
                .plain
                .first()
                .and_then(|line| line.lines().next())
                .or_else(|| self.now().map(|t| t.tags.title.as_str()))
                .unwrap_or_else(|| tr("等待播放"));
            result.push(Phrase {
                main: name.to_owned().into(),
                highlight: name.len(),
                sub: vec![],
            });
        }
        result
    }
}

pub(in crate::ui) fn caption(layout: Layout, phrases: Vec<Phrase>) -> Div {
    flow(layout, phrases, 0)
}

pub(super) fn flow(layout: Layout, phrases: Vec<Phrase>, first: usize) -> Div {
    col()
        .font_family(font::FAMILY)
        .w_full()
        .min_w_0()
        .gap(px(layout.gap as f32))
        .opacity(layout.opacity as f32 / 100.)
        .children(
            phrases
                .into_iter()
                .enumerate()
                .map(|(n, phrase)| phrase.block(layout, first + n)),
        )
}

fn line_height(size: f32) -> f32 {
    size * 1.34 + 3.
}

fn sub_size(layout: Layout) -> f32 {
    (layout.size as f32 * 0.64).max(12.)
}

pub(super) fn block_height(layout: Layout, sub: usize) -> f32 {
    line_height(layout.size as f32) + sub as f32 * line_height(sub_size(layout))
}

impl Phrase {
    pub(super) fn block(self, layout: Layout, n: usize) -> Div {
        col()
            .w_full()
            .flex_shrink_0()
            .min_w_0()
            .child(line(
                self.main,
                self.highlight,
                n,
                layout.size as f32,
                layout,
            ))
            .children(
                self.sub
                    .into_iter()
                    .map(|label| line(label, 0, n, sub_size(layout), layout)),
            )
    }
}

fn line(
    value: SharedString,
    active: usize,
    n: usize,
    size: f32,
    layout: Layout,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), w, cx| {
            if value.is_empty() || bounds.size.width < px(5.) {
                return;
            }
            let mut base = w.text_style().to_run(value.len());
            base.font.weight = FontWeight::SEMIBOLD;
            let colors = layout.colors;
            let shape = |color, end: usize, font_size: Pixels, w: &Window| {
                let mut run = base.clone();
                run.color = rgb(color).into();
                let mut rest = run.clone();
                rest.color = rgb(colors.next).into();
                let mut runs = Vec::with_capacity(2);
                if end > 0 {
                    run.len = end;
                    runs.push(run);
                }
                if end < value.len() {
                    rest.len = value.len() - end;
                    runs.push(rest);
                }
                w.text_system()
                    .shape_line(value.clone(), font_size, &runs, None)
            };
            let padding = px((layout.depth + 4) as f32);
            let available = (bounds.size.width - padding * 2.).max(px(1.));
            let mut font = px(size);
            let mut main = shape(colors.current, active, font, w);
            if main.width() > available {
                font = (font * (available / main.width())).max(px(12.));
                main = shape(colors.current, active, font, w);
            }
            let spare = (available - main.width()).max(px(0.));
            let x = match layout.align {
                Align::Left => px(0.),
                Align::Right => spare,
                Align::Center => spare / 2.,
                Align::Stagger => {
                    if n.is_multiple_of(2) {
                        px(0.)
                    } else {
                        spare
                    }
                }
            };
            let origin = bounds.origin + point(padding + x, px(0.));
            let height = bounds.size.height;
            if layout.shadow {
                let shadow = shape(colors.shadow, value.len(), font, w);
                let delta = px(layout.depth as f32 + 1.6);
                let _ = shadow.paint(
                    origin + point(px(1.), delta),
                    height,
                    TextAlign::Left,
                    None,
                    w,
                    cx,
                );
            }
            if layout.depth > 0 {
                let outline = shape(colors.stroke, value.len(), font, w);
                let radius = px(layout.depth as f32);
                for (x, y) in [
                    (0., 1.),
                    (1., 0.),
                    (0., -1.),
                    (-1., 0.),
                    (-0.7, -0.7),
                    (-0.7, 0.7),
                    (0.7, -0.7),
                    (0.7, 0.7),
                ] {
                    let _ = outline.paint(
                        origin + point(radius * x, radius * y),
                        height,
                        TextAlign::Left,
                        None,
                        w,
                        cx,
                    );
                }
            }
            let _ = main.paint(origin, height, TextAlign::Left, None, w, cx);
        },
    )
    .w_full()
    .h(px(line_height(size)))
    .flex_shrink_0()
}
