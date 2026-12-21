use super::*;
use crate::domain::lyrics::{Align, Colors, Desktop, Layout, PRESETS};
use crate::ui::player::desktop::{Phrase, caption};

impl Center {
    pub(in crate::ui) fn desktop_settings(&self, w: &Window, cx: &mut Cx) -> Div {
        let i = self.i;
        let tab = self.desk.tab;
        let d = &self.c.desktop;
        let dark = dark(d.mode, w);
        let mode = usize::from(dark);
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
        let mut page = col()
            .size_full()
            .gap(px(12.))
            .child(
                self.head(tr("桌面歌词"), tr("将鼠标移至歌词顶部中央，即可解除锁定。"))
                    .child(self.transfer_actions(
                        if tab == 2 {
                            Part::Themes
                        } else {
                            Part::Desktop
                        },
                        i,
                        cx,
                    ))
                    .child(toggle),
            )
            .child(tabs(
                "caption-tabs",
                [
                    ("caption-behavior".into(), tr("窗口与同步").into()),
                    ("caption-layout".into(), tr("排版与字体").into()),
                    ("caption-themes".into(), tr("歌词配色").into()),
                ],
                tab,
                cx,
                |s, k, _, _| s.desk.tab = k,
            ));
        if tab == 0 {
            return page.child(self.behavior_settings(cx));
        }
        let mut appearance = row()
            .gap(px(6.))
            .w_full()
            .flex_shrink_0()
            .child(title(tr("实时预览"), 15., i.ink))
            .child(grow());
        for (k, (label, icon)) in MODES.into_iter().enumerate() {
            appearance = appearance.child(
                action(
                    format!("caption-mode-{k}"),
                    tr(label),
                    icon,
                    if usize::from(d.mode) == k {
                        i.accent
                    } else {
                        i.sub
                    },
                    i.accent,
                )
                .on_click(
                    cx.listener(move |s, _, _, cx| s.preference(cx, |c| c.desktop.mode = k as u8)),
                ),
            );
        }
        let layout = d.layouts[mode];
        let mut rows = vec![];
        for (n, (line, translation, reading)) in [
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
        .into_iter()
        .enumerate()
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
        let family = if d.fonts[mode].is_empty() {
            font::FAMILY.to_owned()
        } else {
            d.fonts[mode].clone()
        };
        let preview = col()
            .id("lyrics-preview")
            .w_full()
            .flex_shrink_0()
            .max_h(w.viewport_size().height * 0.325)
            .rounded(px(12.))
            .overflow_y_scroll()
            .px(px(20.))
            .py(px(13.))
            .font_family(family)
            .bg(linear_gradient(
                115.,
                linear_color_stop(rgb(if dark { 0x171c2b } else { 0xfbfaff }), 0.),
                linear_color_stop(rgb(if dark { 0x2e3248 } else { 0xe3eafb }), 1.),
            ))
            .child(caption(layout, rows));
        page = page.child(appearance).child(preview);
        if tab == 1 {
            page.child(self.layout_settings(mode, cx))
        } else {
            page.child(self.caption_themes(mode, cx))
        }
    }

    fn behavior_settings(&self, cx: &Cx) -> Stateful<Div> {
        let d = &self.c.desktop;
        let i = self.i;
        let mut flags = panel(i).gap(px(5.)).child(
            row()
                .child(title(tr("窗口行为"), 16., i.ink))
                .child(grow())
                .child(
                    action(
                        "reset-caption",
                        tr("恢复默认设置"),
                        "rotate-ccw",
                        i.sub,
                        i.accent,
                    )
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.preference(cx, |c| {
                            let current = std::mem::take(&mut c.desktop);
                            c.desktop = Desktop {
                                themes: current.themes,
                                selected: current.selected,
                                fonts: current.fonts,
                                mode: current.mode,
                                layouts: current.layouts,
                                ..Default::default()
                            };
                        })
                    })),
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
        let color = d.background;
        let background = panel(i)
            .gap(px(8.))
            .child(
                row()
                    .w_full()
                    .child(title(tr("歌词背景"), 16., i.ink))
                    .child(grow())
                    .child(
                        row()
                            .control("caption-background")
                            .cursor_pointer()
                            .gap(px(9.))
                            .h(px(32.))
                            .child(text(format!("#{color:06X}"), 13., i.sub))
                            .child(
                                div()
                                    .h(px(24.))
                                    .w(px(49.))
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(rgb(i.border))
                                    .bg(rgb(color)),
                            )
                            .on_click(cx.listener(move |_, _, w, cx| {
                                let owner = cx.weak_entity();
                                let default = Desktop::default().background;
                                swatch::open(
                                    tr("歌词背景"),
                                    color,
                                    default,
                                    w,
                                    cx,
                                    move |value, _, cx| {
                                        let _ = owner.update(cx, |s, cx| {
                                            s.preference(cx, |c| {
                                                c.desktop.background = value.unwrap_or(default)
                                            });
                                        });
                                    },
                                );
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
                    .child(
                        action("reset-sync", tr("重置"), "rotate-ccw", i.sub, i.accent).on_click(
                            cx.listener(|s, _, _, cx| s.preference(cx, |c| c.desktop.offset = 0)),
                        ),
                    ),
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
        form_scroll("caption-flags")
            .gap(px(13.))
            .child(flags)
            .child(background)
            .child(offset)
    }

    fn layout_settings(&self, mode: usize, cx: &Cx) -> Stateful<Div> {
        let i = self.i;
        let d = &self.c.desktop;
        let layout = d.layouts[mode];
        let family = if d.fonts[mode].is_empty() {
            tr("默认字体").to_owned()
        } else {
            d.fonts[mode].clone()
        };
        let mut body = panel(i)
            .gap(px(10.))
            .child(
                row()
                    .child(title(tr("排版与字体"), 16., i.ink))
                    .child(grow())
                    .child(
                        action(
                            "reset-type",
                            tr("恢复默认设置"),
                            "rotate-ccw",
                            i.sub,
                            i.accent,
                        )
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.preference(cx, |c| {
                                c.desktop.selected = None;
                                c.desktop.layouts[mode] = Layout::new(mode == 1);
                                c.desktop.fonts[mode].clear();
                            })
                        })),
                    ),
            )
            .child(
                row()
                    .child(text(tr("字体"), 14., i.ink))
                    .child(grow())
                    .child(popup::trigger(true, |anchor| {
                        action("font-select", family, "chevron-down", i.sub, i.accent)
                            .max_w(px(300.))
                            .on_click(cx.listener(move |s, _, w, cx| {
                                let mut fonts = cx.text_system().all_font_names();
                                fonts.retain(|f| {
                                    !f.starts_with(['.', '@']) && !f.is_empty() && f.len() <= 160
                                });
                                fonts.sort();
                                fonts.dedup();
                                fonts.insert(0, String::new());
                                let entries = fonts
                                    .into_iter()
                                    .enumerate()
                                    .map(|(k, font)| {
                                        let owner = cx.weak_entity();
                                        let selected = s.c.desktop.fonts[mode] == font;
                                        let label = if font.is_empty() {
                                            tr("默认字体").to_owned()
                                        } else {
                                            font.clone()
                                        };
                                        popup::Item::new(
                                            format!("caption-font-{k}"),
                                            "type",
                                            label,
                                            move |_, cx| {
                                                let _ = owner.update(cx, |s, cx| {
                                                    s.preference(cx, |c| {
                                                        c.desktop.fonts[mode] = font.clone()
                                                    })
                                                });
                                            },
                                        )
                                        .checked(selected)
                                    })
                                    .collect();
                                popup::open(anchor(), entries, s.i.menu(), w, cx);
                            }))
                    })),
            );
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
        body = body.child(self.palette_fields(mode, true, cx));
        let mut alignment = row()
            .gap(px(8.))
            .child(text(tr("对齐方式"), 14., i.ink))
            .child(grow());
        for (n, key) in [Align::Left, Align::Center, Align::Right, Align::Stagger]
            .into_iter()
            .enumerate()
        {
            let label = [tr("靠左"), tr("居中"), tr("靠右"), tr("阶梯式")][n];
            alignment = alignment.child(
                action(
                    format!("caption-align-{n}"),
                    label,
                    "",
                    if layout.align == key { i.accent } else { i.sub },
                    i.accent,
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.preference(cx, |c| c.desktop.layouts[mode].align = key)
                })),
            );
        }
        body = body.child(alignment);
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
        form_scroll("caption-type").child(body)
    }

