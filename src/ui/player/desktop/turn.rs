//! Only adjacent, naturally played lines move. A seek or track change issues
//! a new audio request, even when it happens to land on the following line.
use super::{Center, Drag, Layout, Phrase, col, paint};
use gpui_kit::{App, Div, Window, prelude::*, px};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Cue {
    request: u64,
    at: usize,
    offset: i32,
    layout: Layout,
}

impl Cue {
    fn follows(self, last: Self) -> bool {
        last.at > 0
            && self.at == last.at + 1
            && self.request == last.request
            && self.layout == last.layout
            && self.offset == last.offset
    }
}

#[derive(Default)]
pub(super) struct Turn {
    last: Option<Cue>,
    start: Option<Instant>,
    #[cfg(all(debug_assertions, feature = "qa"))]
    pub(super) sample: Option<f32>,
}

impl Turn {
    fn progress(&mut self, cue: Option<Cue>, now: Instant) -> f32 {
        if self.last != cue {
            self.start = self
                .last
                .zip(cue)
                .filter(|(last, next)| next.follows(*last))
                .map(|_| now);
            self.last = cue;
        }
        let Some(start) = self.start else { return 1. };
        let t = now.saturating_duration_since(start).as_secs_f32() / 0.2;
        if t >= 1. {
            self.start = None;
            return 1.;
        }
        t
    }

    pub(super) fn render(
        &mut self,
        center: &Center,
        layout: Layout,
        w: &mut Window,
        cx: &App,
    ) -> Div {
        let d = &center.c.desktop;
        let ms = d.position(center.displayed_position());
        // The snapshot renderer runs with playback paused in a hidden
        // window. Sample the same frame layout at a deterministic boundary.
        #[cfg(all(debug_assertions, feature = "qa"))]
        let ms = if self.sample.is_some() {
            center.detail.lines.timed.get(1).map_or(ms, |l| l.0)
        } else {
            ms
        };
        let at = center.detail.lines.at(ms);
        let player = &center.transport;
        // Rapidly timed fragments should not start a new slide before the
        // preceding one can settle. Use the whole cue duration, not the
        // remaining time, so a highlight tick cannot interrupt a slide.
        let timed = &center.detail.lines.timed;
        let brief = at > 0
            && timed
                .get(at)
                .is_some_and(|next| next.0.saturating_sub(timed[at - 1].0) < 250);
        let animate = !brief
            && w.is_visible()
            && !cx.reduce_motion()
            && player.playing()
            && player.drag != Some(Drag::Seek);
        let cue = animate.then_some(Cue {
            request: player.request,
            at,
            layout,
            offset: d.offset,
        });
        let t = self.progress(cue, Instant::now());
        #[cfg(all(debug_assertions, feature = "qa"))]
        let t = self.sample.filter(|_| at > 1).unwrap_or(t);
        let phrases = center.phrases(layout, ms, at, t < 1. && layout.double);
        // Keep the same side when the second line of a staggered pair moves up.
        let first = if layout.double {
            at.saturating_sub(1)
        } else {
            0
        };
        if t >= 1. {
            return paint::flow(layout, phrases, first);
        }
        w.request_animation_frame();
        moving(layout, phrases, first, t)
    }
}

// Anchor the shared phrase only once. The old and new pages can have
// different heights if a translation is missing or the song is ending.
fn lift(previous: f32, current: f32, next: Option<f32>, gap: f32, t: f32) -> (f32, f32) {
    let old_height = previous + gap + current;
    let new_height = current + next.map_or(0., |h| gap + h);
    let height = old_height.max(new_height);
    let from = (height - old_height) / 2. + previous + gap;
    let to = (height - new_height) / 2.;
    (height, from + (to - from) * t)
}

// Fade the outside rows near their resting positions. By the midpoint
// only the shared phrase is moving, so the viewport never cuts a word in half.
fn phases(t: f32) -> (f32, f32, f32) {
    let slide = ((t - 0.16) / 0.68).clamp(0., 1.);
    let eased = slide * slide * (3. - 2. * slide);
    let fade = |v: f32| (1. - v / 0.26).max(0.);
    (eased, fade(t), fade(1. - t))
}

