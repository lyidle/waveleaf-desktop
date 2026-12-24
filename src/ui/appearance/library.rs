//! Shared list and actions for the player and desktop lyric palettes.
use super::*;
use crate::domain::lyrics::Theme;

#[derive(Clone, Copy)]
pub(in crate::ui) enum PaletteList {
    Player,
    Lyrics(usize),
}

#[derive(Clone, Copy)]
pub(in crate::ui) enum PaletteAction {
    Apply,
    Edit,
    Export,
    Delete,
}

struct Item {
    name: String,
    label: String,
    group: usize,
    selected: bool,
    preset: bool,
    adjusted: bool,
    colors: [u32; 3],
    shadow: Option<u32>,
}

impl PaletteList {
    fn items(self, c: &Config) -> Vec<Item> {
        match self {
            Self::Player => c
                .colors
                .items()
                .into_iter()
                .map(|s| {
                    let preset = themes::original(&s.name);
                    Item {
                        selected: c.colors.active == s.name,
                        group: preset.map_or(3, |p| p.group),
                        preset: preset.is_some(),
                        adjusted: preset.is_some_and(|p| p.scheme() != s),
                        label: scheme_label(&s.name),
                        colors: s.sample(),
                        shadow: None,
                        name: s.name,
                    }
                })
                .collect(),
            Self::Lyrics(mode) => {
                let active = c.desktop.active_palette();
                c.desktop
                    .palettes()
                    .enumerate()
                    .map(|(index, (name, colors))| {
                        let preset = Theme::original(name);
                        let p = colors[mode];
                        Item {
                            selected: active == Some(index),
                            group: usize::from(preset.is_none()),
                            preset: preset.is_some(),
                            adjusted: preset.as_ref().is_some_and(|p| p.colors != colors),
                            label: preset.as_ref().map_or(name, Theme::caption).to_owned(),
                            colors: [p.current, p.next, p.stroke],
                            shadow: Some(p.shadow),
                            name: name.to_owned(),
                        }
                    })
                    .collect()
            }
        }
    }

    fn action(
        self,
        v: &mut Center,
        name: &str,
        action: PaletteAction,
        w: &mut Window,
        cx: &mut Cx,
    ) {
        if matches!(self, Self::Lyrics(_)) {
            v.caption_action(name, action, w, cx);
            return;
        }
        match action {
            PaletteAction::Apply => {
                let mut cfg = v.c.clone();
                cfg.colors.active = name.to_owned();
                if let Err(e) = v.update_library(cfg, w, cx) {
                    v.report(Err(e), "");
                } else {
                    v.notice = None;
                }
                cx.notify();
            }
            PaletteAction::Edit => v.begin_scheme(Some(name), w, cx),
            PaletteAction::Export => v.export_colors(Some(name), w, cx),
            PaletteAction::Delete => {
                let name = name.to_owned();
                let prompt = if v.c.colors.active == name {
                    tf("删除「{0}」并切换到默认配色？", &[&name])
                } else {
                    tf("确认删除「{0}」？", &[&name])
                };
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
        }
    }

    fn row(self, item: &Item, k: usize, i: Ink, cx: &Cx) -> Stateful<Div> {
        let selected = item.selected;
        let [base, main, other] = item.colors;
        let segment = |color| div().h_full().flex_1().bg(rgb(color));
        // GPUI clips overflow to a rectangle. Round the outside segments themselves.
        let swatch = row()
            .relative()
            .w(px(62.))
            .h(px(29.))
            .flex_shrink_0()
            .child(
                div()
                    .h_full()
                    .w(px(if item.shadow.is_some() { 16. } else { 18. }))
                    .rounded_l(px(8.))
                    .bg(rgb(base)),
            )
            .child(
                div()
                    .h_full()
                    .w(px(if item.shadow.is_some() { 16. } else { 25. }))
                    .bg(rgb(main)),
            )
            .when_some(item.shadow, |v, _| v.child(segment(other)))
            .child(segment(item.shadow.unwrap_or(other)).rounded_r(px(8.)))
            // Keep the full silhouette when a segment matches the selected row.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(rgba((i.ink << 8) | 0x20)),
            );
        let mut line = list_item(("scheme-row", k), i, selected)
            .h(px(52.))
            .px(px(9.))
            .debug_selector(|| format!("scheme-row-{k}"));
        let name = item.name.clone();
        let display = item.label.clone();
        let mut pick = row()
            .id(SharedString::from(format!("swatch-{k}")))
            .debug_selector(|| format!("swatch-{k}"))
            .role(Role::RadioButton)
            .aria_label(display.clone())
            .aria_toggled(selected.into())
            .cursor_pointer()
            .flex_1()
            .min_w_0()
            .pl(px(4.))
            .h_full()
            .gap(px(13.))
            .child(swatch)
            .child(
                title(display, 14., if selected { i.accent } else { i.ink })
                    .min_w_0()
                    .truncate(),
            );
        if item.adjusted {
            pick = pick.child(text(tr("已调整"), 12., i.sub).flex_shrink_0());
        }
        if selected {
            pick = pick.child(grow()).child(
                row()
                    .gap(px(8.))
                    .flex_shrink_0()
                    .child(glyph("check", 16., i.accent))
                    .child(title(tr("使用中"), 12., i.accent)),
            );
        }
        line = line.child(pick.on_click(cx.listener(move |v, _, w, cx| {
            if !selected {
                self.action(v, &name, PaletteAction::Apply, w, cx);
            }
        })));
        for (index, (action, label, icon)) in [
            (PaletteAction::Edit, tr("编辑"), "pencil"),
            (PaletteAction::Export, tr("导出"), "download"),
            (PaletteAction::Delete, tr("删除"), "trash"),
        ]
        .into_iter()
        .enumerate()
        {
            let delete = matches!(action, PaletteAction::Delete);
            if delete && item.preset {
                continue;
            }
            let name = item.name.clone();
            let hover = if delete { i.red } else { i.accent };
            line = line.child(
                icon_button(
                    format!("color-action-{k}-{index}"),
                    icon,
                    16.,
                    label,
                    i.sub,
                    hover,
                )
                .on_click(cx.listener(move |v, _, w, cx| self.action(v, &name, action, w, cx))),
            );
        }
        line
    }

