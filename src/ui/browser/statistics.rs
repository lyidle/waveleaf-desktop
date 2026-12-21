//! Recompute the snapshot only when entering, refreshing or changing the
//! library. Rendering a tooltip or changing the metric touches only top rows.
use super::*;
use crate::domain::listening::Totals;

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
    today: [u64; 24],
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
        let mut report = Self {
            artists: lib.artists.iter().filter(|g| !g.name.is_empty()).count(),
            albums: lib.albums.iter().filter(|g| !g.name.is_empty()).count(),
            today: c.listening.today(),
            hour: c
                .listening
                .hours
                .iter()
                .enumerate()
                .filter(|(_, v)| **v > 0)
                .max_by_key(|(_, v)| **v)
                .map(|(k, _)| k),
            stamp: chrono::Local::now().format("%H:%M:%S").to_string(),
            ..Default::default()
        };
        for &v in c.listening.tracks.values() {
            report.total.add(v);
        }
        let mut songs = vec![];
        let mut values = vec![Totals::default(); lib.tracks.len()];
        for (idx, t) in lib.tracks.iter().enumerate() {
            if c.catalog.excluded.contains(&t.path) {
                continue;
            }
            report.songs += 1;
            report.size = report.size.saturating_add(t.size);
            report.millis = report.millis.saturating_add(t.tags.millis);
            report.lossless += usize::from(t.lossless());
            if let Some(&v) = c.listening.tracks.get(&t.path) {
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
    fn chart(&self, i: Ink) -> Div {
        let max = self.today.iter().copied().max().unwrap_or(0).max(1);
        let sum = self.today.iter().fold(0u64, |a, &b| a.saturating_add(b));
        let now = chrono::Timelike::hour(&chrono::Local::now()) as usize;
        let mut bars = row().w_full().gap(px(4.)).items_end();
        for (hour, &ms) in self.today.iter().enumerate() {
            let active = ms > 0;
            let label = format!("{hour:02}:00 – {:02}:00   {}", hour + 1, clock(ms));
            let column = col()
                .id(("hour", hour))
                .gap(px(6.))
                .flex_1()
                .min_w_0()
                .items_center()
                .justify_end()
                .h(px(132.))
                .child(
                    div()
                        .w(relative(0.68))
                        .max_w(px(28.))
                        .h(px(if active {
                            (ms as f32 / max as f32 * 96.).max(5.)
                        } else {
                            3.
                        }))
                        .rounded(px(5.))
                        .bg(rgb(if active {
                            if now == hour {
                                i.accent
                            } else {
                                blend(i.accent, i.card, 28)
                            }
                        } else {
                            i.border
                        })),
                )
                .child(
                    text(
                        if hour % 3 == 0 || hour == 23 {
                            format!("{hour:02}")
                        } else {
                            String::new()
                        },
                        11.,
                        i.sub,
                    )
                    .h(px(17.)),
                )
                .menu_hint(move |w, cx| Tooltip::new(label.clone()).build(w, cx));
            bars = bars.child(column);
        }
        surface(i)
            .p(px(16.))
            .flex_shrink_0()
            .child(
                row()
                    .child(title(tr("今日听歌分布"), 16., i.ink))
                    .child(grow())
                    .child(title(clock(sum), 16., i.accent)),
            )
            .child(bars)
    }
}

impl Center {
    pub(in crate::ui) fn refresh_report(&mut self) {
        let by_time = self.library.report.by_time;
        self.library.report = Report::build(&self.library, &self.c);
        self.library.report.by_time = by_time;
    }
    pub(in crate::ui) fn stats(&self, cx: &Cx) -> Div {
        let i = self.i;
        let report = &self.library.report;
        let overview = [
            ("music-2", tr("总歌曲"), report.songs.to_string()),
            ("disc-3", tr("专辑"), report.albums.to_string()),
            ("user-round", tr("艺术家"), report.artists.to_string()),
            ("clock", tr("总时长"), clock(report.millis)),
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
            ("headphones", tr("总听歌时长"), clock(report.total.millis)),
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
        let mut content = form_scroll("statistics-scroll").gap(px(12.));
        for (n, line) in overview.chunks(3).enumerate() {
            let mut cards = row().gap(px(12.)).flex_shrink_0().w_full();
            for (icon, caption, count) in line {
                cards = cards.child(
                    surface(i)
                        .flex_1()
                        .min_w_0()
                        .p(px(15.))
                        .gap(px(7.))
                        .when(n == 2, |s| s.bg(rgb(blend(i.card, i.accent, 5))))
                        .child(
                            row()
                                .gap(px(7.))
                                .child(glyph(icon, 15., i.accent))
                                .child(text(*caption, 13., i.sub).min_w_0().truncate()),
                        )
                        .child(
                            title(count.clone(), 20., if n == 2 { i.accent } else { i.ink })
                                .truncate(),
                        ),
                );
            }
            content = content.child(cards);
        }
        content = content.child(report.chart(i));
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
                        "",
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
                chart = chart.child(
                    clickable(format!("rank-{n}-{pos}"), i.card, i.bg)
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
                                        .bg(rgb(blend(i.accent, i.card, 23))),
                                ),
                        )
                        .child(
                            text(
                                if by_time {
                                    clock(value)
                                } else {
                                    value.to_string()
                                },
                                14.,
                                i.sub,
                            )
                            .w(px(97.))
                            .text_right()
                            .truncate(),
                        )
                        .on_click(cx.listener(move |s, _, w, cx| match id {
                            Subject::Song(k) => s.play_indices(&[k], false, cx),
                            Subject::Album(k) => s.select_scope(Scope::Album(k), w, cx),
                            Subject::Artist(k) => s.select_scope(Scope::Artist(k), w, cx),
                        })),
                );
            }
            content = content.child(chart);
        }
        col()
            .flex_1()
            .min_w_0()
            .h_full()
            .p(px(24.))
            .gap(px(17.))
            .child(
                row()
                    .w_full()
                    .gap(px(9.))
                    .child(title(tr("统计"), 26., i.ink))
                    .child(grow())
                    .child(text(tf("更新于 {0}", &[&report.stamp]), 13., i.sub))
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
