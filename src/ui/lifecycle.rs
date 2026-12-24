use super::*;

#[derive(Clone, Copy)]
pub(super) enum Action {
    Open,
    Previous,
    Play,
    Next,
    Mute,
    DesktopLyrics,
    LockLyrics,
    Settings,
    About,
    Exit,
}

pub(super) fn name() -> &'static str {
    tr(NAME)
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct MenuState {
    pub playing: bool,
    pub muted: bool,
    pub has_track: bool,
    pub desktop: bool,
    pub lyrics_locked: bool,
}

impl MenuState {
    fn read(s: &Center) -> Self {
        Self {
            playing: s.transport.playing(),
            muted: s.volume() == 0,
            has_track: s.transport.current.is_some(),
            desktop: s.desk.enabled(),
            lyrics_locked: s.c.desktop.locked,
        }
    }
}

pub(super) fn menu(state: MenuState) -> [Option<(Action, &'static str, &'static str)>; 13] {
    use self::Action::*;
    let (lock_label, lock_icon) = player::desktop::lock_control(state.lyrics_locked);
    [
        Some((Open, tr("打开听澜"), "audio-lines")),
        None,
        Some((Previous, tr("上一首"), "skip-back")),
        Some(if state.playing {
            (Play, tr("暂停"), "pause")
        } else {
            (Play, tr("播放"), "play")
        }),
        Some((Next, tr("下一首"), "skip-forward")),
        Some(if state.muted {
            (Mute, tr("取消静音"), "volume-2")
        } else {
            (Mute, tr("静音"), "volume-x")
        }),
        Some((
            DesktopLyrics,
            if state.desktop {
                tr("隐藏桌面歌词")
            } else {
                tr("显示桌面歌词")
            },
            "captions",
        )),
        Some((LockLyrics, lock_label, lock_icon)),
        None,
        Some((Settings, tr("设置"), "settings")),
        Some((About, tr("关于听澜"), "info")),
        None,
        Some((Exit, tr("退出听澜"), "power")),
    ]
}

fn tray_label() -> &'static str {
    if cfg!(target_os = "macos") {
        tr("隐藏到菜单栏")
    } else {
        tr("最小化到托盘")
    }
}

pub(super) fn setting() -> &'static str {
    if cfg!(target_os = "macos") {
        tr("关闭时隐藏到菜单栏")
    } else {
        tr("关闭时最小化到托盘")
    }
}

pub(super) fn hint(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => tr("窗口隐藏后继续播放音乐"),
        Some(false) => tr("关闭主窗口时退出应用"),
        None => tr("首次关闭主窗口时询问"),
    }
}

pub(super) fn install(center: &Entity<Center>, w: &Window, cx: &mut App) {
    let window = w.window_handle();
    let view = center.downgrade();
    tray::install(cx, move |action, cx| {
        if decision::raise(cx) {
            return;
        }
        let _ = window.update(cx, |_, w, cx| {
            let _ = view.update(cx, |s, cx| s.tray_action(action, w, cx));
        });
    });
    let mut last = MenuState::read(center.read(cx));
    tray::sync(last, cx);
    cx.observe(center, move |view, cx| {
        let state = MenuState::read(view.read(cx));
        if last != state {
            last = state;
            tray::sync(state, cx);
        }
    })
    .detach();
}

impl Center {
    pub(super) fn tray_action(&mut self, action: Action, w: &mut Window, cx: &mut Cx) {
        use self::Action::*;
        match action {
            Play => {
                if self.transport.current.is_some() {
                    self.toggle_play(cx);
                } else if let Some(index) = self.first_playable() {
                    self.play_in_view(index, cx);
                } else {
                    tray::show(w, cx);
                }
            }
            Previous | Next => self.skip(matches!(action, Previous), false, cx),
            Mute => self.mute(cx),
            DesktopLyrics => self.toggle_desktop(w, cx),
            LockLyrics => self.toggle_lyrics_lock(cx),
            Exit => self.request_exit(true, w, cx),
            Open | Settings | About => {
                tray::show(w, cx);
                if w.has_active_dialog(cx) {
                    return;
                }
                match action {
                    Settings => self.show_page(Page::General, w, cx),
                    About => self.show_page(Page::About, w, cx),
                    _ => {}
                }
            }
        }
    }

    pub(super) fn remember_close(&mut self, minimize: bool, cx: &mut Cx) -> bool {
        let mut next = self.c.clone();
        next.minimize_to_tray = Some(minimize);
        let saved = self.commit(next);
        cx.notify();
        saved
    }

    pub(super) fn close_requested(&mut self, w: &mut Window, cx: &mut Cx) {
        if decision::raise(cx) {
            return;
        }
        if w.has_active_dialog(cx) || self.setting_busy {
            return;
        }
        if let Some(minimize) = self.c.minimize_to_tray {
            self.finish_window_close(minimize, w, cx);
        } else {
            self.prompt_close(w, cx);
        }
    }