    pub(in crate::ui) fn view(self, center: &Center, cx: &mut Cx) -> Div {
        let i = center.i;
        let (titles, group, scroll, list_id): (&[&'static str], _, _, _) = match self {
            Self::Player => (
                &themes::GROUPS,
                center.studio.group,
                &center.studio.scroll,
                "scheme-list",
            ),
            Self::Lyrics(_) => (
                &["预设配色", "自定义配色"],
                center.captions.group,
                &center.captions.scroll,
                "caption-colors",
            ),
        };
        let items = self.items(&center.c);
        let active = items.iter().find(|item| item.selected).map_or_else(
            || tr("当前配色").to_owned(),
            |item| tf("当前 · {0}", &[&item.label]),
        );
        let groups = tabs(
            "color-tabs",
            std::iter::once("全部")
                .chain(titles.iter().copied())
                .enumerate()
                .map(|(k, label)| (format!("group-{k}"), tr(label).into())),
            group.map_or(0, |k| k + 1),
            cx,
            move |v, n, _, _| {
                let (filter, handle) = match self {
                    Self::Player => (&mut v.studio.group, &v.studio.scroll),
                    Self::Lyrics(_) => (&mut v.captions.group, &v.captions.scroll),
                };
                *filter = n.checked_sub(1);
                handle.set_offset(Point::default());
            },
        )
        .suffix(text(active, 12., i.sub).max_w(px(220.)).truncate());
        let mut sticky = None;
        let mut section = 0;
        let mut list = col()
            .id(list_id)
            .size_full()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(scroll)
            .gap(px(14.));
        for (g, label) in titles.iter().enumerate() {
            if group.is_some_and(|k| k != g) {
                continue;
            }
            let rows = items
                .iter()
                .enumerate()
                .filter(|(_, s)| s.group == g)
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
                    .on_click(cx.listener(move |v, _, w, cx| match self {
                        Self::Player => v.begin_scheme(None, w, cx),
                        Self::Lyrics(_) => v.begin_caption(None, w, cx),
                    })),
                );
            }
            for (n, s) in rows {
                block = block.child(self.row(s, n, i, cx));
            }
            list = list.child(block);
        }
        col().flex_1().min_h_0().gap(px(10.)).child(groups).child(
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
