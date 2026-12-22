//! Setup edits a draft. The receipt keeps the data anchor while the field
//! shows the active profile, which may have moved since the last install.
use super::*;
use component::input::{InputEvent, InputState};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Slot {
    Program,
    Data,
    Music,
}

impl Slot {
    fn label(self) -> &'static str {
        match self {
            Self::Program => tr("程序位置"),
            Self::Data => tr("索引与设置"),
            Self::Music => tr("音乐文件夹（可选）"),
        }
    }

    fn picker(self) -> &'static str {
        match self {
            Self::Program => tr("选择父文件夹，将创建 Waveleaf"),
            Self::Data => tr("选择已有的听澜数据目录，或选择父文件夹创建 Waveleaf Data"),
            Self::Music => tr("选择音乐文件夹"),
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Program => "program",
            Self::Data => "data",
            Self::Music => "music",
        }
    }
}

pub(super) struct Inputs {
    program: Entity<InputState>,
    data: Entity<InputState>,
    pub(super) music: Entity<InputState>,
    pub(super) proceed: FocusHandle,
    default_data: PathBuf,
}

impl Inputs {
    pub(super) fn new(program: &Path, data: &Path, w: &mut Window, cx: &mut Cx) -> Self {
        let inputs = Self {
            program: path_field::new(program, w, cx),
            data: path_field::new(data, w, cx),
            music: cx.new(|cx| InputState::new(w, cx).placeholder(tr("暂不添加"))),
            proceed: cx.focus_handle().tab_stop(true),
            default_data: program.join("data"),
        };
        for slot in [Slot::Program, Slot::Data, Slot::Music] {
            cx.subscribe_in(
                inputs.get(slot),
                w,
                move |s, _, event: &InputEvent, w, cx| {
                    if s.remove
                        || !matches!(
                            (s.step, slot),
                            (Step::Options, Slot::Program | Slot::Data)
                                | (Step::Integration, Slot::Music)
                        )
                    {
                        return;
                    }
                    match event {
                        InputEvent::Change => {
                            s.error = None;
                            if slot == Slot::Program
                                && let Ok(path) =
                                    path_field::parse(&s.inputs.program.read(cx).value())
                            {
                                s.follow_program(&program_dir(path), w, cx);
                            }
                        }
                        // Let submit detect a rewrite on the same click as Next.
                        // Otherwise the normalized path would disappear immediately.
                        InputEvent::Blur if s.inputs.proceed.is_focused(w) => return,
                        InputEvent::Blur | InputEvent::PressEnter { .. } => {
                            if s.inputs.problem(slot, cx).is_some() {
                                cx.notify();
                                return;
                            }
                            let result = s.normalize(slot, w, cx);
                            if matches!(event, InputEvent::PressEnter { .. }) {
                                match result {
                                    Ok(_) => w.focus_next(cx),
                                    Err(e) => s.error = Some(crate::i18n::user_error(&e)),
                                }
                            }
                        }
                        InputEvent::Focus => return,
                    }
                    cx.notify();
                },
            )
            .detach();
        }
        inputs
    }
    pub(super) fn problem(&self, slot: Slot, cx: &App) -> Option<String> {
        let value = self.get(slot).read(cx).value();
        if slot == Slot::Music && value.trim().is_empty() {
            return None;
        }
        path_field::parse(&value)
            .err()
            .map(|e| crate::i18n::user_error(&e))
    }
    fn get(&self, slot: Slot) -> &Entity<InputState> {
        match slot {
            Slot::Program => &self.program,
            Slot::Data => &self.data,
            Slot::Music => &self.music,
        }
    }
}

fn named(path: &Path, name: &str) -> bool {
    path.file_name()
        .is_some_and(|leaf| leaf.eq_ignore_ascii_case(name))
}

fn program_dir(mut dir: PathBuf) -> PathBuf {
    if named(&dir, "Waveleaf") {
        dir.pop();
    }
    dir.join("Waveleaf")
}