    fn request_exit(&mut self, from_tray: bool, w: &mut Window, cx: &mut Cx) {
        if self.setting_busy || w.has_active_dialog(cx) {
            failure::show(
                (!from_tray).then_some(w.window_handle()),
                tr("请先完成当前操作，再退出听澜。").into(),
                cx,
            );
            return;
        }
        if self.selection.working() {
            failure::show(
                (!from_tray).then_some(w.window_handle()),
                tr("请等待文件操作完成，或先取消任务").into(),
                cx,
            );
            return;
        }
        if let Err(error) = self.flush_playback() {
            // Keep a way out even if the settings directory stays unavailable.
            let window = w.window_handle();
            decision::Question {
                title: tr("退出听澜"),
                detail: format!("waveleaf.db\n{}", i18n::user_error(&error)),
                accept: tr("直接退出"),
                alternative: None,
            }
            .open((!from_tray).then_some(window), cx, move |answer, cx| {
                if answer == decision::Answer::Accept {
                    let _ = window.update(cx, |_, w, _| w.remove_window());
                }
            });
        } else {
            w.remove_window();
        }
    }

    fn prompt_close(&mut self, w: &mut Window, cx: &mut Cx) {
        let owner = cx.weak_entity();
        let window = w.window_handle();
        decision::Question {
            title: tr("关闭主窗口"),
            detail: format!(
                "{}\n{}",
                tr("窗口隐藏后继续播放音乐"),
                tr("选择会自动保存，可在常规设置中更改此选项。")
            ),
            accept: tray_label(),
            alternative: Some(tr("直接退出")),
        }
        .open(Some(window), cx, move |answer, cx| {
            if answer == decision::Answer::Cancel {
                return;
            }
            let tray = answer == decision::Answer::Accept;
            let _ = window.update(cx, |_, w, cx| {
                let _ = owner.update(cx, |s, cx| {
                    if s.remember_close(tray, cx) || !tray {
                        s.finish_window_close(tray, w, cx);
                    }
                });
            });
        });
    }

    fn finish_window_close(&mut self, minimize: bool, w: &mut Window, cx: &mut Cx) {
        if minimize {
            if !tray::hide(w, cx) {
                self.problem("托盘暂不可用，窗口已最小化");
                cx.notify();
                w.minimize_window();
            }
        } else {
            self.request_exit(false, w, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Center, MenuState, Store, menu, tr};
    use gpui_kit::{AppContext, TestAppContext, base::Root};

    #[test]
    fn tray_lyrics_lock_is_independent_of_visibility_and_playback() {
        for desktop in [false, true] {
            for lyrics_locked in [false, true] {
                let entries = menu(MenuState {
                    desktop,
                    lyrics_locked,
                    ..Default::default()
                });
                let visibility = if desktop {
                    tr("隐藏桌面歌词")
                } else {
                    tr("显示桌面歌词")
                };
                let lock = if lyrics_locked {
                    (tr("解锁桌面歌词"), "lock")
                } else {
                    (tr("锁定桌面歌词"), "lock-open")
                };
                let mut actions = entries.into_iter().flatten();
                assert!(actions.any(|(action, label, _)| {
                    matches!(action, Action::DesktopLyrics) && label == visibility
                }));
                assert!(actions.any(|(action, label, icon)| {
                    matches!(action, Action::LockLyrics) && (label, icon) == lock
                }));
            }
        }
    }

    #[gpui_kit::test]
    fn tray_lyrics_toggles_without_activating_the_player(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
        let (db, config) = Store::open(temp.path().to_owned()).unwrap();
        cx.update(gpui_kit::init);
        let mut subject = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| Center::new(db, config, w, cx));
            subject = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = subject.unwrap();
        cx.deactivate_window();
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                // Cancel the pending open before the simulated window is adopted.
                for enabled in [true, false] {
                    s.tray_action(Action::DesktopLyrics, w, cx);
                    assert!(!w.is_window_active());
                    let state = MenuState::read(s);
                    assert_eq!(state.desktop, enabled);
                    for locked in [true, false] {
                        s.tray_action(Action::LockLyrics, w, cx);
                        let updated = MenuState::read(s);
                        assert_eq!((updated.desktop, updated.lyrics_locked), (enabled, locked));
                        assert!(s.c.desktop.topmost);
                        assert!(!w.is_window_active());
                    }
                    let mut labels =
                        menu(state)
                            .into_iter()
                            .flatten()
                            .filter_map(|(action, label, _)| {
                                matches!(action, Action::DesktopLyrics).then_some(label)
                            });
                    assert_eq!(
                        labels.next(),
                        Some(if enabled {
                            tr("隐藏桌面歌词")
                        } else {
                            tr("显示桌面歌词")
                        })
                    );
                    assert!(labels.next().is_none());
                }
            });
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            assert!(!w.is_window_active());
            assert!(!view.read(cx).desk.enabled());
            assert_eq!(cx.windows().len(), 1);
        });
    }
}
