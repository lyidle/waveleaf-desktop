//! Capture and normal dispatch use the same catalog and conflict check.
use super::*;
use crate::domain::shortcuts::{self, Bindings, Cmd};
use crate::ui::popup::MenuHint as _;
use gpui_kit::component::{WindowExt, tooltip::Tooltip};

pub(super) struct Recorder {
    pub active: Option<Cmd>,
    global: bool,
    testing: bool,
    pub(super) matched: Option<(Cmd, bool)>,
    pub(super) filter: Entity<component::input::InputState>,
    issue: Option<(Cmd, String)>,
}
fn normalize(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}
impl Recorder {
    pub(super) fn new(w: &mut Window, cx: &mut Cx) -> Self {
        let filter = cx
            .new(|cx| component::input::InputState::new(w, cx).placeholder(tr("搜索命令或快捷键")));
        cx.subscribe(&filter, |s, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                s.recorder.cancel();
                cx.notify();
            }
        })
        .detach();
        cx.observe_window_activation(w, |s, w, cx| {
            if !w.is_window_active() && s.recorder.active.is_some() {
                s.recorder.cancel();
                cx.notify()
            }
        })
        .detach();
        Self {
            active: None,
            global: false,
            testing: false,
            matched: None,
            filter,
            issue: None,
        }
    }
    pub(super) fn cancel(&mut self) {
        self.active = None;
        self.testing = false;
        self.matched = None;
        self.issue = None;
    }
}
pub(super) fn install(view: &Entity<Center>, w: &Window, cx: &mut App) {
    let window = w.window_handle();
    let keys = view.read(cx).c.keys.clone();
    let weak = view.downgrade();
    native_keys::install(&keys, cx, move |cmd, cx| {
        if decision::raise(cx) {
            return;
        }
        let _ = window.update(cx, |_, w, cx| {
            let _ = weak.update(cx, |s, cx| {
                if let Some(target) = s
                    .recorder
                    .active
                    .filter(|_| w.is_window_active() && s.is_keys())
                {
                    s.captured_key(target, s.c.keys.key(cmd).to_owned(), cx);
                } else {
                    s.run_key(cmd, w, cx);
                }
            });
        });
    });
}
impl Center {
    fn captured_key(&mut self, cmd: Cmd, key: String, cx: &mut Cx) {
        if self.recorder.testing {
            let matched = !key.is_empty() && key == self.c.keys.key(cmd);
            self.recorder.cancel();
            self.recorder.matched = Some((cmd, matched));
            cx.notify();
        } else {
            self.assign_key(cmd, key, cx)
        }
    }
    fn assign_key(&mut self, cmd: Cmd, key: String, cx: &mut Cx) {
        let mut next = self.c.keys.clone();
        self.recorder.cancel();
        if let Err(error) = next.set(cmd, key).and_then(|()| self.save_keys(next, cx)) {
            self.recorder.issue = Some((cmd, error.to_string()));
        }
        cx.notify()
    }
    pub(super) fn save_keys(&mut self, keys: Bindings, cx: &mut Cx) -> Result<()> {
        let mut cfg = self.c.clone();
        cfg.keys = keys;
        self.replace_config(cfg, cx)
    }
    pub(super) fn replace_config(&mut self, cfg: Config, cx: &mut Cx) -> Result<()> {
        cfg.validate()?;
        native_keys::sync(&self.c.keys, &cfg.keys, cx).map_err(|c| {
            anyhow::anyhow!(
                "{}",
                tf("系统无法注册 {0}，请更换快捷键", &[&cfg.keys.key(c)])
            )
        })?;
        if let Err(error) = self.db.save(&cfg) {
            native_keys::saved(&self.c.keys, cx);
            return Err(error);
        }
        self.c = cfg;
        self.recorder.cancel();
        Ok(())
    }
    fn reset_keys(&mut self, clear: bool, cx: &mut Cx) -> Result<()> {
        let mut cfg = self.c.clone();
        cfg.keys = if clear {
            Bindings::cleared()
        } else {
            Bindings::default()
        };
        self.db.save(&cfg)?;
        self.c = cfg;
        self.recorder.cancel();
        self.recorder.issue = native_keys::saved(&self.c.keys, cx).map(|cmd| {
            (
                cmd,
                tf("系统无法注册 {0}，请更换快捷键", &[&self.c.keys.key(cmd)]),
            )
        });
        if self.recorder.issue.is_some() {
            self.recorder.global = true;
        }
        Ok(())
    }
    pub(super) fn keys_page(&self, cx: &mut Cx) -> Div {
        let i = self.i;
        let r = &self.recorder;
        let head = self
            .head(
                tr("快捷键"),
                tr("点击快捷键录制，按 Esc 取消。检测只检查按键，不执行命令。"),
            )
            .child(self.transfer_actions(crate::domain::transfer::Part::Keys, i, cx));
        let bulk = |id: &'static str, clear: bool| {
            let (label, message, icon, hover) = if clear {
                (
                    tr("清空全部"),
                    tr("将清空应用内和全局快捷键。可通过“恢复默认”重新启用。"),
                    "eraser",
                    i.red,
                )
            } else {
                (
                    tr("恢复默认"),
                    tr("恢复全部快捷键？"),
                    "rotate-ccw",
                    i.accent,
                )
            };
            icon_button(id, icon, 16., label, i.sub, hover)
                .size(px(30.))
                .on_click(cx.listener(move |s, _, w, cx| {
                    s.recorder.cancel();
                    ask(label, message, w, cx, move |s, _, cx| {
                        let result = s.reset_keys(clear, cx);
                        s.report(result, "");
                        cx.notify()
                    })
                }))
        };
        let actions = row()
            .gap(px(8.))
            .child(bulk("clear-keys", true))
            .child(bulk("restore-keys", false));
        let groups = tabs(
            "shortcut-tabs",
            [
                (String::from("local-keys"), tr("应用内快捷键").to_owned()),
                (String::from("global-keys"), tr("全局快捷键").to_owned()),
            ],
            usize::from(r.global),
            cx,
            |s, n, _, _| {
                s.recorder.cancel();
                s.recorder.global = n == 1;
            },
        )
        .suffix(actions);
        let mut body = col().size_full().gap(px(11.)).child(head).child(groups);
        let query = normalize(&r.filter.read(cx).value());
        body = body.child(
            div()
                .id("key-search")
                .w_full()
                .flex_shrink_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.recorder.cancel();
                        cx.notify()
                    }),
                )
                .child(TextField::search(&r.filter)),
        );
        if let Some((cmd, matched)) = r.matched {
            let (feedback, color) = if matched {
                (tr("快捷键匹配"), i.accent)
            } else {
                (tr("按键不匹配"), i.red)
            };
            body = body.child(
                text(format!("{} · {feedback}", cmd.label()), 13., color)
                    .debug_selector(|| "key-feedback".into()),
            );
        } else if let Some((c, issue)) = &r.issue {
            body = body.child(
                row()
                    .px(px(12.))
                    .py(px(7.))
                    .gap(px(8.))
                    .rounded(px(8.))
                    .bg(rgb(blend(i.card, i.red, 8)))
                    .child(glyph("circle-alert", 15., i.red))
                    .child(text(format!("{} · {issue}", c.label()), 13., i.red)),
            );
        } else if r.global {
            body = body.child(text(
                tr("应用在后台时也可用。红框表示系统占用，点击重新录制。"),
                13.,
                i.sub,
            ));
        }
        let mut card = list_card(i);
        let mut any = false;
        for &cmd in Cmd::ALL.iter().filter(|c| c.global() == r.global) {
            let active = r.active == Some(cmd);
            let key = self.c.keys.key(cmd);
            if !query.is_empty()
                && !normalize(cmd.label()).contains(&query)
                && !normalize(key).contains(&query)
            {
                continue;
            }
            any = true;
            let label = if active && r.testing {
                tr("请按绑定的快捷键…")
            } else if active {
                tr("请按新快捷键…")
            } else if key.is_empty() {
                tr("未绑定")
            } else {
                key
            };
            let blocked = native_keys::blocked(cmd, &self.c.keys, cx);
            let issue = blocked || r.issue.as_ref().is_some_and(|(c, _)| *c == cmd);
            let tip = if blocked {
                tr("系统占用，当前仅在应用内可用")
            } else {
                tr("点击录制")
            };
            let record = action(
                format!("bind-{cmd:?}"),
                label.to_owned(),
                "",
                if issue { i.red } else { i.ink },
                i.accent,
            )
            .role(Role::Button)
            .aria_label(format!("{}  {label}", cmd.label()))
            .menu_hint(move |w, cx| Tooltip::new(tip).build(w, cx))
            .h(px(34.))
            .w(px(205.))
            .text_size(px(14.))
            .bg(rgb(if active { i.tint } else { i.bg }))
            .border_1()
            .border_color(rgb(if issue {
                i.red
            } else if active {
                i.accent
            } else {
                i.border
            }))
            .on_click(cx.listener(move |s, _, w, cx| {
                let cancel = active && !s.recorder.testing;
                s.recorder.cancel();
                s.recorder.active = (!cancel).then_some(cmd);
                s.focus_shortcuts(w, cx);
                cx.notify();
            }));
            let icon = |id: &str, name: &str, hint: String| {
                let button = tool(format!("{id}-{cmd:?}"), name, hint, i).size(px(30.));
                if id == "test" && active && r.testing {
                    button.bg(rgb(i.tint))
                } else {
                    button
                }
            };
            card = card.child(
                row()
                    .min_h(px(50.))
                    .px(px(13.))
                    .gap(px(8.))
                    .child(text(cmd.label(), 14., i.ink).min_w_0().truncate())
                    .child(grow())
                    .child(record)
                    .child(
                        icon("test", "keyboard", tr("检测").into())
                            .opacity(if key.is_empty() { 0.45 } else { 1. })
                            .on_click(cx.listener(move |s, _, w, cx| {
                                let cancel = active && s.recorder.testing;
                                s.recorder.cancel();
                                if s.c.keys.key(cmd).is_empty() {
                                    s.recorder.issue = Some((cmd, tr("未绑定快捷键").into()));
                                } else if !cancel {
                                    s.recorder.active = Some(cmd);
                                    s.recorder.testing = true;
                                    s.focus_shortcuts(w, cx);
                                }
                                cx.notify();
                            })),
                    )
                    .child(icon("clear", "x", tr("清除").into()).on_click(
                        cx.listener(move |s, _, _, cx| s.assign_key(cmd, String::new(), cx)),
                    ))
                    .child(
                        icon(
                            "restore",
                            "rotate-ccw",
                            tf("重置为 {0}", &[&cmd.default_key()]),
                        )
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.assign_key(cmd, cmd.default_key().into(), cx)
                        })),
                    ),
            );
        }
        if !any {
            card = card.child(text(tr("未找到匹配的命令"), 14., i.sub).p(px(13.)))
        }
        body.child(
            form_scroll(if r.global {
                "global-bindings"
            } else {
                "local-bindings"
            })
            .child(card),
        )
    }
    pub(super) fn shortcut(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Cx) {
        if decision::inline(w, cx) {
            return;
        }
        if decision::raise(cx) {
            w.prevent_default();
            cx.stop_propagation();
            return;
        }
        if w.has_active_dialog(cx) || popup::active(w, cx) {
            return;
        }
        if w.context_stack().iter().any(|c| c.contains("NumberDraft")) {
            return;
        }
        let k = &e.keystroke;
        if self.editing_time(w, cx) {
            if k.key == "escape" {
                self.cancel_time(w, cx);
                w.prevent_default();
                cx.stop_propagation();
            }
            return;
        }
        if let Some(cmd) = self.recorder.active.filter(|_| self.is_keys()) {
            w.prevent_default();
            cx.stop_propagation();
            if k.is_modifier_key() || e.is_held {
                return;
            }
            if k.key == "escape" && !k.modifiers.modified() {
                self.recorder.cancel();
            } else if self.recorder.testing {
                self.captured_key(cmd, shortcuts::chord(k).unwrap_or_default(), cx)
            } else {
                self.recorder.active = None;
                let key = if cmd.plain_allowed(k) {
                    Ok(shortcuts::chord(k).unwrap_or_default())
                } else {
                    shortcuts::validate(k)
                };
                match key {
                    Ok(key) => self.assign_key(cmd, key, cx),
                    Err(error) => self.recorder.issue = Some((cmd, error.to_string())),
                }
            }
            cx.notify();
            return;
        }
        if self.is_keys()
            && self.recorder.filter.focus_handle(cx).is_focused(w)
            && k.key == "escape"
        {
            self.recorder.filter.update(cx, |f, cx| f.clean(w, cx));
            self.focus_shortcuts(w, cx);
            cx.stop_propagation();
            w.prevent_default();
            return;
        }
        if !self.key_allowed(k, w, cx) {
            return;
        }
        let Some(key) = shortcuts::chord(k) else {
            return;
        };
        let Some(cmd) = self.c.keys.lookup(&key) else {
            return;
        };
        w.prevent_default();
        cx.stop_propagation();
        if !e.is_held && !native_keys::registered(cmd, cx) {
            self.run_key(cmd, w, cx);
        }
    }
    fn is_keys(&self) -> bool {
        self.page == Page::Keys
    }
    fn focus_shortcuts(&self, w: &mut Window, cx: &mut Cx) {
        self.focus.focus(w, cx);
    }
    fn key_allowed(&self, k: &Keystroke, w: &Window, cx: &App) -> bool {
        let m = k.modifiers;
        m.platform
            || m.control
            || m.alt
            || k.key.starts_with('f') && k.key.len() > 1
            || (self.page == Page::Library
                && !self.eq_input(w, cx)
                && !self.library.input.focus_handle(cx).is_focused(w))
    }
    fn run_key(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Cx) {
        match cmd {
            Cmd::Toggle => tray::set_shown(w, !tray::shown(w), cx),
            Cmd::Play | Cmd::PlayGlobal => self.toggle_play(cx),
            Cmd::Previous | Cmd::PrevGlobal => self.skip(true, false, cx),
            Cmd::Next | Cmd::NextGlobal => self.skip(false, false, cx),
            Cmd::Lyrics => self.toggle_desktop(w, cx),
            Cmd::LockLyrics => self.preference(cx, |c| c.desktop.locked ^= true),
            Cmd::Queue => self.toggle_queue(cx),
            Cmd::Equalizer => self.toggle_eq(cx),
            Cmd::EnableEq => self.eq_power(cx),
            Cmd::Output => self.toggle_output(cx),
            Cmd::Favorite => {
                if let Some(n) = self.transport.current {
                    self.favorite(n, cx)
                }
            }
            Cmd::Cycle => {
                use crate::domain::queue::PlayMode::*;
                self.set_play_mode(
                    match self.c.play_mode {
                        Sequential => RepeatAll,
                        RepeatAll => RepeatOne,
                        RepeatOne => Shuffle,
                        Shuffle => Sequential,
                    },
                    cx,
                )
            }
            Cmd::Playlist => self.create_playlist(Vec::new(), w, cx),
            Cmd::AddRoot => self.pick_folder(w, cx),
            Cmd::Rescan => {
                if !self.library.busy {
                    self.scan(cx)
                }
            }

            Cmd::Mute => self.mute(cx),
            Cmd::Detail => self.toggle_detail(w, cx),
            Cmd::Louder | Cmd::Softer => {
                let v = self.volume();
                self.change_volume(
                    if cmd == Cmd::Louder {
                        (v + 5).min(100)
                    } else {
                        v.saturating_sub(5)
                    },
                    cx,
                );
            }
            Cmd::Find => {
                self.show_page(Page::Library, w, cx);
                self.library.input.focus_handle(cx).focus(w, cx);
            }
            Cmd::Settings => self.show_page(
                if self.page == Page::Library {
                    Page::General
                } else {
                    Page::Library
                },
                w,
                cx,
            ),
            Cmd::Theme => {
                let before = self.i;
                self.select_mode(if self.i.dark { 1 } else { 2 }, w, cx);
                self.begin_reveal(before, w.mouse_position(), w, cx);
            }
        }
    }
}
