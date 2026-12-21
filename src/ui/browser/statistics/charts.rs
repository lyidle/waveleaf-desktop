use super::*;
use crate::storage::library::Track;
use gpui_kit::component::chart::{BarChart, PieChart};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(super) enum Distribution {
    #[default]
    Format,
    Quality,
}

use super::palette::{SLOTS, format_slots};
type Datum = (String, usize, u32);

#[derive(Default)]
pub(super) struct Breakdown {
    formats: BTreeMap<String, usize>,
    quality: [usize; 4],
}
impl Breakdown {
    pub(super) fn add(&mut self, track: &Track) {
        *self.formats.entry(track.format()).or_default() += 1;
        let meta = &track.tags;
        let band = if track.lossless() {
            if meta.bits >= 24 && meta.rate > 48000 {
                0
            } else {
                1
            }
        } else if !meta.unreadable && meta.kbps >= 256 {
            2
        } else {
            3
        };
        self.quality[band] += 1;
    }
    fn slices(&self, detail: Distribution, colors: ChartColors) -> Vec<Datum> {
        let mut rows = Vec::new();
        match detail {
            Distribution::Format => {
                let mut formats: Vec<_> = self.formats.iter().collect();
                formats.sort_by_key(|(_, count)| std::cmp::Reverse(**count));
                let cap = if formats.len() > SLOTS {
                    SLOTS - 1
                } else {
                    formats.len()
                };
                let slots = format_slots(
                    formats[..cap].iter().map(|(f, _)| f.as_str()),
                    formats.len() > cap,
                );
                for (n, (label, count)) in formats[..cap].iter().enumerate() {
                    rows.push(((*label).clone(), **count, colors.at(slots[n])));
                }
                if formats.len() > cap {
                    rows.push((
                        tr("其他格式").into(),
                        formats[cap..].iter().map(|(_, n)| **n).sum(),
                        colors.at(cap),
                    ));
                }
            }
            Distribution::Quality => {
                for (n, label) in [
                    tr("高解析无损"),
                    tr("标准无损"),
                    tr("高码率"),
                    tr("其他音质"),
                ]
                .into_iter()
                .enumerate()
                {
                    if self.quality[n] > 0 {
                        rows.push((
                            label.to_owned(),
                            self.quality[n],
                            colors.at([2, 0, 1, 4][n]),
                        ));
                    }
                }
            }
        }
        rows
    }
}

impl Center {
    pub(super) fn metrics(
        &self,
        stats: &[(&str, &str, String)],
        start: usize,
        space: f32,
        colors: ChartColors,
        cx: &Cx,
    ) -> Div {
        let i = self.i;
        let mut row_view = row().items_stretch().gap(px(11.)).w_full().flex_shrink_0();
        for (n, (icon, caption, count)) in stats.iter().enumerate() {
            let idx = start + n;
            let detail = match idx {
                4 => Some(Distribution::Format),
                5 => Some(Distribution::Quality),
                _ => None,
            };
            let report = &self.library.report;
            let on = detail == Some(report.detail) && report.expanded.target();
            let color = colors.at([0, 3, 1, 2, 5, 4, 2, 0, 3][idx]);
            let small = space < 184.;
            let compact: f32 = if small { 18. } else { 21. };
            let duration = matches!(idx, 3 | 6);
            let font = if duration {
                compact.min(((space - 36.) / (0.59 * count.len() as f32)).max(14.))
            } else {
                compact
            };
            let metric = title(count.clone(), font, i.ink)
                .min_w_0()
                .when(duration, |m| m.whitespace_normal())
                .when(!duration, |m| m.truncate());
            let mut heading = row()
                .w_full()
                .gap(px(if small { 5. } else { 8. }))
                .child(
                    row()
                        .size(px(27.))
                        .justify_center()
                        .flex_shrink_0()
                        .rounded(px(8.))
                        .bg(rgb(blend(i.card, color, 14)))
                        .child(glyph(icon, 15., color)),
                )
                .child(
                    text((*caption).to_owned(), 13., i.sub)
                        .truncate()
                        .flex_1()
                        .min_w_0(),
                );
            if detail.is_some() {
                heading = heading.child(glyph(
                    if on { "chevron-up" } else { "chevron-down" },
                    14.,
                    if on { color } else { i.sub },
                ));
            }
            let card = surface(i)
                .p(px(if small { 10. } else { 14. }))
                .gap(px(8.))
                .min_w_0()
                .flex_1()
                .when(on, |d| {
                    d.border_color(rgb(color)).bg(rgb(blend(i.card, color, 5)))
                })
                .child(heading)
                .child(metric);
            if let Some(kind) = detail {
                let id = if idx == 4 {
                    "format-chart"
                } else {
                    "quality-chart"
                };
                row_view = row_view.child(
                    card.control(id)
                        .role(Role::Button)
                        .aria_label((*caption).to_owned())
                        .cursor_pointer()
                        .hover(move |s| s.border_color(rgb(color)))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            let r = &mut s.library.report;
                            r.detail = kind;
                            r.expanded.set(!on);
                            cx.notify();
                        })),
                );
            } else {
                row_view = row_view.child(card)
            }
        }
        row_view
    }
}