fn select_data(folder: &Path) -> Result<PathBuf> {
    // Location::select accepts a profile with a lock/pointer, or an existing
    // parent. Pass the parent for a new (possibly empty) dedicated folder.
    let dedicated = named(folder, "Waveleaf Data");
    let parent = if dedicated {
        folder
            .parent()
            .ok_or_else(|| anyhow::anyhow!(tr("缺少父目录")))?
    } else {
        folder
    };
    ensure!(files::directory(parent)?, tr("数据目录无效"));
    let anchor = storage::Location::select(parent)?;
    ensure!(
        !dedicated || anchor == parent.join("Waveleaf Data"),
        tr("数据目录无效")
    );
    Ok(anchor)
}

fn music_dir(path: &Path) -> Result<PathBuf> {
    ensure!(
        path.is_dir() && path.to_str().is_some(),
        tr("请选择可访问的音乐文件夹")
    );
    storage::normal_path(path)
}

impl Wizard {
    /// Editing the program should move only the default profile. In
    /// particular, keep a manually typed location even before it loses focus.
    fn follow_program(&mut self, program: &Path, w: &mut Window, cx: &mut Cx) -> bool {
        let next = program.join("data");
        if next == self.inputs.default_data {
            return false;
        }
        let value = self.inputs.data.read(cx).value();
        let automatic = path_field::parse(&value).is_ok_and(|p| {
            p == self.inputs.default_data || (self.spec.data.is_none() && p == self.displayed_data)
        });
        self.inputs.default_data = next.clone();
        automatic && path_field::set(&self.inputs.data, &next, w, cx)
    }
    fn set_data(&mut self, anchor: Option<PathBuf>, w: &mut Window, cx: &mut Cx) -> Result<bool> {
        let spec = Install {
            data: anchor,
            ..self.spec.clone()
        };
        let active = spec.data_dir()?;
        if spec.data.is_none() {
            self.inputs.default_data = spec.dir.join("data");
        }
        self.spec.data = spec.data;
        self.displayed_data = active;
        Ok(path_field::set(
            &self.inputs.data,
            &self.displayed_data,
            w,
            cx,
        ))
    }

    fn normalize(&mut self, slot: Slot, w: &mut Window, cx: &mut Cx) -> Result<bool> {
        let raw = self.inputs.get(slot).read(cx).value();
        if slot == Slot::Music && raw.trim().is_empty() {
            self.choices.music = None;
            return Ok(path_field::set(&self.inputs.music, Path::new(""), w, cx));
        }
        let path = path_field::parse(&raw)?;
        match slot {
            Slot::Program => {
                let dir = program_dir(path);
                let followed = self.follow_program(&dir, w, cx);
                self.spec.dir = dir;
                Ok(path_field::set(&self.inputs.program, &self.spec.dir, w, cx) || followed)
            }
            Slot::Data => {
                let anchor = if path == self.spec.dir.join("data") {
                    None
                } else if path == self.displayed_data {
                    self.spec.data.clone()
                } else {
                    Some(select_data(&path)?)
                };
                self.set_data(anchor, w, cx)
            }
            Slot::Music => {
                let path = music_dir(&path)?;
                let changed = path_field::set(&self.inputs.music, &path, w, cx);
                self.choices.music = Some(path);
                Ok(changed)
            }
        }
    }

    pub(super) fn validate_options(&mut self, w: &mut Window, cx: &mut Cx) -> Result<()> {
        let program_changed = self.normalize(Slot::Program, w, cx)?;
        let data_changed = self.normalize(Slot::Data, w, cx)?;
        ensure!(
            !program_changed && !data_changed,
            tr("请核对更新后的路径，然后继续。")
        );
        Ok(())
    }

    pub(super) fn check_locations(spec: &Install, displayed: &Path) -> Result<()> {
        cleanup::retained(spec)?;
        ensure!(
            cleanup::locations(spec)?.active == displayed,
            tr("数据位置或文件已改变，请重新打开向导")
        );
        if let Some(anchor) = &spec.data {
            ensure!(select_data(anchor)? == *anchor, tr("数据目录无效"));
        }
        Ok(())
    }

    pub(super) fn validate_music(&mut self, w: &mut Window, cx: &mut Cx) -> Result<()> {
        ensure!(
            !self.normalize(Slot::Music, w, cx)?,
            tr("请核对更新后的路径，然后继续。")
        );
        Ok(())
    }

