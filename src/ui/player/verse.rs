//! Timed lyrics use a fractional row as the center, so wrapping or toggling
//! translations doesn't invalidate scroll positions. Only measure visible rows.
use super::*;
use std::time::Duration;

#[derive(Default)]
pub(super) struct TrackScroll {
    target: Option<f32>,
    motion: Option<(Instant, f32, f32)>,
    resume: Option<Task<()>>,
}

impl TrackScroll {
    pub(super) fn follow(&mut self) {
        self.resume = None
    }
    fn sample(&self, now: Instant) -> f32 {
        let end = self.target.unwrap_or_default();
        let Some((start, from, seconds)) = self.motion else {
            return end;
        };
        let t = (now.saturating_duration_since(start).as_secs_f32() / seconds).min(1.);
        end + (from - end) * (1. - t).powi(3)
    }
    fn move_to(&mut self, target: f32, seconds: f32, now: Instant) {
        if self.target == Some(target) {
            return;
        }
        self.motion = self.target.map(|_| (now, self.sample(now), seconds));
        self.target = Some(target);
    }
    fn frame(&mut self, index: usize, w: &Window, cx: &Cx) -> f32 {
        let now = Instant::now();
        if self.resume.is_none() {
            self.move_to(index as f32, 0.34, now);
        }
        let target = self.target.unwrap_or_default();
        let value = self.sample(now);
        if cfg!(test) || !w.is_visible() || cx.reduce_motion() || (target - value).abs() < 0.0005 {
            self.motion = None;
            return target;
        }
        w.request_animation_frame();
        value
    }
}

impl Center {
    pub(in crate::ui) fn lyric_changed(&self, old: u64, new: u64, progressive: bool) -> bool {
        let cfg = &self.c.desktop;
        let l = &self.detail.lines;
        let (a, b) = (cfg.position(old), cfg.position(new));
        let (from, to) = (l.at(a), l.at(b));
        from != to
            || progressive
                && to > 0
                && l.highlight(to - 1, a, self.duration())
                    != l.highlight(to - 1, b, self.duration())
    }

