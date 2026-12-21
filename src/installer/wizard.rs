mod installations;
mod language;
mod paths;
mod removal;
use super::*;
use crate::ui::{self, font, path_field, style::*};
use gpui_kit::{
    component::{TitleBar, scroll::ScrollableElement},
    *,
};
use paths::{Inputs, Slot};
use std::{path::Path, process::Command};

#[derive(Copy, Clone, PartialEq)]
enum Step {
    Scanning,
    Welcome,
    Installed,
    Upgrading,
    Upgraded,
    Options,
    Integration,
    Remove,
    Running,
    Checking,
    CheckingExit,
    Closing,
    Busy,
    Finished,
}
impl Step {
    fn busy(self) -> bool {
        matches!(
            self,
            Self::Checking | Self::CheckingExit | Self::Closing | Self::Busy | Self::Upgrading
        )
    }
}

struct Wizard {
    spec: Install,
    displayed_data: PathBuf,
    inputs: Inputs,
    choices: integration::Choices,
    messages: integration::Summary,
    existing: Vec<installations::Located>,
    remove: bool,
    selection: Removal,
    force_delay: Option<Task<()>>,
    instance: Option<running::Instance>,
    step: Step,
    motion: PageMotion,
    saving_language: bool,
    error: Option<String>,
    bytes: u64,
}
type Cx<'a> = gpui_kit::Context<'a, Wizard>;
fn preview_mode() -> bool {
    cfg!(all(feature = "qa", debug_assertions)) && env::args_os().any(|s| s == "--snap-setup")
}

fn player_command(spec: &Install) -> Command {
    let mut cmd = Command::new(executable(&spec.dir));
    // The installed copy reads the location chosen in this wizard from its
    // own receipt. Do not carry a launcher's temporary data override across.
    cmd.current_dir(&spec.dir).env_remove("WAVELEAF_DATA");
    cmd
}