    fn palette_fields(&self, mode: usize, only_outline: bool, cx: &Cx) -> Div {
        let i = self.i;
        let colors = self.c.desktop.layouts[mode].colors;
        let values = |c: Colors| [c.current, c.next, c.stroke, c.shadow];
        let mut form = col().gap(px(9.)).w_full();
        for (n, (label, color)) in [
            tr("已唱颜色"),
            tr("未唱颜色"),
            tr("描边颜色"),
            tr("阴影颜色"),
        ]
        .into_iter()
        .zip(values(colors))
        .enumerate()
        {
            if only_outline && n < 2 {
                continue;
            }
            form = form.child(
                row()
                    .w_full()
                    .child(text(label, 14., i.ink))
                    .child(grow())
                    .child(
                        row()
                            .control(format!("ink-{n}"))
                            .cursor_pointer()
                            .gap(px(9.))
                            .h(px(30.))
                            .child(text(format!("#{color:06X}"), 13., i.sub))
                            .child(
                                div()
                                    .h(px(24.))
                                    .w(px(49.))
                                    .rounded(px(6.))
                                    .border_1()
                                    .border_color(rgb(i.border))
                                    .bg(rgb(color)),
                            )
                            .on_click(cx.listener(move |_, _, w, cx| {
                                let owner = cx.weak_entity();
                                swatch::open(
                                    label,
                                    color,
                                    values(PRESETS[0].1[mode])[n],
                                    w,
                                    cx,
                                    move |value, _, cx| {
                                        let v =
                                            value.unwrap_or_else(|| values(PRESETS[0].1[mode])[n]);
                                        let _ = owner.update(cx, |s, cx| {
                                            s.preference(cx, |c| {
                                                c.desktop.selected = None;
                                                let p = &mut c.desktop.layouts[mode].colors;
                                                match n {
                                                    0 => p.current = v,
                                                    1 => p.next = v,
                                                    2 => p.stroke = v,
                                                    _ => p.shadow = v,
                                                }
                                            })
                                        });
                                    },
                                );
                            })),
                    ),
            );
        }
        form
    }

