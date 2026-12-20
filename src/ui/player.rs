use super::*;
use gpui_kit::component::{scroll::ScrollableElement, tooltip::Tooltip};
use std::{path::PathBuf, time::Instant};
mod lyrics;

#[derive(Default)]
pub(super) struct Detail {
    pub open: bool,
    start: Option<Instant>,
    from: f32,
    track: Option<(PathBuf, u64)>,
    lines: lyrics::Lyrics,
    plain_scroll: Option<ListState>,
    task: Option<Task<()>>,
}
impl Detail {
    pub(super) fn reset_lyrics(&mut self) {
        // Dropping the foreground task cancels delivery even for the same audio key.
        self.task = None;
        self.track = None;
        self.lines = Default::default();
        self.plain_scroll = None;
    }

    pub(super) fn line_at(&self, position: u64) -> usize {
        self.lines.timed.partition_point(|(t, _)| *t <= position)
    }

    pub(super) fn fraction(&self) -> f32 {
        let target = if self.open { 1. } else { 0. };
        let Some(start) = self.start else {
            return target;
        };
        let t = (start.elapsed().as_secs_f32() / 0.31).min(1.);
        self.from + (target - self.from) * (t * t * (3. - 2. * t))
    }
    pub fn progress(&mut self, w: &mut Window) -> f32 {
        if let Some(start) = self.start {
            if start.elapsed().as_secs_f32() < 0.31 {
                w.request_animation_frame();
            } else {
                self.start = None;
            }
        }
        self.fraction()
    }
}

const BAR: f32 = 94.;
const TIMELINE: f32 = 21.;
const COVER: f32 = 52.;
const LINE_HEIGHT: f32 = 34.;

fn plain_block(block: SharedString) -> Div {
    text(block, 18., 0xffffff)
        .w_full()
        .line_height(px(LINE_HEIGHT))
        .pr(px(12.))
}

fn plain_list(lines: &lyrics::Lyrics, scroll: &ListState, viewport: Pixels, i: Ink) -> Div {
    let blocks = lines.plain.clone();
    let contents = list(scroll.clone(), move |index, _, _| {
        plain_block(blocks[index].clone()).into_any_element()
    })
    .size_full();
    // GPUI clears height hints on first layout and width changes. Restore them
    // after wrapping so the scrollbar can reach blocks not yet on screen.
    let state = scroll.clone();
    let width = state.viewport_bounds().size.width;
    let hints = canvas(
        move |_, _, _| {
            if state.viewport_bounds().size.width != width {
                state.with_uniform_item_height(px(LINE_HEIGHT * lyrics::BLOCK_LINES as f32));
            }
        },
        |_, _, _, _| {},
    )
    .absolute();
    with_bar(
        div()
            .relative()
            .w_full()
            .h(viewport)
            .overflow_hidden()
            .child(contents)
            .child(hints),
        "plain-lyrics-scroll",
        scroll,
        i,
    )
}

impl Center {
    pub(super) fn toggle_detail(&mut self, w: &mut Window, cx: &mut Cx) {
        self.focus.focus(w, cx);
        self.detail.from = self.detail.fraction();
        self.detail.open = !self.detail.open;
        self.detail.start = Some(Instant::now());
        cx.notify();
    }

    fn load_lyrics(&mut self, index: usize, cx: &mut Cx) {
        let track = &self.library.tracks[index];
        if self
            .detail
            .track
            .as_ref()
            .is_some_and(|(path, modified)| path == &track.path && *modified == track.modified)
        {
            return;
        }
        let key = (track.path.clone(), track.modified);
        self.detail.track = Some(key.clone());
        self.detail.lines = Default::default();
        self.detail.plain_scroll = None;
        self.detail.task = Some(cx.spawn(async move |view, cx| {
            let path = key.0.clone();
            let lrc = cx
                .background_executor()
                .spawn(async move { lyrics::read(&path) })
                .await;
            let _ = view.update(cx, |s, cx| {
                if s.detail.track.as_ref() == Some(&key) {
                    if lrc.plain.len() > 1 {
                        s.detail.plain_scroll = Some(ListState::new(
                            lrc.plain.len(),
                            ListAlignment::Top,
                            px(LINE_HEIGHT),
                        ));
                    }
                    s.detail.lines = lrc;
                    cx.notify();
                }
            });
        }));
    }

