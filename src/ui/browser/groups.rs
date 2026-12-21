use super::*;

impl Center {
    pub(in crate::ui) fn playlists(&self, bg: u32, cx: &Cx) -> Div {
        let i = self.i;
        let mut list = col().gap(px(4.)).mt(px(12.)).flex_shrink_0().child(
            row()
                .pl(px(12.))
                .pr(px(3.))
                .child(text(tr("歌单"), 13., i.sub))
                .child(grow())
                .child(self.transfer_actions(crate::domain::transfer::Part::Playlists, i, cx))
                .child(
                    icon_button("add-playlist", "plus", 16., tr("新建歌单"), i.sub, i.accent)
                        .size(px(26.))
                        .on_click(cx.listener(|s, _, w, cx| s.create_playlist(vec![], w, cx))),
                ),
        );
        for (k, p) in self.c.catalog.playlists.iter().enumerate() {
            let selected = self.library.scope == Scope::Playlist(k);
            let group = SharedString::from(format!("nav-list-{k}"));
            let label = p.name.clone();
            let remove = icon_button(
                format!("remove-list-{k}"),
                "x",
                13.,
                tr("删除歌单"),
                i.sub,
                i.red,
            )
            .size(px(23.))
            .invisible()
            .group_hover(group.clone(), |v| v.visible())
            .on_click(cx.listener(move |s, _, w, cx| {
                cx.stop_propagation();
                s.remove_playlist(k, w, cx);
            }));
            list = list.child(
                clickable(
                    group.clone(),
                    if selected { i.tint } else { bg },
                    if selected {
                        i.tint
                    } else {
                        blend(bg, i.accent, 6)
                    },
                )
                .group(group.clone())
                .gap(px(5.))
                .pl(px(12.))
                .pr(px(4.))
                .h(px(39.))
                .flex_shrink_0()
                .child(glyph(
                    "list-music",
                    16.,
                    if selected { i.accent } else { i.sub },
                ))
                .child(
                    text(label.clone(), 14., if selected { i.accent } else { i.ink })
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                )
                .child(
                    icon_button(
                        format!("save-list-{k}"),
                        "download",
                        14.,
                        tr("导出歌单"),
                        i.sub,
                        i.accent,
                    )
                    .size(px(23.))
                    .invisible()
                    .group_hover(group.clone(), |v| v.visible())
                    .on_click(cx.listener(move |s, _, w, cx| {
                        cx.stop_propagation();
                        if let Some(list) = s.c.catalog.playlists.get(k) {
                            s.export_payload(
                                crate::domain::transfer::Payload::Playlists(vec![list.clone()]),
                                w,
                                cx,
                            );
                        }
                    })),
                )
                .child(remove)
                .menu_hint(move |w, cx| Tooltip::new(label.clone()).build(w, cx))
                .on_click(
                    cx.listener(move |s, _, w, cx| s.select_scope(Scope::Playlist(k), w, cx)),
                ),
            );
        }
        list
    }

    pub(super) fn group_list(&self, width: f32, pad: f32, cx: &Cx) -> Div {
        let count = self.library.group_rows.len();
        let i = self.i;
        if count == 0 {
            return row()
                .flex_1()
                .justify_center()
                .child(text(tr("暂无匹配项"), 15., i.sub));
        }
        let owner = cx.entity();
        let available = (width - (pad - 8.) * 2.).max(1.);
        let layout = reorder::Cards::grid(available, self.library.scope == Scope::Artists);
        let columns = layout.columns;
        let list = uniform_list(
            "collection-rows",
            count.div_ceil(columns),
            move |range, w, cx| {
                owner.update(cx, |s, cx| {
                    range
                        .map(|line| {
                            let mut strip = row().w_full().h(px(layout.height));
                            for column in 0..columns {
                                let k = line * columns + column;
                                // Keep the last incomplete row aligned to the grid.
                                let card = s.sortable_row(k, layout, w, cx);
                                strip = strip.child(grow().h_full().children(card));
                            }
                            strip
                        })
                        .collect::<Vec<_>>()
                })
            },
        )
        .track_scroll(&self.library.scroll)
        .size_full();
        with_bar(
            self.drop_area(
                col()
                    .flex_1()
                    .relative()
                    .min_h_0()
                    .overflow_hidden()
                    .px(px(pad - 8.))
                    .pb(px(pad - 8.))
                    .child(list),
                layout,
                cx,
            ),
            "groups-scroll",
            &self.library.scroll,
            i,
        )
    }

    pub(super) fn folder_card(&mut self, k: usize, edge: f32, cx: &mut Cx) -> Div {
        let i = self.i;
        let artists = self.library.scope == Scope::Artists;
        let scope = if artists {
            Scope::Artist(k)
        } else {
            Scope::Album(k)
        };
        let first = self.library.groups()[k].items[0];
        let art = self.cover_tile(first, edge, artists, cx);
        let group = &self.library.groups()[k];
        let name = if !group.name.is_empty() {
            group.name.clone()
        } else if artists {
            tr("未知艺术家").to_owned()
        } else {
            tr("未知专辑").to_owned()
        };
        let songs = tf("{0} 首", &[&group.items.len()]);
        let subtitle = if artists || group.artist.is_empty() {
            songs.clone()
        } else {
            format!("{} · {songs}", group.artist)
        };
        let hint = format!("{name}\n{subtitle} · {}", time_span(group.millis));
        let id: SharedString = format!("collection-{k}").into();
        let action = |id: &str, icon: &str, label: &'static str| {
            icon_button(
                format!("collection-{id}-{k}"),
                icon,
                15.,
                label,
                0xffffff,
                0xffffff,
            )
            .bg(rgba(0x111827b8))
        };
        let art = art.relative().child(
            row()
                .absolute()
                .inset_0()
                .justify_center()
                .gap(px(7.))
                .invisible()
                .group_hover(id.clone(), |s| s.visible())
                .child(
                    action("play", "play-solid", tr("播放")).on_click(cx.listener(
                        move |s, _, _, cx| {
                            cx.stop_propagation();
                            let ids = s.library.group_tracks(k, &s.c);
                            s.play_indices(&ids, false, cx);
                        },
                    )),
                )
                .child(
                    action("menu", "ellipsis", tr("更多操作")).on_click(cx.listener(
                        move |s, e: &ClickEvent, w, cx| {
                            cx.stop_propagation();
                            s.group_menu(k, e.position(), w, cx);
                        },
                    )),
                ),
        );
        let card = clickable(id.clone(), i.card, i.bg)
            .group(id)
            .flex_col()
            .items_center()
            .justify_center()
            .w_full()
            .h_full()
            .gap(px(3.))
            .rounded(px(13.))
            .px(px(8.))
            .aria_label(name.clone())
            .child(art.mb(px(5.)))
            .child(title(name, 15., i.ink).w_full().text_center().truncate())
            .child(text(subtitle, 13., i.sub).w_full().text_center().truncate())
            .menu_hint(move |w, cx| Tooltip::new(hint.clone()).build(w, cx))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    s.group_menu(k, e.position, w, cx);
                }),
            )
            .on_click(cx.listener(move |s, _, w, cx| s.select_scope(scope, w, cx)));
        div().size_full().p(px(4.)).child(card)
    }
}
