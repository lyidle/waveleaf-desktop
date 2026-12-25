use super::*;
use crate::domain::lyrics::{Align, Colors};
use crate::ui::appearance::PaletteList;
use crate::ui::player::desktop::{Phrase, caption};
mod palette;
#[cfg(all(test, debug_assertions))]
mod tests;

#[derive(Default)]
pub(in crate::ui) struct CaptionSettings {
    pub(in crate::ui) tab: usize,
    pub(in crate::ui) group: Option<usize>,
    pub(in crate::ui) scroll: ScrollHandle,
    pub(in crate::ui) draft: Option<Box<palette::Draft>>,
}

impl Center {
    pub(in crate::ui) fn caption_appearance(&self) -> (u8, bool) {
        self.captions.draft.as_ref().map_or(
            (self.c.caption_mode(), self.c.desktop.mode.is_none()),
            |draft| (draft.mode, draft.linked),
        )
    }

    pub(in crate::ui) fn set_caption_appearance(
        &mut self,
        mode: u8,
        linked: bool,
        w: &mut Window,
        cx: &mut Cx,
    ) {
        self.close_color(cx);
        if let Some(draft) = &mut self.captions.draft {
            draft.mode = mode;
            draft.linked = linked;
        } else {
            let mut next = self.c.clone();
            next.set_caption_mode(mode, linked);
            let changed = next.mode != self.c.mode;
            if self.commit(next) && changed {
                self.load_look(w, cx);
            }
        }
        cx.notify();
    }

    pub(in crate::ui) fn desktop_settings(&self, w: &Window, cx: &mut Cx) -> Div {
        let i = self.i;
        let tab = self.captions.tab;
        if let Some(draft) = self.captions.draft.as_deref() {
            return self.edit_caption(draft, w, cx);
        }
        let mode = usize::from(dark(self.c.caption_mode(), w));
        let compact = w.viewport_size().width < px(1050.) || w.viewport_size().height < px(660.);
        let toggle = button(
            "show-caption",
            if self.desk.enabled() {
                tr("隐藏桌面歌词")
            } else {
                tr("显示桌面歌词")
            },
            "captions",
            i,
            true,
        )
        .on_click(cx.listener(|s, _, w, cx| s.toggle_desktop(w, cx)));
        let mut head = self
            .head(
                tr("桌面歌词"),
                if tab == 2 {
                    tr("点击配色即可应用，点击右侧铅笔编辑。")
                } else {
                    tr("拖动歌词可移动窗口。点击播放栏的锁图标可解锁，不影响窗口置顶。")
                },
            )
            .child(self.transfer_actions(
                if tab == 2 {
                    Part::Themes
                } else {
                    Part::Desktop
                },
                i,
                cx,
            ));
        if tab == 2 {
            head = head.child(
                button("new-caption-theme", tr("新增配色"), "plus", i, true)
                    .on_click(cx.listener(|s, _, w, cx| s.begin_caption(None, w, cx))),
            );
        }
        let mut page = col()
            .size_full()
            .gap(px(if compact { 9. } else { 12. }))
            .child(head.child(toggle))
            .child(tabs(
                "caption-tabs",
                [
                    ("caption-behavior".into(), tr("窗口与同步").into()),
                    ("caption-layout".into(), tr("歌词排版").into()),
                    ("caption-themes".into(), tr("歌词配色").into()),
                ],
                tab,
                cx,
                |s, k, _, cx| {
                    s.close_color(cx);
                    s.captions.tab = k;
                },
            ));
        if tab == 0 {
            return page.child(self.behavior_settings(cx));
        }
        page = page.child(self.appearance_card(cx));
        if tab == 1 {
            page.child(self.caption_preview(mode, self.c.desktop.layouts[mode].colors, w))
                .child(self.layout_settings(mode, cx))
        } else {
            page.child(PaletteList::Lyrics(mode).view(self, cx))
        }
    }

