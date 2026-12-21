use super::*;
use crate::domain::lyrics::{Align, PlayerStyle};
use gpui_kit::base::ElementExt;
use motion::Motion;
use std::time::Duration;
use std::{cell::Cell, rc::Rc};
mod equalizer;
type HitArea = Rc<Cell<Bounds<Pixels>>>;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Tool {
    #[default]
    Volume,
    Output,
    Queue,
    Style,
    Tone,
}
#[derive(Default)]
pub(in crate::ui) struct Bar {
    current: Tool,
    eq: equalizer::Panel,
    open: Motion,
    hidden: Motion,
    leave: Option<Task<()>>,
    edge: Option<Task<()>>,
    queue: UniformListScrollHandle,
    volume: HitArea,
    flyout: HitArea,
}
impl Bar {
    #[cfg(all(debug_assertions, feature = "qa"))]
    pub(in crate::ui) fn is_open(&self) -> bool {
        self.open.target()
    }
    pub(super) fn queue_open(&self) -> bool {
        self.current == Tool::Queue && self.open.target()
    }
    pub(in crate::ui) fn dismiss(&mut self) -> bool {
        self.leave = None;
        self.eq.cancel();
        let was = self.open.target();
        self.open.set(false);
        was
    }
    pub(super) fn lift(&mut self, w: &mut Window, cx: &App, pinned: bool) -> f32 {
        if pinned || self.open.target() {
            self.hidden.set(false);
        }
        self.hidden.frame(w, cx)
    }
}

