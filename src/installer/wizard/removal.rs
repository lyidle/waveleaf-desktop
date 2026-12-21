//! A confirmation holds the original instance, never a process name.
//! Dropping the one-shot delay on cancel keeps a later prompt independent.
use super::*;
use component::{Disableable, checkbox::Checkbox};
use std::time::Duration;

impl Wizard {
    pub(super) fn removal(&self, i: Ink, cx: &Cx) -> Div {
        let selected = self.selection;
        let label_width = if crate::i18n::tag().starts_with("zh") {
            108.
        } else {
            154.
        };
        let system = if cfg!(windows) {
            tr("快捷方式、登录启动和卸载登记")
        } else {
            tr("桌面快捷方式和登录启动")
        };
        let option = |id: &'static str, title: &'static str, detail: &'static str| {
            Checkbox::new(id)
                .w_full()
                .accessibility_label(format!("{title} · {detail}"))
                .child(
                    row()
                        .w_full()
                        .items_start()
                        .gap(px(12.))
                        .child(
                            strong(title, 15., i.ink)
                                .w(px(label_width))
                                .flex_shrink_0()
                                .line_height(px(20.)),
                        )
                        .child(
                            label(detail, 14., i.sub)
                                .flex_1()
                                .min_w_0()
                                .line_height(px(20.)),
                        ),
                )
        };
        let (note, color) = if selected.data {
            (
                tr("音乐、歌词和封面会保留。删除的应用数据无法恢复。"),
                i.red,
            )
        } else {
            (tr("音乐、歌词和封面会保留。"), i.sub)
        };
        panel(i)
            .gap(px(19.))
            .child(strong(tr("选择要移除的内容"), 18., i.ink))
            .child(
                option("remove-program", tr("程序文件"), tr("主程序和卸载工具"))
                    .checked(selected.program)
                    .on_change(cx.listener(|s, checked, _, cx| {
                        s.selection.set_program(*checked);
                        s.error = None;
                        cx.notify();
                    })),
            )
            .child(
                option("remove-system", tr("系统集成"), system)
                    .checked(selected.system)
                    .disabled(selected.program)
                    .on_change(cx.listener(|s, checked, _, cx| {
                        s.selection.system = s.selection.program || *checked;
                        s.error = None;
                        cx.notify();
                    })),
            )
            .child(
                option(
                    "remove-data",
                    tr("应用数据"),
                    tr("设置、收藏、播放记录和音乐索引"),
                )
                .checked(selected.data)
                .on_change(cx.listener(|s, checked, _, cx| {
                    s.selection.data = *checked;
                    s.error = None;
                    cx.notify();
                })),
            )
            .child(
                label(note, 14., color)
                    .line_height(px(20.))
                    .border_t_1()
                    .border_color(rgb(i.border))
                    .pt(px(14.)),
            )
    }

    pub(super) fn show_running(&mut self, cx: &mut Cx) {
        self.step = Step::Running;
        self.force_delay = Some(cx.spawn(async move |view, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(450))
                .await;
            let _ = view.update(cx, |s, cx| {
                s.force_delay = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn running_prompt(&self, i: Ink) -> Div {
        let exit = if cfg!(windows) {
            tr("请先保存更改，在系统托盘中选择「退出听澜」。")
        } else {
            tr("请先保存更改，在菜单栏中选择「退出听澜」。")
        };
        let warning = if self.remove {
            tr("强制关闭会中断播放，未保存的更改可能丢失。退出后将继续清理所选项目。")
        } else {
            tr("强制关闭会中断播放，未保存的更改可能丢失。退出后将继续升级听澜。")
        };
        panel(i)
            .child(strong(tr("听澜仍在运行"), 20., i.ink))
            .child(label(exit, 15., i.sub).line_height(px(22.)))
            .child(label(warning, 14., i.red).line_height(px(21.)))
    }

    pub(super) fn running_actions(&self, actions: Div, i: Ink, cx: &Cx) -> Div {
        let danger = Ink { accent: i.red, ..i };
        let force = button("force-close", tr("强制关闭并继续"), "power", danger, true);
        let force = if self.force_delay.is_some() {
            force.opacity(0.45).cursor_default()
        } else {
            force
                .tab_index(0)
                .focus_visible(move |v| v.border_2().border_color(rgb(i.ink)))
                .on_click(cx.listener(|s, event, w, cx| {
                    if s.step == Step::Running
                        && s.force_delay.is_none()
                        && !matches!(event, ClickEvent::Mouse(e) if e.down.click_count > 1)
                        && let Some(instance) = s.instance.take()
                    {
                        s.await_exit(Some(instance), w, cx);
                    }
                }))
        };
        actions
            .child(grow())
            .child(
                button("cancel-close", tr("取消"), "x", i, false)
                    .tab_index(0)
                    .focus_visible(move |v| v.border_color(rgb(i.accent)))
                    .on_click(cx.listener(|s, _, _, cx| {
                        if s.step == Step::Running {
                            s.force_delay = None;
                            s.instance = None;
                            s.error = None;
                            s.step = s.confirmation_origin();
                            cx.notify();
                        }
                    })),
            )
            .child(force)
    }

    pub(super) fn check_running(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.step != self.confirmation_origin() {
            return;
        }
        self.instance = None;
        self.await_exit(None, w, cx);
    }

    fn confirmation_origin(&self) -> Step {
        if self.remove {
            Step::Remove
        } else {
            Step::Installed
        }
    }

    fn await_exit(&mut self, confirmed: Option<running::Instance>, w: &mut Window, cx: &mut Cx) {
        if preview_mode() {
            return;
        }
        let target = if self.remove {
            None
        } else if let Some(item) = self.upgrade_candidate() {
            Some(item.clone())
        } else {
            return;
        };
        if self.remove && !self.selection.valid() {
            self.error = Some(tr("请选择要清理的项目").into());
            cx.notify();
            return;
        }
        self.error = None;
        self.step = if confirmed.is_some() {
            Step::Closing
        } else {
            Step::CheckingExit
        };
        cx.notify();
        cx.spawn_in(w, async move |view, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if let Some(item) = &target {
                        maintenance::check_target(item, confirmed.is_some())
                            .map_err(|error| Some(error.to_string()))?;
                    }
                    if let Some(instance) = confirmed {
                        instance.force_close().map_err(|_| None)?;
                    }
                    match target {
                        Some(item) => running::at(&item.dir),
                        None => running::current(),
                    }
                    .map_err(|_| None)
                })
                .await;
            let _ = view.update_in(cx, |s, w, cx| {
                if !matches!(s.step, Step::CheckingExit | Step::Closing) {
                    return;
                }
                match result {
                    Ok(None) => s.deploy(w, cx),
                    Ok(Some(instance)) => {
                        if s.step == Step::Closing {
                            s.error = Some(tr("再次检测到听澜正在运行，请重新确认。").into());
                        }
                        s.instance = Some(instance);
                        s.show_running(cx);
                    }
                    Err(Some(message)) => {
                        s.error = Some(message);
                        s.step = s.confirmation_origin();
                    }
                    Err(None) => {
                        // Process identity and OS diagnostics are not localized UI text.
                        s.error = Some(
                            if !s.remove {
                                tr("无法确认听澜已退出，未进行升级。请正常退出后重试。")
                            } else if s.step == Step::Closing {
                                tr("无法确认听澜已关闭，未清理任何项目。请正常退出后重试。")
                            } else {
                                tr("无法核实听澜的运行状态，未清理任何项目。请正常退出后重试。")
                            }
                            .into(),
                        );
                        s.step = s.confirmation_origin();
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
    use super::{Duration, Install, Removal, Step, Wizard, storage};
    use gpui_kit::{AppContext, TestAppContext, base::Root, px, size};

    #[gpui_kit::test]
    fn removal_delays_force_and_preserves_choices_on_cancel(cx: &mut TestAppContext) {
        let scratch = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
        let root = storage::normal_path(scratch.path()).unwrap();
        let dir = root.join("听澜 Player").join("Waveleaf");
        let data = root.join("Waveleaf Data");
        let spec = Install {
            dir: dir.clone(),
            data: Some(data.clone()),
            desktop: false,
            menu: false,
        };
        cx.update(gpui_kit::init);
        let mut subject = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let view =
                cx.new(|cx| Wizard::new(spec, data.clone(), Default::default(), true, 0, w, cx));
            subject = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = subject.unwrap();
        cx.update(|w, _| w.activate_window());
        cx.simulate_resize(size(px(714.), px(539.)));
        cx.simulate_scale_factor_change(1.5);
        cx.run_until_parked();
        assert!(cx.debug_bounds("program").is_none() && cx.debug_bounds("data").is_none());
        let selected = Removal {
            program: false,
            system: false,
            data: true,
        };
        cx.update(|_, cx| {
            view.update(cx, |s, cx| {
                s.selection = selected;
                s.show_running(cx);
            });
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("proceed").is_none());
        assert!(cx.debug_bounds("program").is_none());
        let force = cx.debug_bounds("force-close").unwrap();
        let cancel = cx.debug_bounds("cancel-close").unwrap();
        assert!(cancel.right() < force.left() && force.right() > px(670.));
        cx.simulate_click(force.center(), Default::default());
        cx.executor().advance_clock(Duration::from_millis(400));
        cx.run_until_parked();
        view.read_with(cx, |s, _| {
            assert!(s.step == Step::Running && s.force_delay.is_some())
        });
        // Cancel and reenter before the original timer would have expired.
        cx.simulate_click(cancel.center(), Default::default());
        cx.update(|_, cx| {
            view.update(cx, |s, cx| {
                assert!(s.step == Step::Remove && s.force_delay.is_none());
                assert_eq!(s.selection, selected);
                s.show_running(cx);
            });
        });
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(400));
        cx.run_until_parked();
        view.read_with(cx, |s, _| assert!(s.force_delay.is_some()));
        cx.executor().advance_clock(Duration::from_millis(60));
        cx.run_until_parked();
        view.read_with(cx, |s, _| assert!(s.force_delay.is_none()));
        // No test process or synthetic token. A click without an identity must not act.
        cx.simulate_click(force.center(), Default::default());
        view.read_with(cx, |s, _| {
            assert!(s.step == Step::Running && s.instance.is_none())
        });
        cx.simulate_click(cancel.center(), Default::default());
        view.read_with(cx, |s, _| {
            assert!(s.step == Step::Remove);
            assert_eq!(s.selection, selected);
        });
        assert!(!dir.exists() && !data.exists());
    }
}