fn moving(layout: Layout, phrases: Vec<Phrase>, first: usize, t: f32) -> Div {
    let heights = |p: &Phrase| paint::block_height(layout, p.sub.len());
    let mut frame = col()
        .relative()
        .w_full()
        .flex_shrink_0()
        .opacity(layout.opacity as f32 / 100.);
    let mut rows = phrases.into_iter();
    let previous = rows.next().expect("a caption always has at least one line");
    let Some(current) = rows.next() else {
        // A single-line window has no staging space for the old text.
        let h = heights(&previous);
        let offset = (1. - t).powi(2);
        return frame.h(px(h)).child(
            previous
                .block(layout, first)
                .absolute()
                .top(px(offset * 4.))
                .opacity(1. - 0.45 * offset),
        );
    };
    let next = rows.next();
    let (a, b, gap) = (heights(&previous), heights(&current), layout.gap as f32);
    let (slide, outgoing, incoming) = phases(t);
    let (height, y) = lift(a, b, next.as_ref().map(heights), gap, slide);
    frame = frame
        .h(px(height))
        .child(current.block(layout, first).absolute().top(px(y)));
    if outgoing > 0. {
        frame = frame.child(
            previous
                .block(layout, first - 1)
                .absolute()
                .top(px(y - a - gap))
                .opacity(outgoing),
        );
    }
    if incoming > 0.
        && let Some(next) = next
    {
        frame = frame.child(
            next.block(layout, first + 1)
                .absolute()
                .top(px(y + b + gap))
                .opacity(incoming),
        );
    }
    frame
}

#[cfg(test)]
mod tests {
    use super::{Cue, Layout, Turn, lift, phases};
    use std::time::{Duration, Instant};

    #[test]
    fn only_natural_advances_animate_and_highlighting_does_not_restart_them() {
        let mut turn = Turn::default();
        let mut cue = Cue {
            request: 7,
            at: 0,
            offset: 0,
            layout: Layout::new(false),
        };
        let now = Instant::now();
        assert_eq!(turn.progress(Some(cue), now), 1.);
        cue.at = 1;
        assert_eq!(turn.progress(Some(cue), now), 1.);
        cue.at = 2;
        assert_eq!(turn.progress(Some(cue), now), 0.);
        let halfway = turn.progress(Some(cue), now + Duration::from_millis(100));
        assert_eq!(halfway, 0.5);
        assert_eq!(
            turn.progress(Some(cue), now + Duration::from_millis(201)),
            1.
        );
        assert!(turn.start.is_none());
        cue.at = 3;
        cue.request += 1;
        assert_eq!(turn.progress(Some(cue), now), 1.);
        cue.at = 6;
        assert_eq!(turn.progress(Some(cue), now), 1.);
        cue.at = 5;
        assert_eq!(turn.progress(Some(cue), now), 1.);
        cue.at = 6;
        cue.offset += 10;
        assert_eq!(turn.progress(Some(cue), now), 1.);
        cue.at = 7;
        cue.layout.double = false;
        assert_eq!(turn.progress(Some(cue), now), 1.);
        cue.at = 8;
        assert_eq!(turn.progress(Some(cue), now), 0.);
        assert_eq!(turn.progress(None, now), 1.);
        assert_eq!(turn.progress(Some(cue), now), 1.);
    }

    #[test]
    fn outside_rows_fade_before_they_reach_the_crop() {
        assert_eq!(phases(0.), (0., 1., 0.));
        assert_eq!(phases(0.5), (0.5, 0., 0.));
        assert_eq!(phases(1.), (1., 0., 1.));
        for i in 0..=100 {
            let (position, old, new) = phases(i as f32 / 100.);
            assert!(old == 0. || position < 0.06);
            assert!(new == 0. || position > 0.94);
        }
    }

    #[test]
    fn shared_line_stays_centered_at_both_ends_even_with_missing_translations() {
        for next in [Some(80.), Some(40.), None] {
            let mut last = f32::INFINITY;
            for step in 0..=10 {
                let (height, y) = lift(50., 75., next, 6., step as f32 / 10.);
                assert!(y < last && y >= 0. && y + 75. <= height);
                last = y;
                if step == 0 {
                    assert_eq!(y - height / 2., 56. - 131. / 2.);
                }
                if step == 10 {
                    assert_eq!(y - height / 2., -(75. + next.map_or(0., |n| 6. + n)) / 2.);
                }
            }
        }
    }
}
