use super::*;
use crate::i18n::Language;
use crate::ui::popup::MenuHint as _;
use gpui_kit::component::tooltip::Tooltip;

impl Center {
    fn language_menu(&self, cx: &Cx) -> impl IntoElement + use<> {
        let i = self.i;
        popup::trigger(true, |anchor| {
            icon_button(
                "language",
                "languages",
                16.,
                tr("界面语言"),
                i.sub,
                i.accent,
            )
            .size(px(28.))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |s, _, w, cx| {
                let items = Language::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(k, lang)| {
                        let weak = cx.weak_entity();
                        popup::Item::new(
                            format!("language-{k}"),
                            "languages",
                            lang.label(),
                            move |w, cx| {
                                let _ = weak.update(cx, |s, cx| s.select_language(lang, w, cx));
                            },
                        )
                        .checked(lang == s.c.language)
                    })
                    .collect();
                popup::open(anchor(), items, s.i.menu(), w, cx);
            }))
        })
    }
    pub(super) fn select_language(&mut self, lang: Language, w: &mut Window, cx: &mut Cx) {
        if self.c.language == lang {
            return;
        }
        let mut next = self.c.clone();
        next.language = lang;
        if self.commit(next) {
            self.translate(w, cx);
        }
        cx.notify();
    }
    pub(super) fn translate(&self, w: &mut Window, cx: &mut Cx) {
        self.c.language.activate();
        tray::translate(cx);
        component::set_locale(i18n::tag());
        w.set_window_title(tr(NAME));
        self.library.input.update(cx, |v, cx| {
            v.set_placeholder(self.library.search_hint(), w, cx)
        });
        self.recorder
            .filter
            .update(cx, |v, cx| v.set_placeholder(tr("搜索命令或快捷键"), w, cx));
        self.studio.translate(w, cx);
    }
    pub(super) fn title_bar(&self, cx: &Cx) -> TitleBar {
        let i = self.i;
        if self.regions.expansion > 0.
            && let Some(track) = self.now()
        {
            let tags = &track.tags;
            let name = if tags.artist.is_empty() {
                tags.title.clone()
            } else {
                format!("{}   ·   {}", tags.title, tags.artist)
            };
            let mut bar = TitleBar::new()
                .bg(transparent_black())
                .border_color(transparent_black())
                .text_color(rgb(0xffffff));
            if cfg!(target_os = "macos") {
                bar = bar.window_controls(false).pl(px(82.));
            }
            let head = row()
                .relative()
                .w_full()
                .gap(px(6.))
                .pr(px(10.))
                .child(
                    icon_button(
                        "collapse-track",
                        "chevron-down",
                        20.,
                        tr("收起播放详情"),
                        0xffffff,
                        0xc4ceff,
                    )
                    .size(px(28.))
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|s, _, w, cx| s.toggle_detail(w, cx))),
                )
                .child(grow())
                .child(
                    title(name, 14., 0xffffff)
                        .opacity(0.90)
                        .text_center()
                        .max_w(relative(0.65))
                        .min_w_0()
                        .truncate()
                        .relative()
                        .left(px(if cfg!(target_os = "macos") { -42. } else { 51. })),
                )
                .child(grow())
                .child(
                    icon_button(
                        "detail-fullscreen",
                        "maximize-2",
                        15.,
                        tr("切换全屏"),
                        0xffffff,
                        0xc4ceff,
                    )
                    .size(px(28.))
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|_, _, w, _| w.toggle_fullscreen())),
                );
            return bar.child(head.flex_1().min_w_0()).caption_buttons(0xffffff);
        }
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
            i.accent,
        )
        .size(px(28.))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|s, e: &ClickEvent, w, cx| {
            let before = s.i;
            s.select_mode(if s.i.dark { 1 } else { 2 }, w, cx);
            s.begin_reveal(before, e.position(), w, cx);
        }));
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
            i.accent,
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
            head.flex_1()
                .min_w_0()
                .child(self.language_menu(cx))
                .child(mode)
                .child(settings)
                .when(!cfg!(target_os = "macos"), |h| {
                    h.child(div().ml(px(6.)).w(px(1.)).h(px(16.)).bg(rgb(i.border)))
                }),
        )
        .caption_buttons(i.ink)
    }

    pub(super) fn library_body(&mut self, w: &mut Window, cx: &mut Cx) -> Div {
        let width = f32::from(w.viewport_size().width);
        let compact = width < 1110.;
        let rail = if i18n::tag() == "ja" {
            206.
        } else if compact {
            176.
        } else {
            195.
        };
        let body = row()
            .size_full()
            .items_stretch()
            .child(self.nav(cx, compact, rail));
        if self.library.scope == Scope::Stats {
            body.child(self.stats(width - rail - 48., w, cx))
        } else if self.library.tracks.is_empty() {
            body.child(self.empty_library(cx))
        } else {
            body.child(self.browser(width - rail, cx))
        }
    }

    fn nav(&self, cx: &mut Cx, compact: bool, rail: f32) -> Div {
        let i = self.i;
        let bg = blend(i.card, i.bg, 65);
        let mut panel = col()
            .id("navigation-tree")
            .w(px(rail))
            .flex_shrink_0()
            .h_full()
            .bg(rgb(bg))
            .border_r_1()
            .border_color(rgb(i.border))
            .pl(px(13.))
            .pr(px(RAIL))
            .pt(px(21.))
            .pb(px(15.))
            .gap(px(5.))
            .child(text(tr("音乐库"), 13., i.sub).px(px(12.)).mb(px(7.)));
        for (index, (scope, caption, icon)) in [
            (Scope::All, tr("全部歌曲"), "music-2"),
            (Scope::Favorites, tr("我的收藏"), "heart"),
            (Scope::Recent, tr("最近播放"), "clock"),
            (Scope::Artists, tr("艺术家"), "user-round"),
            (Scope::Albums, tr("专辑"), "disc-3"),
            (Scope::Stats, tr("统计"), "chart-column"),
        ]
        .into_iter()
        .enumerate()
        {
            let selected = self.library.scope.parent() == scope && self.page == Page::Library;
            let fg = if selected { i.accent } else { i.ink };
            let item = clickable(
                format!("nav-{index}"),
                if selected { i.tint } else { bg },
                if selected {
                    i.tint
                } else {
                    blend(bg, i.accent, 6)
                },
            )
            .h(px(if compact { 37. } else { 41. }))
            .flex_shrink_0()
            .gap(px(10.))
            .px(px(12.))
            .rounded(px(9.))
            .child(glyph(icon, 17., if selected { i.accent } else { i.sub }))
            .child(title(caption, 15., fg).flex_1().min_w_0().truncate());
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
                        icon_button("add-root", "plus", 16., tr("添加文件夹"), i.sub, i.accent)
                            .size(px(26.))
                            .on_click(cx.listener(|s, _, w, cx| s.pick_folder(w, cx))),
                    ),
            );
        let mut folders = col().id("folders").flex_shrink_0().gap(px(4.));
        for (index, root) in self.c.roots.iter().enumerate() {
            let item = BrowseItem::Collection(Scope::Folder(index));
            let selected = (self.library.scope == Scope::Folder(index)
                || self.library.picked == Some(item))
                && self.page == Page::Library;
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
                i.red,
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
                .menu_hint(move |w, cx| Tooltip::new(dir.clone()).build(w, cx))
                .on_click(
                    cx.listener(move |s, e: &ClickEvent, w, cx| s.click_item(item, e, w, cx)),
                ),
            );
        }
        panel = panel.child(folders);
        div().h_full().flex_shrink_0().w(px(rail)).child(
            scroll_pane("library-nav-bar", i, panel.child(self.playlists(bg, cx))).size_full(),
        )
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
        {
            let open = self.license.is_some();
            info = info.child(divider()).child(
                line(tr("应用许可"), tr("GNU GPL 第 3 版 · GPL-3.0-only")).child(
                    button(
                        "app-license",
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
                        } else {
                            match crate::platform::notices::project() {
                                Ok(body) => Some(body.into()),
                                Err(e) => {
                                    s.report(Err(e), "");
                                    None
                                }
                            }
                        };
                        cx.notify();
                    })),
                ),
            );
            if let Some(body) = &self.license {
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
                tr("包含应用、图标和依赖的许可文本。"),
            )
            .child(
                button("export-notices", tr("导出全部"), "file-text", i, false).on_click(
                    cx.listener(|_, _, w, cx| {
                        crate::ui::picker::Picker::save(
                            tr("导出全部许可"),
                            "Waveleaf-LICENSES.txt",
                        )
                        .pick(w, cx, |s, file, _, cx| {
                            s.report(crate::platform::notices::export(&file), tr("许可已导出"));
                            cx.notify();
                        });
                    }),
                ),
            ),
        );
        let mut actions = row().gap(px(11.));
        if self.installed {
            actions = actions.child(
                danger_button("uninstall", tr("卸载听澜"), "trash", i).on_click(cx.listener(
                    |s, _, w, cx| match std::env::current_exe().and_then(|path| {
                        std::process::Command::new(path).arg("--uninstall").spawn()
                    }) {
                        Ok(_) => w.remove_window(),
                        Err(e) => {
                            s.report(Err(e.into()), "");
                            cx.notify();
                        }
                    },
                )),
            );
        }
        col()
            .size_full()
            .gap(px(14.))
            .child(title(tr("关于听澜"), 24., i.ink).pt(px(11.)).pb(px(8.)))
            .child(
                form_scroll("about-scroll", i)
                    .gap(px(15.))
                    .child(info)
                    .child(actions),
            )
    }
    fn keyboard(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Cx) {
        if w.has_active_dialog(cx) || popup::active(w, cx) {
            return;
        }
        let key = e.keystroke.key.as_str();
        if key == "escape" && self.dismiss_color(w, cx) {
            w.prevent_default();
            cx.stop_propagation();
            return;
        }
        let search = self.library.input.focus_handle(cx);
        if key == "enter"
            && e.keystroke.modifiers == Modifiers::default()
            && !e.is_held
            && self.focus.is_focused(w)
            && self.page == Page::Library
            && !self.selection.active
            && let Some(item) = self.library.picked
            && match item {
                BrowseItem::Queue(..) => self.bar.queue_open(),
                _ => !self.detail.open && !self.bar.queue_open(),
            }
        {
            self.open_item(item, w, cx);
        } else if key == "escape" {
            if self.library.picked.take().is_some() {
                cx.notify();
            }
            if self.bar.dismiss() {
                cx.notify();
            } else if self.selection.active {
                self.selection.reset();
                cx.notify();
            } else if self.detail.open {
                self.toggle_detail(w, cx);
            } else if self.studio.editing.is_some() {
                self.load_look(w, cx);
            } else if self.captions.draft.is_some() {
                self.cancel_caption(w, cx);
            } else if self.page != Page::Library {
                self.show_page(Page::Library, w, cx);
            } else if search.is_focused(w) || !self.library.query.is_empty() {
                self.library.input.update(cx, |f, cx| f.clean(w, cx));
                self.focus.focus(w, cx);
            } else {
                w.clear_notifications(cx);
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
        if self.studio.editing.is_none() {
            tray::badge::sync(i.accent, w, cx);
        }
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
        let detail = self.detail.progress(w, cx);
        self.regions.expansion = detail;
        // Register a second face only for a visible lyric surface.
        if detail > 0. || self.page == Page::PlayerLyrics {
            font::registered(cx, self.c.player_style.typeface);
        }
        if self.page == Page::Desktop && self.captions.tab != 0 {
            font::registered(cx, self.c.desktop.typeface);
        }
        let page = if self.captions.draft.is_some() {
            11
        } else if self.studio.editing.is_some() {
            10
        } else {
            self.page as u8
        };
        if self.page == Page::Library {
            self.page_motion.reset(page);
        }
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
            Page::General
            | Page::Appearance
            | Page::Keys
            | Page::PlayerLyrics
            | Page::Desktop
            | Page::Storage
            | Page::Plugins
            | Page::About => {
                body = body.child(self.settings_nav(compact, cx));
                let content = match self.page {
                    Page::General => self.general(cx),
                    Page::Storage => self.storage_settings(cx),
                    Page::Appearance => self.appearance(cx),
                    Page::Keys => self.keys_page(cx),
                    Page::PlayerLyrics => self.player_lyrics_settings(cx),
                    Page::Plugins => self.plugin_page(w, cx),
                    Page::Desktop => self.desktop_settings(w, cx),
                    _ => self.about(cx),
                };
                body = body.child(
                    self.page_motion.apply(
                        page,
                        col()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .px(px(PAGE_PAD))
                            .pt(px(13.))
                            .pb(px(20.))
                            .child(content),
                        w,
                        cx,
                    ),
                );
            }
        }
        let mut root = col()
            .id("waveleaf")
            .size_full()
            .track_focus(&self.focus)
            .font_family(font::family(cx))
            .text_size(px(15.))
            .text_color(rgb(i.ink))
            .bg(rgb(i.card))
            .capture_key_down(cx.listener(Self::shortcut))
            .on_key_down(cx.listener(Self::keyboard))
            .child(self.player_pointer(cx))
            .on_drop(cx.listener(|s, paths: &ExternalPaths, w, cx| {
                if s.page == Page::Library && !w.has_active_dialog(cx) {
                    s.add_roots(paths.paths().to_vec(), w, cx);
                }
            }))
            .child(
                div()
                    .flex_shrink_0()
                    .w_full()
                    .h(component::TITLE_BAR_HEIGHT * (1. - detail)),
            );
        if let Some(note) = self.notice.take() {
            note.display(w, cx);
        }
        if self.selection.working() {
            root = root.child(self.file_progress(cx));
        }
        let root = if self.page == Page::Library && self.transport.current.is_some() {
            root.child(self.player(body, w, cx))
        } else {
            root.child(body)
        };
        root.relative()
            .child(
                // Keep native caption hit regions in this frame's hit test tree.
                div()
                    .absolute()
                    .top_0()
                    .w_full()
                    .h(component::TITLE_BAR_HEIGHT)
                    .child(self.title_bar(cx)),
            )
            .children(self.reveal_layer(w, cx))
            .child(popup::layer(w, cx))
            .children(crate::ui::style::resize::grips(w))
            .children(decision::shield(w, cx))
    }
}
