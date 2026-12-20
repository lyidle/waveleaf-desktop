use super::*;
use crate::i18n::Language;
use gpui_kit::component::{
    Sizable,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    menu::{DropdownMenu, PopupMenuItem},
    scroll::ScrollableElement,
    tooltip::Tooltip,
};

impl Center {
    fn language_menu(&self, cx: &Cx) -> impl IntoElement + use<> {
        let target = cx.weak_entity();
        let selected = self.c.language;
        let i = self.i;
        Button::new("language")
            .custom(
                ButtonCustomVariant::new(cx)
                    .foreground(rgb(i.sub).into())
                    .hover_foreground(rgb(i.accent).into()),
            )
            .small()
            .compact()
            .cursor_pointer()
            .accessibility_label(tr("界面语言"))
            .tooltip(tr("界面语言"))
            .child(row().h(px(28.)).w(px(24.)).justify_center().child(glyph(
                "languages",
                16.,
                i.sub,
            )))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
                menu = menu.min_w(px(155.)).max_h(px(280.)).scrollable(true);
                for lang in Language::ALL {
                    let weak = target.clone();
                    menu = menu.item(
                        PopupMenuItem::new(lang.label())
                            .checked(lang == selected)
                            .on_click(move |_, w, cx| {
                                let _ = weak.update(cx, |s, cx| s.select_language(lang, w, cx));
                            }),
                    );
                }
                menu
            })
    }
    pub(super) fn select_language(&mut self, lang: Language, w: &mut Window, cx: &mut Cx) {
        if self.c.language == lang {
            return;
        }
        let mut next = self.c.clone();
        next.language = lang;
        if self.commit(next) {
            lang.activate();
            tray::translate(cx);
            component::set_locale(i18n::tag());
            w.set_window_title(tr(NAME));
            self.library.input.update(cx, |v, cx| {
                v.set_placeholder(tr("搜索歌曲、歌手、专辑"), w, cx)
            });
            self.studio.translate(w, cx);
            self.notice = None;
        }
        cx.notify();
    }
    pub(super) fn title_bar(&self, cx: &Cx) -> TitleBar {
        let i = self.i;
        let mut bar = TitleBar::new()
            .bg(rgb(i.card))
            .border_color(rgb(i.border))
            .text_color(rgb(i.ink));
        if cfg!(target_os = "macos") {
            bar = bar.window_controls(false).pl(px(78.));
        }
        let brand_name = row()
            .gap(px(8.))
            .child(brand(i, 21.))
            .child(title(tr(NAME), 15., i.ink));
        let head = row()
            .w_full()
            .min_w_0()
            .gap(px(5.))
            .pr(px(10.))
            .when(cfg!(target_os = "macos"), |row| row.pl(px(32.)));
        let head = if cfg!(target_os = "macos") {
            head.child(grow()).child(brand_name).child(grow())
        } else {
            head.child(brand_name).child(grow())
        };
        let dark = i.dark;
        let mode = icon_button(
            "mode",
            if dark { "sun" } else { "moon" },
            16.,
            if dark {
                tr("切换到浅色")
            } else {
                tr("切换到深色")
            },
            i.sub,
            i.tint,
        )
        .size(px(28.))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |s, _, w, cx| s.select_mode(if dark { 1 } else { 2 }, w, cx)));
        let settings = icon_button(
            "settings",
            "settings",
            16.,
            tr("设置"),
            if self.page == Page::Library {
                i.sub
            } else {
                i.accent
            },
            i.tint,
        )
        .size(px(28.))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|s, _, w, cx| {
            s.show_page(
                if s.page == Page::Library {
                    Page::General
                } else {
                    Page::Library
                },
                w,
                cx,
            )
        }));
        bar.child(
            head.child(self.language_menu(cx))
                .child(mode)
                .child(settings)
                .when(!cfg!(target_os = "macos"), |h| {
                    h.child(div().ml(px(6.)).w(px(1.)).h(px(16.)).bg(rgb(i.border)))
                }),
        )
    }

    pub(super) fn library_body(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let width = f32::from(w.viewport_size().width);
        let compact = width < 1110.;
        let body = row()
            .size_full()
            .items_stretch()
            .child(self.nav(cx, compact));
        if self.library.tracks.is_empty() {
            body.child(self.empty_library(cx))
        } else {
            body.child(self.browser(width - if compact { 164. } else { 195. }, cx))
        }
    }

    fn nav(&self, cx: &mut Cx, compact: bool) -> Div {
        let i = self.i;
        let bg = blend(i.card, i.bg, 65);
        let mut panel = col()
            .w(px(if compact { 164. } else { 195. }))
            .flex_shrink_0()
            .h_full()
            .bg(rgb(bg))
            .border_r_1()
            .border_color(rgb(i.border))
            .px(px(13.))
            .pt(px(21.))
            .pb(px(15.))
            .gap(px(5.))
            .child(text(tr("音乐库"), 13., i.sub).px(px(12.)).mb(px(7.)));
        for (index, (scope, caption, icon, count)) in [
            (
                Scope::All,
                tr("全部歌曲"),
                "music-2",
                self.library.tracks.len(),
            ),
            (
                Scope::Favorites,
                tr("我的收藏"),
                "heart",
                self.library.favorite_count,
            ),
            (Scope::Recent, tr("最近播放"), "clock", 0),
        ]
        .into_iter()
        .enumerate()
        {
            let selected = self.library.scope == scope && self.page == Page::Library;
            let fg = if selected { i.accent } else { i.ink };
            let mut item = clickable(
                format!("nav-{index}"),
                if selected { i.tint } else { bg },
                if selected {
                    i.tint
                } else {
                    blend(bg, i.accent, 6)
                },
            )
            .h(px(42.))
            .flex_shrink_0()
            .gap(px(10.))
            .px(px(12.))
            .rounded(px(9.))
            .child(glyph(icon, 17., if selected { i.accent } else { i.sub }))
            .child(title(caption, 15., fg).flex_1().min_w_0().truncate());
            if count > 0 && !compact {
                item = item.child(text(
                    count.to_string(),
                    12.,
                    if selected { i.accent } else { i.sub },
                ));
            }
            panel = panel
                .child(item.on_click(cx.listener(move |s, _, w, cx| s.select_scope(scope, w, cx))));
        }
        panel = panel
            .child(div().mx(px(11.)).my(px(12.)).h(px(1.)).bg(rgb(i.border)))
            .child(
                row()
                    .pl(px(12.))
                    .pr(px(3.))
                    .child(text(tr("文件夹"), 13., i.sub))
                    .child(grow())
                    .child(
                        icon_button("add-root", "plus", 16., tr("添加文件夹"), i.sub, i.tint)
                            .size(px(26.))
                            .on_click(cx.listener(|s, _, w, cx| s.pick_folder(w, cx))),
                    ),
            );
        let mut folders = col()
            .id("folders")
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .gap(px(4.));
        for (index, root) in self.c.roots.iter().enumerate() {
            let selected = self.library.scope == Scope::Folder(index) && self.page == Page::Library;
            let label = library::folder_name(root);
            let dir = root.display().to_string();
            let fg = if selected { i.accent } else { i.ink };
            let id = SharedString::from(format!("root-{index}"));
            let remove = icon_button(
                format!("remove-{index}"),
                "x",
                13.,
                tr("移除文件夹"),
                i.sub,
                blend(bg, i.accent, 13),
            )
            .size(px(23.))
            .invisible()
            .group_hover(id.clone(), |s| s.visible())
            .on_click(cx.listener(move |s, _, w, cx| {
                cx.stop_propagation();
                s.remove_root(index, w, cx);
            }));
            folders = folders.child(
                clickable(
                    id.clone(),
                    if selected { i.tint } else { bg },
                    if selected {
                        i.tint
                    } else {
                        blend(bg, i.accent, 6)
                    },
                )
                .group(id)
                .gap(px(9.))
                .pl(px(12.))
                .pr(px(4.))
                .h(px(39.))
                .flex_shrink_0()
                .child(glyph(
                    if selected { "folder-open" } else { "folder" },
                    16.,
                    if selected { i.accent } else { i.sub },
                ))
                .child(text(label, 14., fg).flex_1().min_w_0().truncate())
                .child(remove)
                .tooltip(move |w, cx| Tooltip::new(dir.clone()).build(w, cx))
                .on_click(
                    cx.listener(move |s, _, w, cx| s.select_scope(Scope::Folder(index), w, cx)),
                ),
            );
        }
        if self.c.roots.is_empty() {
            folders = folders.child(
                action(
                    "empty-add",
                    tr("添加文件夹"),
                    "folder-plus",
                    i.accent,
                    i.ink,
                )
                .h(px(37.))
                .justify_start()
                .pl(px(12.))
                .text_size(px(14.))
                .on_click(cx.listener(|s, _, w, cx| s.pick_folder(w, cx))),
            );
        }
        panel.child(folders)
    }
    fn about(&self, cx: &mut Cx) -> Div {
        let i = self.i;
        let mut info = panel(i).child(
            row().gap(px(16.)).child(brand(i, 52.)).child(
                col()
                    .gap(px(5.))
                    .child(title(tr(NAME), 18., i.ink))
                    .child(text(
                        tf(
                            "版本 {0}  ·  {1}  ·  Rust / GPUI Kit",
                            &[&env!("CARGO_PKG_VERSION"), &crate::platform::build_target()],
                        ),
                        14.,
                        i.sub,
                    )),
            ),
        );
        let divider = || div().w_full().h(px(1.)).bg(rgb(i.border));
        let line = |label, desc| {
            row().gap(px(13.)).child(
                col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(5.))
                    .child(title(label, 16., i.ink))
                    .child(text(desc, 14., i.sub)),
            )
        };
        for (app, label, desc) in [
            (true, tr("应用许可"), tr("GNU GPL 第 3 版 · GPL-3.0-only")),
            (
                false,
                tr("霞鹜文楷"),
                "LXGW WenKai Regular 1.530  ·  SIL Open Font License 1.1",
            ),
        ] {
            let open = self.license.as_ref().is_some_and(|(kind, _)| *kind == app);
            info = info.child(divider()).child(
                line(label, desc).child(
                    button(
                        if app { "app-license" } else { "font-license" },
                        if open {
                            tr("收起许可")
                        } else {
                            tr("查看许可")
                        },
                        "book-open",
                        i,
                        false,
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.license = if open {
                            None
                        } else if app {
                            match crate::platform::notices::project() {
                                Ok(body) => Some((true, body.into())),
                                Err(e) => {
                                    s.report(Err(e), "");
                                    None
                                }
                            }
                        } else {
                            Some((false, font::LICENSE.into()))
                        };
                        cx.notify();
                    })),
                ),
            );
            if let Some((kind, body)) = &self.license
                && *kind == app
            {
                info = info.child(
                    text(body.clone(), 13., i.sub)
                        .line_height(px(19.))
                        .flex_shrink_0(),
                );
            }
        }
        info = info.child(divider()).child(
            line(
                tr("完整许可与第三方声明"),
                tr("包含应用、字体、图标和依赖的许可文本。"),
            )
            .child(
                button("export-notices", tr("导出全部"), "file-text", i, false).on_click(
                    cx.listener(|s, _, _, cx| {
                        match crate::platform::notices::export() {
                            Ok(true) => s.report(Ok(()), tr("许可已导出")),
                            Ok(false) => return,
                            Err(e) => s.report(Err(e), ""),
                        }
                        cx.notify();
                    }),
                ),
            ),
        );
        let mut actions = row().gap(px(11.));
        if self.installed {
            actions = actions.child(button("uninstall", tr("卸载听澜"), "", i, false).on_click(
                cx.listener(|s, _, w, cx| {
                    match std::env::current_exe().and_then(|path| {
                        std::process::Command::new(path).arg("--uninstall").spawn()
                    }) {
                        Ok(_) => w.remove_window(),
                        Err(e) => {
                            s.report(Err(e.into()), "");
                            cx.notify();
                        }
                    }
                }),
            ));
        }
        col()
            .size_full()
            .gap(px(14.))
            .child(title(tr("关于听澜"), 24., i.ink).pt(px(11.)).pb(px(8.)))
            .child(
                form_scroll("about-scroll")
                    .gap(px(15.))
                    .child(info)
                    .child(actions),
            )
    }
    fn notice_bar(&self, cx: &Cx) -> Div {
        let Some(note) = &self.notice else {
            return div();
        };
        let i = self.i;
        let color = if note.error { i.red } else { i.accent };
        row()
            .px(px(14.))
            .min_h(px(40.))
            .flex_shrink_0()
            .gap(px(9.))
            .bg(rgb(blend(i.card, color, 8)))
            .child(glyph(
                if note.error { "circle-alert" } else { "check" },
                16.,
                color,
            ))
            .child(
                text(note.message.clone(), 14., color)
                    .flex_1()
                    .min_w_0()
                    .line_height(px(20.)),
            )
            .child(
                icon_button("dismiss", "x", 15., tr("关闭提示"), color, i.card).on_click(
                    cx.listener(|s, _, _, cx| {
                        s.notice = None;
                        cx.notify();
                    }),
                ),
            )
    }
    fn keyboard(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Cx) {
        if w.has_active_dialog(cx) {
            return;
        }
        let key = e.keystroke.key.as_str();
        let mods = e.keystroke.modifiers;
        let search = self.library.input.focus_handle(cx);
        if key == "escape" {
            if self.detail.open {
                self.toggle_detail(w, cx);
            } else if self.studio.editing.is_some() {
                self.load_look(w, cx);
            } else if self.page != Page::Library {
                self.show_page(Page::Library, w, cx);
            } else if search.is_focused(w) || !self.library.query.is_empty() {
                self.library.input.update(cx, |f, cx| f.clean(w, cx));
                self.focus.focus(w, cx);
            } else {
                self.notice = None;
                cx.notify();
            }
        } else if key == "f" && (mods.control || mods.platform) && self.page == Page::Library {
            self.detail = Default::default();
            search.focus(w, cx);
            cx.notify();
        } else if self.page == Page::Library
            && !search.is_focused(w)
            && !mods.control
            && !mods.platform
            && !mods.alt
        {
            match key {
                "space" if !e.is_held => self.toggle_play(cx),
                "left" | "right" if !e.is_held => self.skip(key == "left", false, cx),
                _ => return,
            }
        } else {
            return;
        }
        w.prevent_default();
        cx.stop_propagation();
    }
}