impl Center {
    fn open_tool(&mut self, tool: Tool, cx: &mut Cx) {
        self.bar.leave = None;
        self.bar.edge = None;
        self.bar.hidden.set(false);
        if self.bar.open.target() && self.bar.current == tool {
            return;
        }
        self.bar.eq.cancel();
        self.bar.current = tool;
        self.bar.open.set(true);
        match tool {
            Tool::Tone | Tool::Output => self.transport.refresh_devices(),
            Tool::Queue => self
                .bar
                .queue
                .scroll_to_item(self.transport.queue.cursor(), ScrollStrategy::Center),
            _ => {}
        }
        cx.notify();
    }
    fn toggle_tool(&mut self, tool: Tool, cx: &mut Cx) {
        if self.bar.open.target() && self.bar.current == tool {
            self.bar.dismiss();
            cx.notify();
        } else {
            self.open_tool(tool, cx);
        }
    }
    pub(in crate::ui) fn eq_input(&self, w: &Window, cx: &App) -> bool {
        self.bar.open.target()
            && self.bar.current == Tool::Tone
            && self.bar.eq.search_focused(w, cx)
    }
    pub(in crate::ui) fn toggle_output(&mut self, cx: &mut Cx) {
        if self.page == Page::Library && self.transport.current.is_some() {
            self.toggle_tool(Tool::Output, cx)
        }
    }
    pub(in crate::ui) fn toggle_eq(&mut self, cx: &mut Cx) {
        if self.page == Page::Library && self.transport.current.is_some() {
            self.toggle_tool(Tool::Tone, cx)
        }
    }
    pub(in crate::ui) fn toggle_queue(&mut self, cx: &mut Cx) {
        if self.transport.current.is_some() && self.page == Page::Library {
            self.toggle_tool(Tool::Queue, cx);
        }
    }
    // A hover flyout spans two distant siblings. Leaving the icon and entering
    // a child of the flyout can arrive in either order during one mouse move.
    // Decide once from the latest window coordinates, including while dragging.
    fn hover_tools(&mut self, at: Point<Pixels>, cx: &mut Cx) {
        if self.transport.drag.is_some() {
            self.bar.leave = None;
            return;
        }
        let opened = self.bar.open.target();
        if opened && self.bar.current != Tool::Volume {
            return;
        }
        if self.bar.volume.get().contains(&at) {
            self.open_tool(Tool::Volume, cx);
        } else if opened {
            let panel = self.bar.flyout.get();
            let trigger = self.bar.volume.get();
            // The short bridge covers the travel from button to panel. Leaving
            // either area schedules just one close, never a repeating timer.
            let crossing = at.y >= panel.bottom()
                && at.y <= trigger.top()
                && at.x >= trigger.left() - px(14.)
                && at.x <= trigger.right() + px(14.);
            if panel.contains(&at) || crossing {
                self.bar.leave = None;
            } else if self.bar.leave.is_none() {
                let tool = self.bar.current;
                self.bar.leave = Some(cx.spawn(async move |weak, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(260))
                        .await;
                    let _ = weak.update(cx, |s, cx| {
                        s.bar.leave = None;
                        if s.transport.drag.is_none() && s.bar.current == tool {
                            s.bar.open.set(false);
                            cx.notify();
                        }
                    });
                }));
            }
        }
    }
    pub(in crate::ui) fn bar_pointer(&mut self, at: Point<Pixels>, w: &mut Window, cx: &mut Cx) {
        if self.page != Page::Library
            || self.transport.current.is_none()
            || w.has_active_dialog(cx)
            || popup::active(w, cx)
        {
            return;
        }
        self.hover_tools(at, cx);
        if self.c.pinned {
            return;
        }
        let distance = w.viewport_size().height - at.y;
        if self.bar.open.target()
            || self.transport.drag.is_some()
            || distance
                <= px(if self.bar.hidden.target() {
                    24.
                } else {
                    BAR + 9.
                })
        {
            self.bar.edge = None;
            if self.bar.hidden.target() {
                self.bar.hidden.set(false);
                cx.notify();
            }
        } else if self.bar.edge.is_none() && !self.bar.hidden.target() {
            self.bar.edge = Some(cx.spawn(async move |weak, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(560))
                    .await;
                let _ = weak.update(cx, |s, cx| {
                    s.bar.edge = None;
                    if !s.c.pinned && !s.bar.open.target() && s.transport.drag.is_none() {
                        s.bar.hidden.set(true);
                        cx.notify();
                    }
                });
            }));
        }
    }
    pub(in crate::ui) fn player_pointer(&self, cx: &Cx) -> impl IntoElement + use<> {
        let view = cx.weak_entity();
        canvas(
            |_, _, _| {},
            move |_, _, w, _| {
                let moved = view.clone();
                w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                    if !phase.capture() {
                        return;
                    }
                    let _ = moved.update(cx, |s, cx| {
                        if s.bar.current == Tool::Tone && s.bar.open.target() {
                            s.eq_pointer(
                                e.position,
                                e.pressed_button == Some(MouseButton::Left),
                                cx,
                            )
                        }
                        if let Some(kind) = s.transport.drag {
                            if e.pressed_button == Some(MouseButton::Left) {
                                s.update_slider(kind, e.position, cx);
                            } else {
                                s.finish_slider(cx);
                            }
                        }
                        s.bar_pointer(e.position, w, cx);
                    });
                });
                w.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
                    if !phase.capture() || e.button != MouseButton::Left {
                        return;
                    }
                    let _ = view.update(cx, |s, cx| {
                        if s.bar.current == Tool::Tone && s.bar.open.target() {
                            s.eq_release(cx)
                        }
                        if let Some(kind) = s.transport.drag {
                            s.update_slider(kind, e.position, cx);
                            s.finish_slider(cx);
                            s.bar_pointer(e.position, w, cx);
                        }
                    });
                });
            },
        )
        .absolute()
        .inset_0()
    }
    pub(super) fn player_tools(&self, panel_width: Pixels, i: Ink, cx: &Cx) -> Div {
        let t = &self.transport;
        let volume = self.volume();
        let active = |tool| {
            if self.bar.current == tool && self.bar.open.target() {
                i.accent
            } else {
                i.sub
            }
        };
        let output = if t.system_muted {
            "circle-alert"
        } else {
            "headphones"
        };
        let level = if volume == 0 {
            "volume-x"
        } else if volume < 40 {
            "volume-1"
        } else {
            "volume-2"
        };
        let spacing = if panel_width < px(270.) { 2. } else { 5. };
        let mut controls = row()
            .w(panel_width)
            .min_w_0()
            .justify_end()
            .gap(px(spacing));
        for (id, icon, label, tool) in [
            ("equalizer", "audio-waveform", tr("均衡器"), Tool::Tone),
            ("devices", output, tr("播放设备"), Tool::Output),
            ("volume-button", level, tr("音量调节"), Tool::Volume),
        ] {
            let mut b = icon_button(
                id,
                icon,
                17.,
                label,
                if t.system_muted && tool == Tool::Output {
                    i.orange
                } else {
                    active(tool)
                },
                i.accent,
            )
            .size(px(31.));
            if tool == Tool::Volume {
                let area = self.bar.volume.clone();
                b = b
                    .relative()
                    .on_prepaint(move |bounds, _, _| area.set(bounds))
                    .on_click(cx.listener(move |s, _, _, cx| s.open_tool(tool, cx)));
            } else {
                b = b.on_click(cx.listener(move |s, _, _, cx| s.toggle_tool(tool, cx)));
            }
            controls = controls.child(b);
        }
        controls
            .child(
                icon_button(
                    "desktop-lyrics",
                    "captions",
                    18.,
                    if self.desk.enabled() {
                        tr("隐藏桌面歌词")
                    } else {
                        tr("显示桌面歌词")
                    },
                    if self.desk.enabled() { i.accent } else { i.sub },
                    i.accent,
                )
                .on_click(cx.listener(|s, _, w, cx| s.toggle_desktop(w, cx))),
            )
            .when(self.detail.open, |c| {
                c.child(
                    icon_button(
                        "lyric-style",
                        "sliders-horizontal",
                        16.,
                        tr("歌词样式"),
                        active(Tool::Style),
                        i.accent,
                    )
                    .on_click(cx.listener(|s, _, _, cx| s.toggle_tool(Tool::Style, cx))),
                )
            })
            .child(
                icon_button(
                    "pin-player",
                    if self.c.pinned { "pin" } else { "pin-off" },
                    16.,
                    if self.c.pinned {
                        tr("取消固定播放器")
                    } else {
                        tr("固定播放器")
                    },
                    i.sub,
                    i.accent,
                )
                .on_click(cx.listener(|s, _, w, cx| {
                    let mut next = s.c.clone();
                    next.pinned = !next.pinned;
                    if s.commit(next) {
                        s.bar_pointer(w.mouse_position(), w, cx);
                    }
                    cx.notify();
                })),
            )
    }

    pub(super) fn flyout(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let alpha = self.bar.open.frame(w, cx);
        if alpha == 0. {
            return div().absolute();
        }
        let tool = self.bar.current;
        let i = if self.regions.expansion > 0.5 {
            Ink::new(self.player_ink().accent, true)
        } else {
            self.i
        };
        let (label, width) = match tool {
            Tool::Volume => ("", 52.),
            Tool::Tone => (tr("均衡器"), 514.),
            Tool::Output => (tr("播放设备"), 345.),
            Tool::Queue => (tr("播放队列"), 388.),
            Tool::Style => (tr("歌词样式"), 350.),
        };
        let mut head = row()
            .gap(px(9.))
            .w_full()
            .mb(px(9.))
            .child(title(label, 15., i.ink))
            .child(grow());
        let max = (w.viewport_size().height - px(BAR + 150.)).clamp(px(160.), px(422.));
        let mut body = col().w_full().gap(px(5.));
        match tool {
            Tool::Volume => {
                let v = self.volume();
                body = body
                    .items_center()
                    .child(title(format!("{v}%"), 12., i.accent))
                    .child(self.slider(Drag::Volume, v as f32 / 100., i, cx))
                    .child(
                        icon_button(
                            "mute",
                            if v == 0 { "volume-x" } else { "volume-2" },
                            17.,
                            if v == 0 {
                                tr("取消静音")
                            } else {
                                tr("静音")
                            },
                            i.sub,
                            i.accent,
                        )
                        .on_click(cx.listener(|s, _, _, cx| s.mute(cx))),
                    );
            }
            Tool::Tone => {
                head = head.child(self.eq_header(i, cx));
                body = body.child(self.eq_body(i, w, cx));
            }
            Tool::Output => {
                head = head.child(
                    icon_button(
                        "bar-refresh",
                        "refresh-cw",
                        15.,
                        tr("刷新设备"),
                        i.sub,
                        i.accent,
                    )
                    .on_click(cx.listener(|s, _, _, _| s.transport.refresh_devices())),
                );
                if self.transport.system_muted {
                    body = body.child(text(
                        tr("系统混音器已静音，请检查设备和应用音量"),
                        13.,
                        i.orange,
                    ));
                }
                body = body.child(
                    col()
                        .id("bar-devices")
                        .overflow_y_scroll()
                        .max_h(max)
                        .gap(px(3.))
                        .child(self.device_options(i, cx)),
                );
            }
            Tool::Queue => {
                let count = self.transport.queue.len();
                head = head.child(text(tf("{0} 首", &[&count]), 13., i.sub));
                let view = cx.entity();
                if count == 0 {
                    body = body.child(text(tr("队列为空"), 13., i.sub).py(px(18.)));
                } else {
                    let list = uniform_list("player-queue", count, move |range, _, cx| {
                        view.update(cx, |s, cx| {
                            range.map(|n| s.queue_entry(n, i, cx)).collect::<Vec<_>>()
                        })
                    })
                    .w_full()
                    .h(px(51. * count as f32).min(max))
                    .track_scroll(&self.bar.queue);
                    body = body.child(with_bar(
                        div().relative().w_full().pr(px(8.)).child(list),
                        "queue-scroll",
                        &self.bar.queue,
                        i,
                    ));
                }
            }
            Tool::Style => {
                head =
                    head.child(self.transfer_actions(crate::domain::transfer::Part::Player, i, cx));
                body = body.child(
                    col()
                        .id("player-appearance")
                        .overflow_y_scroll()
                        .max_h(max)
                        .child(self.lyric_controls(i, cx)),
                );
            }
        }
        head = head.child(
            icon_button(
                "close-player-panel",
                "x",
                15.,
                tr("关闭窗口"),
                i.sub,
                i.accent,
            )
            .on_click(cx.listener(|s, _, _, cx| {
                s.bar.dismiss();
                cx.notify();
            })),
        );
        let area = self.bar.flyout.clone();
        let panel = surface(i)
            .relative()
            .control("player-panel")
            .p(px(if tool == Tool::Volume { 8. } else { 15. }))
            .w(px(width))
            .shadow_lg()
            .occlude()
            .on_prepaint(move |bounds, _, _| area.set(bounds))
            .on_mouse_down_out(cx.listener(|s, e: &MouseDownEvent, w, cx| {
                if !w.has_active_dialog(cx)
                    && e.position.y < w.viewport_size().height - px(BAR)
                    && s.bar.dismiss()
                {
                    cx.notify();
                }
            }))
            .when(tool != Tool::Volume, |d| d.child(head))
            .child(body);
        div()
            .absolute()
            .right(if tool == Tool::Volume {
                (w.viewport_size().width - self.bar.volume.get().center().x - px(width / 2.))
                    .max(px(8.))
            } else {
                px(17.)
            })
            .bottom(px(BAR + 5. - (1. - alpha) * 13.))
            .opacity(alpha)
            .child(panel)
    }
    fn queue_entry(&self, n: usize, i: Ink, cx: &Cx) -> Div {
        let q = &self.transport.queue;
        let current = n == q.cursor();
        let Some(path) = q.at(n) else {
            return div();
        };
        let Some(&idx) = self.library.positions.get(path) else {
            return div();
        };
        let tags = &self.library.tracks[idx].tags;
        let color = if current { i.accent } else { i.ink };
        div().h(px(51.)).w_full().child(
            clickable(
                format!("queued-{n}"),
                if current { i.tint } else { i.card },
                i.bg,
            )
            .w_full()
            .px(px(9.))
            .gap(px(10.))
            .h(px(48.))
            .child(text((n + 1).to_string(), 12., i.sub).w(px(33.)).truncate())
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .child(title(tags.title.clone(), 14., color).truncate())
                    .child(text(tags.artist.clone(), 12., i.sub).truncate()),
            )
            .child(text(clock(tags.millis), 13., color))
            .on_click(cx.listener(move |s, _, _, cx| {
                if let Some(path) = s.transport.queue.select(n)
                    && let Some(&id) = s.library.positions.get(path)
                {
                    s.start_track(id, 0, false, true, cx);
                }
            })),
        )
    }
    fn lyric_controls(&self, i: Ink, cx: &Cx) -> Div {
        let cfg = self.c.player_style;
        let mut controls = col().gap(px(8.)).flex_shrink_0();
        for (k, label, value, min, max, step) in [
            (0, tr("字号"), cfg.size, 12, 46, 1),
            (1, tr("歌词间距"), cfg.gap, 0, 34, 1),
            (2, tr("水平偏移"), cfg.x, -180, 180, 5),
            (3, tr("垂直偏移"), cfg.y, -160, 160, 5),
        ] {
            controls = controls.child(self.numeric(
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
        let mut align = row()
            .w_full()
            .gap(px(4.))
            .child(text(tr("歌词位置"), 14., i.ink))
            .child(grow());
        for (k, key) in [Align::Left, Align::Center, Align::Right]
            .into_iter()
            .enumerate()
        {
            align =
                align.child(
                    action(
                        format!("align-{k}"),
                        [tr("靠左"), tr("居中"), tr("靠右")][k],
                        "",
                        if cfg.align == key { i.accent } else { i.sub },
                        i.accent,
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.preference(cx, |c| c.player_style.align = key)
                    })),
                );
        }
        controls = controls.child(align);
        for (k, label, on) in [
            (0, tr("显示翻译"), cfg.translation),
            (1, tr("显示罗马音"), cfg.roman),
        ] {
            controls = controls.child(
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
        controls.child(
            row().w_full().justify_end().child(
                action(
                    "reset-player-lyrics",
                    tr("恢复默认设置"),
                    "rotate-ccw",
                    i.sub,
                    i.accent,
                )
                .on_click(cx.listener(|s, _, _, cx| {
                    s.preference(cx, |c| c.player_style = PlayerStyle::default())
                })),
            ),
        )
    }
    pub(in crate::ui) fn preference(&mut self, cx: &mut Cx, apply: impl FnOnce(&mut Config)) {
        let mut next = self.c.clone();
        apply(&mut next);
        self.commit(next);
        cx.notify();
    }
    #[allow(clippy::too_many_arguments)]
    pub(in crate::ui) fn numeric(
        &self,
        id: &str,
        k: usize,
        label: &'static str,
        (v, min, max, step): (i32, i32, i32, i32),
        i: Ink,
        cx: &Cx,
        apply: impl Fn(&mut Config, i32) + Copy + 'static,
    ) -> Div {
        let key = |name| format!("{id}-{name}-{k}");
        let change = |diff: i32| {
            cx.listener(move |s, _, _, cx| {
                s.preference(cx, |c| apply(c, (v + diff).clamp(min, max)))
            })
        };
        row()
            .w_full()
            .gap(px(8.))
            .flex_shrink_0()
            .child(text(label, 14., i.ink).min_w_0().truncate())
            .child(grow())
            .child(
                row()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgb(i.border))
                    .child(
                        icon_button(key("minus"), "minus", 14., tr("减少"), i.sub, i.accent)
                            .on_click(change(-step)),
                    )
                    .child(text(v.to_string(), 14., i.ink).w(px(54.)).text_center())
                    .child(
                        icon_button(key("plus"), "plus", 14., tr("增加"), i.sub, i.accent)
                            .on_click(change(step)),
                    ),
            )
    }
}
