use super::*;
use crate::ui::popup::MenuHint as _;
use gpui_kit::component::tooltip::Tooltip;

mod groups;
mod navigation;
mod reorder;
pub(super) mod statistics;
#[cfg(all(test, debug_assertions))]
mod tests;
mod toolbar;

/// Aggregate playback is elapsed time, not a calendar interval. Count whole
/// 365-day years and 30-day months. Leave the year's final short span in days.
fn time_span(ms: u64) -> String {
    use std::fmt::Write as _;
    let seconds = ms / 1000;
    if seconds == 0 {
        return "0S".into();
    }
    let days = seconds / 86_400;
    let months = ((days % 365) / 30).min(11);
    let mut text = String::new();
    for (n, unit) in [
        (days / 365, "Y"),
        (months, "Mo"),
        (days % 365 - months * 30, "D"),
        (seconds / 3600 % 24, "H"),
        (seconds / 60 % 60, "M"),
        (seconds % 60, "S"),
    ] {
        if n > 0 {
            if !text.is_empty() {
                text.push(' ');
            }
            let _ = write!(text, "{n}{unit}");
        }
    }
    text
}

impl Center {
    pub(super) fn empty_library(&self, cx: &mut Cx) -> Div {
        let i = self.i;
        let scanning = self.library.busy;
        let any = !self.c.roots.is_empty();
        let mut record = row()
            .absolute()
            .right_0()
            .size(px(182.))
            .rounded_full()
            .shadow_lg()
            .justify_center()
            .bg(rgb(0x17172a));
        for k in 0..17 {
            record = record.child(
                div()
                    .absolute()
                    .size(px(174. - k as f32 * 5.4))
                    .rounded_full()
                    .border_1()
                    .border_color(rgb(if k % 4 == 0 { 0x414056 } else { 0x313143 })),
            );
        }
        record = record.child(
            row()
                .justify_center()
                .size(px(72.))
                .rounded_full()
                .bg(rgb(i.accent))
                .child(div().size(px(15.)).rounded_full().bg(rgb(i.card))),
        );
        let art = row()
            .relative()
            .w(px(277.))
            .h(px(200.))
            .flex_shrink_0()
            .mb(px(22.))
            .child(record)
            .child(
                div()
                    .size(px(200.))
                    .rounded(px(13.))
                    .shadow_xl()
                    .child(img(self.art.fallback()).size_full().rounded(px(13.))),
            );
        let prompt = if scanning {
            tr("正在扫描音乐文件夹…")
        } else if any {
            tr("没有找到可播放的音乐")
        } else {
            tr("把音乐带到听澜")
        };
        let hint = if self.library.skipped > 0 {
            tr("有文件夹无法访问，请检查路径或权限。")
        } else if any {
            tr("支持 FLAC、MP3、WAV、Ogg 和 M4A 等音频格式")
        } else {
            tr("选择或拖入音乐文件夹，听澜会自动扫描子文件夹。")
        };
        let mut body = col()
            .flex_1()
            .h_full()
            .justify_center()
            .items_center()
            .pb(px(19.))
            .bg(linear_gradient(
                160.,
                linear_color_stop(rgb(i.card), 0.),
                linear_color_stop(rgb(blend(i.bg, i.accent, 5)), 1.),
            ))
            .child(art)
            .child(title(prompt, 28., i.ink))
            .child(text(hint, 15., i.sub).mt(px(10.)).mb(px(24.)));
        if !scanning {
            let mut actions = row().gap(px(12.)).child(
                button("add-first", tr("添加文件夹"), "folder-plus", i, true)
                    .h(px(42.))
                    .rounded(px(11.))
                    .px(px(22.))
                    .text_size(px(16.))
                    .on_click(cx.listener(|s, _, w, cx| s.pick_folder(w, cx))),
            );
            if any {
                actions = actions.child(
                    button("rescan-empty", tr("重新扫描"), "refresh-cw", i, false)
                        .h(px(42.))
                        .on_click(cx.listener(|s, _, _, cx| s.scan(cx))),
                );
            }
            body = body.child(actions);
        }
        body
    }
    pub(super) fn browser(&self, width: f32, cx: &mut Cx) -> Div {
        let i = self.i;
        let lib = &self.library;
        let compact = width < 575.;
        let pad = if compact { 18. } else { 26. };
        let count = lib.visible.len();
        let heading = self.collection_heading(width, cx);
        let toolbar = self.collection_tools(cx);
        let center = col()
            .flex_1()
            .min_w_0()
            .h_full()
            .pt(px(22.))
            .bg(rgb(i.card))
            .child(
                col()
                    .gap(px(17.))
                    .px(px(pad))
                    .pb(px(13.))
                    .flex_shrink_0()
                    .child(heading)
                    .child(toolbar),
            );
        if lib.scope.group_list() {
            return center.child(self.group_list(width, pad, cx));
        }
        if count == 0 {
            let (icon, hint) = if !lib.query.is_empty() {
                ("search", tr("没有匹配的歌曲"))
            } else {
                match lib.scope {
                    Scope::Favorites => ("heart", tr("点击爱心，收藏喜欢的歌曲")),
                    Scope::Recent => ("clock", tr("播放过的歌曲会出现在这里")),
                    _ => ("folder-open", tr("此文件夹中没有找到歌曲")),
                }
            };
            return center.child(
                col()
                    .flex_1()
                    .relative()
                    .items_center()
                    .justify_center()
                    .pb(px(76.))
                    .gap(px(14.))
                    .child(glyph(icon, 36., blend(i.sub, i.card, 30)))
                    .child(text(hint, 16., i.sub))
                    .child(self.navigation(cx)),
            );
        }
        let right = RAIL;
        let album = width - navigation::GUTTER >= 530.;
        let layout = reorder::Cards::songs(album);
        let view = cx.entity();
        let list = uniform_list("songs", count, move |range, w, cx| {
            view.update(cx, |s, cx| {
                range
                    .filter_map(|row| s.sortable_row(row, layout, w, cx))
                    .collect::<Vec<_>>()
            })
        })
        .track_scroll(&lib.scroll)
        .size_full();
        let body = with_bar(
            self.drop_area(
                grow()
                    .relative()
                    .min_h_0()
                    .overflow_hidden()
                    .py(px(5.))
                    .pl(px(pad - 10.))
                    .pr(px(right))
                    .child(list),
                layout,
                cx,
            ),
            "track-scroll",
            &lib.scroll,
            i,
        )
        .child(self.navigation(cx));
        center.child(self.with_index_preview(body))
    }
    fn song(&mut self, row_id: usize, index: usize, album: bool, cx: &mut Cx) -> Div {
        let i = self.i;
        // A fast sweep crosses hundreds of albums. Only request covers for
        // the rows left on screen after release.
        let dragging = self.library.dragging.is_some();
        let art = if dragging {
            row()
                .size(px(40.))
                .rounded(px(7.))
                .flex_shrink_0()
                .justify_center()
                .bg(rgb(i.tint))
                .child(glyph("disc-3", 20., i.accent))
        } else {
            self.thumb(index, cx)
        };
        let track = &self.library.tracks[index];
        let current = self.transport.current == Some(index);
        let batch = self.selection.active;
        let selected = if batch {
            self.selection.selected.contains(&index)
        } else {
            current
        };
        let playing = current && self.transport.playing();
        let fg = if selected { i.accent } else { i.ink };
        let sub = if selected {
            blend(i.accent, i.ink, 16)
        } else {
            i.sub
        };
        let picked = !batch && self.library.picked == Some(BrowseItem::Track(index));
        let bg = if selected {
            i.tint
        } else if picked {
            blend(i.card, i.accent, 8)
        } else {
            i.card
        };
        let hover = if selected {
            blend(i.tint, i.accent, 5)
        } else {
            i.bg
        };
        let id = SharedString::from(format!("song-{index}"));
        let mut num = row().w(px(29.)).justify_center().flex_shrink_0();
        if batch {
            num = num.child(glyph(
                if selected { "square-check" } else { "square" },
                17.,
                if selected { i.accent } else { i.sub },
            ));
        } else if track.tags.unreadable {
            num = num.child(glyph("circle-alert", 16., i.orange));
        } else if selected {
            num = num.child(glyph(
                if playing { "audio-lines" } else { "play-solid" },
                17.,
                i.accent,
            ));
        } else {
            num = num.child(text((row_id + 1).to_string(), 12., i.sub));
        }
        let tags = &track.tags;
        let mut head = row()
            .min_w_0()
            .gap(px(7.))
            .child(title(tags.title.clone(), 16., fg).min_w_0().truncate());
        if !track.tags.unreadable {
            head = head.child(
                text(track.format(), 10., sub)
                    .flex_shrink_0()
                    .px(px(4.))
                    .line_height(px(14.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(rgb(blend(bg, sub, 36))),
            );
        }
        let artist = if tags.artist.is_empty() {
            tr("未知艺术家").to_owned()
        } else {
            tags.artist.clone()
        };
        let main = row().gap(px(12.)).flex_1().min_w_0().child(art).child(
            col()
                .min_w_0()
                .gap(px(2.))
                .child(head)
                .child(text(artist, 13., sub).truncate()),
        );
        let mut line = clickable(id.clone(), bg, hover)
            .group(id)
            .w_full()
            .h(px(59.))
            .rounded(px(10.))
            .gap(px(9.))
            .pl(px(6.))
            .pr(px(if self.library.scroll.is_scrollable() {
                navigation::GUTTER
            } else {
                12.
            }))
            .child(num)
            .child(main)
            .aria_label(tags.title.clone())
            .role(Role::Button)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    s.song_menu(index, e.position, w, cx);
                }),
            )
            .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
                if s.selection.active {
                    s.selection.toggle(index);
                    cx.notify();
                    return;
                }
                s.click_item(BrowseItem::Track(index), e, w, cx);
            }));
        if album {
            let caption = if tags.album.is_empty() {
                "—".to_owned()
            } else {
                tags.album.clone()
            };
            line = line.child(
                text(caption, 14., sub)
                    .w(relative(0.255))
                    .flex_shrink_0()
                    .truncate(),
            );
        }
        let time = if tags.millis == 0 {
            "–:––".to_owned()
        } else {
            clock(tags.millis)
        };
        line = if batch {
            line.child(div().w(px(28.)))
        } else {
            line.child(self.heart(index, false, cx))
        };
        let duration = text(
            time,
            14.,
            if tags.unreadable {
                i.red
            } else if tags.partial {
                i.orange
            } else {
                sub
            },
        )
        .text_right()
        .debug_selector(move || format!("song-duration-{row_id}"))
        .w(px(63.))
        .flex_shrink_0();
        if (tags.partial || tags.unreadable) && !dragging {
            let message = if tags.unreadable {
                tr("无法解码，可点击重试")
            } else {
                tr("可播放，时长仅计已读取部分")
            };
            line = line.child(
                duration
                    .id(("track-status", index))
                    .menu_hint(move |w, cx| Tooltip::new(message).build(w, cx)),
            );
        } else {
            line = line.child(duration);
        }
        div().w_full().h(px(63.)).pt(px(2.)).child(line)
    }
    pub(super) fn heart(&self, index: usize, big: bool, cx: &Cx) -> Stateful<Div> {
        let liked = self.c.favorites.contains(&self.library.tracks[index].path);
        let i = if big { self.player_ink() } else { self.i };
        icon_button(
            format!("heart-{index}-{big}"),
            if liked { "heart-solid" } else { "heart" },
            if big { 21. } else { 15. },
            if liked {
                tr("取消收藏")
            } else {
                tr("收藏")
            },
            if liked {
                if i.dark { 0xff8f9e } else { 0xde516c }
            } else {
                blend(i.sub, i.card, if big { 0 } else { 22 })
            },
            0xe85c77,
        )
        .size(px(if big { 36. } else { 28. }))
        .on_click(cx.listener(move |s, _, _, cx| {
            cx.stop_propagation();
            s.favorite(index, cx);
        }))
    }
}