    fn lyrics_view(&self, position: u64, height: f32, i: Ink, cx: &Cx) -> Div {
        let lines = &self.detail.lines;
        let mut layout = col().w_full().min_w_0().gap(px(9.));
        let viewport = px((height * 0.32).min(380.));
        if !lines.timed.is_empty() {
            let at = self.detail.line_at(position);
            let center = at.saturating_sub(1);
            let rows = if height < 700. { 3 } else { 5 };
            let top = center
                .saturating_sub(rows / 2)
                .min(lines.timed.len().saturating_sub(rows));
            for (j, (ms, line)) in lines.timed.iter().enumerate().skip(top).take(rows) {
                let ms = *ms;
                let active = j + 1 == at;
                let opacity = if active {
                    1.
                } else if j.abs_diff(center) <= 1 {
                    0.67
                } else {
                    0.43
                };
                let full = line.clone();
                layout = layout.child(
                    row()
                        .id(("lrc", j))
                        .h(px(44.))
                        .cursor_pointer()
                        .w_full()
                        .min_w_0()
                        .opacity(opacity)
                        .hover(|s| s.opacity(1.))
                        .child(
                            title(line.clone(), if active { 23. } else { 18. }, 0xffffff)
                                .min_w_0()
                                .truncate(),
                        )
                        .tooltip(move |w, cx| Tooltip::new(full.clone()).build(w, cx))
                        .on_click(cx.listener(move |s, _, _, cx| s.seek(ms, cx))),
                );
            }
        } else if let Some(scroll) = &self.detail.plain_scroll {
            layout = layout.child(plain_list(lines, scroll, viewport, i));
        } else if let Some(block) = lines.plain.first() {
            layout = layout.child(
                col()
                    .id("plain-lyrics")
                    .max_h(viewport)
                    .overflow_y_scrollbar()
                    .child(plain_block(block.clone())),
            );
        }
        layout
    }

    fn player_ink(&self) -> Ink {
        let progress = self.regions.expansion;
        if progress > 0. {
            let dark = Ink::new(blend(self.i.accent, 0xffffff, 64), true);
            let part = (progress * 100.) as u32;
            Ink {
                card: blend(self.i.card, 0x141625, part),
                border: blend(self.i.border, 0x23253a, part),
                ink: blend(self.i.ink, dark.ink, part),
                sub: blend(self.i.sub, 0xc4c6d8, part),
                tint: blend(self.i.tint, dark.tint, part),
                accent: blend(self.i.accent, dark.accent, part),
                white: blend(self.i.white, dark.white, part),
                ..self.i
            }
        } else {
            self.i
        }
    }

    pub(super) fn player(&self, body: Div) -> Div {
        let i = self.player_ink();
        let views = &self.regions;
        let bar = col()
            .h(px(BAR))
            .w_full()
            .bg(rgb(i.card))
            .flex_shrink_0()
            .border_t_1()
            .border_color(rgb(i.border))
            .child(views.position_view(
                &views.timeline,
                StyleRefinement::default().w_full().h(px(TIMELINE)),
            ))
            .child(
                views
                    .controls
                    .clone()
                    .cached(StyleRefinement::default().w_full().h(px(BAR - TIMELINE))),
            );
        let overlay = || StyleRefinement::default().absolute().inset_0();
        col()
            .relative()
            .flex_1()
            .min_h_0()
            .size_full()
            .overflow_hidden()
            .child(body)
            .child(bar)
            .child(views.cover.clone().cached(overlay()))
            .when(views.expansion > 0., |layout| {
                layout.child(views.position_view(&views.details, overlay().bottom(px(BAR))))
            })
    }

    pub(super) fn timeline(&mut self, _: &mut Window, cx: &mut Cx) -> Div {
        let i = self.player_ink();
        let position = self.displayed_position();
        let duration = self.duration();
        let fraction = if duration > 0 {
            position as f32 / duration as f32
        } else {
            0.
        };
        row()
            .size_full()
            .gap(px(12.))
            .px(px(21.))
            .child(text(clock(position), 12., i.sub))
            .child(grow().child(self.slider(Drag::Seek, fraction, i, cx)))
            .child(text(
                if duration == 0 {
                    "–:––".into()
                } else {
                    clock(duration)
                },
                12.,
                i.sub,
            ))
    }