    fn caption_preview(&self, mode: usize, colors: Colors, w: &Window) -> impl IntoElement + use<> {
        let d = &self.c.desktop;
        let dark = mode == 1;
        let mut layout = d.layouts[mode];
        layout.colors = colors;
        let mut rows = vec![];
        for (n, (line, translation, reading)) in
            crate::ui::player::sample_lines().into_iter().enumerate()
        {
            if n > 0 && !layout.double {
                break;
            }
            let mut sub = vec![];
            if layout.translation {
                sub.push(translation.into());
            }
            if layout.roman {
                sub.push(reading.into());
            }
            let highlight = if n > 0 {
                0
            } else if d.progressive {
                line.char_indices().nth(4).map_or(line.len(), |(k, _)| k)
            } else {
                line.len()
            };
            rows.push(Phrase {
                main: line.into(),
                highlight,
                sub,
            });
        }
        scroll_pane(
            "lyrics-preview-bar",
            self.i,
            col()
                .id("lyrics-preview")
                .px(px(20.))
                .py(px(13.))
                .bg(linear_gradient(
                    115.,
                    linear_color_stop(rgb(if dark { 0x171c2b } else { 0xfbfaff }), 0.),
                    linear_color_stop(rgb(if dark { 0x2e3248 } else { 0xe3eafb }), 1.),
                ))
                .child(caption(layout, rows).font_family(d.typeface.family())),
        )
        .w_full()
        .flex_shrink_0()
        .max_h(w.viewport_size().height * 0.325)
        .rounded(px(12.))
    }

