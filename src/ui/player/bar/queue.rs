//! A single right-side queue serves the library and the expanded player.
//! Leave the caption and the entire transport accessible while it is open.
use super::*;

impl Center {
    pub(super) fn queue_drawer(&self, progress: f32, i: Ink, w: &Window, cx: &Cx) -> Div {
        let viewport = w.viewport_size();
        let width = (viewport.width * 0.34)
            .clamp(px(336.), px(424.))
            .min(viewport.width);
        let count = self.transport.queue.len();
        let area = self.bar.flyout.clone();
        let heading = row()
            .w_full()
            .h(px(62.))
            .flex_shrink_0()
            .border_b_1()
            .border_color(rgb(i.border))
            .pl(px(20.))
            .pr(px(12.))
            .gap(px(8.))
            .child(title(tr("播放队列"), 18., i.ink))
            .child(text(tf("{0} 首", &[&count]), 13., i.sub))
            .child(grow())
            .when(count > 0, |d| {
                d.child(
                    icon_button(
                        "queue-locate",
                        "locate-fixed",
                        16.,
                        tr("定位当前歌曲"),
                        i.sub,
                        i.accent,
                    )
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.bar
                            .queue
                            .scroll_to_item(s.transport.queue.cursor(), ScrollStrategy::Center);
                        cx.notify();
                    })),
                )
            })
            .child(
                icon_button("close-player-panel", "x", 17., tr("收起"), i.sub, i.accent).on_click(
                    cx.listener(|s, _, _, cx| {
                        s.bar.dismiss();
                        cx.notify();
                    }),
                ),
            );
        let body = if count == 0 {
            col()
                .flex_1()
                .items_center()
                .justify_center()
                .child(text(tr("队列为空"), 14., i.sub))
        } else {
            let view = cx.entity();
            let list = uniform_list("player-queue", count, move |range, _, cx| {
                view.update(cx, |s, cx| {
                    range.map(|n| s.queue_entry(n, i, cx)).collect::<Vec<_>>()
                })
            })
            .size_full()
            .track_scroll(&self.bar.queue);
            with_bar(
                div().relative().flex_1().min_h_0().w_full().child(list),
                "queue-scroll",
                &self.bar.queue,
                i,
            )
        };
        let panel = col()
            .absolute()
            .right(-width * (1. - progress))
            .top_0()
            .bottom_0()
            .w(width)
            .bg(rgb(i.card))
            .border_l_1()
            .border_color(rgb(i.border))
            .shadow_lg()
            .control("player-panel")
            .occlude()
            .overflow_hidden()
            .on_prepaint(move |bounds, _, _| area.set(bounds))
            .child(heading)
            .child(body);
        div()
            .absolute()
            .inset_0()
            .top(component::TITLE_BAR_HEIGHT * self.regions.expansion)
            .bottom(px(BAR))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .bg(rgb(0x10172b).opacity(0.2 * progress))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.bar.dismiss();
                            cx.stop_propagation();
                            cx.notify();
                        }),
                    ),
            )
            .child(panel)
    }

    fn queue_entry(&mut self, n: usize, i: Ink, cx: &mut Cx) -> Div {
        let q = &self.transport.queue;
        let current = n == q.cursor();
        let Some(&idx) = q.at(n).and_then(|p| self.library.positions.get(p)) else {
            return div().h(px(60.));
        };
        let art = self.cover_tile(idx, 38., false, cx);
        let tags = &self.library.tracks[idx].tags;
        let item = BrowseItem::Queue(n, idx);
        let color = if current { i.accent } else { i.ink };
        let body = clickable(
            format!("queued-{n}"),
            if current || self.library.picked == Some(item) {
                i.tint
            } else {
                i.card
            },
            if current { i.tint } else { i.bg },
        )
        .flex_1()
        .min_w_0()
        .h(px(54.))
        .px(px(9.))
        .gap(px(10.))
        .child(art)
        .child(
            col()
                .flex_1()
                .min_w_0()
                .child(title(tags.title.clone(), 14., color).truncate())
                .child(text(tags.artist.clone(), 12., i.sub).truncate()),
        )
        .when(current, |d| d.child(glyph("audio-lines", 16., i.accent)))
        .when(!current, |d| d.child(text(clock(tags.millis), 12., i.sub)))
        .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| s.click_item(item, e, w, cx)));
        row()
            .h(px(60.))
            .w_full()
            .pl(px(10.))
            .pr(px(RAIL))
            .gap(px(3.))
            .child(body)
            .child(
                icon_button(
                    format!("queue-remove-{n}"),
                    "list-minus",
                    16.,
                    tr("从播放队列移除"),
                    i.sub,
                    i.accent,
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.remove_queued(n, idx, cx);
                })),
            )
    }

    fn remove_queued(&mut self, n: usize, index: usize, cx: &mut Cx) {
        // A skip, rescan or reorder may have occurred since prepaint.
        if !self.bar.queue_open()
            || self
                .transport
                .queue
                .at(n)
                .and_then(|p| self.library.positions.get(p))
                != Some(&index)
        {
            return;
        }
        let selected = n == self.transport.queue.cursor();
        self.transport.queue.remove_at(n);
        self.library.picked = None;
        if selected {
            let next = self
                .transport
                .queue
                .current()
                .and_then(|p| self.library.positions.get(p))
                .copied();
            if let Some(next) = next {
                self.start_track(next, 0, !self.transport.playing(), true, cx);
            } else {
                self.bar.dismiss();
                self.detail.collapse();
                self.detail.reset_lyrics();
                self.transport.reset();
            }
        }
        cx.notify();
    }
}
