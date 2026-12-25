use super::*;
use chrono::{DateTime, Local};

fn date(ms: u64) -> String {
    if ms == 0 {
        return "—".into();
    }
    DateTime::from_timestamp_millis(ms as i64)
        .map(|t| {
            t.with_timezone(&Local)
                .format("%Y-%m-%d  %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "—".into())
}
fn value(name: &str) -> String {
    if name.is_empty() { "—" } else { name }.to_owned()
}
fn quantity(n: impl Into<u32>, unit: &str) -> String {
    match n.into() {
        0 => "—".into(),
        n => format!("{n}{unit}"),
    }
}
fn details(
    icon: &'static str,
    heading: &'static str,
    rows: &[(&'static str, String)],
    split: bool,
    i: Ink,
) -> Div {
    let mut group = col()
        .flex_shrink_0()
        .gap(px(5.))
        .rounded(px(11.))
        .p(px(14.))
        .bg(rgb(blend(i.bg, i.card, 25)))
        .child(
            row()
                .gap(px(8.))
                .pb(px(3.))
                .child(glyph(icon, 16., i.accent))
                .child(title(heading, 14., i.accent)),
        );
    // A final long row (the full path) spans both columns. Keep the audio
    // source and destination visible together at normal window sizes.
    for pair in rows.chunks(if split { 2 } else { 1 }) {
        let mut line = row().w_full().items_start().gap(px(22.));
        for (name, v) in pair {
            line = line.child(
                row()
                    .flex_1()
                    .min_w_0()
                    .items_start()
                    .gap(px(10.))
                    .child(
                        text(*name, 13., i.sub)
                            .line_height(px(19.))
                            .w(px(116.))
                            .flex_shrink_0(),
                    )
                    .child(
                        text(v.clone(), 13., i.ink)
                            .line_height(px(19.))
                            .min_w_0()
                            .flex_1(),
                    ),
            );
        }
        group = group.child(line);
    }
    group
}
impl Center {
    pub(super) fn information(&self, id: usize, w: &mut Window, cx: &mut Cx) {
        let Some(t) = self.library.tracks.get(id) else {
            return;
        };
        let tags = &t.tags;
        let name = tags.title.clone();
        let path = t.path.clone();
        let media = vec![
            (tr("艺术家名"), value(&tags.artist)),
            (tr("专辑名"), value(&tags.album)),
            (tr("专辑艺人"), value(&tags.album_artist)),
            (
                tr("碟号 · 音轨"),
                format!(
                    "{} · {}",
                    quantity(tags.disc, ""),
                    quantity(tags.number, "")
                ),
            ),
            (tr("年份"), quantity(tags.year, "")),
            (
                tr("时长"),
                if tags.millis == 0 {
                    "—".into()
                } else {
                    clock(tags.millis)
                },
            ),
            (tr("文件大小"), storage::size_label(t.size)),
            (tr("添加时间"), date(tags.added)),
            (tr("修改时间"), date(t.modified / 1_000_000)),
            (
                tr("路径"),
                path.to_string_lossy()
                    .chars()
                    .flat_map(|c| {
                        std::iter::once(c).chain(matches!(c, '/' | '\\').then_some('\u{200b}'))
                    })
                    .collect(),
            ),
        ];
        let source = vec![
            (tr("文件格式"), t.format()),
            (tr("音频编码"), tags.encoding.label().to_owned()),
            (tr("采样率"), quantity(tags.rate, " Hz")),
            (tr("比特率"), quantity(tags.kbps, " kbps")),
            (tr("位深"), quantity(tags.bits, " bit")),
            (tr("声道数"), quantity(tags.channels, "")),
            (
                tr("读取状态"),
                if tags.unreadable {
                    tr("无法解码，可点击重试")
                } else if tags.partial {
                    tr("可播放，时长仅计已读取部分")
                } else {
                    tr("已读取")
                }
                .to_owned(),
            ),
        ];
        let active = self.transport.current == Some(id)
            && matches!(self.transport.phase, Phase::Playing | Phase::Paused)
            && !self.transport.device_name.is_empty();
        let mut out = vec![
            (tr("听澜"), env!("CARGO_PKG_VERSION").to_owned()),
            (tr("解码器"), "Rodio / Symphonia".to_owned()),
        ];
        if active {
            out.extend([
                (
                    if self.transport.playing() {
                        tr("播放设备")
                    } else {
                        tr("上次输出设备")
                    },
                    self.transport.device_name.clone(),
                ),
                (
                    tr("音频接口"),
                    if cfg!(target_os = "macos") {
                        "Core Audio"
                    } else {
                        "WASAPI"
                    }
                    .to_owned(),
                ),
                (
                    tr("采样格式"),
                    self.transport
                        .output_format
                        .map_or_else(|| "—".into(), |f| f.to_string().to_uppercase()),
                ),
                (
                    tr("输出采样率"),
                    quantity(self.transport.output_rate, " Hz"),
                ),
                (
                    tr("输出声道数"),
                    quantity(self.transport.output_channels, ""),
                ),
                (
                    tr("重采样"),
                    if tags.rate == 0 || self.transport.output_rate == 0 {
                        "—".into()
                    } else if tags.rate == self.transport.output_rate {
                        tr("无需重采样").to_owned()
                    } else {
                        format!("{} → {} Hz", tags.rate, self.transport.output_rate)
                    },
                ),
                (tr("应用音量"), format!("{}%", self.volume())),
            ]);
        } else {
            out.push((tr("播放设备"), tr("播放时可查看实际输出").to_owned()));
        }
        let i = self.i;
        w.open_alert_dialog(cx, move |d, w, _| {
            let d = d.entrance(gpui_kit::component::dialog::DialogEntrance::Fade);
            let copy = path.clone();
            let reveal = path.clone();
            let wide = w.viewport_size().width >= px(775.);
            let width = if wide {
                px(738.)
            } else {
                (w.viewport_size().width - px(68.)).min(px(556.))
            };
            let block = |icon, header, entries: &[(&'static str, String)]| {
                let part = details(icon, header, entries, false, i).min_w_0();
                if wide { part.flex_1() } else { part.w_full() }
            };
            let channels = if wide { row().items_stretch() } else { col() }
                .gap(px(12.))
                .w_full()
                .min_w_0()
                .flex_shrink_0()
                .child(block("audio-lines", tr("源音频信息"), &source))
                .child(block("headphones", tr("音频输出"), &out));
            let body = col()
                .w_full()
                .gap(px(10.))
                .child(
                    row()
                        .gap(px(5.))
                        .child(
                            action("info-copy", tr("复制路径"), "copy", i.sub, i.accent).on_click(
                                move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        copy.display().to_string(),
                                    ))
                                },
                            ),
                        )
                        .child(
                            action(
                                "info-open",
                                tr("打开文件所在目录"),
                                "folder-open",
                                i.sub,
                                i.accent,
                            )
                            .on_click(move |_, _, cx| cx.reveal_path(&reveal)),
                        ),
                )
                .child(
                    scroll_pane(
                        "song-information-bar",
                        i,
                        col()
                            .id("song-information")
                            .pr(px(RAIL))
                            .gap(px(12.))
                            .child(details("file-text", tr("歌曲信息"), &media, wide, i).w_full())
                            .child(channels),
                    )
                    .max_h((w.viewport_size().height - px(245.)).clamp(px(165.), px(530.))),
                );
            d.centered()
                .title(title(name.clone(), 18., i.ink).truncate())
                .width(width)
                .description(body)
                .show_cancel(false)
                .ok_text(tr("关闭窗口"))
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn zero_names_are_real_and_missing_audio_fields_have_no_units() {
        assert_eq!(super::value("0"), "0");
        assert_eq!(super::quantity(0u32, " Hz"), "—");
        assert_eq!(super::quantity(44_100u32, " Hz"), "44100 Hz");
    }
}