    pub(super) fn controls(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let Some(index) = self.transport.current else {
            return div();
        };
        let width = f32::from(w.viewport_size().width);
        let progress = self.regions.expansion;
        let i = self.player_ink();
        let t = &self.transport;
        let track = &self.library.tracks[index];
        let meta = &track.tags;
        let artist = if meta.artist.is_empty() {
            tr("未知歌手")
        } else {
            &meta.artist
        };
        let compact = width < 1040.;
        let buttons_width = if compact { 262. } else { 300. };
        let panel_width = px((width - buttons_width - 70.) * 0.5);
        let info = row()
            .w(panel_width)
            .min_w_0()
            .pl(px((COVER + 14.) * (1. - progress)))
            .gap(px(8.))
            .child(
                col()
                    .max_w(px((width * 0.195).clamp(150., 330.)))
                    .min_w_0()
                    .gap(px(4.))
                    .child(title(meta.title.clone(), 16., i.ink).truncate())
                    .child(text(artist.to_owned(), 13., i.sub).truncate()),
            )
            .child(self.heart(index, true, cx));
        let volume = self.volume();
        let route = if t.system_muted {
            tr("系统混音器已静音，请检查设备和应用音量").to_owned()
        } else if !t.device_name.is_empty() {
            t.device_name.clone()
        } else {
            tr("播放设备").into()
        };
        let volume_area = row()
            .w(panel_width)
            .min_w_0()
            .justify_end()
            .gap(px(6.))
            .child(
                icon_button(
                    "devices",
                    if t.system_muted {
                        "circle-alert"
                    } else {
                        "headphones"
                    },
                    16.,
                    route,
                    if t.system_muted { i.orange } else { i.sub },
                    i.tint,
                )
                .on_click(cx.listener(|s, _, w, cx| s.show_page(Page::General, w, cx))),
            )
            .child(
                icon_button(
                    "mute",
                    if volume == 0 {
                        "volume-x"
                    } else if volume < 40 {
                        "volume-1"
                    } else {
                        "volume-2"
                    },
                    18.,
                    if volume == 0 {
                        tr("取消静音")
                    } else {
                        tr("静音")
                    },
                    i.sub,
                    i.tint,
                )
                .on_click(cx.listener(|s, _, _, cx| s.mute(cx))),
            )
            .child(
                div()
                    .w(px(if compact { 90. } else { 122. }))
                    .child(self.slider(Drag::Volume, volume as f32 / 100., i, cx)),
            )
            .child(
                text(format!("{volume}%"), 12., i.sub)
                    .w(px(34.))
                    .text_right(),
            );
        row()
            .size_full()
            .px(px(21.))
            .gap(px(14.))
            .child(info)
            .child(
                div()
                    .w(px(buttons_width))
                    .child(self.transport_buttons(buttons_width, i, cx)),
            )
            .child(volume_area)
    }

    pub(super) fn details(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let Some(index) = self.transport.current else {
            return div();
        };
        self.load_lyrics(index, cx);
        let width = f32::from(w.viewport_size().width);
        let height = f32::from(w.viewport_size().height);
        let available = height - BAR - if self.notice.is_some() { 73. } else { 33. };
        let compact = width < 1040.;
        let t = &self.transport;
        let i = self.player_ink();
        let position = self.displayed_position();
        let track = &self.library.tracks[index];
        let meta = &track.tags;
        let artist = if meta.artist.is_empty() {
            tr("未知歌手")
        } else {
            &meta.artist
        };
        let mut quality = vec![track.format()];
        if meta.partial {
            quality.push(tr("文件不完整").to_owned());
        }
        if meta.rate > 0 {
            quality.push(format!("{} kHz", meta.rate as f64 / 1000.));
        }
        if meta.bits > 0 {
            quality.push(format!("{} bit", meta.bits));
        } else if meta.kbps > 0 {
            quality.push(format!("{} kbps", meta.kbps));
        }
        let state = match t.phase {
            Phase::Playing => tr("正在播放"),
            Phase::Paused => tr("已暂停"),
            Phase::Loading { .. } => tr("加载中…"),
            Phase::Idle => tr("待播放"),
        };
        let ink = blend(self.i.accent, 0xffffff, 68);
        col()
            .size_full()
            .pl(px(width * 0.515))
            .pr(px(width * 0.055))
            .justify_center()
            .gap(px(11.))
            .child(
                row()
                    .gap(px(7.))
                    .child(glyph("audio-lines", 16., ink))
                    .child(title(state, 14., ink)),
            )
            .child(
                title(
                    meta.title.clone(),
                    if compact { 28. } else { 34. },
                    0xffffff,
                )
                .w_full()
                .truncate(),
            )
            .child(
                text(
                    if meta.album.is_empty() {
                        artist.to_owned()
                    } else {
                        format!("{artist}   /   {}", meta.album)
                    },
                    17.,
                    0xffffff,
                )
                .opacity(0.82)
                .w_full()
                .truncate(),
            )
            .child(
                self.lyrics_view(position, available + BAR, i, cx)
                    .mt(px(11.)),
            )
            .child(
                text(quality.join("   ·   "), 13., 0xffffff)
                    .opacity(0.68)
                    .mt(px(10.)),
            )
            .opacity(self.regions.expansion)
    }

