use super::{Align, Center, Config, Page, Store};
use crate::domain::lyrics::{Desktop, PRESETS, PlayerStyle, Theme};
use gpui_kit::{
    AppContext, ClipboardItem, Entity, TestAppContext, VisualTestContext, base::Root, px, size,
    test::TestWindowExt,
};

struct Desk {
    cx: VisualTestContext,
    view: Entity<Center>,
    home: tempfile::TempDir,
}
impl Desk {
    fn new(cx: &mut TestAppContext, page: Page, tab: usize) -> Self {
        let home = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
        let (db, cfg) = Store::open(home.path().to_owned()).unwrap();
        cx.update(gpui_kit::init);
        let mut view = None;
        let handle = cx.open_window(size(px(920.), px(590.)), |w, cx| {
            let s = cx.new(|cx| Center::new(db, cfg, w, cx));
            view = Some(s.clone());
            Root::new(s, w, cx)
        });
        let view = view.unwrap();
        let mut cx = VisualTestContext::from_window(handle.into(), cx);
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            w.activate_window();
            view.update(cx, |v, cx| {
                v.captions.tab = tab;
                v.show_page(page, w, cx);
            })
        });
        Self { cx, view, home }
    }
    fn draw(&mut self) {
        self.cx.run_until_parked();
        self.cx.update(|w, cx| w.render_frame(cx));
    }
    fn click(&mut self, id: &'static str) {
        self.draw();
        let bounds = self
            .cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("missing {id}"));
        assert!(
            bounds.left() >= px(0.)
                && bounds.top() >= px(0.)
                && bounds.right() <= px(920.)
                && bounds.bottom() <= px(590.),
            "{id}: {bounds:?}"
        );
        self.cx.simulate_click(bounds.center(), Default::default());
        self.draw();
    }
    fn paste(&mut self, id: &'static str, value: &str) {
        self.click(id);
        self.cx
            .update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(value.to_owned())));
        self.cx.simulate_keystrokes("ctrl-a ctrl-v");
        self.draw();
    }
    fn escape(&mut self) {
        self.cx.simulate_keystrokes("escape");
        self.draw();
    }
    fn config(&mut self) -> Config {
        self.cx.update(|_, cx| self.view.read(cx).c.clone())
    }
    fn saved(&self) -> Config {
        Store::read_settings(self.home.path()).unwrap().unwrap()
    }
}

#[gpui_kit::test]
fn player_style_is_available_without_a_track_and_does_not_edit_desktop(cx: &mut TestAppContext) {
    let mut d = Desk::new(cx, Page::PlayerLyrics, 0);
    let initial = d.config();
    assert_eq!(initial.player_style.align, Align::Center);
    d.click("lyrics-plus-0");
    d.click("align-2");
    d.click("lyrics-flag-1");
    let style = d.config().player_style;
    assert_eq!(style.size, initial.player_style.size + 1);
    assert_eq!(style.align, Align::Right);
    assert!(style.roman);
    assert_eq!(style, d.saved().player_style);
    d.click("open-captions");
    d.click("open-sliders-horizontal");
    assert_eq!(style, d.config().player_style);
    d.click("reset-player-lyrics");
    assert_eq!(d.saved().player_style, PlayerStyle::default());
    assert_eq!(d.saved().desktop, initial.desktop);
}

#[gpui_kit::test]
fn lyric_palette_preview_stages_both_modes_and_supports_local_reset(cx: &mut TestAppContext) {
    let mut d = Desk::new(cx, Page::Desktop, 2);
    let initial = d.config();
    assert_eq!(initial.desktop.active_palette(), Some(0));
    assert_eq!(PRESETS[0].0, "朱砂");
    d.click("color-action-0-0");
    d.click("sync-mode");
    d.click("caption-mode-1");
    d.click("ink-0");
    d.paste("color-value-0", "#DA392E");
    d.escape();
    assert!(d.cx.debug_bounds("color-plane").is_none());
    d.click("caption-mode-2");
    d.click("ink-1");
    d.paste("color-value-0", "#ABCDEF");
    d.escape();
    assert_eq!(initial.desktop, d.config().desktop);
    d.click("reset-caption-mode");
    d.click("save-caption");
    let saved = d.saved();
    assert_eq!(saved.desktop.mode, Some(2));
    assert_eq!(saved.mode, initial.mode);
    assert_eq!(saved.desktop.layouts[0].colors.current, 0xda392e);
    assert_eq!(saved.desktop.layouts[1], initial.desktop.layouts[1]);
    assert_eq!(saved.desktop.active_palette(), Some(0));
    assert_eq!(saved.desktop.themes.len(), 1);
    d.click("swatch-0");
    assert!(d.cx.debug_bounds("save-caption").is_none());
    assert_eq!(saved.desktop, d.config().desktop);
    d.click("color-action-0-0");
    d.click("sync-mode");
    d.click("reset-caption-colors");
    d.click("cancel-caption");
    assert_eq!(saved.desktop, d.config().desktop);
    d.click("color-action-0-0");
    d.click("reset-caption-colors");
    d.click("save-caption");
    assert!(d.saved().desktop.themes.is_empty());
    d.click("new-caption-theme");
    d.paste("caption-name", "Lake");
    d.click("ink-3");
    d.paste("color-value-0", "#AABBCC");
    d.escape();
    d.click("save-caption");
    let name = d.saved().desktop.selected.unwrap();
    assert_eq!(name, "Lake");
    let Theme { colors, .. } = d.config().desktop.palette(&name).unwrap();
    assert_eq!(colors[1].shadow, 0xaabbcc);
    assert_eq!(colors[0], initial.desktop.layouts[0].colors);
    d.click("sync-mode");
    assert_eq!(d.saved().mode, 2);
    assert_eq!(d.saved().desktop.mode, None);
    d.click("caption-mode-0");
    assert_eq!(d.saved().mode, 0);
}

#[gpui_kit::test]
fn bg_picker_previews_until_closed_and_reset_leaves_offset_and_behavior(cx: &mut TestAppContext) {
    let mut d = Desk::new(cx, Page::Desktop, 0);
    d.cx.update(|_, cx| {
        d.view.update(cx, |s, cx| {
            s.preference(cx, |c| {
                c.desktop.offset = 230;
                c.desktop.transparency = 61;
                c.desktop.hide_paused = true;
            })
        })
    });
    let base = d.config().desktop;
    d.click("caption-background");
    d.paste("color-value-0", "#225577");
    assert_eq!(
        d.cx.update(|_, cx| d.view.read(cx).preview_background()),
        0x225577
    );
    assert_eq!(d.saved().desktop, base);
    d.escape();
    assert_eq!(d.saved().desktop.background, 0x225577);
    d.click("reset-caption-background");
    assert_eq!(
        d.saved().desktop,
        Desktop {
            background: Desktop::default().background,
            transparency: Desktop::default().transparency,
            ..base
        }
    );
}
