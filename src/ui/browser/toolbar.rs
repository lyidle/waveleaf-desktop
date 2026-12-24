use super::*;
use crate::domain::catalog::Rule;

impl Center {
    pub(super) fn collection_heading(&self, width: f32, cx: &Cx) -> Div {
        let i = self.i;
        let lib = &self.library;
        let mut header = row().w_full().gap(px(10.)).flex_shrink_0();
        if lib.scope.parent() != lib.scope {
            header = header.child(
                icon_button(
                    "to-collection",
                    "arrow-left",
                    16.,
                    tr("返回"),
                    i.sub,
                    i.accent,
                )
                .on_click(
                    cx.listener(|s, _, w, cx| s.select_scope(s.library.scope.parent(), w, cx)),
                ),
            );
        }
        header
            .child(
                title(
                    lib.name(&self.c),
                    if width < 575. { 23. } else { 26. },
                    i.ink,
                )
                .flex_1()
                .min_w_0()
                .truncate(),
            )
            .when(!lib.scope.group_list(), |h| {
                h.child(
                    div()
                        .w(px((width * 0.405).max(182.)))
                        .child(TextField::search(&lib.input)),
                )
            })
    }

    pub(super) fn collection_tools(&self, cx: &mut Cx) -> Div {
        use Scope::*;
        if self.selection.active {
            return self.batch_toolbar(cx);
        }
        let i = self.i;
        let lib = &self.library;
        let groups = lib.scope.group_list();
        let count = if groups {
            lib.group_rows.len()
        } else {
            lib.visible.len()
        };
        let mut bar = row().w_full().h(px(38.)).flex_shrink_0().gap(px(8.));
        if groups {
            bar = bar.child(
                div()
                    .min_w_0()
                    .w(relative(0.62))
                    .max_w(px(620.))
                    .child(TextField::search(&lib.input)),
            );
        } else if count > 0 {
            for (id, icon, label, shuffle) in [
                ("play-all", "play-solid", tr("播放全部"), false),
                ("shuffle-all", "shuffle", tr("随机播放"), true),
            ] {
                bar = bar.child(
                    button(id, label, icon, i, !shuffle)
                        .h(px(35.))
                        .rounded(px(9.))
                        .text_size(px(14.))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            let ids = s.library.visible.clone();
                            s.play_indices(&ids, shuffle, cx);
                        })),
                );
            }
        }
        if lib.sort == Sort::Custom && count > 1 && !lib.busy {
            bar = bar.child(text(tr("拖动调整顺序"), 12., i.sub).min_w_0().truncate());
        }
        bar = bar.child(grow());
        let (done, total) = lib.progress;
        let summary = if lib.busy && total > 0 {
            tf("读取中 {0} / {1}", &[&done, &total])
        } else if lib.busy {
            tr("扫描中…").to_owned()
        } else {
            match lib.scope {
                Artists => tf("{0} 位艺术家", &[&count]),
                Albums => tf("{0} 张专辑", &[&count]),
                _ => tf("{0} 首", &[&count]),
            }
        };
        bar = bar.child(text(summary, 13., i.sub).min_w_0().truncate());
        if !lib.busy {
            let mut warnings = Vec::new();
            if lib.invalid > 0 {
                warnings.push(tf("{0} 首无法读取", &[&lib.invalid]));
            }
            if lib.skipped > 0 && lib.scope == All && lib.query.is_empty() {
                warnings.push(tf("{0} 处路径无法访问", &[&lib.skipped]));
            }
            if !warnings.is_empty() {
                let message = warnings.join("  ·  ");
                bar = bar.child(
                    icon_button(
                        "skipped",
                        "circle-alert",
                        16.,
                        message.clone(),
                        i.orange,
                        i.ink,
                    )
                    .on_click(cx.listener(move |s, _, w, cx| {
                        let paths = std::rc::Rc::new(
                            s.library
                                .visible
                                .iter()
                                .filter_map(|&k| {
                                    let t = &s.library.tracks[k];
                                    t.tags.unreadable.then(|| t.path.display().to_string())
                                })
                                .collect::<Vec<_>>(),
                        );
                        let message = message.clone();
                        w.open_alert_dialog(cx, move |dialog, _, _| {
                            let dialog =
                                dialog.entrance(gpui_kit::component::dialog::DialogEntrance::Fade);
                            let mut body = col().gap(px(10.)).child(text(
                                tr("检查路径、文件和读取权限后重新扫描。可再次播放歌曲重试。"),
                                14.,
                                i.sub,
                            ));
                            if !paths.is_empty() {
                                let paths = paths.clone();
                                let height = (28. * paths.len() as f32).min(208.);
                                body = body.child(
                                    uniform_list("scan-issues", paths.len(), move |range, _, _| {
                                        range
                                            .map(|n| {
                                                let v = paths[n].clone();
                                                text(v.clone(), 13., i.ink)
                                                    .id(("issue", n))
                                                    .h(px(28.))
                                                    .truncate()
                                                    .menu_hint(move |w, cx| {
                                                        Tooltip::new(v.clone()).build(w, cx)
                                                    })
                                            })
                                            .collect::<Vec<_>>()
                                    })
                                    .h(px(height))
                                    .w_full(),
                                );
                            }
                            dialog
                                .centered()
                                .title(message.clone())
                                .description(body)
                                .width(px(500.))
                                .show_cancel(false)
                                .ok_text(tr("关闭窗口"))
                        });
                    })),
                );
            }
            if !groups && count > 0 && !self.selection.working() {
                bar = bar.child(
                    icon_button("batch", "list-checks", 17., tr("批量操作"), i.sub, i.accent)
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.library.picked = None;
                            s.selection.active = true;
                            cx.notify();
                        })),
                );
            }
        }
        bar = bar.child(popup::trigger(true, |anchor| {
            icon_button(
                "sort-options",
                "arrow-up-down",
                16.,
                tr("排序方式"),
                i.sub,
                i.accent,
            )
            .on_click(cx.listener(move |s, _, w, cx| s.sort_menu(anchor(), w, cx)))
        }));
        if !lib.busy && !self.selection.working() {
            bar = bar.child(
                icon_button("rescan", "refresh-cw", 15., tr("重新扫描"), i.sub, i.accent)
                    .on_click(cx.listener(|s, _, _, cx| s.scan(cx))),
            );
        }
        bar
    }

    fn sort_menu(&self, at: popup::Anchor, w: &mut Window, cx: &mut Cx) {
        use Sort::*;
        let scope = self.library.scope;
        let selected = self.library.sort;
        let desc = self.library.desc;
        let mut choices = if scope.group_list() {
            let mut v = vec![
                (Title, "file-text", tr("按名称排序")),
                (Count, "list-checks", tr("按数量排序")),
                (Duration, "clock", tr("总时长")),
                (Plays, "play", tr("播放次数")),
                (Added, "clock", tr("最近添加")),
            ];
            if scope == Scope::Albums {
                v.insert(1, (Artist, "user-round", tr("按专辑艺人排序")));
                v.insert(2, (Year, "disc-3", tr("年份")));
            }
            v
        } else {
            vec![
                (Folder, "list-music", tr("默认顺序")),
                (Title, "music", tr("歌曲名")),
                (Artist, "user-round", tr("艺术家 · 专辑")),
                (Album, "disc-3", tr("专辑 · 音轨")),
                (TrackNumber, "list-start", tr("碟号 · 音轨")),
                (Year, "disc-3", tr("年份")),
                (Plays, "play", tr("播放次数")),
                (Duration, "clock", tr("时长")),
                (Added, "clock", tr("添加时间")),
                (Modified, "pencil", tr("修改时间")),
                (FileName, "file-music", tr("文件名")),
                (FolderTitle, "folder", tr("文件夹 · 歌曲名")),
                (Size, "hard-drive", tr("文件大小")),
            ]
        };
        choices.push((Custom, "sliders-horizontal", tr("自定义排序")));
        let mut items = Vec::new();
        for (sort, icon, label) in choices {
            let weak = cx.weak_entity();
            let item = popup::Item::new(format!("order-{sort:?}"), icon, label, move |_, cx| {
                let _ = weak.update(cx, |s, cx| {
                    let descending = if selected == sort {
                        desc
                    } else {
                        matches!(sort, Added | Modified | Count | Year | Size | Plays)
                    };
                    s.choose_sort(Rule { sort, descending }, cx)
                });
            })
            .checked(sort == selected);
            items.push(item);
        }
        if !matches!(selected, Custom | Folder) {
            for reverse in [false, true] {
                let weak = cx.weak_entity();
                let descending = reverse;
                let opt = popup::Item::new(
                    if reverse { "sort-desc" } else { "sort-asc" },
                    if reverse { "arrow-down" } else { "arrow-up" },
                    if reverse { tr("降序") } else { tr("升序") },
                    move |_, cx| {
                        let _ = weak.update(cx, |s, cx| {
                            s.choose_sort(
                                Rule {
                                    sort: selected,
                                    descending,
                                },
                                cx,
                            )
                        });
                    },
                )
                .checked(desc == descending);
                items.push(if reverse { opt } else { opt.separate() });
            }
        }
        popup::open(at, items, self.i.menu(), w, cx);
    }
}
