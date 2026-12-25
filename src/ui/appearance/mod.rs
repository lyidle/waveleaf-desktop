mod library;
pub(super) use library::{PaletteAction, PaletteList};
mod palette;
mod picker;
use self::palette::Draft;
use super::*;
use crate::domain::{
    color::Hsb,
    themes::{self, Scheme},
};
use gpui_kit::component::input::InputState;
use std::{cell::Cell, rc::Rc};
type Area = Rc<Cell<Bounds<Pixels>>>;
pub(super) struct Studio {
    pub(super) draft: Draft,
    pub(super) fields: [Entity<InputState>; 3],
    pub(super) editing: Option<String>,
    name: Entity<InputState>,
    group: Option<usize>,
    scroll: ScrollHandle,
    invalid: bool,
    name_error: Option<String>,
    pub(super) picker: Option<Box<swatch::Picker>>,
    pub(super) drag: Rc<Cell<Option<picker::Track>>>,
    areas: [Area; 5],
}
impl Studio {
    pub(super) fn translate(&self, w: &mut Window, cx: &mut Cx) {
        self.name
            .update(cx, |v, cx| v.set_placeholder(tr("为配色命名"), w, cx));
    }
    pub(super) fn new(c: &Config, w: &mut Window, cx: &mut Cx) -> Self {
        cx.observe_window_activation(w, |s, w, _| {
            if !w.is_window_active() {
                s.studio.drag.set(None);
            }
        })
        .detach();
        let draft = Draft::from(c);
        let fields = draft
            .seed
            .values(draft.tune.format)
            .map(|t| cx.new(|ctx| InputState::new(w, ctx).default_value(t)));
        for field in &fields {
            cx.subscribe_in(field, w, |view, _, event: &InputEvent, w, cx| {
                if matches!(event, InputEvent::Change | InputEvent::PressEnter { .. }) {
                    let values =
                        std::array::from_fn(|i| view.studio.fields[i].read(cx).value().to_string());
                    if values == view.studio.draft.seed.values(view.studio.draft.tune.format) {
                        return;
                    }
                    if let Some(mut hsb) = Hsb::read(view.studio.draft.tune.format, values) {
                        if hsb.s == 0. && view.studio.draft.tune.format != 1 {
                            hsb.h = view.studio.draft.seed.h;
                        }
                        view.studio.draft.seed = hsb;
                        view.studio.invalid = false;
                        view.preview(w, cx, matches!(event, InputEvent::PressEnter { .. }));
                    } else {
                        view.studio.invalid = true;
                        cx.notify()
                    }
                }
            })
            .detach();
        }
        let name = cx.new(|cx| InputState::new(w, cx).placeholder(tr("为配色命名")));
        cx.subscribe(&name, |v, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) && v.studio.name_error.take().is_some() {
                cx.notify();
            }
        })
        .detach();
        Self {
            draft,
            fields,
            editing: None,
            name,
            name_error: None,
            group: None,
            scroll: ScrollHandle::new(),
            invalid: false,
            picker: None,
            drag: Default::default(),
            areas: Default::default(),
        }
    }
    fn sync(&mut self, w: &mut Window, cx: &mut Cx) {
        self.invalid = false;
        for (n, t) in self
            .draft
            .seed
            .values(self.draft.tune.format)
            .into_iter()
            .enumerate()
        {
            let state = &self.fields[n];
            if state.read(cx).value().as_str() != t {
                state.update(cx, |v, cx| v.set_value(t, w, cx))
            }
        }
    }
}
impl Center {
    pub(super) fn load_look(&mut self, w: &mut Window, cx: &mut Cx) {
        let before = self.i;
        self.studio.draft = Draft::from(&self.c);
        self.close_color(cx);
        self.studio.editing = None;
        self.studio.drag.set(None);
        self.preview(w, cx, true);
        if self.i != before {
            self.dissolve(w, cx);
        } else {
            self.clear_reveal(w);
        }
    }
    pub(super) fn select_mode(&mut self, mode: u8, w: &mut Window, cx: &mut Cx) {
        self.close_color(cx);
        if self.studio.draft.mode == mode {
            return;
        }
        if self.studio.editing.is_none() {
            let mut next = self.c.clone();
            next.mode = mode;
            if let Err(e) = self.db.save(&next) {
                self.report(Err(e), "");
                cx.notify();
                return;
            }
            self.c = next;
        }
        self.studio.draft.mode = mode;
        self.preview(w, cx, false);
    }
    pub(super) fn preview(&mut self, w: &mut Window, cx: &mut Cx, sync: bool) {
        if sync {
            self.studio.sync(w, cx);
        }
        let d = self.studio.draft;
        let next = d.ink(dark(d.mode, w));
        if self.i != next {
            self.i = next;
            self.i.apply(cx);
        }
        cx.notify()
    }
    fn begin_scheme(&mut self, old: Option<&str>, w: &mut Window, cx: &mut Cx) {
        let mut scheme = old
            .and_then(|n| self.c.colors.get(n))
            .unwrap_or_else(|| self.c.colors.active());
        if old.is_none() {
            scheme.name = self.c.colors.unique(tr("我的配色"));
        }
        self.studio.name_error = None;
        self.studio
            .name
            .update(cx, |f, cx| f.set_value(scheme.name.clone(), w, cx));
        let before = self.i;
        self.close_color(cx);
        self.studio.editing = Some(old.unwrap_or_default().into());
        self.studio.draft = Draft::scheme(&scheme, self.c.mode);
        self.notice = None;
        self.preview(w, cx, true);
        if before != self.i {
            self.dissolve(w, cx);
        }
    }
    fn update_library(&mut self, c: Config, w: &mut Window, cx: &mut Cx) -> Result<()> {
        self.db.save(&c)?;
        self.c = c;
        self.load_look(w, cx);
        Ok(())
    }
    fn save_scheme(&mut self, w: &mut Window, cx: &mut Cx) -> Result<()> {
        ensure!(!self.studio.invalid, tr("请检查颜色数值"));
        let old = self.studio.editing.as_deref().unwrap_or_default();
        let built_in = themes::original(old).is_some();
        let name = if built_in {
            old.to_string()
        } else {
            self.studio.name.read(cx).value().trim().to_owned()
        };
        let d = self.studio.draft;
        let mut cfg = self.c.clone();
        cfg.mode = d.mode;
        self.studio.name_error = None;
        cfg.colors
            .save(
                old,
                Scheme {
                    name,
                    color: d.seed.rgb(),
                    tune: d.tune,
                },
            )
            .inspect_err(|e| {
                if !built_in {
                    self.studio.name_error = Some(i18n::user_error(e));
                }
            })?;
        let added = old.is_empty();
        self.update_library(cfg, w, cx)?;
        if added {
            self.studio.group = Some(3);
            self.studio.scroll.scroll_to_bottom();
        }
        Ok(())
    }
    pub(super) fn export_colors(&mut self, name: Option<&str>, w: &mut Window, cx: &mut Cx) {
        let filename = if name.is_some() {
            "Waveleaf-color.json"
        } else {
            "Waveleaf-colors.json"
        };
        let name = name.map(str::to_owned);
        crate::ui::picker::Picker::save(tr("导出配色"), filename).pick(
            w,
            cx,
            move |s, file, _, cx| {
                let name = name.as_deref();
                let result = s.c.colors.export(name, &file);
                s.report(
                    result,
                    if name.is_some() {
                        tr("配色已导出")
                    } else {
                        tr("已导出全部配色")
                    },
                );
                cx.notify()
            },
        );
    }
    pub(super) fn import_colors(&mut self, w: &mut Window, cx: &mut Cx) {
        crate::ui::picker::Picker::open(tr("导入配色"), &["json"]).many(
            w,
            cx,
            |s, files, w, cx| s.merge_palettes(files, w, cx),
        );
    }
    fn merge_palettes(&mut self, files: Vec<std::path::PathBuf>, w: &mut Window, cx: &mut Cx) {
        let mut cfg = self.c.clone();
        let result = (|| -> Result<usize> {
            let mut count = 0;
            for file in files {
                count += cfg.colors.import(&file)?;
            }
            if count > 0 {
                self.update_library(cfg, w, cx)?;
                self.studio.group = Some(3);
                self.studio.scroll.scroll_to_bottom();
            }
            Ok(count)
        })();
        match result {
            Ok(0) => self.report(Ok(()), tr("相同配色已存在")),
            Ok(n) => self.report(Ok(()), &tf("已导入 {0} 项自定义配色", &[&n])),
            Err(e) => self.report(Err(e), ""),
        }
        cx.notify();
    }
    fn edit_scheme(&self, old: &str, cx: &mut Cx) -> Div {
        let i = self.i;
        let mut head = self.head(
            if old.is_empty() {
                tr("新增配色")
            } else {
                tr("编辑配色")
            },
            tr("更改会实时预览，保存后应用到整个播放器。"),
        );
        if let Some(base) = themes::original(old) {
            head = head.child(
                tool("reset-look", "rotate-ccw", tr("还原预设"), i)
                    .size(px(34.))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        v.studio.draft = Draft::scheme(&base.scheme(), v.c.mode);
                        v.preview(w, cx, true);
                        v.dissolve(w, cx)
                    })),
            );
        } else {
            let source = old.to_string();
            head = head.child(
                tool("reset-look", "rotate-ccw", tr("重置"), i)
                    .size(px(34.))
                    .on_click(cx.listener(move |v, _, w, cx| {
                        v.begin_scheme((!source.is_empty()).then_some(source.as_str()), w, cx);
                    })),
            );
        }
        let head = head
            .child(
                button("cancel-look", tr("取消"), "x", i, false).on_click(cx.listener(
                    |v, _, w, cx| {
                        v.notice = None;
                        v.load_look(w, cx);
                    },
                )),
            )
            .child(
                button("save-look", tr("保存并使用"), "check", i, true).on_click(cx.listener(
                    |v, _, w, cx| {
                        let result = v.save_scheme(w, cx);
                        if !v.studio.invalid && v.studio.name_error.is_none() {
                            v.report(result, tr("配色已保存"));
                        }
                        cx.notify();
                    },
                )),
            );
        let body = row()
            .w_full()
            .gap(px(16.))
            .items_start()
            .flex_shrink_0()
            .child(self.spectrum(cx))
            .child(self.tuning(cx));
        col().gap(px(14.)).size_full().child(head).child(
            form_scroll("edit-scheme", i)
                .debug_selector(|| "scroll-edit-scheme".into())
                .child(body),
        )
    }
    pub(super) fn appearance(&self, cx: &mut Cx) -> Div {
        if let Some(editing) = &self.studio.editing {
            return self.edit_scheme(editing, cx);
        }
        let i = self.i;
        let head = self
            .head(tr("外观设置"), tr("点击配色即可应用，点击右侧铅笔编辑。"))
            .child(
                tool("import-color", "upload", tr("导入配色"), i)
                    .size(px(34.))
                    .on_click(cx.listener(|v, _, w, cx| v.import_colors(w, cx))),
            )
            .child(
                tool("export-colors", "download", tr("导出全部"), i)
                    .size(px(34.))
                    .on_click(cx.listener(|v, _, w, cx| v.export_colors(None, w, cx))),
            )
            .child(
                button("new-color", tr("新增配色"), "plus", i, true)
                    .on_click(cx.listener(|v, _, w, cx| v.begin_scheme(None, w, cx))),
            );
        col()
            .size_full()
            .gap(px(13.))
            .child(head)
            .child(self.appearance_card(cx))
            .child(PaletteList::Player.view(self, cx))
    }
}

fn scheme_label(name: &str) -> String {
    themes::original(name)
        .map(|p| tr(p.name).to_owned())
        .unwrap_or_else(|| name.to_owned())
}
