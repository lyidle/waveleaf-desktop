mod typefaces;
pub(super) use typefaces::FontTarget;
mod captions;
mod navigation;
pub(super) mod plugins;
pub(super) use captions::CaptionSettings;
mod storage;
mod transfer;
use super::*;
use crate::domain::transfer::Part;
use crate::platform::login::{self, Login};
use gpui_kit::base::A11yDisabledExt;
use gpui_kit::component::{input::InputState, scroll::ScrollableElement};
use std::path::{Path, PathBuf};
pub(super) use storage::Space;

fn profile_target(text: &str) -> Result<PathBuf> {
    let path = path_field::parse(text)?;
    ensure!(
        path.is_dir() && !path.is_symlink(),
        tr("请选择一个空文件夹，原数据将保留")
    );
    crate::storage::normal_path(&path)
}

impl Center {
    fn choose_login(&mut self, next: Login, cx: &mut Cx) {
        if self.setting_busy {
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            self.failed(
                crate::storage::diagnostics::Event::Error,
                tr("程序路径不可用").into(),
            );
            cx.notify();
            return;
        };
        let previous = self.c.login_for(&exe);
        if previous == next {
            return;
        }
        self.setting_busy = true;
        self.notice = None;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let path = exe.clone();
            let result = cx
                .background_executor()
                .spawn(async move { login::apply(&path, previous, next) })
                .await;
            let mut changed = result.is_ok();
            let _ = view.update(cx, |s, cx| {
                s.setting_busy = false;
                match result {
                    Ok(()) => {
                        // Keep changes made during the background OS operation.
                        let mut c = s.c.clone();
                        c.set_login(&exe, next);
                        changed = !s.commit(c);
                    }
                    Err(e) => s.report(Err(e), ""),
                }
                cx.notify();
            });
            if changed {
                let rollback = cx
                    .background_executor()
                    .spawn(async move { login::apply(&exe, next, previous) })
                    .await;
                if let Err(e) = rollback {
                    let _ = view.update(cx, |s, cx| {
                        s.report(Err(e), "");
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn choose_output(&mut self, name: &str, cx: &mut Cx) {
        // The worker acknowledges only after both the output and the decoder
        // are ready. A failed selection never overwrites the saved device.
        self.notice = None;
        self.transport.select_device(name.to_owned());
        cx.notify();
    }

    pub(super) fn profile_input(path: &Path, w: &mut Window, cx: &mut Cx) -> Entity<InputState> {
        let input = path_field::new(path, w, cx);
        cx.subscribe_in(
            &input,
            w,
            |_, field, event: &InputEvent, w, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => w.focus_next(cx),
                InputEvent::Blur => {
                    if let Ok(path) = profile_target(&field.read(cx).value()) {
                        path_field::set(field, &path, w, cx);
                        cx.notify();
                    }
                }
                InputEvent::Focus => {}
            },
        )
        .detach();
        input
    }

    fn change_location(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.selection.working() || self.library.busy || self.setting_busy {
            self.problem("正在处理数据，请稍后重试");
            cx.notify();
            return;
        }
        let path = match profile_target(&self.profile.read(cx).value()) {
            Ok(path) => path,
            Err(e) => {
                self.report(Err(e), "");
                cx.notify();
                return;
            }
        };
        path_field::set(&self.profile, &path, w, cx);
        self.notice = None;
        cx.notify();
        if path == self.db.root {
            return;
        }
        ask(
            tr("更改数据目录"),
            tf(
                "将设置和索引复制到 {0}。音乐文件和原数据保留在原处。",
                &[&path.display()],
            ),
            w,
            cx,
            move |s, w, cx| {
                if s.selection.working() || s.library.busy || s.setting_busy || s.space.working {
                    s.problem("正在处理数据，请稍后重试");
                    return;
                }
                let result = (|| {
                    ensure!(
                        profile_target(&s.profile.read(cx).value())? == path,
                        tr("数据目录无效")
                    );
                    s.db.relocate(&s.c, &path)
                })();
                if result.is_ok() {
                    s.db.mark_running();
                    path_field::set(&s.profile, &s.db.root, w, cx);
                }
                s.report(result, tr("已切换数据目录"));
            },
        );
    }

    fn location_panel(&self, cx: &Cx) -> Div {
        let i = self.i;
        let value = self.profile.read(cx).value();
        let dirty = value.as_str() != self.db.root.to_string_lossy();
        let issue = path_field::parse(&value).err();
        let enabled = dirty && issue.is_none();
        let mut heading = row()
            .gap(px(8.))
            .child(glyph("hard-drive", 17., i.accent))
            .child(title(tr("数据目录"), 16., i.ink))
            .child(text("*", 15., i.red))
            .child(grow());
        if dirty {
            heading = heading.child(
                tool("restore-root", "rotate-ccw", tr("恢复当前位置"), i)
                    .tab_index(0)
                    .focus_visible(move |v| v.bg(rgb(i.tint)))
                    .on_click(cx.listener(|s, _, w, cx| {
                        path_field::set(&s.profile, &s.db.root, w, cx);
                        s.notice = None;
                        cx.notify();
                    })),
            );
        }
        heading = heading
            .child(
                tool("copy-root", "copy", tr("复制当前数据目录路径"), i)
                    .tab_index(0)
                    .focus_visible(move |v| v.bg(rgb(i.tint)))
                    .on_click(cx.listener(|s, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(
                            s.db.root.display().to_string(),
                        ));
                        s.report(Ok(()), tr("已复制数据目录路径"));
                        cx.notify();
                    })),
            )
            .child(
                tool("open-root", "folder-open", tr("打开当前数据目录"), i)
                    .tab_index(0)
                    .focus_visible(move |v| v.bg(rgb(i.tint)))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.report(crate::platform::reveal(&s.db.root, true), "");
                        cx.notify();
                    })),
            );
        let choose = path_field::choose("change-root", i).on_click(cx.listener(|s, _, w, cx| {
            path_field::picker(tr("请选择一个空文件夹，原数据将保留"), &s.profile, cx).pick(
                w,
                cx,
                |s, dir, w, cx| {
                    let result = profile_target(&dir.to_string_lossy()).map(|path| {
                        path_field::set(&s.profile, &path, w, cx);
                    });
                    s.report(result, "");
                    cx.notify();
                },
            );
        }));
        let apply = button("apply-root", tr("应用"), "check", i, enabled);
        let apply = if enabled {
            apply
                .tab_index(0)
                .focus_visible(move |v| v.border_2().border_color(rgb(i.ink)))
                .on_click(cx.listener(|s, _, w, cx| s.change_location(w, cx)))
        } else {
            apply.opacity(0.55).cursor_default()
        };
        col()
            .gap(px(14.))
            .child(
                panel(i)
                    .p(px(18.))
                    .gap(px(12.))
                    .child(heading)
                    .child(
                        row()
                            .w_full()
                            .gap(px(9.))
                            .child(path_field::field(
                                "profile",
                                tr("数据目录"),
                                &self.profile,
                                false,
                                issue.as_ref().map(|_| i.red),
                            ))
                            .child(choose)
                            .child(apply.a11y_disabled(!enabled)),
                    )
                    .children(issue.map(|e| {
                        text(crate::i18n::user_error(&e), 12., i.red).control("error-profile")
                    }))
                    .child(self.folder_row(
                        tr("运行日志位置"),
                        self.db.root.join("logs"),
                        "logs".into(),
                        None,
                        cx,
                    )),
            )
            .child(self.folders_panel(cx))
    }

    pub(super) fn device_options(&self, i: Ink, cx: &Cx) -> Div {
        let mut output = col().w_full().gap(px(4.)).flex_shrink_0();
        let devices = self.transport.devices.as_ref();
        let mut names = vec![String::new()];
        if let Some(devices) = devices {
            names.extend(devices.list.iter().cloned());
        }
        if !names.contains(&self.c.output) {
            names.push(self.c.output.clone());
        }
        for name in names {
            let active = name == self.c.output;
            let label = if name.is_empty() {
                match devices.map(|d| &d.default).filter(|n| !n.is_empty()) {
                    Some(system) => format!("{}  ·  {system}", tr("系统默认")),
                    None => tr("系统默认").to_owned(),
                }
            } else {
                name.clone()
            };
            let fg = if active { i.accent } else { i.ink };
            output = output.child(
                clickable(
                    format!("device-{name}"),
                    if active { i.tint } else { i.card },
                    i.tint,
                )
                .w_full()
                .h(px(37.))
                .flex_shrink_0()
                .gap(px(10.))
                .px(px(12.))
                .child(glyph(
                    if active { "circle-check" } else { "headphones" },
                    16.,
                    fg,
                ))
                .child(text(label, 14., fg).min_w_0().flex_1().truncate())
                .on_click(cx.listener(move |s, _, _, cx| s.choose_output(&name, cx))),
            );
        }
        output
    }
    pub(super) fn general(&self, cx: &Cx) -> Div {
        let i = self.i;
        let selected = std::env::current_exe()
            .map(|exe| self.c.login_for(&exe))
            .unwrap_or_default();
        let target = cx.weak_entity();
        let starts = panel(i).child(
            login_choices_enabled(selected, i, !self.setting_busy, move |mode, cx| {
                let _ = target.update(cx, |s, cx| s.choose_login(mode, cx));
            })
            .when(self.setting_busy, |d| d.opacity(0.55)),
        );
        let minimize = self.c.minimize_to_tray;
        let close = panel(i).child(
            switch_hit("close-to-tray")
                .w_full()
                .justify_between()
                .gap(px(12.))
                .child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(5.))
                        .child(title(lifecycle::setting(), 16., i.ink))
                        .child(text(lifecycle::hint(minimize), 13., i.sub)),
                )
                .child(toggle(minimize == Some(true), i))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.remember_close(minimize != Some(true), cx);
                })),
        );
        use crate::domain::config::MotionMode;
        let mut animations = segments("motion-policy", i).w(px(316.));
        for (mode, id, name, glyph) in [
            (
                MotionMode::System,
                "motion-system",
                tr("跟随系统"),
                "monitor",
            ),
            (MotionMode::On, "motion-on", tr("开启"), "check"),
            (MotionMode::Off, "motion-off", tr("关闭"), "x"),
        ] {
            let active = self.c.motion_mode == mode;
            animations = animations.item(
                active,
                choice(id, name, glyph, i, active)
                    .flex_1()
                    .h(px(36.))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if active {
                            return;
                        }
                        s.preference(cx, |c| c.motion_mode = mode);
                        s.c.motion_mode.apply(cx);
                    })),
            );
        }
        let actions = self.c.single_click_open;
        let mut opening = panel(i)
            .gap(px(8.))
            .child(title(tr("列表打开方式"), 16., i.ink));
        for (key, label, current) in [
            ("tracks", tr("歌曲与播放队列"), actions.tracks),
            ("lists", tr("歌单与文件夹"), actions.lists),
            ("cards", tr("艺术家与专辑"), actions.cards),
        ] {
            let mut clicks =
                segments(SharedString::from(format!("open-action-{key}")), i).aria_label(label);
            for (suffix, text, single) in
                [("double", tr("双击"), false), ("single", tr("单击"), true)]
            {
                let active = current == single;
                clicks = clicks.item(
                    active,
                    choice(format!("open-{key}-{suffix}"), text, "", i, active)
                        .min_w(px(68.))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if !active {
                                s.library.picked = None;
                                s.preference(cx, |c| match key {
                                    "tracks" => c.single_click_open.tracks = single,
                                    "lists" => c.single_click_open.lists = single,
                                    _ => c.single_click_open.cards = single,
                                });
                            }
                        })),
                );
            }
            opening = opening.child(
                row()
                    .gap(px(12.))
                    .child(text(label, 14., i.ink).min_w_0().truncate())
                    .child(grow())
                    .child(clicks),
            );
        }
        let mut output = panel(i).gap(px(4.)).child(
            row()
                .mb(px(3.))
                .child(title(tr("播放设备"), 16., i.ink))
                .child(grow())
                .child(
                    tool("refresh-devices", "refresh-cw", tr("刷新设备"), i)
                        .on_click(cx.listener(|s, _, _, _| s.transport.refresh_devices())),
                ),
        );
        output = output.child(self.device_options(i, cx));
        col()
            .size_full()
            .gap(px(9.))
            .child(
                self.head(tr("常规设置"), tr("调整列表操作、界面动效、播放设备和启动选项。"))
                    .child(self.transfer_actions(Part::General, i, cx)),
            )
            .child(
                col()
                    .id("general-settings")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(
                        col()
                            .gap(px(13.))
                            .pr(px(RAIL + 7.))
                            .child(opening)
                            .child(panel(i).child(self.font_selector(FontTarget::Interface, i, cx)))
                            .child(panel(i).child(
                                row().gap(px(12.))
                                    .child(col().flex_1().min_w_0().gap(px(5.))
                                        .child(title(tr("界面动效"),16.,i.ink))
                                        .child(text(tr("控制菜单和播放页的过渡，以及桌面歌词的悬浮和换句动效。"),13.,i.sub)))
                                    .child(animations)
                            ))
                            .child(output)
                            .child(starts)
                            .child(close)
                            ,
                    ),
            )
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::{Center, Page, Store};
    use gpui_kit::{
        AppContext, ClipboardItem, TestAppContext, base::Root, component::WindowExt, px, size,
    };
    use std::fs;

    #[gpui_kit::test]
    fn profile_draft_waits_for_apply_and_confirmation(cx: &mut TestAppContext) {
        let tmp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
        let (db, cfg) = Store::open(tmp.path().join("current")).unwrap();
        let current = db.root.clone();
        let next = current.with_file_name("新 位置");
        fs::create_dir(&next).unwrap();
        cx.update(gpui_kit::init);
        let mut subject = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| {
                let mut s = Center::new(db, cfg, w, cx);
                // Keep the panel still without requesting the user's audio devices.
                s.page = Page::Storage;
                s
            });
            subject = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = subject.unwrap();
        cx.simulate_resize(size(px(920.), px(780.)));
        cx.simulate_scale_factor_change(2.);
        cx.update(|w, cx| {
            w.activate_window();
            assert_eq!(
                view.read(cx).profile.read(cx).value().as_str(),
                current.to_string_lossy()
            );
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("export-settings").is_some());
        let location = cx.debug_bounds("location-tab").unwrap();
        cx.simulate_click(location.center(), Default::default());
        cx.run_until_parked();
        let input = cx.debug_bounds("profile").unwrap();
        cx.simulate_click(input.center(), Default::default());
        cx.write_to_clipboard(ClipboardItem::new_string(next.display().to_string()));
        cx.simulate_keystrokes(if cfg!(target_os = "macos") {
            "cmd-a cmd-v"
        } else {
            "ctrl-a ctrl-v"
        });
        cx.update(|w, cx| {
            assert_eq!(
                view.read(cx).profile.read(cx).value().as_str(),
                next.to_string_lossy()
            );
            assert!(!w.has_active_dialog(cx));
        });
        let choose = cx.debug_bounds("change-root").unwrap();
        let apply = cx.debug_bounds("apply-root").unwrap();
        assert!(input.right() < choose.left() && choose.right() < apply.left());
        cx.simulate_click(apply.center(), Default::default());
        cx.update(|w, cx| {
            assert!(w.has_active_dialog(cx));
            w.close_dialog(cx);
            assert_eq!(view.read(cx).db.root, current);
        });
        assert!(!current.join(".waveleaf-location.json").exists());
        assert!(fs::read_dir(next).unwrap().next().is_none());
    }
}