    fn behavior_settings(&self, cx: &Cx) -> FormScroll {
        let d = &self.c.desktop;
        let i = self.i;
        let mut flags = panel(i).gap(px(5.)).child(
            row()
                .child(title(tr("窗口行为"), 16., i.ink))
                .child(grow())
                .child(
                    tool("reset-caption", "rotate-ccw", tr("恢复默认设置"), i).on_click(
                        cx.listener(|s, _, _, cx| s.preference(cx, |c| c.desktop.reset_behavior())),
                    ),
                ),
        );
        for (n, (label, on)) in [
            (tr("窗口置顶"), d.topmost),
            (tr("全屏时自动隐藏"), d.hide_full),
            (tr("暂停时自动隐藏"), d.hide_paused),
            (tr("逐字效果"), d.progressive),
            (tr("锁定位置并启用鼠标穿透"), d.locked),
            (tr("记住锁定状态"), d.remember),
        ]
        .into_iter()
        .enumerate()
        {
            flags = flags.child(
                switch_hit(format!("caption-flag-{n}"))
                    .h(px(38.))
                    .w_full()
                    .justify_between()
                    .child(text(label, 15., i.ink))
                    .child(toggle(on, i))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.preference(cx, |c| {
                            let d = &mut c.desktop;
                            match n {
                                0 => d.topmost = !on,
                                1 => d.hide_full = !on,
                                2 => d.hide_paused = !on,
                                3 => d.progressive = !on,
                                4 => d.locked = !on,
                                _ => d.remember = !on,
                            }
                        })
                    })),
            );
        }
        let color = self.preview_background();
        let background = panel(i)
            .gap(px(8.))
            .child(
                row()
                    .w_full()
                    .gap(px(10.))
                    .child(title(tr("歌词背景"), 16., i.ink))
                    .child(grow())
                    .child(self.color_field(swatch::Slot::Background, tr("歌词背景"), color, cx))
                    .child(
                        tool(
                            "reset-caption-background",
                            "rotate-ccw",
                            tr("重置歌词背景"),
                            i,
                        )
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.close_color(cx);
                            s.preference(cx, |c| c.desktop.reset_background())
                        })),
                    ),
            )
            .child(self.numeric(
                "caption-alpha",
                0,
                tr("背景透明度（%）"),
                (i32::from(d.transparency), 0, 100, 1),
                i,
                cx,
                |c, v| c.desktop.transparency = v as u8,
            ))
            .child(text(
                tr("未锁定时，移入歌词区域显示背景和播放按钮。"),
                13.,
                i.sub,
            ));
        let offset = panel(i)
            .child(
                row()
                    .child(title(tr("歌词同步"), 16., i.ink))
                    .child(grow())
                    .child(tool("reset-sync", "rotate-ccw", tr("重置"), i).on_click(
                        cx.listener(|s, _, _, cx| s.preference(cx, |c| c.desktop.offset = 0)),
                    )),
            )
            .child(self.numeric(
                "sync",
                0,
                tr("时间偏移（毫秒）"),
                (d.offset, -10000, 10000, 100),
                i,
                cx,
                |c, v| c.desktop.offset = v,
            ))
            .child(text(
                tr("正值提前，负值延后。播放器和桌面歌词同时生效。"),
                13.,
                i.sub,
            ));
        form_scroll("caption-flags", i)
            .gap(px(13.))
            .child(flags)
            .child(background)
            .child(offset)
    }

    fn layout_settings(&self, mode: usize, cx: &Cx) -> FormScroll {
        let i = self.i;
        let d = &self.c.desktop;
        let layout = d.layouts[mode];
        let mut body = panel(i).gap(px(10.)).child(
            row()
                .child(title(tr("歌词排版"), 16., i.ink))
                .child(grow())
                .child(
                    tool("reset-type", "rotate-ccw", tr("恢复默认设置"), i).on_click(cx.listener(
                        move |s, _, _, cx| {
                            s.preference(cx, |c| {
                                c.desktop.reset_layout(mode);
                            })
                        },
                    )),
                ),
        );
        body = body.child(self.font_selector(super::FontTarget::Desktop, i, cx));
        for (n, label, v, min, max) in [
            (0, tr("字号"), layout.size, 16, 68),
            (1, tr("不透明度（%）"), layout.opacity, 10, 100),
            (2, tr("行距"), layout.gap, 0, 36),
            (3, tr("描边深度"), layout.depth, 0, 5),
        ] {
            body = body.child(self.numeric(
                "caption",
                n,
                label,
                (v, min, max, 1),
                i,
                cx,
                move |c, v| {
                    let l = &mut c.desktop.layouts[mode];
                    match n {
                        0 => l.size = v,
                        1 => l.opacity = v,
                        2 => l.gap = v,
                        _ => l.depth = v,
                    }
                },
            ));
        }
        let alignment = row()
            .gap(px(8.))
            .child(text(tr("对齐方式"), 14., i.ink))
            .child(grow());
        let mut options = segments("caption-alignment", i);
        for (n, key) in [Align::Left, Align::Center, Align::Right, Align::Stagger]
            .into_iter()
            .enumerate()
        {
            let label = [tr("靠左"), tr("居中"), tr("靠右"), tr("阶梯式")][n];
            options = options.item(
                layout.align == key,
                choice(
                    format!("caption-align-{n}"),
                    label,
                    "",
                    i,
                    layout.align == key,
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.preference(cx, |c| c.desktop.layouts[mode].align = key)
                })),
            );
        }
        body = body.child(alignment.child(options));
        for (n, (label, on)) in [
            (tr("描边阴影"), layout.shadow),
            (tr("显示翻译"), layout.translation),
            (tr("显示罗马音"), layout.roman),
            (tr("双行显示"), layout.double),
        ]
        .into_iter()
        .enumerate()
        {
            body = body.child(
                switch_hit(format!("type-flag-{n}"))
                    .w_full()
                    .h(px(33.))
                    .justify_between()
                    .child(text(label, 14., i.ink))
                    .child(toggle(on, i))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.preference(cx, |c| {
                            let l = &mut c.desktop.layouts[mode];
                            match n {
                                0 => l.shadow = !on,
                                1 => l.translation = !on,
                                2 => l.roman = !on,
                                _ => l.double = !on,
                            }
                        })
                    })),
            );
        }
        form_scroll("caption-type", i).child(body)
    }
}