    fn caption_themes(&self, mode: usize, cx: &Cx) -> Stateful<Div> {
        let i = self.i;
        let d = &self.c.desktop;
        let edit = panel(i)
            .child(
                row()
                    .child(title(tr("当前配色"), 16., i.ink))
                    .child(grow())
                    .child(
                        action(
                            "reset-caption-colors",
                            tr("重置"),
                            "rotate-ccw",
                            i.sub,
                            i.accent,
                        )
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.preference(cx, |c| {
                                c.desktop.selected = None;
                                c.desktop.layouts[mode].colors = PRESETS[0].1[mode]
                            })
                        })),
                    )
                    .child(
                        button("new-caption-theme", tr("保存为新配色"), "plus", i, true)
                            .on_click(cx.listener(|s, _, w, cx| s.name_theme(w, cx))),
                    ),
            )
            .child(self.palette_fields(mode, false, cx));
        let active_theme = d.active_palette();
        let mut themes = list_card(i);
        for (k, (name, palette)) in PRESETS
            .iter()
            .map(|(name, c)| (tr(name), *c))
            .chain(d.themes.iter().map(|p| (p.name.as_str(), p.colors)))
            .enumerate()
        {
            let active = active_theme == Some(k);
            let mut item = list_item(("caption-theme", k), i, active)
                .cursor_pointer()
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.preference(cx, |c| c.desktop.choose_palette(k))
                }));
            for color in [
                palette[mode].current,
                palette[mode].next,
                palette[mode].stroke,
                palette[mode].shadow,
            ] {
                item = item.child(
                    div()
                        .w(px(21.))
                        .h(px(25.))
                        .bg(rgb(color))
                        .border_1()
                        .border_color(rgb(i.border))
                        .rounded(px(5.)),
                );
            }
            item = item.child(
                title(name.to_owned(), 14., if active { i.accent } else { i.ink })
                    .flex_1()
                    .min_w_0()
                    .ml(px(6.))
                    .truncate(),
            );
            if active {
                item = item.child(glyph("check", 16., i.accent));
            }
            item = item.child(
                icon_button(
                    format!("export-caption-{k}"),
                    "download",
                    16.,
                    tr("导出配色"),
                    i.sub,
                    i.accent,
                )
                .on_click(cx.listener(move |s, _, w, cx| {
                    cx.stop_propagation();
                    let theme = if let Some((name, colors)) = PRESETS.get(k) {
                        crate::domain::lyrics::Theme {
                            name: (*name).into(),
                            colors: *colors,
                        }
                    } else {
                        let Some(theme) = s.c.desktop.themes.get(k - PRESETS.len()) else {
                            return;
                        };
                        theme.clone()
                    };
                    s.export_payload(crate::domain::transfer::Payload::Themes(vec![theme]), w, cx);
                })),
            );
            if let Some(n) = k.checked_sub(PRESETS.len()) {
                item = item.child(
                    icon_button(
                        format!("delete-caption-{k}"),
                        "trash",
                        16.,
                        tr("删除配色"),
                        i.sub,
                        i.red,
                    )
                    .on_click(cx.listener(move |_, _, w, cx| {
                        cx.stop_propagation();
                        ask(
                            tr("删除配色"),
                            tr("移除此配色？当前显示效果会保留。").to_owned(),
                            w,
                            cx,
                            move |s, _, cx| {
                                if n < s.c.desktop.themes.len() {
                                    s.preference(cx, |c| {
                                        c.desktop.remove_theme(n);
                                    });
                                }
                            },
                        );
                    })),
                );
            }
            themes = themes.child(item);
        }
        form_scroll("caption-colors")
            .gap(px(12.))
            .child(edit)
            .child(themes)
    }

    fn name_theme(&self, w: &mut Window, cx: &mut Cx) {
        self.name_dialog(
            tr("保存为新配色"),
            tr("配色名称"),
            tr("保存"),
            w,
            cx,
            |s, name, _| {
                let mut next = s.c.clone();
                next.desktop.add_theme(name)?;
                Ok(s.commit(next))
            },
        );
    }
}
