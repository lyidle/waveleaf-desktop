use super::*;

#[derive(Clone, Copy)]
pub(super) enum Action {
    Open,
    Previous,
    Play,
    Next,
    Mute,
    Settings,
    About,
    Exit,
}

pub(super) fn name() -> &'static str {
    tr(NAME)
}

pub(super) fn menu() -> [Option<(Action, &'static str, &'static str)>; 11] {
    use self::Action::*;
    [
        Some((Open, tr("打开听澜"), "audio-lines")),
        None,
        Some((Previous, tr("上一首"), "skip-back")),
        Some((Play, tr("播放"), "play")),
        Some((Next, tr("下一首"), "skip-forward")),
        Some((Mute, tr("静音"), "volume-x")),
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
        let _ = window.update(cx, |_, w, cx| {
            let _ = view.update(cx, |s, cx| s.tray_action(action, w, cx));
        });
    });
    let mut last = None;
    cx.observe(center, move |view, cx| {
        let s = view.read(cx);
        let state = (
            s.transport.playing(),
            s.volume() == 0,
            s.transport.current.is_some(),
            s.c.language,
        );
        if last != Some(state) {
            last = Some(state);
            tray::playback(state.0, state.1, state.2, cx);
        }
    })
    .detach();
    let s = center.read(cx);
    tray::playback(
        s.transport.playing(),
        s.volume() == 0,
        s.transport.current.is_some(),
        cx,
    );
}

impl Center {
    fn tray_action(&mut self, action: Action, w: &mut Window, cx: &mut Cx) {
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
            Open | Settings | About | Exit => {
                tray::show(w, cx);
                if w.has_active_dialog(cx) {
                    return;
                }
                match action {
                    Settings => self.show_page(Page::General, w, cx),
                    About => self.show_page(Page::About, w, cx),
                    Exit => self.request_exit(w, cx),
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
        if w.has_active_dialog(cx) || self.setting_busy {
            return;
        }
        if let Some(minimize) = self.c.minimize_to_tray {
            self.finish_window_close(minimize, w, cx);
        } else {
            self.prompt_close(w, cx);
        }
    }

    fn request_exit(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.setting_busy || self.defer_during_batch(cx) {
            return;
        }
        if let Err(error) = self.flush_playback() {
            // Keep a way out even if the settings directory stays unavailable.
            ask(
                tr(NAME),
                format!("settings.json\n{}", i18n::user_error(&error)),
                w,
                cx,
                |_, w, _| w.remove_window(),
            );
        } else {
            w.remove_window();
        }
    }

    fn prompt_close(&mut self, w: &mut Window, cx: &mut Cx) {
        use gpui_kit::component::{
            button::{Button, ButtonCustomVariant, ButtonVariants},
            dialog::DialogFooter,
        };
        let owner = cx.weak_entity();
        let ink = self.i;
        w.open_alert_dialog(cx, move |d, _, cx| {
            let choose = |tray: bool| {
                let owner = owner.clone();
                move |_: &ClickEvent, w: &mut Window, cx: &mut App| {
                    w.close_dialog(cx);
                    let _ = owner.update(cx, |s, cx| {
                        // A settings write failure must not block the normal exit checks.
                        if s.remember_close(tray, cx) || !tray {
                            s.finish_window_close(tray, w, cx);
                        }
                    });
                }
            };
            d.title(tr("关闭主窗口"))
                .icon(glyph("monitor", 22., ink.accent))
                .description(
                    col()
                        .gap(px(5.))
                        .child(tr("窗口隐藏后继续播放音乐"))
                        .child(tr("选择会自动保存，可在常规设置中更改此选项。")),
                )
                .width(px(500.))
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("close-cancel")
                                .label(tr("取消"))
                                .on_click(|_, w, cx| w.close_dialog(cx)),
                        )
                        .child(
                            Button::new("close-exit")
                                .label(tr("直接退出"))
                                .on_click(choose(false)),
                        )
                        .child(
                            Button::new("close-tray")
                                .custom(
                                    ButtonCustomVariant::new(cx)
                                        .color(rgb(ink.accent).into())
                                        .foreground(rgb(ink.accent).into())
                                        .hover(rgb(ink.accent).into())
                                        .hover_foreground(rgb(ink.white).into())
                                        .active(rgb(ink.accent).into()),
                                )
                                .label(tray_label())
                                .on_click(choose(true)),
                        ),
                )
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
            self.request_exit(w, cx);
        }
    }
}