pub fn show(remove: bool) -> Result<()> {
    let spec = if preview_mode() {
        // A hidden preview must never resolve a real user's profile or redirect.
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("qa");
        Install {
            data: Some(root.join("Waveleaf Data")),
            ..Install::fresh(root.join("Programs").join("Waveleaf"))
        }
    } else if remove {
        deploy::current()?.spec
    } else {
        Install::suggested()?
    };
    let displayed_data = if remove {
        cleanup::locations(&spec)?.active
    } else {
        spec.data_dir().or_else(|_| spec.data_anchor())?
    };
    let mut choices = integration::Choices::default();
    if remove && let Some(language) = integration::installed_language(&spec) {
        choices.language = Some(language);
        language.activate();
    }
    let bytes = env::current_exe()?.metadata()?.len();
    gpui_kit::application().with_assets(Icons).run(move |cx| {
        if let Err(e) = font::init(cx) {
            crate::startup_failed(e);
        }
        let title = language::title();
        let size = size(px(714.), px(539.));
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size, cx))),
            window_min_size: Some(size),
            titlebar: Some(TitlebarOptions {
                title: Some(title.into()),
                ..TitleBar::title_bar_options()
            }),
            ..ui::window_options()
        };
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let activate = opts.focus && opts.show;
        let opening = gpui_kit::open_window(opts, cx, move |w, cx| {
            #[cfg(windows)]
            if !activate {
                crate::platform::background_window(w);
            }
            Ink::new(crate::domain::themes::PRESETS[0].seed, setup_dark(w)).apply(cx);
            let window = cx.new(|cx| {
                let wizard: WeakEntity<Wizard> = cx.weak_entity();
                cx.observe_window_appearance(w, |_: &mut Wizard, w, cx| {
                    Ink::new(crate::domain::themes::PRESETS[0].seed, setup_dark(w)).apply(cx);
                    cx.notify();
                })
                .detach();
                w.on_window_should_close(cx, move |_, cx| {
                    wizard.upgrade().is_none_or(|v| !v.read(cx).locked())
                });
                Wizard::new(spec, displayed_data, choices, remove, bytes, w, cx)
            });
            if !remove && !preview_mode() {
                window.update(cx, |s, cx| s.detect_installations(w, cx));
            }
            #[cfg(all(feature = "qa", debug_assertions))]
            if preview_mode() {
                ui::qa::size_hidden(w, size);
                window.update(cx, |_, cx| {
                    cx.spawn_in(w, async move |view, cx| {
                        use crate::i18n::{Language, tag};
                        let original = tag();
                        let title_before = language::title();
                        let selected = if original == "en" {
                            Language::Japanese
                        } else {
                            Language::English
                        };
                        for name in [
                            "setup",
                            "setup-languages",
                            "setup-selected",
                            "setup-detected",
                            "setup-upgrade",
                            "upgrade-running",
                            "setup-conflict",
                            "options",
                            "integration",
                            "setup-busy",
                            "setup-finished",
                            "setup-remove",
                            "remove-running",
                            "remove-finished",
                            "remove-languages",
                            "remove-selected",
                        ] {
                            if matches!(name, "setup-languages" | "remove-languages") {
                                cx.update(|w, cx| ui::qa::press(w, cx, "setup-switch-language"))
                                    .unwrap();
                            } else if matches!(name, "setup-selected" | "remove-selected") {
                                cx.update(|w, cx| {
                                    ui::qa::press(
                                        w,
                                        cx,
                                        &format!("setup-locale-{}", selected as usize),
                                    )
                                })
                                .unwrap();
                            }
                            if name == "integration" {
                                // Destination validation completes off the UI thread.
                                for _ in 0..100 {
                                    if !view.update(cx, |s, _| s.step == Step::Checking).unwrap() {
                                        break;
                                    }
                                    cx.background_executor()
                                        .timer(std::time::Duration::from_millis(20))
                                        .await;
                                }
                            }
                            // Hidden windows require an explicit first frame to start the transition.
                            if matches!(
                                name,
                                "setup-detected"
                                    | "setup-upgrade"
                                    | "upgrade-running"
                                    | "setup-conflict"
                                    | "options"
                                    | "integration"
                                    | "setup-busy"
                                    | "setup-finished"
                                    | "setup-remove"
                                    | "remove-running"
                                    | "remove-finished"
                            ) {
                                cx.update(|w, cx| w.draw(cx).clear(cx)).unwrap();
                            }
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(600))
                                .await;
                            if cx
                                .update(|w, cx| {
                                    if name == "setup" {
                                        w.bounds_changed(cx);
                                    }
                                    w.draw(cx).clear(cx);
                                })
                                .is_err()
                            {
                                return;
                            }
                            let _ = view.update_in(cx, |s, w, cx| {
                                let out = ui::qa::dest();
                                fs::create_dir_all(&out).unwrap();
                                w.render_to_image()
                                    .unwrap()
                                    .save(out.join(format!("{name}.png")))
                                    .unwrap();
                                if matches!(name, "setup" | "setup-languages") {
                                    assert_eq!(s.choices.language, None);
                                } else if name == "setup-selected" {
                                    assert_eq!(s.choices.language, Some(selected));
                                    assert_eq!(&*component::locale(), tag());
                                    assert_ne!(language::title(), title_before);
                                    s.select_language(Language::System, w, cx);
                                    assert_eq!(tag(), original);
                                    s.show_installations(
                                        vec![discovery::Existing {
                                            dir: s.spec.dir.clone(),
                                            version: VERSION.to_string(),
                                        }],
                                        w,
                                        cx,
                                    );
                                } else if name == "setup-detected" {
                                    assert!(s.upgrade_candidate().is_none());
                                    s.show_installations(
                                        vec![discovery::Existing {
                                            dir: s.spec.dir.clone(),
                                            version: "0.0.1".into(),
                                        }],
                                        w,
                                        cx,
                                    );
                                } else if name == "setup-upgrade" {
                                    assert!(s.upgrade_candidate().is_some());
                                    s.show_running(cx);
                                } else if name == "upgrade-running" {
                                    assert!(s.instance.is_none() && !s.remove);
                                    s.show_installations(
                                        vec![
                                            discovery::Existing {
                                                dir: s.spec.dir.clone(),
                                                version: "0.0.1".into(),
                                            },
                                            discovery::Existing {
                                                dir: s
                                                    .spec
                                                    .dir
                                                    .with_file_name("Other")
                                                    .join("Waveleaf"),
                                                version: VERSION.into(),
                                            },
                                        ],
                                        w,
                                        cx,
                                    );
                                } else if name == "setup-conflict" {
                                    assert!(s.upgrade_candidate().is_none());
                                    s.show_installations(Vec::new(), w, cx);
                                    s.submit(w, cx);
                                } else if name == "options" {
                                    assert!(s.spec.desktop);
                                    assert_eq!(s.spec.menu, cfg!(windows));
                                    s.submit(w, cx);
                                } else if name == "integration" {
                                    // Set the view only, without deploying or registering anything.
                                    assert!(s.step == Step::Integration, "{:?}", s.error);
                                    assert!(s.displayed_data.is_absolute());
                                    let music = s.displayed_data.with_file_name("Music");
                                    path_field::set(&s.inputs.music, &music, w, cx);
                                    s.choices.music = Some(music);
                                    s.step = Step::Busy;
                                    cx.notify();
                                } else if name == "setup-busy" {
                                    s.select_language(selected, w, cx);
                                    assert_eq!(tag(), original);
                                    s.step = Step::Finished;
                                    cx.notify();
                                } else if name == "setup-finished" {
                                    assert!(s.inputs.music.read(cx).presentation().is_readonly());
                                    s.remove = true;
                                    s.step = Step::Remove;
                                    cx.notify();
                                } else if name == "setup-remove" {
                                    s.show_running(cx);
                                } else if name == "remove-running" {
                                    assert!(s.instance.is_none());
                                    s.step = Step::Finished;
                                    cx.notify();
                                } else if name == "remove-selected" {
                                    assert_eq!(s.choices.language, Some(selected));
                                    assert_ne!(tag(), original);
                                    assert!(!s.saving_language && s.error.is_none());
                                    cx.quit();
                                }
                            });
                        }
                    })
                    .detach();
                });
            }
            if activate {
                w.activate_window();
            }
            window
        });
        crate::check_window(opening, cx);
    });
    Ok(())
}
impl Wizard {
    fn new(
        spec: Install,
        displayed_data: PathBuf,
        choices: integration::Choices,
        remove: bool,
        bytes: u64,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Self {
        Self {
            inputs: Inputs::new(&spec.dir, &displayed_data, w, cx),
            spec,
            displayed_data,
            choices,
            messages: integration::Summary::default(),
            existing: Vec::new(),
            remove,
            selection: Removal::default(),
            force_delay: None,
            instance: None,
            motion: PageMotion::default(),
            step: if remove {
                Step::Remove
            } else if preview_mode() {
                Step::Welcome
            } else {
                Step::Scanning
            },
            saving_language: false,
            error: None,
            bytes,
        }
    }

    fn badge(glyph: &str, i: Ink) -> Div {
        row()
            .size(px(38.))
            .flex_shrink_0()
            .rounded(px(10.))
            .bg(rgb(i.tint))
            .justify_center()
            .child(icon(glyph, 20., i.accent))
    }
    fn options(&self, i: Ink, cx: &Cx) -> Div {
        let mut card = panel(i)
            .gap(px(18.))
            .child(self.editor(Slot::Program, i, cx))
            .child(self.editor(Slot::Data, i, cx))
            .child(div().w_full().h(px(1.)).bg(rgb(i.border)));
        let mut items = row().gap(px(22.));
        for (desktop, name, on) in [
            (true, tr("桌面快捷方式"), self.spec.desktop),
            (false, tr("开始菜单"), self.spec.menu),
        ] {
            if !desktop && !cfg!(windows) {
                continue;
            }
            items = items.child(
                hit(format!("shortcut-{desktop}"), i)
                    .tab_index(0)
                    .focus_visible(move |v| v.bg(rgb(i.tint)))
                    .px(px(4.))
                    .h(px(31.))
                    .gap(px(8.))
                    .child(switch(on, i))
                    .child(label(name, 15., i.ink))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if desktop {
                            s.spec.desktop = !s.spec.desktop;
                        } else {
                            s.spec.menu = !s.spec.menu;
                        }
                        cx.notify();
                    })),
            );
        }
        card = card.child(items);
        card
    }
    fn integration(&self, i: Ink, cx: &Cx) -> Div {
        let target = cx.weak_entity();
        let options = login_choices(self.choices.login, i, move |mode, cx| {
            let _ = target.update(cx, |s, cx| {
                s.choices.login = mode;
                cx.notify();
            });
        });
        panel(i)
            .child(options.child(div().w_full().h(px(1.)).bg(rgb(i.border))))
            .child(self.editor(Slot::Music, i, cx))
            .child(
                label(
                    tr("首次打开时将扫描所选文件夹及其子文件夹。你也可以稍后添加。"),
                    14.,
                    i.sub,
                )
                .line_height(px(20.)),
            )
    }
    fn content(&self, i: Ink, cx: &Cx) -> Div {
        match self.step {
            Step::Installed => self.installations(i, cx),
            Step::Scanning | Step::Welcome => self.welcome(i),
            Step::Options => self.options(i, cx),
            Step::Integration => self.integration(i, cx),
            Step::Remove => self.removal(i, cx),
            Step::Running => self.running_prompt(i),
            Step::Checking | Step::CheckingExit | Step::Closing | Step::Busy | Step::Upgrading => {
                let label = match self.step {
                    Step::Upgrading => tr("正在升级听澜…"),
                    Step::Closing => tr("正在关闭听澜并确认退出…"),
                    Step::CheckingExit => tr("正在检查听澜是否仍在运行…"),
                    Step::Checking => tr("正在检查安装位置…"),
                    _ if self.remove => tr("正在清理所选项目…"),
                    _ => tr("正在复制并核验程序…"),
                };
                panel(i).p(px(32.)).child(strong(label, 19., i.accent))
            }
            Step::Finished | Step::Upgraded => self.finished(i, cx),
        }
    }

    fn welcome(&self, i: Ink) -> Div {
        let mut card = panel(i).p(px(22.)).gap(px(23.));
        let features = [
            (
                "folder-open",
                tr("本地音乐库"),
                tr("添加音乐文件夹，原文件保留在原处。"),
            ),
            (
                "audio-lines",
                tr("随心聆听"),
                tr("播放 FLAC、MP3 等本地音乐，随时切换歌曲。"),
            ),
            (
                "palette",
                tr("个性配色"),
                tr("从 17 款预设中选择，或用一种颜色定制播放器。"),
            ),
        ];
        for (glyph, name, body) in features {
            let text = col()
                .flex_1()
                .min_w_0()
                .gap(px(4.))
                .child(strong(name, 16., i.ink))
                .child(label(body, 14., i.sub));
            card = card.child(
                row()
                    .py(px(4.))
                    .gap(px(16.))
                    .child(Self::badge(glyph, i))
                    .child(text),
            );
        }
        card
    }

    fn finished(&self, i: Ink, cx: &Cx) -> Div {
        let title = if self.step == Step::Upgraded {
            tr("升级完成")
        } else if !self.remove {
            tr("安装完成")
        } else if !self.selection.program {
            tr("所选项目已清理，程序已保留")
        } else if cfg!(windows) {
            tr("关闭此窗口后完成卸载")
        } else {
            tr("卸载完成")
        };
        let mut body = panel(i).child(
            row()
                .gap(px(11.))
                .child(icon("check", 26., i.accent))
                .child(strong(title, 22., i.ink)),
        );
        for message in self.messages.settings_error.iter() {
            body = body.child(label(message.clone(), 15., i.sub).line_height(px(21.)));
        }
        if self.remove {
            return body;
        }
        body = body.child(self.folder(Slot::Program, &self.spec.dir, i, cx));
        if self.step != Step::Upgraded
            && let Some(music) = &self.choices.music
        {
            body = body.child(self.folder(Slot::Music, music, i, cx));
        }
        body.child(self.folder(Slot::Data, &self.displayed_data, i, cx))
    }
    fn submit(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.locked() {
            return;
        }
        self.error = None;
        match self.step {
            Step::Welcome => {
                self.step = Step::Options;
                cx.notify();
            }
            Step::Options | Step::Integration => {
                let fields: &[Slot] = if self.step == Step::Options {
                    &[Slot::Program, Slot::Data]
                } else {
                    &[Slot::Music]
                };
                if fields
                    .iter()
                    .any(|&slot| self.inputs.problem(slot, cx).is_some())
                {
                    cx.notify();
                    return;
                }
                let result = if self.step == Step::Options {
                    self.validate_options(w, cx)
                } else {
                    self.validate_music(w, cx)
                };
                if let Err(error) = result {
                    self.error = Some(crate::i18n::user_error(&error));
                    cx.notify();
                    return;
                }
                self.check_destination(w, cx);
            }
            Step::Remove => self.check_running(w, cx),
            Step::Finished | Step::Upgraded => {
                if self.step == Step::Finished
                    && !self.remove
                    && !preview_mode()
                    && let Err(e) = player_command(&self.spec).spawn()
                {
                    self.error = Some(tf("无法启动 · {0}", &[&crate::i18n::Message::from_io(&e)]));
                    cx.notify();
                    return;
                }
                w.remove_window();
            }
            Step::Scanning
            | Step::Installed
            | Step::Upgrading
            | Step::Running
            | Step::Checking
            | Step::CheckingExit
            | Step::Closing
            | Step::Busy => {}
        }
    }

    fn deploy(&mut self, w: &mut Window, cx: &mut Cx) {
        if preview_mode() {
            return;
        }
        let upgrade = match self.step {
            Step::CheckingExit | Step::Closing if !self.remove => {
                let Some(item) = self.upgrade_candidate() else {
                    return;
                };
                Some(item.clone())
            }
            Step::Checking if !self.remove && self.existing.is_empty() => None,
            Step::CheckingExit | Step::Closing if self.remove => None,
            _ => return,
        };
        let upgrading = upgrade.is_some();
        let choices = self.choices.clone();
        let spec = self.spec.clone();
        let remove = self.remove;
        let removal = self.selection;
        let displayed = self.displayed_data.clone();
        if remove && !removal.valid() {
            self.error = Some(tr("请选择要清理的项目").into());
            cx.notify();
            return;
        }
        self.step = if upgrading {
            Step::Upgrading
        } else {
            Step::Busy
        };
        cx.notify();
        cx.spawn_in(w, async move |this, cx| {
            let result = if remove {
                deploy::uninstall(spec, removal, displayed, cx.background_executor()).await
            } else if let Some(item) = upgrade {
                cx.background_executor()
                    .spawn(async move { maintenance::upgrade(&item) })
                    .await
            } else {
                cx.background_executor()
                    .spawn(async move { maintenance::install(spec) })
                    .await
            };
            let messages = match &result {
                Ok(installed) if !remove && !upgrading => {
                    choices.apply(installed, cx.background_executor()).await
                }
                _ => integration::Summary::default(),
            };
            let profile = if !remove && let Ok(installed) = &result {
                let spec = installed.clone();
                cx.background_executor()
                    .spawn(async move { spec.data_dir().or_else(|_| spec.data_anchor()).ok() })
                    .await
            } else {
                None
            };
            let _ = this.update_in(cx, |s, w, cx| {
                match result {
                    Ok(spec) => {
                        s.spec = spec;
                        if let Some(data) = profile {
                            s.displayed_data = data;
                        }
                        if !remove {
                            s.sync_finished(w, cx);
                        }
                        s.messages = messages;
                        s.step = if upgrading {
                            Step::Upgraded
                        } else {
                            Step::Finished
                        };
                    }
                    Err(e) => {
                        s.step = if remove {
                            Step::Remove
                        } else if upgrading {
                            Step::Installed
                        } else {
                            Step::Options
                        };
                        s.error = Some(crate::i18n::user_error(&e));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
fn setup_dark(w: &Window) -> bool {
    #[cfg(all(feature = "qa", debug_assertions))]
    if std::env::var_os("WAVELEAF_QA_DARK_SETUP").is_some() {
        return true;
    }
    dark(0, w)
}

impl Wizard {
    // Only a fresh install follows these four stages. Maintenance and
    // upgrading have their own choices, with no path or startup steps.
    fn progress(&self, i: Ink) -> Option<Div> {
        if self.remove || !self.existing.is_empty() {
            return None;
        }
        let stage = match self.step {
            Step::Welcome => 1,
            Step::Options | Step::Checking => 2,
            Step::Integration | Step::Busy => 3,
            Step::Finished => 4,
            _ => return None,
        };
        Some(
            row()
                .flex_shrink_0()
                .gap(px(12.))
                .child(text(format!("{stage} / 4"), 13., i.sub))
                .child(row().gap(px(5.)).children((1..=4).map(|index| {
                    div()
                        .rounded_full()
                        .w(px(24.))
                        .h(px(4.))
                        .bg(rgb(if index <= stage { i.accent } else { i.border }))
                }))),
        )
    }
}

impl Render for Wizard {
    fn render(&mut self, w: &mut Window, cx: &mut Cx) -> impl IntoElement {
        let i = Ink::new(crate::domain::themes::PRESETS[0].seed, setup_dark(w));
        let mut bar = TitleBar::new().bg(rgb(i.card)).border_color(rgb(i.border));
        if cfg!(target_os = "macos") {
            bar = bar.window_controls(false).pl(px(78.));
        }
        let title = if self.remove {
            tr("听澜卸载向导")
        } else {
            tr("听澜安装向导")
        };
        let hero = row()
            .w_full()
            .px(px(32.))
            .py(px(20.))
            .gap(px(16.))
            .flex_shrink_0()
            .child(brand(i, 54.))
            .child(
                col()
                    .gap(px(2.))
                    .child(strong(title, 25., i.ink))
                    .child(label(
                        tf(
                            "版本 {0}   ·   {1}   ·   程序 {2}",
                            &[
                                &VERSION,
                                &crate::platform::build_target(),
                                &storage::size_label(self.bytes),
                            ],
                        ),
                        14.,
                        i.sub,
                    )),
            )
            .child(grow())
            .child(
                row()
                    .control("setup-switch-language")
                    .child(self.language_picker(i, cx)),
            );
        let mut actions = row()
            .h(px(68.))
            .flex_shrink_0()
            .px(px(32.))
            .children(self.progress(i))
            .gap(px(10.))
            .bg(rgb(i.card))
            .border_t_1()
            .border_color(rgb(i.border));
        if self.step == Step::Running {
            actions = self.running_actions(actions, i, cx);
        } else if matches!(self.step, Step::Scanning | Step::Installed) {
            actions = self.installation_actions(actions, i, cx);
        } else if !self.step.busy() {
            actions = actions.child(grow());
            if !(self.remove && self.step == Step::Finished) && self.step != Step::Upgraded {
                let back = matches!(self.step, Step::Options | Step::Integration);
                actions = actions.child(
                    button(
                        "back",
                        if back {
                            tr("上一步")
                        } else if self.step == Step::Finished {
                            tr("稍后启动")
                        } else {
                            tr("取消")
                        },
                        if back { "arrow-left" } else { "x" },
                        i,
                        false,
                    )
                    .tab_index(0)
                    .focus_visible(move |v| v.border_color(rgb(i.accent)))
                    .on_click(cx.listener(move |s, _, w, cx| {
                        if s.locked() {
                            return;
                        }
                        if back {
                            s.step = if s.step == Step::Integration {
                                Step::Options
                            } else {
                                Step::Welcome
                            };
                            s.error = None;
                            cx.notify();
                        } else {
                            w.remove_window();
                        }
                    })),
                );
            }
            let next = match self.step {
                Step::Welcome | Step::Options => tr("下一步"),
                Step::Remove if !self.selection.program => tr("清理所选项"),
                Step::Remove => tr("确认卸载"),
                Step::Finished if self.remove => tr("完成"),
                Step::Upgraded => tr("完成"),
                Step::Finished => tr("启动听澜"),
                _ => tr("安装听澜"),
            };
            let tone = if self.step == Step::Remove {
                Ink { accent: i.red, ..i }
            } else {
                i
            };
            let proceed = button(
                "proceed",
                next,
                match self.step {
                    Step::Welcome | Step::Options => "arrow-right",
                    Step::Remove => "trash",
                    Step::Finished if !self.remove => "power",
                    Step::Upgraded | Step::Finished => "check",
                    _ => "download",
                },
                tone,
                true,
            )
            .min_w(px(82.));
            if self.step == Step::Remove && !self.selection.valid() {
                actions = actions
                    .child(label(tr("请选择要清理的项目"), 14., i.sub))
                    .child(proceed.opacity(0.45).cursor_default());
            } else {
                actions = actions.child(
                    proceed
                        .track_focus(&self.inputs.proceed)
                        .focus_visible(move |v| v.border_2().border_color(rgb(i.ink)))
                        .on_click(cx.listener(|s, _, w, cx| s.submit(w, cx))),
                );
            }
        }
        let content = self.content(i, cx);
        let content = self.motion.apply(self.step as u8, content, w, cx);
        let mut layout = col()
            .size_full()
            .bg(linear_gradient(
                135.,
                linear_color_stop(rgb(i.tint), 0.),
                linear_color_stop(rgb(i.bg), 0.78),
            ))
            .font_family(font::FAMILY)
            .text_color(rgb(i.ink))
            .text_size(px(15.))
            .child(
                bar.child(
                    row()
                        .justify_start()
                        .gap(px(8.))
                        .child(brand(i, 20.))
                        .child(strong(language::title(), 14., i.ink)),
                ),
            )
            .child(hero)
            .child(
                col()
                    .id("wizard-body")
                    .min_h_0()
                    .flex_1()
                    .overflow_y_scrollbar()
                    .child(col().px(px(32.)).pb(px(12.)).flex_shrink_0().child(content)),
            );
        if let Some(err) = &self.error {
            layout = layout.child(label(err.clone(), 14., i.red).px(px(32.)).py(px(8.)));
        }
        if self.saving_language {
            actions = actions.opacity(0.55);
        }
        layout.child(actions).child(crate::ui::popup::layer(w, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::{Install, executable, player_command};
    use anyhow::Result;
    use std::path::Path;
    #[test]
    fn finished_install_launches_the_player_outside_the_setup_directory() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let spec = Install {
            dir: temp.path().join("Install path").join("Waveleaf"),
            data: Some(temp.path().join("data")),
            desktop: false,
            menu: false,
        };
        let cmd = player_command(&spec);
        assert_eq!(Path::new(cmd.get_program()), executable(&spec.dir));
        assert_eq!(cmd.get_current_dir(), Some(spec.dir.as_path()));
        assert_eq!(cmd.get_args().count(), 0);
        assert!(
            cmd.get_envs()
                .any(|(key, value)| key == "WAVELEAF_DATA" && value.is_none())
        );
        Ok(())
    }
}
