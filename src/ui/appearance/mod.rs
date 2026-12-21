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
    drag: Rc<Cell<Option<usize>>>,
    areas: [Area; 3],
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
                button("reset-look", tr("还原预设"), "rotate-ccw", i, false).on_click(cx.listener(
                    move |v, _, w, cx| {
                        v.studio.draft = Draft::scheme(&base.scheme(), v.c.mode);
                        v.preview(w, cx, true);
                        v.dissolve(w, cx)
                    },
                )),
            );
        } else {
            let source = old.to_string();
            head = head.child(
                button("reset-look", tr("重置"), "rotate-ccw", i, false).on_click(cx.listener(
                    move |v, _, w, cx| {
                        v.begin_scheme((!source.is_empty()).then_some(source.as_str()), w, cx);
                    },
                )),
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
            form_scroll("edit-scheme")
                .debug_selector(|| "scroll-edit-scheme".into())
                .child(body),
        )
    }
    fn scheme_row(&self, s: &Scheme, k: usize, cx: &mut Cx) -> Stateful<Div> {
        let i = self.i;
        let selected = s.name == self.c.colors.active;
        let preset = themes::original(&s.name);
        let [base, primary, other] = s.sample();
        let swatch = row()
            .w(px(62.))
            .h(px(29.))
            .flex_shrink_0()
            .child(div().h_full().w(px(18.)).rounded_l(px(8.)).bg(rgb(base)))
            .child(div().h_full().w(px(25.)).bg(rgb(primary)))
            .child(div().h_full().flex_1().rounded_r(px(8.)).bg(rgb(other)));
        let mut line = list_item(("scheme-row", k), i, selected)
            .h(px(52.))
            .px(px(9.))
            .debug_selector(|| format!("scheme-row-{k}"));
        let name = s.name.clone();
        let display = scheme_label(&name);
        let mut pick = row()
            .id(SharedString::from(format!("swatch-{k}")))
            .debug_selector(|| format!("swatch-{k}"))
            .cursor_pointer()
            .flex_1()
            .min_w_0()
            .pl(px(4.))
            .h_full()
            .gap(px(13.))
            .child(swatch)
            .child(title(display, 14., if selected { i.accent } else { i.ink }).truncate());
        if preset.is_some_and(|p| p.scheme() != *s) {
            pick = pick.child(text(tr("已调整"), 12., i.sub).flex_shrink_0());
        }
        if selected {
            pick = pick
                .child(grow())
                .child(glyph("check", 16., i.accent))
                .child(title(tr("使用中"), 12., i.accent));
        }
        line = line.child(pick.on_click(cx.listener(move |v, _, w, cx| {
            if selected {
                v.begin_scheme(Some(&name), w, cx);
            } else {
                let mut cfg = v.c.clone();
                cfg.colors.active = name.clone();
                if let Err(e) = v.update_library(cfg, w, cx) {
                    v.report(Err(e), "");
                } else {
                    v.notice = None;
                }
                cx.notify();
            }
        })));
        for (action, label, icon) in [
            (0, tr("编辑"), "pencil"),
            (1, tr("导出"), "download"),
            (2, tr("删除"), "trash"),
        ] {
            if action == 2 && preset.is_some() {
                continue;
            }
            let name = s.name.clone();
            let hover = if action == 2 { i.red } else { i.accent };
            line = line.child(
                style::action(
                    format!("color-action-{k}-{action}"),
                    label,
                    icon,
                    i.sub,
                    hover,
                )
                .on_click(cx.listener(move |v, _, w, cx| match action {
                    0 => v.begin_scheme(Some(&name), w, cx),
                    1 => v.export_colors(Some(&name), w, cx),
                    _ => {
                        let prompt = if v.c.colors.active == name {
                            tf("删除「{0}」并切换到默认配色？", &[&name])
                        } else {
                            tf("确认删除「{0}」？", &[&name])
                        };
                        let name = name.clone();
                        ask(tr("删除配色"), prompt, w, cx, move |v, w, cx| {
                            let mut cfg = v.c.clone();
                            let r = cfg
                                .colors
                                .remove(&name)
                                .and_then(|_| v.update_library(cfg, w, cx));
                            v.report(r, tr("已删除配色"));
                            cx.notify();
                        });
                    }
                })),
            );
        }
        line
    }
    pub(super) fn appearance(&self, cx: &mut Cx) -> Div {
        if let Some(editing) = &self.studio.editing {
            return self.edit_scheme(editing, cx);
        }
        let i = self.i;
        let head = self
            .head(
                tr("外观设置"),
                tr("点击切换配色，再次点击已选配色进行微调。"),
            )
            .child(
                button("import-color", tr("导入配色"), "upload", i, false)
                    .on_click(cx.listener(|v, _, w, cx| v.import_colors(w, cx))),
            )
            .child(
                button("export-colors", tr("导出全部"), "download", i, false)
                    .on_click(cx.listener(|v, _, w, cx| v.export_colors(None, w, cx))),
            )
            .child(
                button("new-color", tr("新增配色"), "plus", i, true)
                    .on_click(cx.listener(|v, _, w, cx| v.begin_scheme(None, w, cx))),
            );
        let modes = surface(i)
            .flex_row()
            .items_center()
            .px(px(16.))
            .h(px(60.))
            .gap(px(18.))
            .flex_shrink_0()
            .child(title(tr("外观模式"), 14., i.ink))
            .child(grow())
            .child(div().w(px(352.)).child(self.modes(cx)));
        let groups = tabs(
            "color-tabs",
            std::iter::once(tr("全部"))
                .chain(themes::GROUPS)
                .enumerate()
                .map(|(k, label)| (format!("group-{k}"), tr(label).into())),
            self.studio.group.map_or(0, |k| k + 1),
            cx,
            |v, n, _, _| {
                v.studio.group = n.checked_sub(1);
                v.studio.scroll.set_offset(Point::default());
            },
        )
        .suffix(
            text(
                tf("当前 · {0}", &[&scheme_label(&self.c.colors.active)]),
                12.,
                i.sub,
            )
            .max_w(px(220.))
            .truncate(),
        );
        let schemes = self.c.colors.items();
        let scroll = &self.studio.scroll;
        let mut sticky = None;
        let mut section = 0;
        let mut list = col()
            .id("scheme-list")
            .size_full()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.studio.scroll)
            .gap(px(14.));
        for (g, label) in themes::GROUPS.iter().enumerate() {
            if self.studio.group.is_some_and(|k| k != g) {
                continue;
            }
            let rows = schemes
                .iter()
                .enumerate()
                .filter(|(_, s)| themes::original(&s.name).map_or(3, |p| p.group) == g)
                .collect::<Vec<_>>();

            let heading = tr(label);
            // Bounds include the card's original insets. Push the sticky
            // title out with its card and mask the rows under both corners.
            if let Some(bounds) = scroll.bounds_for_item(section) {
                let top = scroll.bounds().top() - scroll.offset().y;
                if top > bounds.top() && top < bounds.bottom() {
                    sticky = Some(
                        div()
                            .absolute()
                            .top((bounds.bottom() - top - px(44.)).min(px(0.)))
                            .left_0()
                            .right_0()
                            .h(px(44.))
                            .bg(rgb(i.bg))
                            .block_mouse_except_scroll()
                            .child(
                                col()
                                    .size_full()
                                    .rounded_t(px(13.))
                                    .border_x_1()
                                    .border_t_1()
                                    .border_color(rgb(i.border))
                                    .bg(rgb(i.card))
                                    .px(px(9.))
                                    .pt(px(9.))
                                    .child(list_title(heading, rows.len(), i)),
                            ),
                    );
                }
            }
            section += 1;
            let mut block = list_card(i).child(list_title(heading, rows.len(), i));
            if rows.is_empty() {
                block = block.child(
                    action(
                        "custom-empty",
                        tr("创建第一套配色"),
                        "plus",
                        i.accent,
                        i.ink,
                    )
                    .h(px(56.))
                    .bg(rgb(i.bg))
                    .text_size(px(13.))
                    .on_click(cx.listener(|v, _, w, cx| v.begin_scheme(None, w, cx))),
                );
            }
            for (n, s) in rows {
                block = block.child(self.scheme_row(s, n, cx));
            }
            list = list.child(block);
        }
        col()
            .size_full()
            .gap(px(13.))
            .child(head)
            .child(modes)
            .child(groups)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .child(list)
                    .children(sticky),
            )
    }
}

fn scheme_label(name: &str) -> String {
    themes::original(name)
        .map(|p| tr(p.name).to_owned())
        .unwrap_or_else(|| name.to_owned())
}
