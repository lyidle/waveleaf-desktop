//! A lyric palette edits both modes in memory. Save is the only write.
use super::*;
use crate::domain::{lyrics::Theme, transfer::Payload};
use crate::ui::{appearance::PaletteAction, swatch::Slot};

pub(in crate::ui) struct Draft {
    previous: String,
    name: Option<Entity<InputState>>,
    error: Option<(String, String)>,
    original: [Colors; 2],
    colors: [Colors; 2],
    pub(super) mode: u8,
    pub(super) linked: bool,
}

impl Center {
    pub(in crate::ui) fn caption_action(
        &mut self,
        name: &str,
        action: PaletteAction,
        w: &mut Window,
        cx: &mut Cx,
    ) {
        match action {
            PaletteAction::Apply => {
                let mut next = self.c.clone();
                match next.desktop.choose_palette(name) {
                    Ok(()) => {
                        self.commit(next);
                    }
                    Err(error) => self.report(Err(error), ""),
                }
                cx.notify();
            }
            PaletteAction::Edit => self.begin_caption(Some(name), w, cx),
            PaletteAction::Export => {
                if let Some(theme) = self.c.desktop.palette(name) {
                    self.export_payload(Payload::Themes(vec![theme]), w, cx);
                }
            }
            PaletteAction::Delete => {
                let name = name.to_owned();
                ask(
                    tr("删除配色"),
                    tr("移除此配色？当前显示效果会保留。").to_owned(),
                    w,
                    cx,
                    move |s, _, cx| {
                        let mut next = s.c.clone();
                        let result = next.desktop.remove_theme(&name);
                        if result.is_err() || s.commit(next) {
                            s.report(result, tr("已删除配色"));
                        }
                        cx.notify();
                    },
                );
            }
        }
    }

    pub(in crate::ui) fn begin_caption(&mut self, name: Option<&str>, w: &mut Window, cx: &mut Cx) {
        let colors = if let Some(name) = name {
            let Some(theme) = self.c.desktop.palette(name) else {
                return;
            };
            theme.colors
        } else {
            self.c.desktop.layouts.map(|l| l.colors)
        };
        let previous = name.unwrap_or_default().to_owned();
        let preset = Theme::original(&previous);
        let name = if preset.is_some() {
            self.focus.focus(w, cx);
            None
        } else {
            let field = cx.new(|cx| {
                InputState::new(w, cx)
                    .default_value(previous.clone())
                    .placeholder(tr("为配色命名"))
            });
            cx.subscribe_in(&field, w, |s, field, event: &InputEvent, w, cx| {
                let Some(d) = &mut s.captions.draft else {
                    return;
                };
                if d.name.as_ref() != Some(field) {
                    return;
                }
                match event {
                    InputEvent::PressEnter { .. } => s.save_caption(w, cx),
                    InputEvent::Change
                        if d.error.as_ref().is_some_and(|(invalid, _)| {
                            field.read(cx).value().trim() != invalid
                        }) =>
                    {
                        d.error = None;
                        cx.notify();
                    }
                    _ => {}
                }
            })
            .detach();
            field.update(cx, |v, cx| v.focus(w, cx));
            Some(field)
        };
        self.captions.draft = Some(Box::new(Draft {
            previous,
            name,
            error: None,
            colors,
            original: preset.map_or(colors, |p| p.colors),
            mode: self.c.caption_mode(),
            linked: self.c.desktop.mode.is_none(),
        }));
        self.notice = None;
        cx.notify();
    }

    pub(in crate::ui) fn cancel_caption(&mut self, w: &mut Window, cx: &mut Cx) {
        self.close_color(cx);
        self.captions.draft = None;
        self.focus.focus(w, cx);
        cx.notify();
    }

    fn save_caption(&mut self, w: &mut Window, cx: &mut Cx) {
        self.close_color(cx);
        let Some(d) = &mut self.captions.draft else {
            return;
        };
        let name = d.name.as_ref().map_or_else(
            || d.previous.clone(),
            |f| f.read(cx).value().trim().to_owned(),
        );
        let mut next = self.c.clone();
        next.set_caption_mode(d.mode, d.linked);
        let added = d.previous.is_empty();
        if let Err(error) = next.desktop.save_theme(
            &d.previous,
            Theme {
                name: name.clone(),
                colors: d.colors,
            },
        ) {
            if let Some(input) = &d.name {
                d.error = Some((name, error.to_string()));
                input.update(cx, |f, cx| f.focus(w, cx));
            } else {
                self.report(Err(error), "");
            }
            cx.notify();
            return;
        }
        let changed = next.mode != self.c.mode;
        if self.commit(next) {
            self.captions.draft = None;
            if added {
                self.captions.group = Some(1);
                self.captions.scroll.scroll_to_bottom();
            }
            if changed {
                self.load_look(w, cx);
            }
            self.focus.focus(w, cx);
            self.report(Ok(()), tr("配色已保存"));
        }
        cx.notify();
    }

