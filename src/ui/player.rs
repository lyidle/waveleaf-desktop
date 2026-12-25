use super::*;
use crate::domain::lyrics::{Align, PlayerStyle};
use crate::ui::popup::MenuHint as _;
use gpui_kit::component::tooltip::Tooltip;
use std::{path::PathBuf, time::Instant};
mod bar;
pub(super) mod desktop;
mod lyric_style;
mod lyrics;
pub(super) use lyric_style::sample_lines;
mod time;
mod verse;
pub(super) use {bar::Bar, desktop::Desk};

#[derive(Default)]
pub(super) struct Detail {
    pub open: bool,
    start: Option<Instant>,
    from: f32,
    track: Option<(PathBuf, u64)>,
    lines: lyrics::Lyrics,
    plain_scroll: Option<ListState>,
    scroll: verse::TrackScroll,
    time: Option<time::Entry>,
    task: Option<Task<()>>,
}
impl Detail {
    pub(super) fn collapse(&mut self) {
        self.open = false;
        self.time = None;
        self.scroll.follow();
        self.from = 0.;
        self.start = None;
    }
    pub(super) fn reset_lyrics(&mut self) {
        // Dropping the foreground task cancels delivery even for the same audio key.
        self.task = None;
        self.track = None;
        self.scroll = Default::default();
        self.time = None;
        self.lines = Default::default();
        self.plain_scroll = None;
    }

    #[cfg(test)]
    pub(super) fn line_at(&self, ms: u64) -> usize {
        self.lines.at(ms)
    }

