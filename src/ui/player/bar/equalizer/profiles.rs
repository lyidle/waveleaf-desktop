use super::*;
use crate::ui::picker::Picker;

impl Center {
    pub(super) fn save_curve(&self, w: &mut Window, cx: &mut Cx) {
        self.name_dialog(
            tr("保存个人调音"),
            tr("预设名称"),
            tr("保存"),
            w,
            cx,
            |s, n, cx| {
                let n = n.trim();
                ensure!(
                    equalizer::valid_name(n),
                    tr("请输入 1 到 80 个字符作为名称")
                );
                ensure!(
                    !s.c.eq.saved.contains_key(n),
                    tr("名称已存在，请换一个名称")
                );
                let mut next = s.c.clone();
                let eq = Arc::make_mut(&mut next.eq);
                eq.saved
                    .insert(n.to_owned(), eq.session.current.personal.clone());
                eq.validate()?;
                let saved = s.commit(next);
                if saved {
                    s.bar.eq.tab = 2;
                    s.report(Ok(()), tr("已保存预设"));
                }
                cx.notify();
                Ok(saved)
            },
        )
    }
    pub(super) fn share_curve(&self, curve: Preset, w: &mut Window, cx: &mut Cx) {
        Picker::save(tr("导出音效预设"), "Waveleaf-EQ.json").pick(w, cx, move |s, path, _, cx| {
            if path == s.db.root.join("waveleaf.db")
                || !path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                s.problem("请保存为 JSON 文件");
                cx.notify();
                return;
            }
            cx.spawn(async move |view, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move { curve.write(&path) })
                    .await;
                let _ = view.update(cx, |s, cx| {
                    s.report(result, tr("配置已导出"));
                    cx.notify()
                });
            })
            .detach();
        });
    }
    fn save_imported(&mut self, file: &Preset, w: &mut Window, cx: &mut Cx) {
        let mut next = self.c.clone();
        let eq = Arc::make_mut(&mut next.eq);
        let tab = if file.correction {
            eq.headphones.insert(file.name.clone(), file.curve.clone());
            eq.choose(Some(file.name.clone()));
            1
        } else {
            eq.saved.insert(file.name.clone(), file.curve.clone());
            eq.session.current.personal = file.curve.clone();
            eq.session.current.enabled = true;
            2
        };
        eq.remember();
        if self.commit(next) {
            if let Some(input) = &self.bar.eq.search {
                input.update(cx, |f, cx| f.set_value("", w, cx));
            }
            self.bar.eq.tab = tab;
            self.transport.audio.equalize(self.c.eq.clone(), false);
            self.report(Ok(()), tr("已导入并启用预设"));
        }
        cx.notify()
    }
    pub(super) fn import_curve(&self, w: &mut Window, cx: &mut Cx) {
        Picker::open(tr("导入调音预设或 AutoEq"), &["json", "txt"]).pick(
            w,
            cx,
            move |_, path, w, cx| {
                cx.spawn_in(w, async move |view, cx| {
                    let result = cx
                        .background_executor()
                        .spawn(async move { Preset::read(&path) })
                        .await;
                    let _ = view.update_in(cx, |s, w, cx| {
                        let f = match result {
                            Ok(v) => v,
                            Err(e) => {
                                s.report(Err(e), "");
                                cx.notify();
                                return;
                            }
                        };
                        let collection = if f.correction {
                            &s.c.eq.headphones
                        } else {
                            &s.c.eq.saved
                        };
                        let exists = collection.contains_key(&f.name);
                        let description = if exists {
                            tf("覆盖同名预设「{0}」并启用？", &[&f.name])
                        } else {
                            tf(
                                "启用「{0}」的 {1} 个滤波器？前置增益为 {2}。",
                                &[&f.name, &f.curve.bands.len(), &db(f.curve.preamp)],
                            )
                        };
                        ask(
                            if f.correction {
                                tr("导入耳机校正")
                            } else {
                                tr("导入个人调音")
                            },
                            description,
                            w,
                            cx,
                            move |s, w, cx| s.save_imported(&f, w, cx),
                        );
                    });
                })
                .detach()
            },
        );
    }
    fn remove_curve(&self, name: String, headphone: bool, w: &mut Window, cx: &mut Cx) {
        ask(
            tr("删除预设"),
            tf("删除「{0}」？", &[&name]),
            w,
            cx,
            move |s, _, cx| {
                let mut next = s.c.clone();
                let e = Arc::make_mut(&mut next.eq);
                if headphone {
                    e.forget_headphone(&name)
                } else {
                    e.saved.remove(&name);
                }
                if s.commit(next) {
                    s.transport.audio.equalize(s.c.eq.clone(), false);
                }
                cx.notify();
            },
        )
    }
    pub(super) fn profiles(&self, headphone: bool, i: Ink, cx: &Cx) -> Div {
        let eq = &self.c.eq;
        let c = &eq.session.current;
        let mut content = col().w_full().flex_shrink_0().gap(px(4.));
        let mut names = Vec::new();
        if headphone {
            let (label, unique) = self.output_key();
            let name = if label.is_empty() {
                tr("系统默认设备")
            } else {
                label
            };
            let bound = eq.bindings.contains_key(label);
            let field = self.bar.eq.search.as_ref().unwrap();
            let q = field.read(cx).value().trim().to_lowercase();
            let bindable = unique && eq.session.device.as_deref() == Some(label);
            let device = row()
                .w_full()
                .gap(px(6.))
                .child(glyph("headphones", 16., i.sub))
                .child(
                    text(name.to_owned(), 13., i.ink)
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                )
                .when(!bindable, |r| {
                    r.child(text(tr("请手动选择音效"), 12., i.sub))
                })
                .when(bindable, |r| {
                    r.child(
                        choice(
                            "eq-bind",
                            if bound {
                                tr("解除绑定")
                            } else {
                                tr("绑定当前调音")
                            },
                            "",
                            i,
                            bound,
                        )
                        .on_click(cx.listener(move |s, _, _, cx| {
                            let mut cfg = s.c.clone();
                            Arc::make_mut(&mut cfg.eq).toggle_binding();
                            if s.commit(cfg) {
                                s.transport.audio.equalize(s.c.eq.clone(), false);
                                s.report(
                                    Ok(()),
                                    if bound {
                                        tr("已解除绑定")
                                    } else {
                                        tr("已记住此设备的音效")
                                    },
                                );
                            }
                            cx.notify();
                        })),
                    )
                });
            content = content
                .child(device)
                .child(
                    row()
                        .gap(px(6.))
                        .w_full()
                        .px(px(3.))
                        .py(px(3.))
                        .child(grow().child(TextField::search(field)))
                        .child(
                            choice("eq-import-headphone", tr("导入"), "upload", i, false)
                                .on_click(cx.listener(|s, _, w, cx| s.import_curve(w, cx))),
                        ),
                )
                .child(
                    row()
                        .control("eq-no-correction")
                        .h(px(30.))
                        .px(px(8.))
                        .rounded(px(6.))
                        .hover(move |d| d.bg(rgb(i.bg)))
                        .cursor_pointer()
                        .child(text(tr("不使用耳机校正"), 13., i.ink))
                        .child(grow())
                        .when(c.headphone.is_none(), |r| {
                            r.child(glyph("check", 15., i.accent))
                        })
                        .on_click(cx.listener(|s, _, _, cx| s.tune(cx, |eq| eq.choose(None)))),
                );
            for n in &eq.session.recent {
                if n.to_lowercase().contains(&q) {
                    names.push(n)
                }
            }
            names.extend(
                eq.headphones
                    .keys()
                    .filter(|n| !eq.session.recent.contains(n) && n.to_lowercase().contains(&q)),
            );
        } else {
            names.extend(eq.saved.keys())
        }
        if names.is_empty() {
            return content.child(
                text(
                    if !headphone {
                        tr("调整曲线后，点击“保存预设”即可在这里切换。")
                    } else if eq.headphones.is_empty() {
                        tr("导入 AutoEq 的 ParametricEQ.txt，耳机校正会与个人调音叠加。")
                    } else {
                        tr("没有匹配的预设")
                    },
                    13.,
                    i.sub,
                )
                .px(px(8.))
                .py(px(8.)),
            );
        }
        let mut recent = false;
        let mut rest = false;
        for (n, key) in names.into_iter().enumerate() {
            let used = headphone && eq.session.recent.contains(key);
            if used && !recent {
                content = content.child(text(tr("最近使用"), 12., i.sub).px(px(8.)));
                recent = true
            }
            if headphone && !used && !rest {
                content = content.child(text(tr("已导入"), 12., i.sub).px(px(8.)));
                rest = true
            }
            let selected = if headphone {
                c.headphone.as_ref() == Some(key)
            } else {
                c.personal == eq.saved[key] && c.enabled
            };
            let pick = key.clone();
            let share = key.clone();
            let remove = key.clone();
            let id = if headphone { "correction" } else { "custom" };
            let entry = row()
                .w_full()
                .h(px(34.))
                .flex_shrink_0()
                .rounded(px(6.))
                .bg(rgb(if selected { i.tint } else { i.card }))
                .child(
                    row()
                        .control(format!("{id}-{n}"))
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .cursor_pointer()
                        .px(px(8.))
                        .gap(px(8.))
                        .rounded(px(6.))
                        .hover(move |d| d.bg(rgb(if selected { i.tint } else { i.bg })))
                        .child(
                            text(key.clone(), 13., if selected { i.accent } else { i.ink })
                                .truncate(),
                        )
                        .child(grow())
                        .when(selected, |r| r.child(glyph("check", 15., i.accent)))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.tune(cx, |e| {
                                if headphone {
                                    e.choose(Some(pick.clone()))
                                } else if let Some(curve) = e.saved.get(&pick) {
                                    e.session.current.enabled = true;
                                    e.session.current.personal = curve.clone();
                                }
                            })
                        })),
                )
                .child(
                    tool(format!("share-{id}-{n}"), "download", tr("导出音效预设"), i).on_click(
                        cx.listener(move |s, _, w, cx| {
                            let curves = if headphone {
                                &s.c.eq.headphones
                            } else {
                                &s.c.eq.saved
                            };
                            if let Some(curve) = curves.get(&share) {
                                s.share_curve(
                                    Preset::new(share.clone(), headphone, curve.clone()),
                                    w,
                                    cx,
                                )
                            }
                        }),
                    ),
                )
                .child(
                    tool(format!("remove-{id}-{n}"), "trash", tr("删除预设"), i).on_click(
                        cx.listener(move |s, _, w, cx| {
                            s.remove_curve(remove.clone(), headphone, w, cx)
                        }),
                    ),
                );
            content = content.child(entry);
        }
        content
    }
}