    pub(super) fn cover(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let width = f32::from(w.viewport_size().width);
        let height = f32::from(w.viewport_size().height);
        let progress = self.regions.expansion;
        let Some(index) = self.transport.current else {
            return div();
        };
        let expanded = progress > 0.;
        let art = if expanded {
            self.artwork(index, true, cx)
                .or_else(|| self.art.cached_thumbnail(index))
        } else {
            self.artwork(index, false, cx)
        }
        .unwrap_or_else(|| self.art.fallback());
        let mut layout = div().relative().size_full();
        let available = height - BAR - if self.notice.is_some() { 73. } else { 33. };
        let size = (width * 0.332).min(available * 0.69).clamp(205., 490.);
        let left = (width * 0.275 - size * 0.5).max(40.);
        if expanded {
            let backdrop = self.art.backdrop(&art);
            layout = layout.child(
                div()
                    .id("expanded-track")
                    .absolute()
                    .inset_0()
                    .bottom(px(BAR))
                    .overflow_hidden()
                    .occlude()
                    .opacity(progress)
                    .bg(rgb(0x15192b))
                    .child(
                        img(backdrop)
                            .absolute()
                            .inset_0()
                            .size_full()
                            .object_fit(ObjectFit::Cover),
                    )
                    .child(div().absolute().inset_0().bg(linear_gradient(
                        140.,
                        linear_color_stop(rgba(0x10132665), 0.),
                        linear_color_stop(rgba(0x0b0f20df), 1.),
                    )))
                    .child(
                        div().absolute().top(px(20.)).left(px(22.)).child(
                            icon_button(
                                "collapse-track",
                                "chevron-down",
                                21.,
                                tr("收起播放详情"),
                                0xffffff,
                                0x33374d,
                            )
                            .on_click(cx.listener(|s, _, w, cx| s.toggle_detail(w, cx))),
                        ),
                    ),
            );
        }
        let lerp = |a: f32, b: f32| px(a + (b - a) * progress);
        let radius = lerp(9., 19.);
        let hint = if self.detail.open {
            tr("收起播放详情")
        } else {
            tr("展开播放详情")
        };
        let cover = div()
            .control("now-cover")
            .role(Role::Button)
            .aria_label(hint)
            .absolute()
            .cursor_pointer()
            .rounded(radius)
            .overflow_hidden()
            .size(lerp(COVER, size))
            .left(lerp(21., left))
            .bottom(lerp(
                (BAR - TIMELINE - COVER) * 0.5,
                BAR + (available - size) * 0.5,
            ))
            .when(expanded, |d| d.shadow_lg())
            .child(
                img(art)
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .rounded(radius),
            )
            .tooltip(move |w, cx| Tooltip::new(hint).build(w, cx))
            .on_click(cx.listener(|s, _, w, cx| s.toggle_detail(w, cx)));
        layout.child(cover)
    }

