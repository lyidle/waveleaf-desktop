//! Recompute the snapshot only when entering, refreshing or changing the
//! library. Rendering a tooltip or changing the metric touches only top rows.
use super::*;
use crate::domain::listening::{Period, Totals};
mod charts;
mod palette;
use charts::{Breakdown, Distribution};
use palette::ChartColors;

#[derive(Clone, Copy)]
enum Subject {
    Song(usize),
    Artist(usize),
    Album(usize),
}
#[derive(Default)]
pub(in crate::ui) struct Report {
    pub(in crate::ui) songs: usize,
    pub(in crate::ui) artists: usize,
    pub(in crate::ui) albums: usize,
    size: u64,
    millis: u64,
    lossless: usize,
    total: Totals,
    hours: [u64; 24],
    period: Period,
    breakdown: Breakdown,
    expanded: motion::Motion,
    detail: Distribution,
    hour: Option<usize>,
    ranking: [[Vec<(Subject, Totals)>; 2]; 3],
    by_time: [bool; 3],
    stamp: String,
}

fn label_with_artist(name: &str, artist: &str) -> String {
    if artist.is_empty() {
        name.to_owned()
    } else {
        format!("{name}  ·  {artist}")
    }
}

fn leaders(input: &mut Vec<(Subject, Totals)>) -> [Vec<(Subject, Totals)>; 2] {
    input.retain(|(_, v)| v.plays > 0 || v.millis > 0);
    std::array::from_fn(|k| {
        input.sort_by_key(|(_, t)| std::cmp::Reverse((t.metric(k != 0), t.metric(k == 0))));
        input.iter().copied().take(8).collect()
    })
}
impl Report {
    pub(in crate::ui) fn build(lib: &Library, c: &Config) -> Self {
        Self::in_period(lib, c, lib.report.period)
    }
    fn in_period(lib: &Library, c: &Config, period: Period) -> Self {
        let listened = c.listening.snapshot(period);
        let mut report = Self {
            period,
            by_time: lib.report.by_time,
            detail: lib.report.detail,
            total: listened.total,
            artists: lib.artists.iter().filter(|g| !g.name.is_empty()).count(),
            albums: lib.albums.iter().filter(|g| !g.name.is_empty()).count(),
            hours: listened.hours,
            hour: listened
                .hours
                .iter()
                .enumerate()
                .filter(|(_, v)| **v > 0)
                .max_by_key(|(_, v)| **v)
                .map(|(k, _)| k),
            stamp: chrono::Local::now().format("%H:%M:%S").to_string(),
            ..Default::default()
        };
        report.expanded.set(lib.report.expanded.target());
        let mut songs = vec![];
        let mut values = vec![Totals::default(); lib.tracks.len()];
        for (idx, t) in lib.tracks.iter().enumerate() {
            report.songs += 1;
            report.size = report.size.saturating_add(t.size);
            report.millis = report.millis.saturating_add(t.tags.millis);
            report.lossless += usize::from(t.lossless());
            report.breakdown.add(t);
            if let Some(&v) = listened.tracks.get(t.path.as_path()) {
                songs.push((Subject::Song(idx), v));
                values[idx] = v;
            }
        }
        let sum = |groups: &[library::Group], subject: fn(usize) -> Subject| {
            let mut table = groups
                .iter()
                .enumerate()
                .filter(|(_, g)| !g.name.is_empty())
                .map(|(idx, g)| {
                    let mut result = Totals::default();
                    for &id in &g.items {
                        result.add(values[id]);
                    }
                    (subject(idx), result)
                })
                .collect();
            leaders(&mut table)
        };
        report.ranking = [
            leaders(&mut songs),
            sum(&lib.artists, Subject::Artist),
            sum(&lib.albums, Subject::Album),
        ];
        report
    }
}
impl Center {
    pub(in crate::ui) fn refresh_report(&mut self) {
        self.library.report = Report::build(&self.library, &self.c);
    }
    pub(in crate::ui) fn stats(&mut self, width: f32, w: &mut Window, cx: &Cx) -> Div {
        let i = self.i;
        let amount = self.library.report.expanded.frame(w, cx);
        let colors = ChartColors::new(i, self.c.chart_mono);
        let mut switch = row()
            .bg(rgb(i.card))
            .rounded(px(9.))
            .p(px(3.))
            .gap(px(3.))
            .flex_shrink_0();
        for (id, mono, label) in [
            ("chart-color", false, tr("多彩")),
            ("chart-mono", true, tr("单色")),
        ] {
            let on = self.c.chart_mono == mono;
            switch = switch.child(
                clickable(id, if on { i.tint } else { i.card }, i.tint)
                    .role(Role::Button)
                    .aria_label(label)
                    .px(px(11.))
                    .py(px(4.))
                    .child(
                        text(label, 13., if on { i.accent } else { i.sub })
                            .when(on, |d| d.font_weight(FontWeight::SEMIBOLD)),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if s.c.chart_mono != mono {
                            s.preference(cx, |c| c.chart_mono = mono);
                        }
                    })),
            );
        }
        let report = &self.library.report;
        let period = report.period;
        let overview = [
            ("music-2", tr("总歌曲"), report.songs.to_string()),
            ("disc-3", tr("专辑"), report.albums.to_string()),
            ("user-round", tr("艺术家"), report.artists.to_string()),
            ("clock", tr("总时长"), time_span(report.millis)),
            (
                "hard-drive",
                tr("库大小"),
                crate::storage::size_label(report.size),
            ),
            (
                "audio-waveform",
                tr("无损占比"),
                format!(
                    "{:.1}%",
                    report.lossless as f64 * 100. / report.songs.max(1) as f64
                ),
            ),
            (
                "headphones",
                tr("总听歌时长"),
                time_span(report.total.millis),
            ),
            ("play", tr("播放次数"), report.total.plays.to_string()),
            (
                "chart-column",
                tr("最活跃时段"),
                report
                    .hour
                    .map(|h| format!("{h:02}:00 – {:02}:00", h + 1))
                    .unwrap_or_else(|| "—".into()),
            ),
        ];
        let mut content = form_scroll("statistics-scroll", i).gap(px(14.));
        let columns = if width >= 916. { 6 } else { 3 };
        for (n, chunk) in overview[..6].chunks(columns).enumerate() {
            content =
                content.child(self.metrics(chunk, n * columns, width / columns as f32, colors, cx));
        }
        if amount > 0. {
            content = content.child(report.donut(i, colors, amount, width, cx));
        }
        let mut ranges = row()
            .gap(px(4.))
            .flex_shrink_0()
            .mt(px(6.))
            .w_full()
            .child(title(tr("听歌记录"), 17., i.ink))
            .child(grow());
        for (key, p, label) in [
            ("week", Period::Week, tr("近7天")),
            ("month", Period::Month, tr("近30天")),
            ("year", Period::Year, tr("今年")),
            ("all", Period::All, tr("全部")),
        ] {
            let on = period == p;
            ranges = ranges.child(
                clickable(
                    format!("range-{key}"),
                    if on { i.tint } else { i.bg },
                    i.tint,
                )
                .px(px(11.))
                .py(px(6.))
                .role(Role::Button)
                .aria_label(label)
                .child(
                    text(label, 14., if on { i.accent } else { i.sub })
                        .when(on, |d| d.font_weight(FontWeight::SEMIBOLD)),
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    if s.library.report.period != p {
                        s.library.report = Report::in_period(&s.library, &s.c, p);
                        cx.notify();
                    }
                })),
            );
        }
        content = content
            .child(ranges)
            .child(self.metrics(&overview[6..], 6, width / 3., colors, cx))
            .child(report.hour_chart(i, colors, cx));
        for (n, label) in [tr("最常播放"), tr("常听艺术家"), tr("常听专辑")]
            .into_iter()
            .enumerate()
        {
            let by_time = report.by_time[n];
            let mut cap = row()
                .pl(px(7.))
                .gap(px(6.))
                .mb(px(7.))
                .child(title(label, 16., i.ink))
                .child(grow());
            for (flag, caption) in [(false, tr("按次数")), (true, tr("按时长"))] {
                cap = cap.child(
                    action(
                        format!("metric-{n}-{flag}"),
                        caption,
                        if flag { "clock" } else { "play" },
                        if by_time == flag { i.accent } else { i.sub },
                        i.accent,
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.library.report.by_time[n] = flag;
                        cx.notify();
                    })),
                );
            }
            let mut chart = surface(i).p(px(12.)).flex_shrink_0().child(cap);
            let ranks = &report.ranking[n][usize::from(by_time)];
            if ranks.is_empty() {
                chart = chart.child(text(tr("暂无播放记录"), 14., i.sub).p(px(12.)));
            }
            let best = ranks
                .first()
                .map(|(_, t)| t.metric(by_time))
                .unwrap_or(0)
                .max(1);
            for (pos, &(id, totals)) in ranks.iter().enumerate() {
                let label = match id {
                    Subject::Song(k) => self
                        .library
                        .tracks
                        .get(k)
                        .map(|t| label_with_artist(&t.tags.title, &t.tags.artist)),
                    Subject::Artist(k) => self.library.artists.get(k).map(|g| g.name.clone()),
                    Subject::Album(k) => self
                        .library
                        .albums
                        .get(k)
                        .map(|g| label_with_artist(&g.name, &g.artist)),
                }
                .unwrap_or_default();
                let value = totals.metric(by_time);
                let item = match id {
                    Subject::Song(k) => BrowseItem::RankedTrack(k),
                    Subject::Album(k) => BrowseItem::Collection(Scope::Album(k)),
                    Subject::Artist(k) => BrowseItem::Collection(Scope::Artist(k)),
                };
                chart = chart.child(
                    clickable(
                        format!("rank-{n}-{pos}"),
                        if self.library.picked == Some(item) {
                            i.tint
                        } else {
                            i.card
                        },
                        i.bg,
                    )
                    .gap(px(12.))
                    .h(px(38.))
                    .px(px(8.))
                    .child(title(format!("{:02}", pos + 1), 13., i.accent))
                    .child(text(label, 14., i.ink).flex_1().min_w_0().truncate())
                    .child(
                        div()
                            .w(relative(0.32))
                            .h(px(6.))
                            .rounded_full()
                            .bg(rgb(i.bg))
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(value as f32 / best as f32))
                                    .rounded_full()
                                    .bg(rgb(colors.at([0, 1, 3][n]))),
                            ),
                    )
                    .child(
                        text(
                            if by_time {
                                time_span(value)
                            } else {
                                value.to_string()
                            },
                            14.,
                            i.sub,
                        )
                        .min_w(px(64.))
                        .flex_shrink_0()
                        .text_right()
                        .truncate(),
                    )
                    .on_click(
                        cx.listener(move |s, e: &ClickEvent, w, cx| s.click_item(item, e, w, cx)),
                    ),
                );
            }
            content = content.child(chart);
        }
        col()
            .flex_1()
            .min_w_0()
            .h_full()
            .py(px(24.))
            .px(px(PAGE_PAD))
            .gap(px(17.))
            .child(
                row()
                    .w_full()
                    .gap(px(9.))
                    .child(title(tr("统计"), 26., i.ink))
                    .child(switch)
                    .child(grow())
                    .child(
                        text(tf("更新于 {0}", &[&report.stamp]), 13., i.sub)
                            .min_w_0()
                            .truncate(),
                    )
                    .child(
                        icon_button(
                            "refresh-stats",
                            "refresh-cw",
                            16.,
                            tr("刷新统计"),
                            i.sub,
                            i.accent,
                        )
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.refresh_report();
                            cx.notify();
                        })),
                    ),
            )
            .child(content)
    }
}
