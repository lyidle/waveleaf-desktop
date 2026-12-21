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

    pub(super) fn group_list(&self, pad: f32, cx: &Cx) -> Div {
        let count = self.library.group_rows.len();
        let i = self.i;
        if count == 0 {
            return row()
                .flex_1()
                .justify_center()
                .child(text(tr("暂无匹配项"), 15., i.sub));
        }
        let owner = cx.entity();
        let list = uniform_list("collection-rows", count, move |range, w, cx| {
            owner.update(cx, |s, cx| {
                range
                    .filter_map(|slot| s.sortable_row(slot, true, w, cx))
                    .collect::<Vec<_>>()
            })
        })
        .track_scroll(&self.library.scroll)
        .size_full();
        with_bar(
            self.drop_area(
                col()
                    .flex_1()
                    .relative()
                    .min_h_0()
                    .overflow_hidden()
                    .p(px(pad - 8.))
                    .child(list),
                cx,
            ),
            "groups-scroll",
            &self.library.scroll,
            i,
        )
    }

    pub(super) fn folder_card(&mut self, k: usize, cx: &mut Cx) -> Div {
        let i = self.i;
        let artists = self.library.scope == Scope::Artists;
        let scope = if artists {
            Scope::Artist(k)
        } else {
            Scope::Album(k)
        };
        let first = self.library.groups()[k].items[0];
        let art = self.thumb(first, cx);
        let group = &self.library.groups()[k];
        let name = if !group.name.is_empty() {
            group.name.as_str()
        } else if artists {
            tr("未知艺术家")
        } else {
            tr("未知专辑")
        };
        let songs = tf("{0} 首", &[&group.items.len()]);
        let mut middle = col()
            .flex_1()
            .min_w_0()
            .gap(px(3.))
            .child(title(name.to_owned(), 16., i.ink).truncate());
        if !artists && !group.name.is_empty() {
            let artist = if group.artist.is_empty() {
                tr("未知艺术家")
            } else {
                group.artist.as_str()
            };
            middle = middle.child(text(artist.to_owned(), 13., i.sub).truncate());
        }
        let card = clickable(format!("collection-{k}"), i.card, i.bg)
            .h(px(66.))
            .w_full()
            .px(px(12.))
            .gap(px(15.))
            .rounded(px(11.))
            .child(art)
            .child(middle)
            .child(text(songs, 14., i.sub).flex_shrink_0())
            .child(
                text(clock(group.millis), 13., i.sub)
                    .w(px(95.))
                    .text_right()
                    .truncate(),
            )
            .child(
                icon_button(
                    format!("collection-play-{k}"),
                    "play",
                    16.,
                    tr("播放"),
                    i.sub,
                    i.accent,
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    cx.stop_propagation();
                    let ids = s.library.groups()[k].items.clone();
                    s.play_indices(&ids, false, cx);
                })),
            )
            .child(
                icon_button(
                    format!("collection-menu-{k}"),
                    "ellipsis",
                    17.,
                    tr("更多操作"),
                    i.sub,
                    i.accent,
                )
                .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
                    cx.stop_propagation();
                    s.group_menu(k, e.position(), w, cx);
                })),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    s.group_menu(k, e.position, w, cx);
                }),
            )
            .on_click(cx.listener(move |s, _, w, cx| s.select_scope(scope, w, cx)));
        div().w_full().h(px(70.)).pt(px(2.)).child(card)
    }
}