impl Report {
    pub(super) fn donut(
        &self,
        i: Ink,
        colors: ChartColors,
        amount: f32,
        width: f32,
        cx: &Cx,
    ) -> Div {
        let rows = self.breakdown.slices(self.detail, colors);
        let format = self.detail == Distribution::Format;
        let label = if format {
            tr("音乐格式分布")
        } else {
            tr("音质分布")
        };
        let value = if format {
            self.songs.to_string()
        } else {
            format!(
                "{:.1}%",
                self.lossless as f64 * 100. / self.songs.max(1) as f64
            )
        };
        let side = px((width * 0.43).clamp(224., 295.));
        let mut list = col()
            .min_w_0()
            .flex_1()
            .max_w(px(372.))
            .gap(px(if rows.len() > 4 { 10. } else { 18. }));
        for (name, n, c) in &rows {
            let ratio = *n as f32 / self.songs.max(1) as f32;
            list = list.child(
                col()
                    .w_full()
                    .gap(px(5.))
                    .child(
                        row()
                            .gap(px(8.))
                            .child(div().rounded_full().size(px(9.)).bg(rgb(*c)))
                            .child(
                                title(name.clone(), 14., i.ink)
                                    .flex_1()
                                    .min_w_0()
                                    .truncate(),
                            )
                            .child(title(n.to_string(), 14., i.ink))
                            .child(
                                text(format!("{:.1}%", ratio * 100.), 13., i.sub)
                                    .w(px(60.))
                                    .text_right(),
                            ),
                    )
                    .child(
                        div().w_full().h(px(5.)).rounded_full().bg(rgb(i.bg)).child(
                            div()
                                .h_full()
                                .w(relative(amount * ratio))
                                .rounded_full()
                                .bg(rgb(*c)),
                        ),
                    ),
            )
        }
        let center = col()
            .absolute()
            .inset_0()
            .items_center()
            .justify_center()
            .gap(px(3.))
            .child(title(value, if width < 600. { 23. } else { 30. }, i.ink))
            .child(text(
                if format {
                    tr("总歌曲")
                } else {
                    tr("无损占比")
                },
                13.,
                i.sub,
            ));
        let ring = div()
            .relative()
            .size(side)
            .flex_shrink_0()
            .child(center)
            .when(!rows.is_empty(), |d| {
                d.child(
                    PieChart::new(rows)
                        .id("music-distribution")
                        .accessibility_label(label)
                        .appear(!cx.reduce_motion())
                        .appear_key(self.detail)
                        .inner_radius_ratio(0.79)
                        .pad_angle(0.018)
                        .value(|d| d.1 as f32)
                        .color(|d| rgb(d.2))
                        .tooltip_name(|d| d.0.clone().into())
                        .tooltip_value(|d, _, pct| format!("{}   ·   {pct:.1}%", d.1).into()),
                )
            });
        let chart = row()
            .w_full()
            .h(side)
            .justify_center()
            .gap(px((width * 0.05).min(64.)))
            .child(ring)
            .child(list);
        let contents = surface(i)
            .p(px(15.))
            .gap(px(2.))
            .w_full()
            .flex_shrink_0()
            .child(
                row()
                    .pl(px(5.))
                    .child(title(label, 16., i.ink))
                    .child(grow())
                    .child(
                        icon_button("collapse-chart", "chevron-up", 16., label, i.sub, i.accent)
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.library.report.expanded.set(false);
                                cx.notify()
                            })),
                    ),
            )
            .child(chart);
        div()
            .flex_shrink_0()
            .w_full()
            .h((side + px(66.)) * amount)
            .opacity(amount)
            .overflow_hidden()
            .child(contents)
    }
    pub(super) fn hour_chart(&self, i: Ink, colors: ChartColors, cx: &Cx) -> Div {
        let label = tr("24 小时播放分布");
        let chart = BarChart::new(self.hours.into_iter().enumerate())
            .id("hourly-listening")
            .accessibility_label(label)
            .appear(!cx.reduce_motion())
            .appear_key(self.period)
            .band(|&(h, _)| format!("{h:02}"))
            .value(|&(_, ms)| ms as f64 / 1000.)
            .name(tr("总听歌时长"))
            .tooltip_title(|&(h, _)| format!("{h:02}:00 – {:02}:00", h + 1).into())
            .tooltip_value(|&(_, ms), _| time_span(ms).into())
            .fill(move |&(h, ms), _, _, _| rgb(if ms > 0 { colors.hour(h) } else { i.border }))
            .min_length(3.)
            .corner_radii(px(4.))
            .band_tick_count(8)
            .padding_inner(0.38)
            .grid(false);
        surface(i)
            .p(px(16.))
            .gap(px(9.))
            .flex_shrink_0()
            .child(title(label, 16., i.ink))
            .child(
                div()
                    .control("chart-hours")
                    .w_full()
                    .h(px(153.))
                    .child(chart),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Breakdown, ChartColors, Distribution, Ink, Track, time_span};
    use crate::storage::library::{Encoding, Tags};
    #[test]
    fn quality_tracks_encoding_and_sample_resolution_without_counting_bad_files() {
        let colors = ChartColors::new(Ink::new(0x5264dc, false), false);
        let mut split = Breakdown::default();
        for (n, encoding) in [
            Encoding::Flac,
            Encoding::Alac,
            Encoding::Aac,
            Encoding::Flac,
        ]
        .into_iter()
        .enumerate()
        {
            split.add(&Track {
                path: if n % 2 == 0 {
                    "same.m4a".into()
                } else {
                    "same.flac".into()
                },
                size: 1,
                modified: 1,
                search: String::new(),
                tags: Tags {
                    encoding,
                    rate: if n == 0 { 96000 } else { 44100 },
                    bits: 24,
                    kbps: 320,
                    unreadable: n == 3,
                    ..Default::default()
                },
            });
        }
        assert_eq!(split.quality, [1, 1, 1, 1]);
        assert_eq!(split.slices(Distribution::Format, colors).len(), 2);
        assert_eq!(
            split
                .slices(Distribution::Quality, colors)
                .iter()
                .map(|d| d.1)
                .sum::<usize>(),
            4
        );
    }

    #[test]
    fn duration_omits_zero_components_and_keeps_months_distinct_from_minutes() {
        let day = 86_400_000;
        assert_eq!(time_span(999), "0S");
        assert_eq!(time_span(12_345), "12S");
        assert_eq!(time_span(43 * 60_000 + 12_000), "43M 12S");
        assert_eq!(time_span((9 * 60 + 11) * 60000), "9H 11M");
        assert_eq!(time_span(2 * day + 5_000), "2D 5S");
        assert_eq!(time_span(30 * day), "1Mo");
        assert_eq!(time_span(365 * day), "1Y");
        assert_eq!(
            time_span((365 + 60 + 3) * day + 4 * 3_600_000 + 306_000),
            "1Y 2Mo 3D 4H 5M 6S"
        );
    }
}