    pub(super) fn fraction(&self) -> f32 {
        let target = if self.open { 1. } else { 0. };
        let Some(start) = self.start else {
            return target;
        };
        let t = (start.elapsed().as_secs_f32() / 0.31).min(1.);
        self.from + (target - self.from) * (t * t * (3. - 2. * t))
    }
    pub fn progress(&mut self, w: &mut Window, cx: &App) -> f32 {
        if cx.reduce_motion() {
            self.start = None;
        }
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

struct AlbumLayout {
    left: f32,
    side: f32,
    top: f32,
    caption: f32,
}

impl Detail {
    fn album_layout(&self, width: f32, available: f32) -> AlbumLayout {
        let lyrics = !self.lines.timed.is_empty() || !self.lines.plain.is_empty();
        let caption = if lyrics { 106. } else { 0. };
        let side = (width * 0.332)
            .min(available * 0.69)
            .min(available - caption - 54.)
            .clamp(180., 490.);
        AlbumLayout {
            left: (width * 0.275 - side * 0.5).max(40.),
            side,
            top: (available - side - caption) * 0.5,
            caption,
        }
    }
}

fn aligned(view: Div, align: Align) -> Div {
    match align {
        Align::Left | Align::Stagger => view,
        Align::Center => view.text_center(),
        Align::Right => view.text_right(),
    }
}
fn plain_block(block: SharedString, cfg: PlayerStyle) -> Div {
    aligned(
        text(block, cfg.size as f32, 0xffffff)
            .w_full()
            .line_height(px((cfg.size + cfg.gap + 2) as f32))
            .pr(px(12.)),
        cfg.align,
    )
}

fn plain_list(
    lines: &lyrics::Lyrics,
    scroll: &ListState,
    viewport: Pixels,
    i: Ink,
    cfg: PlayerStyle,
) -> Div {
    let blocks = lines.plain.clone();
    let contents = list(scroll.clone(), move |index, _, _| {
        plain_block(blocks[index].clone(), cfg).into_any_element()
    })
    .size_full();
    // GPUI clears height hints on first layout and width changes. Restore them
    // after wrapping so the scrollbar can reach blocks not yet on screen.
    let state = scroll.clone();
    let width = state.viewport_bounds().size.width;
    let hints = canvas(
        move |_, _, _| {
            if state.viewport_bounds().size.width != width {
                state.with_uniform_item_height(px(
                    (cfg.size + cfg.gap + 2) as f32 * lyrics::BLOCK_LINES as f32
                ));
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
        self.detail.start = (!cx.reduce_motion()).then(Instant::now);
        if !self.detail.open {
            self.bar.dismiss();
            self.detail.time = None;
            self.detail.scroll.follow();
        }
        cx.notify();
    }

    pub(super) fn load_lyrics(&mut self, index: usize, cx: &mut Cx) {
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
        self.detail.scroll = Default::default();
        self.detail.time = None;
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

    fn lyrics_view(&mut self, position: u64, height: f32, i: Ink, w: &mut Window, cx: &Cx) -> Div {
        let lines = &self.detail.lines;
        let cfg = self.c.player_style;
        let mut layout = col()
            .font_family(cfg.typeface.family())
            .relative()
            .left(px(cfg.x as f32))
            .top(px(cfg.y as f32))
            .w_full()
            .min_w_0()
            .gap(px(cfg.gap as f32));
        let viewport = px((height - 58.).clamp(124., 820.));
        if !lines.timed.is_empty() {
            layout = layout.child(self.timed_lyrics(position, viewport, w, cx));
        } else if let Some(scroll) = &self.detail.plain_scroll {
            layout = layout.child(plain_list(lines, scroll, viewport, i, cfg));
        } else if let Some(block) = lines.plain.first() {
            layout = layout.child(
                scroll_pane(
                    "plain-lyrics-bar",
                    i,
                    col()
                        .id("plain-lyrics")
                        .px(px(RAIL))
                        .child(plain_block(block.clone(), cfg)),
                )
                .max_h(viewport),
            );
        }
        layout
    }

    pub(super) fn player_ink(&self) -> Ink {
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
                red: blend(self.i.red, dark.red, part),
                orange: blend(self.i.orange, dark.orange, part),
                green: blend(self.i.green, dark.green, part),
                dark: self.i.dark || progress > 0.5,
                bg: blend(self.i.bg, dark.bg, part),
            }
        } else {
            self.i
        }
    }

    pub(super) fn player(&mut self, body: Div, w: &mut Window, cx: &mut Cx) -> Div {
        let i = self.player_ink();
        let lift = self.bar.lift(w, cx, self.c.pinned);
        let flyout = self.flyout(w, cx);
        let views = &self.regions;
        let p = views.expansion;
        let hide = px(BAR * lift);
        // The album art animates out of the footer. Keep the footer paint
        // underneath it, and the seek/playback controls on top of both.
        let backdrop = div()
            .absolute()
            .bottom(-hide)
            .h(px(BAR))
            .w_full()
            .bg(rgb(i.card).opacity(1. - p))
            .border_t_1()
            .border_color(rgb(i.border).opacity(1. - p));
        let bar = col()
            .absolute()
            .bottom(-hide)
            .h(px(BAR))
            .w_full()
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
            .when(self.c.pinned, |d| d.child(div().flex_shrink_0().h(px(BAR))))
            .child(backdrop)
            .child(
                views
                    .cover
                    .clone()
                    .cached(overlay().bottom(-hide * (1. - p))),
            )
            .when(p > 0., |d| {
                d.child(views.position_view(&views.details, overlay().bottom(px(BAR)).top(px(34.))))
            })
            .child(bar)
            .when(lift > 0., |d| {
                d.child(
                    div()
                        .absolute()
                        .bottom(px(3.))
                        .left(relative(0.46))
                        .w(relative(0.08))
                        .h(px(4.))
                        .rounded_full()
                        .bg(rgb(i.sub).opacity(0.42 * lift)),
                )
            })
            .child(flyout)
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
            .when(!self.detail.open, |d| {
                d.child(text(clock(position), 12., i.sub))
            })
            .child(grow().child(self.slider(Drag::Seek, fraction, i, cx)))
            .when(!self.detail.open, |d| {
                d.child(text(
                    if duration == 0 {
                        "–:––".into()
                    } else {
                        clock(duration)
                    },
                    12.,
                    i.sub,
                ))
            })
    }

    pub(super) fn controls(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let Some(index) = self.transport.current else {
            return div();
        };
        let width = f32::from(w.viewport_size().width);
        let progress = self.regions.expansion;
        let i = self.player_ink();
        let track = &self.library.tracks[index];
        let meta = &track.tags;
        let artist = if meta.artist.is_empty() {
            tr("未知艺术家")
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
            .when(self.detail.open, |d| d.child(self.time_view(i, cx)))
            .when(!self.detail.open, |d| {
                d.child(
                    col()
                        .max_w(px((width * 0.195).clamp(150., 330.)))
                        .min_w_0()
                        .gap(px(4.))
                        .child(title(meta.title.clone(), 16., i.ink).truncate())
                        .child(text(artist.to_owned(), 13., i.sub).truncate()),
                )
            })
            .child(self.heart(index, true, cx));
        let volume_area = self.player_tools(panel_width, i, cx);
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
        let available = height - BAR - 33.;
        let compact = width < 1040.;
        let i = self.player_ink();
        let position = self.displayed_position();
        let track = &self.library.tracks[index];
        let meta = &track.tags;
        let artist = if meta.artist.is_empty() {
            tr("未知艺术家")
        } else {
            &meta.artist
        };
        let mut quality = vec![track.format()];
        if meta.partial {
            quality.push(tr("已读取部分时长").to_owned());
        }
        if meta.rate > 0 {
            quality.push(format!("{} kHz", meta.rate as f64 / 1000.));
        }
        if meta.bits > 0 {
            quality.push(format!("{} bit", meta.bits));
        } else if meta.kbps > 0 {
            quality.push(format!("{} kbps", meta.kbps));
        }
        let art = self.detail.album_layout(width, available);
        let beside = art.caption == 0.;
        let primary = if beside {
            if compact { 28. } else { 34. }
        } else if compact {
            20.
        } else {
            23.
        };
        let text_width = if beside { width * 0.43 } else { art.side };
        let info = col()
            .w(px(text_width))
            .gap(px(if beside { 11. } else { 4. }))
            .child(
                title(meta.title.clone(), primary, 0xffffff)
                    .w_full()
                    .line_height(px(primary * 1.36))
                    .truncate(),
            )
            .child(
                text(
                    if meta.album.is_empty() || meta.album == meta.title {
                        artist.to_owned()
                    } else {
                        format!("{artist}   /   {}", meta.album)
                    },
                    if beside { 17. } else { 15. },
                    0xffffff,
                )
                .opacity(0.83)
                .w_full()
                .truncate(),
            )
            .child(
                text(
                    quality.join("   ·   "),
                    if beside { 13. } else { 12. },
                    0xffffff,
                )
                .opacity(0.66)
                .mt(px(if beside { 10. } else { 2. }))
                .w_full()
                .truncate(),
            );
        let right = col()
            .size_full()
            .pl(px(width * 0.515))
            .pr(px(width * 0.055))
            .justify_center()
            .opacity(self.regions.expansion);
        if beside {
            return right.child(info);
        }
        right
            .relative()
            .child(
                info.absolute()
                    .left(px(art.left))
                    .top(px(art.top + art.side + 16.)),
            )
            .child(self.lyrics_view(position, available, i, w, cx))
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
        let available = height - BAR - 33.;
        let layout_art = self.detail.album_layout(width, available);
        let size = layout_art.side;
        let left = layout_art.left;
        if expanded {
            let backdrop = self.art.backdrop(&art);
            layout = layout.child(
                div()
                    .id("expanded-track")
                    .absolute()
                    .inset_0()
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
                    ))),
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
                BAR + layout_art.top + layout_art.caption,
            ))
            .when(expanded, |d| d.shadow_lg())
            .child(
                img(art)
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .rounded(radius),
            )
            .menu_hint(move |w, cx| Tooltip::new(hint).build(w, cx))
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
            .justify_center()
            .when(volume, |d| d.w(px(30.)).h(px(130.)))
            .when(!volume, |d| d.w_full().h(px(23.)))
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
                    .flex()
                    .when(volume, |d| d.w(px(size)).h_full().flex_col().justify_end())
                    .when(!volume, |d| d.w_full().h(px(size)))
                    .bg(rgb(blend(i.card, i.sub, 23)))
                    .child(
                        div()
                            .rounded_full()
                            .when(volume, |d| d.w_full().h(relative(pos)))
                            .when(!volume, |d| d.h_full().w(relative(pos)))
                            .bg(rgb(i.accent)),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .when(volume, |d| {
                        d.left(px(9.5)).bottom(relative(pos)).mb(px(-5.5))
                    })
                    .when(!volume, |d| d.left(relative(pos)).top(px(6.)).ml(px(-5.5)))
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
                    s.update_slider(kind, e.position, cx);
                }),
            )
    }
    fn transport_buttons(&self, width: f32, i: Ink, cx: &Cx) -> Div {
        let playing = self.transport.playing();
        use crate::domain::queue::PlayMode::*;
        let modes = [
            (Sequential, "list-checks", tr("顺序播放"), "mode-order"),
            (RepeatAll, "repeat", tr("列表循环"), "mode-repeat-all"),
            (RepeatOne, "repeat-1", tr("单曲循环"), "mode-repeat-one"),
            (Shuffle, "shuffle", tr("随机播放"), "mode-shuffle"),
        ];
        let current = self.c.play_mode;
        let (_, icon, label, _) = modes.iter().find(|m| m.0 == current).unwrap();
        let mode = popup::trigger(false, |anchor| {
            icon_button(
                "play-mode",
                icon,
                17.,
                format!("{} · {}", tr("播放模式"), label),
                i.sub,
                i.accent,
            )
            .on_click(cx.listener(move |s, _, w, cx| {
                s.bar.dismiss();
                let rows = modes
                    .into_iter()
                    .map(|(mode, icon, label, id)| {
                        let weak = cx.weak_entity();
                        popup::Item::new(id, icon, label, move |_, cx| {
                            let _ = weak.update(cx, |s, cx| s.set_play_mode(mode, cx));
                        })
                        .checked(mode == current)
                    })
                    .collect();
                popup::open(anchor(), rows, i.menu(), w, cx);
                cx.notify();
            }))
        });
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
            .child(mode)
            .child(
                icon_button("previous", "back-solid", 23., tr("上一首"), i.ink, i.accent)
                    .size(px(37.))
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.focus.focus(w, cx);
                        s.skip(true, false, cx);
                    })),
            )
            .child(play)
            .child(
                icon_button("next", "next-solid", 23., tr("下一首"), i.ink, i.accent)
                    .size(px(37.))
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.focus.focus(w, cx);
                        s.skip(false, false, cx);
                    })),
            )
            .child(
                icon_button(
                    "queue",
                    "list-music",
                    17.,
                    tr("播放队列"),
                    if self.bar.queue_open() {
                        i.accent
                    } else {
                        i.sub
                    },
                    i.accent,
                )
                .on_click(cx.listener(|s, _, _, cx| s.toggle_queue(cx))),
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
                    Default::default(),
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
