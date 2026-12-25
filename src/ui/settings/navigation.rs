use super::*;

impl Center {
    pub(in crate::ui) fn settings_nav(&self, compact: bool, cx: &Cx) -> Div {
        let i = self.i;
        let top = clickable("back-library", i.card, i.bg)
            .h(px(43.))
            .px(px(10.))
            .gap(px(10.))
            .flex_shrink_0()
            .child(glyph("arrow-left", 17., i.ink))
            .child(
                text(tr("返回音乐库"), 15., i.ink)
                    .font_weight(FontWeight::SEMIBOLD)
                    .min_w_0()
                    .truncate(),
            )
            .on_click(cx.listener(|s, _, w, cx| s.show_page(Page::Library, w, cx)));
        let mut list = col()
            .id("settings-nav")
            .gap(px(5.))
            .size_full()
            .pr(px(RAIL));
        for (page, icon, label) in [
            (Page::General, "settings", tr("常规设置")),
            (Page::Appearance, "palette", tr("外观设置")),
            (Page::PlayerLyrics, "sliders-horizontal", tr("播放器歌词")),
            (Page::Desktop, "captions", tr("桌面歌词")),
            (Page::Keys, "keyboard", tr("快捷键")),
            (Page::Storage, "hard-drive", tr("存储与迁移")),
            (Page::Plugins, "puzzle", tr("插件中心")),
            (Page::About, "info", tr("关于听澜")),
        ] {
            let active = self.page == page;
            let fg = if active { i.accent } else { i.ink };
            list = list.child(
                clickable(
                    format!("open-{icon}"),
                    if active { i.tint } else { i.card },
                    i.tint,
                )
                .flex_shrink_0()
                .h(px(40.))
                .gap(px(10.))
                .px(px(10.))
                .child(glyph(icon, 16., if active { fg } else { i.sub }))
                .child(
                    text(label, 14., fg)
                        .min_w_0()
                        .flex_1()
                        .line_height(px(17.))
                        .line_clamp(2),
                )
                .on_click(cx.listener(move |s, _, w, cx| s.show_page(page, w, cx))),
            );
        }
        let width = if compact {
            166.
        } else if crate::i18n::tag() == "en" {
            224.
        } else {
            180.
        };
        col()
            .w(px(width))
            .h_full()
            .flex_shrink_0()
            .bg(rgb(i.card))
            .border_r_1()
            .border_color(rgb(i.border))
            .p(px(12.))
            .gap(px(6.))
            .child(top)
            .child(
                div()
                    .mx(px(10.))
                    .my(px(4.))
                    .h(px(1.))
                    .flex_shrink_0()
                    .bg(rgb(i.border)),
            )
            .child(
                scroll_pane("settings-nav-bar", i, list)
                    .flex_1()
                    .mr(-px(12.)),
            )
    }
}
