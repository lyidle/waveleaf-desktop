//! The player popover and Settings edit one player profile, even without a track.
use super::*;

pub(in crate::ui) fn sample_lines() -> [(&'static str, &'static str, &'static str); 2] {
    [
        (
            tr("灯火落在水面上"),
            "Lights on the water",
            "dēng huǒ luò zài shuǐ miàn shàng",
        ),
        (
            tr("晚风掠过安静的湖岸"),
            "Evening along the shore",
            "wǎn fēng lüè guò ān jìng de hú àn",
        ),
    ]
}

pub(super) struct Metrics {
    pub size: f32,
    pub line_height: Pixels,
    pub sub_size: f32,
    pub aux_height: Pixels,
}

impl Metrics {
    pub(super) fn new(cfg: PlayerStyle) -> Self {
        let size = cfg.size as f32;
        let sub_size = (size * 0.65).clamp(12., 21.);
        Self {
            size,
            line_height: px(size * 1.36),
            sub_size,
            aux_height: px(sub_size * 1.42),
        }
    }

    pub(super) fn main(&self, lyric: StyledText, active: bool, align: Align) -> Div {
        aligned(
            div()
                .w_full()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(self.size))
                .line_height(self.line_height)
                .line_clamp(4)
                .text_color(if active {
                    rgba(0xffffffa3)
                } else {
                    rgba(0xffffffff)
                })
                .child(lyric),
            align,
        )
    }

    pub(super) fn subtitle(&self, t: SharedString, align: Align) -> Div {
        aligned(
            text(t, self.sub_size, 0xffffff)
                .w_full()
                .line_height(self.aux_height)
                .opacity(0.78)
                .truncate(),
            align,
        )
    }
}

fn preview(cfg: PlayerStyle, i: Ink) -> Div {
    let metrics = Metrics::new(cfg);
    // Scale the travel within the smaller sample, preserving the full control range.
    let mut lyrics = col()
        .font_family(cfg.typeface.family())
        .relative()
        .w_full()
        .gap(px(cfg.gap as f32))
        .left(px(cfg.x as f32 * 0.36))
        .top(px(cfg.y as f32 * 0.2));
    for (n, (line, translation, reading)) in sample_lines().into_iter().enumerate() {
        let mut block = col()
            .w_full()
            .opacity(if n == 0 { 1. } else { 0.54 })
            .child(metrics.main(StyledText::new(line), false, cfg.align));
        if cfg.translation {
            block = block.child(metrics.subtitle(translation.into(), cfg.align));
        }
        if cfg.roman {
            block = block.child(metrics.subtitle(reading.into(), cfg.align));
        }
        lyrics = lyrics.child(block);
    }
    col()
        .w_full()
        .min_h(px(174.))
        .flex_shrink_0()
        .justify_center()
        .rounded(px(12.))
        .px(px(82.))
        .py(px(34.))
        .bg(linear_gradient(
            130.,
            linear_color_stop(rgb(blend(0x36374d, i.accent, 30)), 0.),
            linear_color_stop(rgb(blend(0x0d1121, i.accent, 8)), 1.),
        ))
        .child(lyrics)
}

impl Center {
    pub(in crate::ui) fn player_lyrics_settings(&self, cx: &Cx) -> Div {
        let i = self.i;
        let head = self
            .head(
                tr("播放器歌词"),
                tr("与播放页的歌词样式同步，桌面歌词可单独设置。"),
            )
            .child(self.transfer_actions(crate::domain::transfer::Part::Player, i, cx));
        col().size_full().gap(px(10.)).child(head).child(
            form_scroll("player-lyrics-settings", i)
                .gap(px(12.))
                .child(title(tr("实时预览"), 15., i.ink))
                .child(preview(self.c.player_style, i))
                .child(
                    panel(i)
                        .w_full()
                        .gap(px(9.))
                        .py(px(12.))
                        .child(
                            row()
                                .w_full()
                                .justify_between()
                                .child(title(tr("歌词样式"), 16., i.ink))
                                .child(self.reset_player_lyrics(i, cx)),
                        )
                        .child(self.lyric_controls(i, cx, true)),
                ),
        )
    }

    pub(super) fn lyric_controls(&self, i: Ink, cx: &Cx, wide: bool) -> Div {
        let cfg = self.c.player_style;
        let mut numbers = col().gap(px(8.)).min_w_0();
        for (k, label, value, min, max, step) in [
            (0, tr("字号"), cfg.size, 12, 46, 1),
            (1, tr("歌词间距"), cfg.gap, 0, 34, 1),
            (2, tr("水平偏移"), cfg.x, -180, 180, 5),
            (3, tr("垂直偏移"), cfg.y, -160, 160, 5),
        ] {
            numbers = numbers.child(self.numeric(
                "lyrics",
                k,
                label,
                (value, min, max, step),
                i,
                cx,
                move |c, v| match k {
                    0 => c.player_style.size = v,
                    1 => c.player_style.gap = v,
                    2 => c.player_style.x = v,
                    _ => c.player_style.y = v,
                },
            ));
        }
        let align = row()
            .w_full()
            .gap(px(4.))
            .child(text(tr("歌词位置"), 14., i.ink))
            .child(grow());
        let mut positions = segments("lyrics-alignment", i);
        for (k, key) in [Align::Left, Align::Center, Align::Right]
            .into_iter()
            .enumerate()
        {
            positions =
                positions.item(
                    cfg.align == key,
                    choice(
                        format!("align-{k}"),
                        [tr("靠左"), tr("居中"), tr("靠右")][k],
                        "",
                        i,
                        cfg.align == key,
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.preference(cx, |c| c.player_style.align = key)
                    })),
                );
        }
        let mut options = col().gap(px(8.)).min_w_0().child(align.child(positions));
        for (k, label, on) in [
            (0, tr("显示翻译"), cfg.translation),
            (1, tr("显示罗马音"), cfg.roman),
        ] {
            options = options.child(
                switch_hit(format!("lyrics-flag-{k}"))
                    .w_full()
                    .h(px(32.))
                    .justify_between()
                    .child(text(label, 14., i.ink))
                    .child(toggle(on, i))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.preference(cx, |c| {
                            if k == 0 {
                                c.player_style.translation = !on
                            } else {
                                c.player_style.roman = !on
                            }
                        })
                    })),
            );
        }
        let face = self.font_selector(crate::ui::settings::FontTarget::Player, i, cx);
        if wide {
            col().w_full().gap(px(8.)).child(face).child(
                row()
                    .items_start()
                    .w_full()
                    .gap(px(32.))
                    .child(numbers.flex_1())
                    .child(options.flex_1()),
            )
        } else {
            col()
                .gap(px(8.))
                .flex_shrink_0()
                .child(face)
                .child(numbers)
                .child(options)
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .child(self.reset_player_lyrics(i, cx)),
                )
        }
    }

    fn reset_player_lyrics(&self, i: Ink, cx: &Cx) -> Stateful<Div> {
        tool("reset-player-lyrics", "rotate-ccw", tr("恢复默认设置"), i).on_click(
            cx.listener(|s, _, _, cx| {
                s.preference(cx, |c| c.player_style = PlayerStyle::default())
            }),
        )
    }
}
