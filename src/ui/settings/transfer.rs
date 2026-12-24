use super::*;
use crate::{domain::transfer::Payload, storage::diagnostics, ui::picker::Picker};

fn storage_row(glyph: &str, name: &'static str, hint: &'static str, i: Ink) -> Div {
    row()
        .w_full()
        .flex_shrink_0()
        .gap(px(12.))
        .py(px(15.))
        .child(
            row()
                .size(px(37.))
                .flex_shrink_0()
                .rounded(px(10.))
                .bg(rgb(i.tint))
                .justify_center()
                .child(icon(glyph, 18., i.accent)),
        )
        .child(
            col()
                .min_w_0()
                .flex_1()
                .gap(px(5.))
                .child(strong(name, 14., i.ink))
                .child(label(hint, 12., i.sub).line_height(px(19.))),
        )
}

impl Center {
    pub(in crate::ui) fn transfer_actions(&self, part: Part, i: Ink, cx: &Cx) -> Div {
        let id = part.slug();
        let button = if part == Part::Playlists { 26. } else { 34. };
        row()
            .gap(px(if part == Part::Playlists { 3. } else { 8. }))
            .flex_shrink_0()
            .child(
                tool(
                    format!("import-{id}"),
                    "upload",
                    tf("导入{0}", &[&part.label()]),
                    i,
                )
                .size(px(button))
                .on_click(cx.listener(move |s, _, w, cx| {
                    s.bar.dismiss();
                    s.import_part(part, w, cx)
                })),
            )
            .child(
                tool(
                    format!("export-{id}"),
                    "download",
                    tf("导出全部{0}", &[&part.label()]),
                    i,
                )
                .size(px(button))
                .on_click(cx.listener(move |s, _, w, cx| {
                    s.bar.dismiss();
                    s.export_payload(Payload::from_config(&s.c, part), w, cx)
                })),
            )
    }
    pub(in crate::ui) fn export_payload(&self, payload: Payload, w: &mut Window, cx: &mut Cx) {
        let filename = format!("Waveleaf-{}.json", payload.part().slug());
        Picker::save(tr("导出配置"), filename).pick(w, cx, move |s, path, _, cx| {
            let result = if path == s.db.root.join("waveleaf.db") {
                Err(anyhow::anyhow!(tr("请选择其他文件")))
            } else {
                payload.export(&path)
            };
            s.report(result, tr("配置已导出"));
            cx.notify();
        });
    }
    fn import_part(&self, part: Part, w: &mut Window, cx: &mut Cx) {
        Picker::open(tr("导入配置"), &["json"]).pick(w, cx, move |s, path, w, cx| {
            let payload = match Payload::read(&path, part)
                .and_then(|data| data.prepare(&s.c).map(|_| data))
            {
                Ok(v) => v,
                Err(e) => {
                    s.report(Err(e), "");
                    cx.notify();
                    return;
                }
            };
            let hint = match part {
                Part::All => {
                    tr("将替换设置、音乐库路径、歌单与收听记录，并重新扫描。音乐文件不会改动。")
                        .into()
                }
                Part::Themes | Part::Playlists => {
                    tr("将合并所选内容。重复项会跳过，同名但内容不一致时取消本次导入。").into()
                }
                _ => tf("将替换当前的{0}，其他配置保持不变。", &[&part.label()]),
            };
            ask(tr("导入配置"), hint, w, cx, move |s, w, cx| {
                let result = s.apply_payload(&payload, w, cx);
                s.report(result, tr("配置已导入"));
            });
        });
    }
    fn apply_payload(&mut self, data: &Payload, w: &mut Window, cx: &mut Cx) -> Result<()> {
        let part = data.part();
        ensure!(
            !(self.selection.working()
                || self.setting_busy
                || self.space.working
                || (part == Part::All && self.library.busy)),
            tr("正在处理数据，请稍后重试")
        );
        let mut next = data.prepare(&self.c)?;
        // Changing login integration is a separate, explicit opt-in. The
        // audio worker also owns the final choice of the active endpoint.
        let wanted_login = next.login;
        next.login = self.c.login;
        next.login_owner = self.c.login_owner.clone();
        let output = std::mem::replace(&mut next.output, self.c.output.clone());
        let lang = next.language;
        let changed = lang != self.c.language;
        let index_changed = next.index_mode != self.c.index_mode;
        self.replace_config(next, cx)?;
        if matches!(part, Part::All | Part::Equalizer) {
            self.follow_output(false);
            self.transport.audio.equalize(self.c.eq.clone(), false);
        }
        if index_changed && part != Part::All {
            for song in &mut self.library.tracks {
                song.search = String::new();
            }
            if self.c.index_mode == crate::domain::config::IndexMode::Auto {
                self.scan(cx)
            }
        }
        if changed {
            self.translate(w, cx);
        }
        if part == Part::All {
            self.load_look(w, cx);
            self.library.scope = Scope::All;
            self.library.load_rule(&self.c);
            self.library.filter(&self.c, true);
            self.scan(cx);
        }
        if matches!(part, Part::All | Part::General) {
            self.c.motion_mode.apply(cx);
            crate::ui::font::activate(cx, self.c.typeface);
            self.apply_player_settings();
            if output != self.c.output {
                self.choose_output(&output, cx);
            }
            if std::env::current_exe().is_ok_and(|exe| self.c.login_for(&exe) != wanted_login) {
                let weak = cx.weak_entity();
                w.defer(cx, move |w, cx| {
                    let _ = weak.update(cx, |_, cx| {
                        ask(
                            tr("登录时启动"),
                            tf(
                                "也将本机的登录启动方式改为“{0}”？",
                                &[&wanted_login.label()],
                            ),
                            w,
                            cx,
                            move |s, _, cx| s.choose_login(wanted_login, cx),
                        );
                    });
                });
            }
        }
        cx.notify();
        Ok(())
    }

