//! Only the completed scan can enable a fresh install. A manually discovered
//! copy also participates in subsequent scans, even without OS registration.
use super::*;
use crate::installer::discovery::Existing;
use component::input::InputState;

pub(super) struct Located {
    item: Existing,
    path: Entity<InputState>,
}

impl Wizard {
    pub(super) fn detect_installations(&mut self, w: &mut Window, cx: &mut Cx) {
        if preview_mode() || self.remove {
            return;
        }
        let known: Vec<_> = self
            .existing
            .iter()
            .map(|entry| entry.item.dir.clone())
            .collect();
        self.step = Step::Scanning;
        self.error = None;
        cx.notify();
        cx.spawn_in(w, async move |view, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    let mut found = discovery::scan();
                    for dir in known {
                        if !found.iter().any(|item| item.dir == dir)
                            && let Some(item) = discovery::at(&dir)
                        {
                            found.push(item);
                        }
                    }
                    found
                })
                .await;
            let _ = view.update_in(cx, |s, w, cx| {
                if s.step == Step::Scanning {
                    s.show_installations(found, w, cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn show_installations(&mut self, found: Vec<Existing>, w: &mut Window, cx: &mut Cx) {
        self.existing = found
            .into_iter()
            .map(|item| Located {
                path: path_field::new(&item.dir, w, cx),
                item,
            })
            .collect();
        self.step = if self.existing.is_empty() {
            Step::Welcome
        } else {
            Step::Installed
        };
        self.error = None;
        cx.notify();
    }

    pub(super) fn upgrade_candidate(&self) -> Option<&Existing> {
        match self.existing.as_slice() {
            [entry] if maintenance::newer(&entry.item.version) => Some(&entry.item),
            _ => None,
        }
    }

    pub(super) fn installations(&self, i: Ink, cx: &Cx) -> Div {
        let upgrade = self.upgrade_candidate().is_some();
        let title = if upgrade {
            tr("可以升级听澜")
        } else {
            tr("检测到已安装的听澜")
        };
        let note = if upgrade {
            tr("将在原位置升级，保留设置和音乐库。请先退出听澜。").to_owned()
        } else if self.existing.len() > 1 {
            tr("检测到多份安装，无法安全升级。请只保留一份安装后重新检测。").to_owned()
        } else {
            let tool = if cfg!(windows) {
                "Uninstall.exe"
            } else {
                "Uninstall.app"
            };
            tf(
                "不能重复安装、降级或升级不兼容的版本。如需重装，请先运行 {0} 卸载。",
                &[&tool],
            )
        };
        let mut card = panel(i)
            .child(strong(title, 19., i.ink))
            .child(label(note, 14., i.sub).line_height(px(20.)));
        for (index, entry) in self.existing.iter().enumerate() {
            let version = if upgrade {
                tf("版本 {0} → {1}", &[&entry.item.version, &VERSION])
            } else {
                tf("版本 {0}", &[&entry.item.version])
            };
            card = card
                .child(div().w_full().h(px(1.)).bg(rgb(i.border)))
                .child(
                    col()
                        .gap(px(5.))
                        .child(strong(version.clone(), 15., i.ink))
                        .child(
                            row()
                                .id(("installation", index))
                                .w_full()
                                .gap(px(9.))
                                .child(path_field::field(
                                    "installed-path",
                                    tr("程序位置"),
                                    &entry.path,
                                    true,
                                    None,
                                ))
                                .child(Self::open_directory(
                                    format!("open-installed-{index}"),
                                    &version,
                                    &entry.item.dir,
                                    i,
                                    cx,
                                )),
                        ),
                );
        }
        card
    }

    pub(super) fn installation_actions(&self, actions: Div, i: Ink, cx: &Cx) -> Div {
        let mut actions = actions.child(grow());
        if self.step == Step::Scanning {
            actions = actions.child(label(tr("正在检测已安装的听澜…"), 14., i.sub));
        }
        actions = actions.child(
            button("back", tr("取消"), "x", i, false)
                .tab_index(0)
                .focus_visible(move |v| v.border_color(rgb(i.accent)))
                .on_click(cx.listener(|s, _, w, _| {
                    if !s.locked() {
                        w.remove_window();
                    }
                })),
        );
        if self.step == Step::Installed {
            let upgrade = self.upgrade_candidate().is_some();
            let (id, text) = if upgrade {
                ("upgrade", tr("升级"))
            } else {
                ("rescan", tr("重新检测"))
            };
            actions = actions.child(
                button(
                    id,
                    text,
                    if upgrade { "refresh-cw" } else { "search" },
                    i,
                    true,
                )
                .tab_index(0)
                .focus_visible(move |v| v.border_2().border_color(rgb(i.ink)))
                .on_click(cx.listener(move |s, _, w, cx| {
                    if s.step != Step::Installed {
                        return;
                    }
                    if upgrade {
                        s.check_running(w, cx);
                    } else {
                        s.detect_installations(w, cx);
                    }
                })),
            );
        }
        actions
    }

    pub(super) fn check_destination(&mut self, w: &mut Window, cx: &mut Cx) {
        let install = self.step == Step::Integration;
        let spec = self.spec.clone();
        let displayed = self.displayed_data.clone();
        self.step = Step::Checking;
        cx.notify();
        cx.spawn_in(w, async move |view, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    // A manually selected installation may not be registered.
                    if !preview_mode()
                        && let Some(item) = discovery::at(&spec.dir)
                    {
                        return Ok(Some(item));
                    }
                    Self::check_locations(&spec, &displayed)?;
                    Ok::<_, anyhow::Error>(None)
                })
                .await;
            let _ = view.update_in(cx, |s, w, cx| {
                if s.step != Step::Checking || s.remove {
                    return;
                }
                match result {
                    Ok(Some(item)) => s.show_installations(vec![item], w, cx),
                    Ok(None) if install => s.deploy(w, cx),
                    Ok(None) => s.step = Step::Integration,
                    Err(e) => {
                        s.step = Step::Options;
                        s.error = Some(crate::i18n::user_error(&e));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::{Existing, Install, Path, Step, VERSION, Wizard};
    use gpui_kit::{AppContext, TestAppContext, base::Root, px, size};

    #[gpui_kit::test]
    fn only_a_single_older_copy_offers_upgrade_and_cancel_keeps_it(cx: &mut TestAppContext) {
        // Render only. Never start discovery, check processes, or run maintenance.
        let root = Path::new(env!("OUT_DIR")).join("模拟 安装");
        let dir = root.join("Waveleaf");
        let old = Existing {
            dir: dir.clone(),
            version: "0.0.1".into(),
        };
        let data = root.join("Waveleaf Data");
        let spec = Install {
            dir,
            data: Some(data.clone()),
            desktop: false,
            menu: false,
        };
        cx.update(gpui_kit::init);
        let mut subject = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| Wizard::new(spec, data, Default::default(), false, 0, w, cx));
            subject = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = subject.unwrap();
        cx.update(|w, _| w.activate_window());
        cx.simulate_resize(size(px(714.), px(539.)));
        cx.simulate_scale_factor_change(1.5);
        cx.run_until_parked();
        assert!(cx.debug_bounds("proceed").is_none());
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                s.submit(w, cx);
                assert!(s.step == Step::Scanning);
                for version in [VERSION, "500.0.1", "unrecognized"] {
                    s.show_installations(
                        vec![Existing {
                            version: version.into(),
                            ..old.clone()
                        }],
                        w,
                        cx,
                    );
                    s.submit(w, cx);
                    assert!(s.step == Step::Installed && s.upgrade_candidate().is_none());
                }
                let other = Existing {
                    dir: root.join("Other/Waveleaf"),
                    ..old.clone()
                };
                s.show_installations(vec![old.clone(), other], w, cx);
                assert!(s.upgrade_candidate().is_none());
            });
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("rescan").is_some());
        assert!(cx.debug_bounds("upgrade").is_none() && cx.debug_bounds("proceed").is_none());
        cx.update(|w, cx| view.update(cx, |s, cx| s.show_installations(vec![old.clone()], w, cx)));
        cx.run_until_parked();
        assert!(cx.debug_bounds("upgrade").is_some() && cx.debug_bounds("proceed").is_none());
        let field = cx.debug_bounds("installed-path").unwrap();
        cx.simulate_click(field.center(), Default::default());
        cx.simulate_keystrokes(if cfg!(target_os = "macos") {
            "cmd-a cmd-c"
        } else {
            "ctrl-a ctrl-c"
        });
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().unwrap(),
            old.dir.to_string_lossy()
        );
        cx.update(|_, cx| {
            view.update(cx, |s, cx| {
                assert!(s.existing[0].path.read(cx).presentation().is_readonly());
                s.show_running(cx);
            })
        });
        cx.run_until_parked();
        view.read_with(cx, |s, _| assert!(!s.remove && s.force_delay.is_some()));
        assert!(cx.debug_bounds("installed-path").is_none());
        let cancel = cx.debug_bounds("cancel-close").unwrap();
        cx.simulate_click(cancel.center(), Default::default());
        view.read_with(cx, |s, _| {
            assert!(s.step == Step::Installed && s.instance.is_none() && s.force_delay.is_none());
            assert_eq!(s.upgrade_candidate(), Some(&old));
        });
        cx.update(|w, cx| view.update(cx, |s, cx| s.show_installations(Vec::new(), w, cx)));
        cx.run_until_parked();
        assert!(cx.debug_bounds("proceed").is_some());
    }
}