    fn slider(&self, kind: Drag, fraction: f32, i: Ink, cx: &Cx) -> Stateful<Div> {
        let volume = kind == Drag::Volume;
        let area = if volume {
            self.transport.volume_bounds.clone()
        } else {
            self.transport.seek_bounds.clone()
        };
        let id = if volume { "volume" } else { "timeline" };
        let pos = fraction.clamp(0., 1.);
        let size = if volume { 4. } else { 3. };
        row()
            .control(id)
            .group(id)
            .w_full()
            .h(px(23.))
            .relative()
            .cursor_pointer()
            .child(
                canvas(move |bounds, _, _| area.set(bounds), |_, _, _, _| {})
                    .size_full()
                    .absolute()
                    .inset_0(),
            )
            .child(
                div()
                    .rounded_full()
                    .w_full()
                    .h(px(size))
                    .bg(rgb(blend(i.card, i.sub, 23)))
                    .child(
                        div()
                            .rounded_full()
                            .h_full()
                            .w(relative(pos))
                            .bg(rgb(i.accent)),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .left(relative(pos))
                    .top(px(6.))
                    .ml(px(-5.5))
                    .size(px(11.))
                    .rounded_full()
                    .bg(rgb(i.accent))
                    .border_2()
                    .border_color(rgb(i.card))
                    .shadow_sm()
                    .group_hover(id, move |s| s.border_color(rgb(i.accent))),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    s.focus.focus(w, cx);
                    s.update_slider(kind, e.position.x, cx);
                }),
            )
    }
    fn transport_buttons(&self, width: f32, i: Ink, cx: &Cx) -> Div {
        let playing = self.transport.playing();
        let shuffle = self.c.shuffle;
        let single = self.c.repeat_one;
        let play_size = if width >= 285. { 47. } else { 44. };
        let play = row()
            .control("play")
            .role(Role::Button)
            .aria_label(if playing { tr("暂停") } else { tr("播放") })
            .cursor_pointer()
            .justify_center()
            .flex_shrink_0()
            .size(px(play_size))
            .rounded_full()
            .shadow_md()
            .bg(rgb(i.accent))
            .hover(move |s| s.bg(rgb(blend(i.accent, i.ink, 13))))
            .child(glyph(
                if playing { "pause-solid" } else { "play-solid" },
                play_size * 0.46,
                i.white,
            ))
            .on_click(cx.listener(|s, _, w, cx| {
                s.focus.focus(w, cx);
                s.toggle_play(cx);
            }));
        row()
            .w_full()
            .justify_between()
            .flex_shrink_0()
            .child(
                icon_button(
                    "shuffle",
                    "shuffle",
                    17.,
                    if shuffle {
                        tr("关闭随机播放")
                    } else {
                        tr("随机播放")
                    },
                    if shuffle { i.accent } else { i.sub },
                    i.tint,
                )
                .on_click(cx.listener(|s, _, _, cx| s.toggle_shuffle(cx))),
            )
            .child(
                icon_button("previous", "back-solid", 23., tr("上一首"), i.ink, i.tint)
                    .size(px(37.))
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.focus.focus(w, cx);
                        s.skip(true, false, cx);
                    })),
            )
            .child(play)
            .child(
                icon_button("next", "next-solid", 23., tr("下一首"), i.ink, i.tint)
                    .size(px(37.))
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.focus.focus(w, cx);
                        s.skip(false, false, cx);
                    })),
            )
            .child(
                icon_button(
                    "repeat",
                    if single { "repeat-1" } else { "repeat" },
                    17.,
                    if single {
                        tr("切换到列表循环")
                    } else {
                        tr("切换到单曲循环")
                    },
                    if single { i.accent } else { i.sub },
                    i.tint,
                )
                .on_click(cx.listener(|s, _, _, cx| s.toggle_repeat(cx))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Ink, LINE_HEIGHT, lyrics, plain_list};
    use gpui_kit::{
        AppContext, Context, IntoElement, ListAlignment, ListOffset, ListState, Render,
        SharedString, TestAppContext, Window, point, px, size,
    };

    #[gpui_kit::test]
    fn long_lyrics_scroll_to_last_block_after_resize(cx: &mut TestAppContext) {
        struct View {
            lines: lyrics::Lyrics,
            scroll: ListState,
        }
        impl Render for View {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                plain_list(
                    &self.lines,
                    &self.scroll,
                    px(190.),
                    Ink::new(0x5264dc, true),
                )
            }
        }

        cx.update(gpui_kit::init);
        let cx = cx.add_empty_window();
        let block = SharedString::from(["Song"; lyrics::BLOCK_LINES].join("\n"));
        let lines = lyrics::Lyrics {
            plain: vec![block; 64].into(),
            ..Default::default()
        };
        let last = lines.plain.len() - 1;
        let scroll = ListState::new(lines.plain.len(), ListAlignment::Top, px(LINE_HEIGHT));
        let view = cx.update(|_, cx| {
            cx.new(|_| View {
                lines,
                scroll: scroll.clone(),
            })
        });
        for width in [520., 370.] {
            scroll.scroll_to(ListOffset::default());
            let bounds = size(px(width), px(190.));
            cx.draw(point(px(0.), px(0.)), bounds, |_, _| {
                view.clone().into_any_element()
            });
            assert!(scroll.bounds_for_item(last).is_none());
            scroll.set_offset_from_scrollbar(point(px(0.), -scroll.max_offset_for_scrollbar().y));
            cx.draw(point(px(0.), px(0.)), bounds, |_, _| {
                view.clone().into_any_element()
            });
            assert!(scroll.bounds_for_item(last).is_some());
        }
    }
}