impl Render for Center {
    fn render(&mut self, w: &mut Window, cx: &mut Cx) -> impl IntoElement {
        let i = self.i;
        self.art.release(w);
        let size = w.viewport_size();
        let width = f32::from(size.width);
        let compact = width < 1110.;
        let mut body = row()
            .items_stretch()
            .flex_1()
            .min_h_0()
            .w_full()
            .bg(rgb(i.bg));
        if self.transport.current.is_none() && self.detail.open {
            self.detail = Default::default();
        }
        let detail = self.detail.progress(w);
        self.regions.expansion = detail;
        match self.page {
            Page::Library if detail >= 1. && self.transport.current.is_some() => {}
            Page::Library => {
                body = body.child(
                    self.regions
                        .library
                        .clone()
                        .cached(StyleRefinement::default().size_full()),
                );
            }
            Page::General | Page::Appearance | Page::About => {
                body = body.child(self.settings_nav(compact, cx));
                let content = match self.page {
                    Page::General => self.general(cx),
                    Page::Appearance => self.appearance(cx),
                    _ => self.about(cx),
                };
                body = body.child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .px(px(27.))
                        .pt(px(13.))
                        .pb(px(20.))
                        .child(content),
                );
            }
        }
        let page = if self.studio.editing.is_some() {
            10
        } else {
            self.page as u8
        };
        let body = self.page_motion.apply(page, body, w);
        let mut root = col()
            .id("waveleaf")
            .size_full()
            .track_focus(&self.focus)
            .font_family(font::FAMILY)
            .text_size(px(15.))
            .text_color(rgb(i.ink))
            .bg(rgb(i.card))
            .on_key_down(cx.listener(Self::keyboard))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if let Some(kind) = s.transport.drag {
                    if e.pressed_button == Some(MouseButton::Left) {
                        s.update_slider(kind, e.position.x, cx);
                    } else {
                        s.finish_slider(cx);
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| s.finish_slider(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| s.finish_slider(cx)),
            )
            .on_drop(cx.listener(|s, paths: &ExternalPaths, w, cx| {
                if s.page == Page::Library && !w.has_active_dialog(cx) {
                    s.add_roots(paths.paths().to_vec(), w, cx);
                }
            }))
            .child(
                self.regions.title.clone().cached(
                    StyleRefinement::default()
                        .w_full()
                        .h(component::TITLE_BAR_HEIGHT)
                        .flex_shrink_0(),
                ),
            );
        if self.notice.is_some() {
            root = root.child(self.notice_bar(cx));
        }
        if self.page == Page::Library && self.transport.current.is_some() {
            root.child(self.player(body))
        } else {
            root.child(body)
        }
    }
}
