//! Measure storage only when this page is requested. Artwork lives in memory.
use super::*;
use crate::ui::popup::MenuHint;
use crate::{
    domain::config::IndexMode,
    storage::{database, size_label},
};

#[derive(Default)]
pub(in crate::ui) struct Space {
    pub(in crate::ui) usage: Option<database::Usage>,
    pub(in crate::ui) working: bool,
    pub(in crate::ui) pending_scan: bool,
}

impl Center {
    pub(super) fn folder_row(
        &self,
        label: impl Into<SharedString>,
        path: PathBuf,
        id: String,
        remove: Option<usize>,
        cx: &Cx,
    ) -> Div {
        let i = self.i;
        let copy = path.clone();
        let value = path.display().to_string();
        let action = |kind: &str, icon: &str, hint| {
            tool(format!("{kind}-{id}"), icon, hint, i)
                .tab_index(0)
                .focus_visible(move |s| s.bg(rgb(i.tint)))
        };
        let mut item = row()
            .gap(px(8.))
            .pt(px(12.))
            .min_h(px(60.))
            .w_full()
            .border_t_1()
            .border_color(rgb(i.border))
            .child(glyph(
                if remove.is_some() {
                    "folder"
                } else {
                    "file-clock"
                },
                17.,
                i.accent,
            ))
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(title(label, 14., i.ink).truncate())
                    .child(
                        text(value.clone(), 13., i.sub)
                            .truncate()
                            .id(format!("path-{id}"))
                            .menu_hint(move |w, cx| {
                                component::tooltip::Tooltip::new(value.clone()).build(w, cx)
                            }),
                    ),
            )
            .child(action("copy", "copy", tr("复制路径")).on_click(cx.listener(
                move |s, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copy.display().to_string()));
                    s.report(Ok(()), tr("路径已复制"));
                    cx.notify()
                },
            )))
            .child(
                action("open", "folder-open", tr("打开文件夹")).on_click(cx.listener(
                    move |s, _, _, cx| {
                        let result = if id == "logs" {
                            crate::storage::diagnostics::directory(&s.db.root)
                                .and_then(|dir| crate::platform::reveal(&dir, true))
                        } else {
                            crate::platform::reveal(&path, true)
                        };
                        s.report(result, "");
                        cx.notify()
                    },
                )),
            );
        if let Some(n) = remove {
            item = item.child(
                icon_button(
                    format!("forget-root-{n}"),
                    "minus",
                    16.,
                    tr("从音乐库移除"),
                    i.sub,
                    i.red,
                )
                .tab_index(0)
                .focus_visible(move |s| s.bg(rgb(i.tint)))
                .on_click(cx.listener(move |s, _, w, cx| s.remove_root(n, w, cx))),
            );
        }
        item
    }
    pub(super) fn folders_panel(&self, cx: &Cx) -> Div {
        let i = self.i;
        let mut list = panel(i).p(px(18.)).gap(px(12.)).child(
            row()
                .gap(px(8.))
                .child(glyph("music", 17., i.accent))
                .child(title(tr("音乐文件夹"), 16., i.ink))
                .child(grow())
                .child(
                    button(
                        "add-library-folder",
                        tr("添加文件夹"),
                        "folder-plus",
                        i,
                        false,
                    )
                    .on_click(cx.listener(|s, _, w, cx| s.pick_folder(w, cx))),
                ),
        );
        for (n, p) in self.c.roots.iter().enumerate() {
            list = list.child(
                self.folder_row(
                    p.file_name()
                        .unwrap_or(p.as_os_str())
                        .to_string_lossy()
                        .into_owned(),
                    p.clone(),
                    format!("music-{n}"),
                    Some(n),
                    cx,
                ),
            )
        }
        list
    }
    fn set_index_mode(&mut self, mode: IndexMode, cx: &mut Cx) {
        if mode == self.c.index_mode {
            return;
        }
        if self.space.working || self.library.busy || self.selection.working() {
            self.problem("正在处理数据，请稍后重试");
            cx.notify();
            return;
        }
        let mut c = self.c.clone();
        c.index_mode = mode;
        if self.commit(c) {
            for song in &mut self.library.tracks {
                song.search = String::new()
            }
            if mode == IndexMode::Auto {
                self.scan(cx)
            }
        }
        cx.notify()
    }
    fn manage_storage(&mut self, clear: bool, cx: &mut Cx) {
        if self.space.working || self.library.busy || self.selection.working() || self.setting_busy
        {
            self.problem("正在处理数据，请稍后重试");
            cx.notify();
            return;
        }
        self.space.working = true;
        self.notice = None;
        let root = self.db.root.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if clear {
                        database::clear_metadata(&root).map(|()| true)
                    } else {
                        database::check(&root)
                    }
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.space.working = false;
                if result.is_ok() && clear {
                    for item in &mut s.library.tracks {
                        item.search = String::new()
                    }
                    s.art.invalidate();
                }
                match result {
                    Ok(false) => s.report(Ok(()), tr("数据库尚未创建")),
                    Ok(true) => s.report(
                        Ok(()),
                        if clear {
                            tr("已清理可重建缓存")
                        } else {
                            tr("数据库检查通过")
                        },
                    ),
                    Err(_) => s.failed(
                        crate::storage::diagnostics::Event::Error,
                        if clear {
                            tr("清理未完成，请稍后重试")
                        } else {
                            tr("数据库检查失败，请先备份应用数据。")
                        }
                        .into(),
                    ),
                }
                if std::mem::take(&mut s.space.pending_scan) {
                    s.scan(cx)
                }
                if s.page == Page::Storage && s.storage_tab == 2 {
                    s.load_diagnostics(cx)
                }
                cx.notify()
            });
        })
        .detach();
    }
    pub(super) fn space_panel(&self, cx: &Cx) -> Div {
        let i = self.i;
        let u = self.space.usage.unwrap_or_default();
        let mut top = panel(i);
        let heading = if self.space.usage.is_some() {
            format!("{}  {}", tr("应用占用"), size_label(u.db + u.logs))
        } else if self.log_rows.is_none() {
            tr("正在读取空间占用…").to_owned()
        } else {
            tr("无法读取空间占用").to_owned()
        };
        top = top.child(
            row()
                .w_full()
                .gap(px(8.))
                .child(title(heading, 17., i.ink))
                .child(grow())
                .when(self.space.usage.is_some(), |row| {
                    row.child(text(
                        tf("可清理 {0}", &[&size_label(u.metadata)]),
                        13.,
                        i.sub,
                    ))
                })
                .child(
                    button("refresh-storage", tr("刷新"), "refresh-cw", i, false).on_click(
                        cx.listener(|s, _, _, cx| {
                            s.load_diagnostics(cx);
                            cx.notify()
                        }),
                    ),
                ),
        );
        if self.space.usage.is_some() {
            top = top.child(crate::ui::capacity::capacity(
                i,
                [tr("用户数据"), tr("可重建缓存"), tr("运行日志")],
                [u.db.saturating_sub(u.metadata), u.metadata, u.logs],
                size_label,
            ));
        }
        let modes = row()
            .w_full()
            .gap(px(5.))
            .child(title(tr("搜索索引"), 16., i.ink))
            .child(grow());
        let mut options = segments("search-index", i);
        for (id, label, mode) in [
            ("index-off", tr("关闭"), IndexMode::Off),
            ("index-demand", tr("按需"), IndexMode::Demand),
            ("index-auto", tr("自动"), IndexMode::Auto),
        ] {
            options = options.item(
                self.c.index_mode == mode,
                choice(id, label, "", i, self.c.index_mode == mode)
                    .on_click(cx.listener(move |s, _, _, cx| s.set_index_mode(mode, cx))),
            );
        }
        let modes = modes.child(options);
        let hint = match self.c.index_mode {
            IndexMode::Off => tr("直接匹配歌曲信息，不保留搜索文本。"),
            IndexMode::Demand => tr("首次搜索时为匹配范围内的歌曲建立索引。"),
            IndexMode::Auto => tr("扫描时为全部歌曲建立搜索索引。"),
        };
        let cache_hint = if self.library.busy {
            let (done, count) = self.library.progress;
            if count == 0 {
                tr("正在扫描…").to_owned()
            } else {
                tf("正在索引 {0} / {1}", &[&done, &count])
            }
        } else {
            tf(
                "已缓存 {0} 首 · 可回收 {1}",
                &[&u.songs, &size_label(u.metadata)],
            )
        };
        let scan = if self.library.busy {
            button("cancel-index", tr("取消构建"), "x", i, false)
                .on_click(cx.listener(|s, _, _, cx| s.cancel_scan(cx)))
        } else {
            button("rebuild-index", tr("重建索引"), "refresh-cw", i, false)
                .on_click(cx.listener(|s, _, _, cx| s.scan_tags(true, cx)))
        };
        let line = |name: &'static str, hint: String| {
            row()
                .w_full()
                .gap(px(7.))
                .pt(px(12.))
                .border_t_1()
                .border_color(rgb(i.border))
                .child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(4.))
                        .child(title(name, 15., i.ink))
                        .child(text(hint, 13., i.sub)),
                )
        };
        let tracks = self
            .library
            .tracks
            .iter()
            .map(|t| t.search.capacity() as u64)
            .sum::<u64>();
        let mut body = panel(i).child(modes).child(text(hint, 13., i.sub)).child(
            line(tr("歌曲信息缓存"), cache_hint).child(scan).child(
                danger_button("clear-cache", tr("清理缓存"), "trash", i)
                    .on_click(cx.listener(|_, _, w, cx| {
                    ask(
                        tr("清理缓存"),
                        tr("清空歌曲信息、搜索文本和封面缓存？音乐、歌单、收藏和收听记录会保留。"),
                        w,
                        cx,
                        |s, _, cx| s.manage_storage(true, cx),
                    );
                })),
            ),
        );
        if self.library.busy && self.library.progress.1 > 0 {
            let (done, count) = self.library.progress;
            body = body.child(
                div()
                    .h(px(4.))
                    .w_full()
                    .rounded_full()
                    .overflow_hidden()
                    .bg(rgb(i.bg))
                    .child(
                        div()
                            .h_full()
                            .w(relative((done as f32 / count as f32).min(1.)))
                            .bg(rgb(i.accent)),
                    ),
            );
        }
        let memory = tf(
            "封面 {0} · 搜索 {1}",
            &[&size_label(self.art.bytes()), &size_label(tracks)],
        );
        body = body
            .child(line(tr("内存缓存"), memory).child(
                button("release-art", tr("释放内存"), "eraser", i, false).on_click(cx.listener(
                    |s, _, _, cx| {
                        s.art.invalidate();
                        for item in &mut s.library.tracks {
                            item.search = String::new()
                        }
                        s.report(Ok(()), tr("已释放内存缓存"));
                        cx.notify();
                    },
                )),
            ))
            .child(
                line(
                    tr("本地数据库"),
                    format!("{} · {}", database::NAME, size_label(u.db)),
                )
                .child(
                    button(
                        "check-db",
                        if self.space.working {
                            tr("正在处理…")
                        } else {
                            tr("检查完整性")
                        },
                        "hard-drive",
                        i,
                        false,
                    )
                    .on_click(cx.listener(|s, _, _, cx| s.manage_storage(false, cx))),
                ),
            );
        col().w_full().gap(px(14.)).child(top).child(body)
    }
}