    pub(in crate::ui) fn storage_settings(&self, cx: &mut Cx) -> Div {
        let i = self.i;
        let header = self.head(tr("存储与迁移"), tr("备份配置、迁移数据或管理本机日志。"));
        let nav = tabs(
            "storage-tabs",
            [
                ("backup-tab".into(), tr("导入与导出").into()),
                ("location-tab".into(), tr("本机存储").into()),
                ("diagnostic-tab".into(), tr("空间管理").into()),
            ],
            self.storage_tab,
            cx,
            |s, n, _, cx| {
                s.storage_tab = n;
                if n == 2 {
                    s.load_diagnostics(cx);
                } else {
                    s.log_read = None;
                    s.log_rows = None;
                }
            },
        );
        let body = match self.storage_tab {
            1 => self.location_panel(cx),
            2 => self.space_panel(cx).child(self.diagnostic_panel(cx)),
            _ => {
                let mut sections = surface(i).px(px(20.)).flex_shrink_0();
                for (n, (part, icon, label, desc)) in [
                    (
                        Some(Part::General),
                        "settings",
                        tr("常规设置"),
                        tr("语言、播放设备、音量、播放方式和窗口行为。"),
                    ),
                    (
                        None,
                        "palette",
                        tr("主题配色"),
                        tr("单项配色可在外观设置中导出。"),
                    ),
                    (
                        Some(Part::Keys),
                        "keyboard",
                        tr("快捷键"),
                        tr("包含应用内和全局快捷键。"),
                    ),
                    (
                        Some(Part::Equalizer),
                        "sliders-horizontal",
                        tr("均衡器"),
                        tr("包含调音曲线、耳机校正与输出设备绑定。"),
                    ),
                    (
                        Some(Part::Desktop),
                        "captions",
                        tr("桌面歌词"),
                        tr("包含窗口行为、同步偏移、两套排版和配色。"),
                    ),
                    (
                        Some(Part::Themes),
                        "palette",
                        tr("歌词配色"),
                        tr("包含预设和自定义配色的明暗两套颜色。"),
                    ),
                    (
                        Some(Part::Player),
                        "sliders-horizontal",
                        tr("播放器歌词"),
                        tr("字号、行距、显示内容和位置。"),
                    ),
                    (
                        Some(Part::Playlists),
                        "list-music",
                        tr("歌单"),
                        tr("只保存歌曲路径，不复制音乐文件。"),
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    sections = sections.child(
                        storage_row(icon, label, desc, i)
                            .when(n > 0, |d| d.border_t_1().border_color(rgb(i.border)))
                            .child(
                                button(format!("load-section-{n}"), tr("导入"), "upload", i, false)
                                    .w(px(110.))
                                    .on_click(cx.listener(move |s, _, w, cx| {
                                        if let Some(part) = part {
                                            s.import_part(part, w, cx)
                                        } else {
                                            s.import_colors(w, cx)
                                        }
                                    })),
                            )
                            .child(
                                button(
                                    format!("save-section-{n}"),
                                    tr("导出全部"),
                                    "download",
                                    i,
                                    false,
                                )
                                .w(px(137.))
                                .on_click(cx.listener(
                                    move |s, _, w, cx| {
                                        if let Some(part) = part {
                                            s.export_payload(
                                                Payload::from_config(&s.c, part),
                                                w,
                                                cx,
                                            )
                                        } else {
                                            s.export_colors(None, w, cx)
                                        }
                                    },
                                )),
                            ),
                    );
                }
                let actions = row()
                    .gap(px(10.))
                    .flex_wrap()
                    .child(
                        button("import-settings", tr("导入配置"), "upload", i, false)
                            .on_click(cx.listener(|s, _, w, cx| s.import_part(Part::All, w, cx))),
                    )
                    .child(
                        button("export-settings", tr("导出配置"), "download", i, true).on_click(
                            cx.listener(|s, _, w, cx| {
                                s.export_payload(Payload::from_config(&s.c, Part::All), w, cx)
                            }),
                        ),
                    );
                let full = surface(i)
                    .px(px(20.))
                    .pb(px(17.))
                    .flex_shrink_0()
                    .child(storage_row(
                        "layers",
                        tr("全部配置"),
                        tr("含音乐库路径、歌单和收听记录，不含音频、索引或日志。"),
                        i,
                    ))
                    .child(actions);
                col().gap(px(14.)).child(full).child(sections)
            }
        };
        col()
            .size_full()
            .gap(px(12.))
            .child(header)
            .child(nav)
            .child(
                col()
                    .id(("storage-body", self.storage_tab))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(body.pr(px(RAIL + 7.))),
            )
    }
    // Read once per visit, away from paint and off the UI thread. Starting a
    // fresh read cancels delivery of an earlier snapshot after a clear.
    pub(in crate::ui) fn load_diagnostics(&mut self, cx: &mut Cx) {
        self.log_rows = None;
        self.space.usage = None;
        let root = self.db.root.clone();
        self.log_read = Some(cx.spawn(async move |view, cx| {
            let data = cx
                .background_executor()
                .spawn(async move {
                    let usage = crate::storage::database::measure(&root);
                    let lines = diagnostics::snapshot(&root).map(|s| {
                        s.lines()
                            .rev()
                            .take(40)
                            .map(|line| line.chars().take(320).collect::<String>())
                            .collect::<Vec<_>>()
                    });
                    (usage, lines)
                })
                .await;
            let _ = view.update(cx, move |s, cx| {
                if let Ok(usage) = data.0 {
                    s.space.usage = Some(usage)
                } else {
                    s.problem("无法读取空间占用");
                }
                s.log_rows = Some(data.1);
                cx.notify();
            });
        }));
    }
    fn diagnostic_panel(&self, cx: &Cx) -> Div {
        let i = self.i;
        let mut body = panel(i)
            .child(
                row()
                    .w_full()
                    .gap(px(10.))
                    .child(title(tr("运行日志"), 16., i.ink))
                    .child(grow())
                    .child(
                        button("refresh-diagnostics", tr("刷新"), "refresh-cw", i, false).on_click(
                            cx.listener(|s, _, _, cx| {
                                s.load_diagnostics(cx);
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        button("save-log", tr("导出日志"), "download", i, false).on_click(
                            cx.listener(|_, _, w, cx| {
                                Picker::save(tr("导出日志"), "Waveleaf.log").pick(
                                    w,
                                    cx,
                                    |s, dest, _, cx| {
                                        s.report(
                                            diagnostics::export(&s.db.root, &dest),
                                            tr("日志已导出"),
                                        );
                                        cx.notify();
                                    },
                                );
                            }),
                        ),
                    )
                    .child(
                        danger_button("clear-log", tr("清理日志"), "trash", i).on_click(
                            cx.listener(|_, _, w, cx| {
                                ask(
                                    tr("清理日志"),
                                    tr("清空本机运行与异常记录？"),
                                    w,
                                    cx,
                                    |s, _, cx| {
                                        s.report(diagnostics::clear(&s.db.root), tr("日志已清理"));
                                        s.load_diagnostics(cx);
                                    },
                                );
                            }),
                        ),
                    ),
            )
            .child(text(
                tr("显示最近 40 条。导出包含轮换日志，不记录歌名、歌词或音乐路径。"),
                13.,
                i.sub,
            ));
        match &self.log_rows {
            None => body = body.child(text(tr("正在读取…"), 13., i.sub)),
            Some(Ok(lines)) if lines.is_empty() => {
                body = body.child(text(tr("暂无记录"), 13., i.sub))
            }
            Some(Ok(lines)) => {
                for line in lines {
                    body = body.child(text(line.clone(), 13., i.ink));
                }
            }
            Some(Err(e)) => body = body.child(text(i18n::user_error(e), 13., i.red)),
        }
        body
    }
}