    fn browse_lyrics(&mut self, delta: f32, cx: &mut Cx) {
        let max = self.detail.lines.timed.len().saturating_sub(1) as f32;
        if delta == 0. || max == 0. {
            return;
        }
        let scroll = &mut self.detail.scroll;
        let dest = (scroll.target.unwrap_or_default() - delta).clamp(0., max);
        scroll.move_to(dest, 0.125, Instant::now());
        scroll.resume = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor().timer(Duration::from_secs(3)).await;
            let _ = weak.update(cx, |s, cx| {
                s.detail.scroll.follow();
                App::notify(cx, s.regions.details.entity_id());
            });
        }));
        App::notify(cx, self.regions.details.entity_id());
    }

    pub(super) fn timed_lyrics(
        &mut self,
        position: u64,
        height: Pixels,
        w: &Window,
        cx: &Cx,
    ) -> impl IntoElement + use<> {
        let cfg = self.c.player_style;
        let lines = &self.detail.lines;
        let moment = self.c.desktop.position(position);
        let at = lines.at(moment);
        let center = self.detail.scroll.frame(at.saturating_sub(1), w, cx);
        let base = center.floor() as usize;
        let width = w.viewport_size().width * 0.43 - px(1.);
        let size = cfg.size as f32;
        let line_height = px(size * 1.36);
        let sub_size = (size * 0.65).clamp(12., 21.);
        let gap = px(cfg.gap as f32);
        let aux_height = px(sub_size * 1.42);
        let step = f32::from(line_height + gap);
        let mut style = w.text_style();
        style.font_weight = FontWeight::SEMIBOLD;
        let subtitles = |n: usize| {
            let extra = &lines.extra[n];
            [
                extra.translation.clone().filter(|_| cfg.translation),
                extra.roman.clone().filter(|_| cfg.roman),
            ]
            .into_iter()
            .flatten()
        };
        let measure = |n: usize| {
            let line = &lines.timed[n].1;
            let rows = w
                .text_system()
                .shape_text(
                    line.clone(),
                    px(size),
                    &[style.to_run(line.len())],
                    Some(width),
                    Some(4),
                )
                .ok()
                .and_then(|text| text.first().map(|l| l.wrap_boundaries.len() + 1))
                .unwrap_or(1);
            line_height * rows + aux_height * subtitles(n).count()
        };
        let mut top = height * 0.5 - measure(base) * 0.5;
        if center.fract() > 0. && base + 1 < lines.timed.len() {
            top -= ((measure(base) + measure(base + 1)) * 0.5 + gap) * center.fract();
        }
        let mut start = base;
        while start > 0 && top > px(0.) {
            start -= 1;
            top -= measure(start) + gap;
        }
        let mut layout = div()
            .control("timed-lyrics")
            .w_full()
            .h(height)
            .relative()
            .overflow_hidden()
            .on_scroll(cx.listener(move |s, event: &ScrollEvent, _, cx| {
                let dy = f32::from(event.delta.pixel_delta(px(step)).y);
                s.browse_lyrics(dy / step, cx);
                cx.stop_propagation();
            }));
        for n in start..lines.timed.len() {
            if top >= height {
                break;
            }
            let extent = measure(n);
            let (ms, line) = &lines.timed[n];
            let seek = ms.saturating_add_signed(-i64::from(self.c.desktop.offset));
            let active = n + 1 == at;
            let distance = (((top + extent * 0.5) / height - 0.5) * 2.).abs().min(1.);
            let opacity = if active {
                1.
            } else {
                // The lyric at the focal point is brighter than the incoming lines.
                // Fade the last fraction of the viewport before a row is clipped.
                (0.61 - 0.33 * distance.powi(2)) * ((1.0 - distance) * 6.0).min(1.)
            };
            let mut lyric = StyledText::new(line.clone());
            if active {
                let end = lines.highlight(n, moment, self.duration());
                lyric = lyric.with_highlights([(
                    0..end,
                    HighlightStyle {
                        color: Some(rgb(0xffffff).into()),
                        ..Default::default()
                    },
                )]);
            }
            let main = aligned(
                div()
                    .w_full()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(size))
                    .line_height(line_height)
                    .line_clamp(4)
                    .text_color(if active {
                        rgba(0xffffffa3)
                    } else {
                        rgba(0xffffffff)
                    })
                    .child(lyric),
                cfg.align,
            );
            let full = line.clone();
            let mut block = col()
                .control(format!("lyric-{n}"))
                .absolute()
                .top(top)
                .left_0()
                .w(width)
                .h(extent)
                .cursor_pointer()
                .opacity(opacity)
                .hover(|s| s.opacity(1.))
                .child(main)
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.detail.scroll.follow();
                    s.seek(seek, cx);
                }));
            if extent >= line_height * 4. {
                block = block.menu_hint(move |w, cx| Tooltip::new(full.clone()).build(w, cx));
            }
            for t in subtitles(n) {
                block = block.child(aligned(
                    text(t, sub_size, 0xffffff)
                        .w_full()
                        .line_height(aux_height)
                        .opacity(0.78)
                        .truncate(),
                    cfg.align,
                ));
            }
            layout = layout.child(block);
            top += extent + gap;
        }
        layout
    }
}

#[cfg(test)]
mod tests {
    use super::{Duration, Instant, TrackScroll};
    #[test]
    fn interrupt_line_motion_from_its_current_fraction() {
        let mut s = TrackScroll::default();
        let now = Instant::now();
        s.move_to(1., 0.3, now);
        s.move_to(4., 0.3, now);
        let mid = now + Duration::from_millis(75);
        let before = s.sample(mid);
        assert!(before > 1. && before < 4.);
        s.move_to(0., 0.12, mid);
        assert_eq!(s.sample(mid), before);
        assert_eq!(s.sample(mid + Duration::from_secs(1)), 0.);
    }
}