    pub(super) fn editor(&self, slot: Slot, i: Ink, cx: &Cx) -> Div {
        let input = self.inputs.get(slot);
        let button_id = match slot {
            Slot::Program => "choose-false",
            Slot::Data => "choose-true",
            Slot::Music => "setup-folder",
        };
        let issue = self.inputs.problem(slot, cx);
        let mut heading = row()
            .gap(px(5.))
            .h(px(24.))
            .children((slot != Slot::Music).then(|| label("*", 15., i.red)))
            .child(strong(slot.label(), 15., i.ink))
            .child(grow());
        if slot == Slot::Data
            && input.read(cx).value().as_str() != self.inputs.default_data.to_string_lossy()
        {
            heading = heading.child(
                tool("reset-location", "rotate-ccw", tr("恢复默认位置"), i)
                    .size(px(24.))
                    .tab_index(0)
                    .focus_visible(move |v| v.bg(rgb(i.tint)))
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.error = s
                            .set_data(None, w, cx)
                            .err()
                            .map(|e| crate::i18n::user_error(&e));
                        cx.notify();
                    })),
            );
        }
        if slot == Slot::Music && input.read(cx).text().len() > 0 {
            heading = heading.child(
                tool("skip-folder", "x", tr("移除文件夹"), i)
                    .size(px(24.))
                    .tab_index(0)
                    .focus_visible(move |v| v.bg(rgb(i.tint)))
                    .on_click(cx.listener(|s, _, w, cx| {
                        path_field::set(&s.inputs.music, Path::new(""), w, cx);
                        s.choices.music = None;
                        s.error = None;
                        cx.notify();
                    })),
            );
        }
        let choose = path_field::choose(button_id, i).on_click(cx.listener(move |s, _, w, cx| {
            let input = s.inputs.get(slot);
            path_field::picker(slot.picker(), input, cx).pick(w, cx, move |s, dir, w, cx| {
                let input = s.inputs.get(slot);
                path_field::set(input, &dir, w, cx);
                s.error = s
                    .normalize(slot, w, cx)
                    .err()
                    .map(|e| crate::i18n::user_error(&e));
                cx.notify();
            });
        }));
        col()
            .gap(px(5.))
            .child(heading)
            .child(
                row()
                    .w_full()
                    .gap(px(9.))
                    .child(path_field::field(
                        slot.id(),
                        slot.label(),
                        input,
                        false,
                        issue.as_ref().map(|_| i.red),
                    ))
                    .child(choose),
            )
            .children(issue.map(|e| label(e, 12., i.red).control(format!("error-{}", slot.id()))))
    }

    pub(super) fn open_directory(
        id: String,
        title: &str,
        dir: &Path,
        i: Ink,
        cx: &Cx,
    ) -> Stateful<Div> {
        let hint = tf("打开文件夹 · {0}", &[&title]);
        let path = dir.to_owned();
        button(id, tr("打开"), "folder-open", i, false)
            .tab_index(0)
            .focus_visible(move |v| v.border_color(rgb(i.accent)))
            .aria_label(format!("{hint} · {}", path.display()))
            .tooltip(move |w, cx| component::tooltip::Tooltip::new(hint.clone()).build(w, cx))
            .on_click(cx.listener(move |s, _, _, cx| {
                let result = (|| -> Result<()> {
                    ensure!(files::directory(&path)?, tr("文件或目录不存在"));
                    crate::platform::reveal(&path, true)
                })();
                s.error = result.err().map(|e| crate::i18n::user_error(&e));
                cx.notify();
            }))
    }

    pub(super) fn folder(&self, slot: Slot, dir: &Path, i: Ink, cx: &Cx) -> Div {
        let title = match slot {
            Slot::Music => tr("音乐文件夹"),
            _ => slot.label(),
        };
        let open = Self::open_directory(format!("open-{}", slot.id()), title, dir, i, cx);
        col().gap(px(5.)).child(strong(title, 15., i.ink)).child(
            row()
                .w_full()
                .gap(px(9.))
                .child(path_field::field(
                    slot.id(),
                    title,
                    self.inputs.get(slot),
                    true,
                    None,
                ))
                .child(open),
        )
    }

    pub(super) fn sync_finished(&self, w: &mut Window, cx: &mut Cx) {
        path_field::set(&self.inputs.program, &self.spec.dir, w, cx);
        path_field::set(&self.inputs.data, &self.displayed_data, w, cx);
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::{Install, Step, Wizard, path_field, storage};
    use gpui_kit::{AppContext, ClipboardItem, TestAppContext, base::Root, px, size};
    use std::fs;

    #[gpui_kit::test]
    fn setup_paths_keep_drafts_and_finish_readonly(cx: &mut TestAppContext) {
        let scratch = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
        let root = storage::normal_path(scratch.path()).unwrap();
        let parent = root.join("听澜 Music");
        fs::create_dir(&parent).unwrap();
        let program = parent.join("Waveleaf");
        let data = parent.join("Waveleaf Data");
        let spec = Install {
            data: Some(root.join("Waveleaf Data")),
            ..Install::fresh(root.join("Waveleaf"))
        };
        cx.update(gpui_kit::init);
        let mut subject = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| {
                let data = spec.data_anchor().unwrap();
                let mut wizard = Wizard::new(spec, data, Default::default(), false, 0, w, cx);
                wizard.step = Step::Options;
                wizard
            });
            subject = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = subject.unwrap();
        cx.update(|w, _| w.activate_window());
        cx.simulate_resize(size(px(714.), px(539.)));
        cx.simulate_scale_factor_change(1.5);
        cx.run_until_parked();
        if cfg!(windows) {
            view.read_with(cx, |s, _| assert!(s.spec.desktop && s.spec.menu));
            for (id, expected) in [
                ("shortcut-true", (false, true)),
                ("shortcut-false", (false, false)),
                ("shortcut-true", (true, false)),
                ("shortcut-false", (true, true)),
                ("shortcut-true", (false, true)),
            ] {
                let b = cx.debug_bounds(id).unwrap();
                cx.simulate_click(b.center(), Default::default());
                cx.run_until_parked();
                view.read_with(cx, |s, _| {
                    assert_eq!((s.spec.desktop, s.spec.menu), expected)
                });
            }
        } else {
            view.read_with(cx, |s, _| assert!(s.spec.desktop && !s.spec.menu));
            assert!(cx.debug_bounds("shortcut-false").is_none());
            let b = cx.debug_bounds("shortcut-true").unwrap();
            cx.simulate_click(b.center(), Default::default());
            cx.run_until_parked();
            view.read_with(cx, |s, _| assert!(!s.spec.desktop && !s.spec.menu));
        }
        let paste = if cfg!(target_os = "macos") {
            "cmd-a cmd-v"
        } else {
            "ctrl-a ctrl-v"
        };
        cx.write_to_clipboard(ClipboardItem::new_string("relative".into()));
        let pos = cx.debug_bounds("program").unwrap().center();
        cx.simulate_click(pos, Default::default());
        cx.simulate_keystrokes(paste);
        let pos = cx.debug_bounds("proceed").unwrap().center();
        cx.simulate_click(pos, Default::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("error-program").is_some());
        view.read_with(cx, |s, _| {
            assert!(s.step == Step::Options && s.error.is_none())
        });
        cx.write_to_clipboard(ClipboardItem::new_string(format!(
            "\"{}\"",
            parent.display()
        )));
        let field = cx.debug_bounds("program").unwrap();
        cx.simulate_click(field.center(), Default::default());
        cx.simulate_keystrokes(paste);
        let proceed = cx.debug_bounds("proceed").unwrap();
        cx.simulate_click(proceed.center(), Default::default());
        view.read_with(cx, |s, cx| {
            assert!(s.step == Step::Options && s.error.is_some());
            assert_eq!(
                s.inputs.program.read(cx).value().as_str(),
                program.to_string_lossy()
            );
        });
        // A manually chosen profile survives a program change. Reset it,
        // then verify the default follows a different installation root.
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                assert_eq!(s.spec.data, Some(root.join("Waveleaf Data")));
                s.set_data(None, w, cx).unwrap();
                assert_eq!(s.displayed_data, program.join("data"));
                path_field::set(&s.inputs.program, &root, w, cx);
                s.normalize(super::Slot::Program, w, cx).unwrap();
                s.normalize(super::Slot::Data, w, cx).unwrap();
                assert_eq!(s.displayed_data, root.join("Waveleaf/data"));
                assert!(s.spec.data.is_none());
            });
        });
        cx.run_until_parked();
        for (id, button) in [("program", "choose-false"), ("data", "choose-true")] {
            let bounds = cx.debug_bounds(id).unwrap();
            assert!(bounds.right() < cx.debug_bounds(button).unwrap().left());
            cx.simulate_click(bounds.center(), Default::default());
            cx.simulate_keystrokes(paste);
            cx.simulate_keystrokes("tab");
        }
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                assert_eq!(s.spec.dir, program);
                assert_eq!(s.spec.data.as_ref(), Some(&data));
                s.validate_options(w, cx).unwrap();
                s.submit(w, cx);
            })
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                assert!(s.step == Step::Integration);
                path_field::set(&s.inputs.music, &parent, w, cx);
                s.validate_music(w, cx).unwrap();
            })
        });
        cx.run_until_parked();
        let back = cx.debug_bounds("back").unwrap();
        cx.simulate_click(back.center(), Default::default());
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                assert!(s.step == Step::Options);
                assert_eq!((s.spec.desktop, s.spec.menu), (false, cfg!(windows)));
                assert_eq!(
                    s.inputs.program.read(cx).value().as_str(),
                    program.to_string_lossy()
                );
                assert_eq!(
                    s.inputs.data.read(cx).value().as_str(),
                    data.to_string_lossy()
                );
                assert_eq!(
                    s.inputs.music.read(cx).value().as_str(),
                    parent.to_string_lossy()
                );
                s.validate_options(w, cx).unwrap();
                s.step = Step::Finished;
                cx.notify();
            })
        });
        cx.run_until_parked();
        let bounds = cx.debug_bounds("program").unwrap();
        assert!(bounds.right() < cx.debug_bounds("open-program").unwrap().left());
        cx.simulate_click(bounds.center(), Default::default());
        cx.simulate_keystrokes(if cfg!(target_os = "macos") {
            "cmd-a cmd-c"
        } else {
            "ctrl-a ctrl-c"
        });
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().unwrap(),
            program.to_string_lossy()
        );
        cx.write_to_clipboard(ClipboardItem::new_string("other".to_owned()));
        cx.simulate_keystrokes(paste);
        view.read_with(cx, |s, cx| {
            assert!(s.inputs.program.read(cx).presentation().is_readonly());
            assert_eq!(
                s.inputs.program.read(cx).value().as_str(),
                program.to_string_lossy()
            );
            assert!(s.error.is_none());
        });
        assert!(!program.exists() && !data.exists());

        // A new collision or a moved profile invalidates the displayed plan.
        fs::create_dir(&data).unwrap();
        assert_eq!(super::select_data(&data).unwrap(), data);
        fs::write(data.join("notes.txt"), b"keep").unwrap();
        view.read_with(cx, |s, _| {
            assert!(Wizard::check_locations(&s.spec, &s.displayed_data).is_err())
        });
        assert_eq!(fs::read(data.join("notes.txt")).unwrap(), b"keep");
        assert!(!data.join("waveleaf.lock").exists());
        let (mut store, cfg) = storage::Store::open(data.clone()).unwrap();
        store.save(&cfg).unwrap();
        let location = storage::Location::installed(data.clone(), program.clone());
        let moved = root.join("Moved profile");
        fs::create_dir(&moved).unwrap();
        store.relocate_from(&cfg, &moved, &location).unwrap();
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                assert!(Wizard::check_locations(&s.spec, &s.displayed_data).is_err());
                s.normalize(super::Slot::Data, w, cx).unwrap();
                assert_eq!(s.spec.data.as_ref(), Some(&data));
                assert_eq!(s.displayed_data, moved);
                Wizard::check_locations(&s.spec, &s.displayed_data).unwrap();
                fs::create_dir(&program).unwrap();
                assert!(Wizard::check_locations(&s.spec, &s.displayed_data).is_err());
                // An occupied directory without a verified receipt is not an installation.
                fs::write(program.join("unrelated.txt"), b"untouched").unwrap();
                s.step = Step::Options;
                s.submit(w, cx);
                assert!(s.step == Step::Checking && s.locked());
                s.submit(w, cx);
            })
        });
        cx.run_until_parked();
        view.read_with(cx, |s, _| {
            assert!(s.step == Step::Options && s.error.is_some() && s.existing.is_empty());
        });
        assert_eq!(
            fs::read(program.join("unrelated.txt")).unwrap(),
            b"untouched"
        );
    }
}