    pub(super) fn edit_caption(&self, draft: &Draft, w: &Window, cx: &Cx) -> Div {
        let i = self.i;
        let mode = usize::from(dark(draft.mode, w));
        let preset = Theme::original(&draft.previous);
        let head = self
            .head(
                if draft.previous.is_empty() {
                    tr("新增配色")
                } else {
                    tr("编辑配色")
                },
                tr("实时预览，保存后应用到桌面歌词。"),
            )
            .child(
                tool(
                    "reset-caption-colors",
                    "rotate-ccw",
                    if preset.is_some() {
                        tr("还原预设")
                    } else {
                        tr("重置")
                    },
                    i,
                )
                .size(px(34.))
                .on_click(cx.listener(|s, _, _, cx| {
                    s.close_color(cx);
                    if let Some(d) = &mut s.captions.draft {
                        d.colors = d.original;
                        cx.notify();
                    }
                })),
            )
            .child(
                button("cancel-caption", tr("取消"), "", i, false)
                    .on_click(cx.listener(|s, _, w, cx| s.cancel_caption(w, cx))),
            )
            .child(
                button("save-caption", tr("保存并使用"), "check", i, true)
                    .on_click(cx.listener(|s, _, w, cx| s.save_caption(w, cx))),
            );
        let mut heading = row()
            .w_full()
            .flex_shrink_0()
            .gap(px(10.))
            .child(title(tr("实时预览"), 15., i.ink))
            .child(grow());
        if let Some(name) = &draft.name {
            heading = heading
                .child(text("*", 14., i.red))
                .child(text(tr("名称"), 14., i.ink))
                .child(
                    div()
                        .w(relative(0.47))
                        .control("caption-name")
                        .child(TextField::new(name).invalid(i.red, draft.error.is_some())),
                );
        } else if let Some(theme) = preset {
            heading = heading.child(title(theme.caption().to_owned(), 14., i.sub).truncate());
        }
        let mut fields = panel(i).w_full().py(px(10.)).gap(px(9.)).child(
            row()
                .justify_between()
                .child(title(tr("歌词配色"), 16., i.ink))
                .child(
                    tool(
                        "reset-caption-mode",
                        "rotate-ccw",
                        tr("重置当前模式配色"),
                        i,
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.close_color(cx);
                        if let Some(d) = &mut s.captions.draft {
                            d.colors[mode] = d.original[mode];
                            cx.notify();
                        }
                    })),
                ),
        );
        let labels = [
            tr("已唱颜色"),
            tr("未唱颜色"),
            tr("描边颜色"),
            tr("阴影颜色"),
        ];
        for first in [0, 2] {
            fields = fields.child(row().w_full().gap(px(32.)).children([first, first + 1].map(
                |n| {
                    let c = draft.colors[mode];
                    let color = [c.current, c.next, c.stroke, c.shadow][n];
                    row()
                        .flex_1()
                        .min_w_0()
                        .gap(px(8.))
                        .justify_between()
                        .child(text(labels[n], 14., i.ink).min_w_0().truncate())
                        .child(self.color_field(Slot::Caption(n, mode), labels[n], color, cx))
                },
            )));
        }
        col()
            .size_full()
            .gap(px(10.))
            .child(head)
            .child(self.appearance_card(cx))
            .child(
                form_scroll("caption-editor", i)
                    .gap(px(9.))
                    .child(heading)
                    .children(
                        draft
                            .error
                            .as_ref()
                            .map(|(_, error)| text(error.clone(), 12., i.red).text_right()),
                    )
                    .child(self.caption_preview(mode, draft.colors[mode], w))
                    .child(fields),
            )
    }
}

impl Draft {
    pub(in crate::ui) fn set_color(&mut self, n: usize, mode: usize, color: u32) {
        let c = &mut self.colors[mode];
        *[&mut c.current, &mut c.next, &mut c.stroke, &mut c.shadow][n] = color;
    }
}
