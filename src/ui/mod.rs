mod actions;
mod appearance;
mod artwork;
mod browser;
mod flip;
mod library;
mod lifecycle;
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
mod media;
mod motion;
mod native_keys;
mod player;
pub(crate) mod popup;
mod regions;
mod reveal;
mod shell;
mod shortcuts;
mod swatch;
mod transport;
#[cfg_attr(target_os = "linux", path = "tray/linux.rs")]
mod tray;
use artwork::Artwork;
use library::{BrowseItem, Library, Scope, Sort};
use transport::{Drag, Phase, Transport, clock};
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Library,
    General,
    Appearance,
    Keys,
    PlayerLyrics,
    Desktop,
    Storage,
    Plugins,
    About,
}

mod decision;
mod failure;
mod message;
use message::Message;
mod capacity;
pub mod font;
pub(crate) mod path_field;
pub(crate) mod picker;
#[cfg(all(debug_assertions, feature = "qa"))]
pub(crate) mod qa;
mod settings;
pub mod style;
mod widgets;

use crate::{
    domain::config::Config,
    i18n::{self, tf, tr},
    storage::Store,
};
use anyhow::{Result, ensure};
use appearance::Studio;
use gpui_kit::{
    component::{TitleBar, input::InputEvent},
    prelude::FluentBuilder,
    *,
};
use style::{surface, *};
use widgets::*;

pub const NAME: &str = "听澜";
pub const MODES: [(&str, &str); 3] = [("跟随系统", "monitor"), ("浅色", "sun"), ("深色", "moon")];
type Cx<'a> = Context<'a, Center>;

struct Center {
    db: Store,
    profile: Entity<component::input::InputState>,
    save_failures: async_channel::Sender<()>,
    c: Config,
    i: Ink,
    studio: Studio,
    reveal: Option<reveal::Reveal>,
    recorder: shortcuts::Recorder,
    notice: Option<Message>,
    library: Library,
    selection: actions::Selection,
    transport: Transport,
    regions: regions::Regions,
    art: Artwork,
    page: Page,
    plugins: Option<settings::plugins::Hub>,
    space: settings::Space,
    storage_tab: usize,
    log_rows: Option<Result<Vec<String>>>,
    log_read: Option<Task<()>>,
    focus: FocusHandle,
    installed: bool,
    setting_busy: bool,
    page_motion: PageMotion,
    license: Option<SharedString>,
    detail: player::Detail,
    bar: player::Bar,
    desk: player::Desk,
    captions: settings::CaptionSettings,
}

pub(crate) fn window_options() -> WindowOptions {
    let mut opts = TitleBar::window_options();
    #[cfg(target_os = "linux")]
    {
        opts.window_decorations = Some(WindowDecorations::Client);
        opts.app_id = Some("waveleaf".into());
    }
    opts.focus &=
        std::env::var_os("WAVELEAF_NO_ACTIVATE").as_deref() != Some(std::ffi::OsStr::new("1"));
    #[cfg(all(debug_assertions, feature = "qa"))]
    if std::env::args_os().any(|arg| arg == "--snapshots" || arg == "--snap-setup") {
        opts.focus = false;
        opts.show = false;
    }
    opts
}

pub fn run(db: Store, c: Config) {
    let interrupted = db.mark_running();
    use crate::storage::diagnostics::{Event, record};
    record(&db.root, Event::Start);
    if interrupted {
        record(&db.root, Event::Interrupted);
    }
    #[cfg(not(target_os = "linux"))]
    let _instance = crate::installer::running::register();
    let app = gpui_kit::application().with_assets(Icons);
    app.on_reopen(tray::reopen);
    app.run(move |cx| {
        c.motion_mode.apply(cx);
        font::init(cx, c.typeface);
        if interrupted {
            failure::interrupted(cx);
        }
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let size = size(px(1216.), px(780.));
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size, cx))),
            window_min_size: Some(gpui_kit::size(px(920.), px(590.))),
            titlebar: Some(TitlebarOptions {
                title: Some(tr(NAME).into()),
                ..TitleBar::title_bar_options()
            }),
            ..window_options()
        };
        let activate = opts.focus && opts.show;
        let opening = gpui_kit::open_window(opts, cx, move |w, cx| {
            #[cfg(target_os = "linux")]
            crate::linux::use_app_title(w, true);
            #[cfg(windows)]
            if !activate {
                crate::platform::background_window(w);
            }
            let center = cx.new(|cx| Center::new(db, c, w, cx));
            // Direct app quit can bypass the window close request. GPUI will
            // tear down the window before another notice can be painted.
            let quitting = center.downgrade();
            cx.on_app_quit(move |cx| {
                if let Some(view) = quitting.upgrade()
                    && let Err(error) = view.read(cx).flush_playback()
                {
                    crate::startup_error(&error);
                }
                crate::incident::finish();
                std::future::ready(())
            })
            .detach();
            lifecycle::install(&center, w, cx);
            if activate {
                #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
                media::install(&center, w, cx);
                shortcuts::install(&center, w, cx);
            }
            let weak = center.downgrade();
            w.on_window_should_close(cx, move |w, cx| {
                weak.update(cx, |s, cx| s.close_requested(w, cx)).is_err()
            });
            #[cfg(all(debug_assertions, feature = "qa"))]
            if std::env::args_os().any(|arg| arg == "--snapshots") {
                center.update(cx, |_, cx| qa::capture(w, cx));
            }
            if activate {
                w.activate_window();
            }
            center
        });
        crate::check_window(opening, cx);
    });
}

impl Center {
    fn new(db: Store, mut c: Config, w: &mut Window, cx: &mut Cx) -> Self {
        if !c.desktop.remember {
            c.desktop.locked = false;
        }
        Self::monitor_lyrics(w, cx);
        #[cfg(windows)]
        tray::badge::observe_pins(w, cx);
        let studio = Studio::new(&c, w, cx);
        let i = studio.draft.ink(dark(c.mode, w));
        i.apply(cx);
        cx.observe_window_activation(w, |_, w, cx| {
            if w.is_window_active() {
                motion::sync_system(cx);
            }
        })
        .detach();
        cx.observe_window_appearance(w, |s, w, cx| {
            if s.studio.draft.mode == 0 {
                s.preview(w, cx, false);
            }
        })
        .detach();
        let focus = cx.focus_handle();
        focus.focus(w, cx);
        let (save_failures, failures) = async_channel::bounded(1);
        cx.spawn(async move |view, cx| {
            while failures.recv().await.is_ok() {
                if view
                    .update(cx, |s, cx| {
                        // Read the current profile's error. A newer save or a
                        // successful move may already have superseded the signal.
                        if let Some(error) = s.db.take_save_error() {
                            s.report(Err(error), "");
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let transport = Transport::new(c.output.clone(), cx);
        transport.audio.equalize(c.eq.clone(), false);
        let profile = Self::profile_input(&db.root, w, cx);
        let mut s = Self {
            db,
            profile,
            save_failures,
            c,
            i,
            studio,
            reveal: None,
            recorder: shortcuts::Recorder::new(w, cx),
            notice: None,
            library: Library::new(w, cx),
            selection: Default::default(),
            transport,
            regions: regions::Regions::new(w, cx),
            setting_busy: false,
            page_motion: Default::default(),
            license: None,
            detail: player::Detail::default(),
            bar: Default::default(),
            desk: Default::default(),
            captions: Default::default(),
            art: Artwork::new(),
            page: Page::Library,
            plugins: None,
            space: Default::default(),
            storage_tab: 0,
            log_rows: None,
            log_read: None,
            focus,
            installed: crate::installer::installed_here(),
        };
        if !s.c.roots.is_empty() {
            s.scan(cx);
        }
        s
    }
    fn flush_playback(&self) -> Result<()> {
        if self.transport.unsaved > 0 {
            self.db.save(&self.c)
        } else {
            self.db.flush()
        }
    }
    fn save(&mut self) {
        if let Err(e) = self.db.save_playback(&self.c, &self.save_failures) {
            self.report(Err(e), "");
        }
    }
    fn commit(&mut self, next: Config) -> bool {
        match self.db.save(&next) {
            Ok(()) => {
                self.c = next;
                true
            }
            Err(e) => {
                self.report(Err(e), "");
                false
            }
        }
    }
    #[track_caller]
    fn problem(&mut self, key: &'static str) {
        crate::storage::diagnostics::record(
            &self.db.root,
            crate::storage::diagnostics::Event::Warning,
        );
        self.notice = Some(Message::Warning(tr(key).into()));
    }
    fn show_page(&mut self, page: Page, w: &mut Window, cx: &mut Cx) {
        self.close_color(cx);
        self.library.picked = None;
        self.captions.draft = None;
        if self.studio.editing.is_some() {
            self.load_look(w, cx);
        }
        self.notice = None;
        self.detail.open = false;
        self.detail.collapse();
        self.bar.dismiss();
        if !self.desk.enabled() {
            self.detail.reset_lyrics();
        }
        if page == Page::General {
            self.transport.refresh_devices();
        }
        if page == Page::Storage && self.storage_tab == 2 {
            self.load_diagnostics(cx);
        } else {
            self.log_rows = None;
            self.log_read = None;
        }
        self.license = None;
        self.recorder.cancel();
        self.page = page;
        self.focus.focus(w, cx);
        cx.notify();
    }
    #[track_caller]
    fn report(&mut self, result: Result<()>, success: &str) {
        self.notice = match result {
            Ok(()) if success.is_empty() => None,
            Ok(()) => Some(Message::Done(success.to_owned())),
            Err(e) => {
                return self.failed(
                    crate::storage::diagnostics::Event::Error,
                    i18n::user_error(&e),
                );
            }
        }
    }
    #[track_caller]
    fn failed(&mut self, event: crate::storage::diagnostics::Event, message: String) {
        crate::storage::diagnostics::record(&self.db.root, event);
        self.notice = Some(Message::Error(message));
    }
}
use gpui_kit::component::WindowExt;
use std::rc::Rc;
fn ask(
    label: &'static str,
    body: impl Into<SharedString>,
    w: &mut Window,
    cx: &mut Cx,
    action: impl Fn(&mut Center, &mut Window, &mut Cx) + 'static,
) {
    if w.has_active_dialog(cx) {
        return;
    }
    let owner = cx.weak_entity();
    let body = body.into();
    let action = Rc::new(action);
    w.open_alert_dialog(cx, move |a, _, _| {
        let a = a.entrance(gpui_kit::component::dialog::DialogEntrance::Fade);
        let owner = owner.clone();
        let action = action.clone();
        a.confirm()
            .centered()
            .title(label)
            .description(body.clone())
            .width(px(440.))
            .show_cancel(true)
            .ok_text(tr("确认"))
            .cancel_text(tr("取消"))
            .on_ok(move |_, w, cx| {
                let _ = owner.update(cx, |v, cx| {
                    action(v, w, cx);
                    cx.notify();
                });
                true
            })
    });
}

#[cfg(test)]
mod scroll_tests;

#[cfg(test)]
mod tests {
    use super::{Center, Store};
    use gpui_kit::{AppContext, TestAppContext, base::Root};

    #[gpui_kit::test]
    fn clear_shortcuts_requires_confirmation_and_restores_both_scopes(cx: &mut TestAppContext) {
        use crate::domain::shortcuts::{Bindings, Cmd};
        use gpui_kit::{VisualTestContext, component::WindowExt, px, size, test::TestWindowExt};
        let tmp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
        let (db, cfg) = Store::open(tmp.path().to_owned()).unwrap();
        cx.update(gpui_kit::init);
        let mut subject = None;
        let handle = cx.open_window(size(px(920.), px(590.)), |w, cx| {
            let view = cx.new(|cx| Center::new(db, cfg, w, cx));
            subject = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = subject.unwrap();
        let cx = &mut VisualTestContext::from_window(handle.into(), cx);
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            w.activate_window();
            view.update(cx, |v, cx| v.show_page(super::Page::Keys, w, cx));
        });
        let click = |cx: &mut VisualTestContext, id: &'static str| {
            cx.run_until_parked();
            cx.update(|w, cx| w.render_frame(cx));
            let button = cx
                .debug_bounds(id)
                .unwrap_or_else(|| panic!("missing {id}"));
            assert!(button.right() <= px(920.) && button.left() >= px(0.));
            cx.simulate_click(button.center(), Default::default());
            cx.run_until_parked();
        };
        let confirm = |cx: &mut VisualTestContext, action: &str| {
            cx.update(|w, cx| {
                assert!(w.has_active_dialog(cx));
                w.press(action, cx);
            });
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(480));
            cx.run_until_parked();
            cx.update(|w, cx| assert!(!w.has_active_dialog(cx)));
        };
        let keys = |cx: &mut VisualTestContext| cx.update(|_, cx| view.read(cx).c.keys.clone());
        click(cx, "test-Play");
        cx.simulate_keystrokes("space");
        assert_eq!(
            cx.update(|_, cx| view.read(cx).recorder.matched),
            Some((Cmd::Play, true))
        );
        assert_eq!(keys(cx), Bindings::default());
        click(cx, "test-Play");
        cx.simulate_keystrokes("ctrl-e");
        assert_eq!(
            cx.update(|_, cx| view.read(cx).recorder.matched),
            Some((Cmd::Play, false))
        );
        assert_eq!(keys(cx), Bindings::default());
        click(cx, "bind-Play");
        click(cx, "clear-keys");
        confirm(cx, "escape");
        assert_eq!(keys(cx), Bindings::default());
        click(cx, "global-keys");
        click(cx, "clear-keys");
        confirm(cx, "enter");
        assert_eq!(keys(cx), Bindings::cleared());
        assert_eq!(
            Store::read_settings(tmp.path()).unwrap().unwrap().keys,
            Bindings::cleared()
        );
        click(cx, "local-keys");
        click(cx, "restore-Play");
        assert_eq!(keys(cx).key(Cmd::Play), Cmd::Play.default_key());
        assert!(keys(cx).key(Cmd::Toggle).is_empty());
        click(cx, "restore-keys");
        confirm(cx, "enter");
        assert_eq!(keys(cx), Bindings::default());
        assert_eq!(
            Store::read_settings(tmp.path()).unwrap().unwrap().keys,
            Bindings::default()
        );
    }

    #[gpui_kit::test]
    fn contrast_drag_survives_leaving_the_track_and_preview_opens(cx: &mut TestAppContext) {
        use gpui_kit::{MouseButton, component::WindowExt, point};
        use gpui_kit::{VisualTestContext, px, size, test::TestWindowExt};
        let tmp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
        let (db, cfg) = Store::open(tmp.path().to_owned()).unwrap();
        cx.update(gpui_kit::init);
        let mut subject = None;
        let handle = cx.open_window(size(px(1180.), px(746.)), |w, cx| {
            let view = cx.new(|cx| Center::new(db, cfg, w, cx));
            subject = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = subject.unwrap();
        let cx = &mut VisualTestContext::from_window(handle.into(), cx);
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            w.activate_window();
        });
        cx.update(|w, cx| view.update(cx, |v, cx| v.show_page(super::Page::Appearance, w, cx)));
        {
            let id = "color-action-0-0";
            cx.run_until_parked();
            cx.update(|w, cx| w.render_frame(cx));
            let p = cx
                .debug_bounds(id)
                .unwrap_or_else(|| panic!("missing {id}"))
                .center();
            cx.simulate_click(p, Default::default());
        }
        cx.run_until_parked();
        let slider = cx.debug_bounds("theme-track-2").expect("contrast");
        let outside = slider.bottom() + px(85.);
        cx.simulate_mouse_down(slider.center(), MouseButton::Left, Default::default());
        for (x, value) in [
            (slider.left() - px(260.), -100),
            (slider.right() + px(250.), 100),
            (slider.center().x, 0),
        ] {
            cx.simulate_mouse_move(point(x, outside), MouseButton::Left, Default::default());
            cx.run_until_parked();
            cx.update(|_, cx| assert_eq!(view.read(cx).studio.draft.tune.contrast, value));
        }
        let p = point(slider.right() + px(300.), slider.top() - px(155.));
        cx.simulate_mouse_up(p, MouseButton::Left, Default::default());
        cx.simulate_mouse_move(slider.center(), None, Default::default());
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).studio.draft.tune.contrast, 100));
        let color = cx.debug_bounds("preview-color-5").unwrap().center();
        cx.simulate_click(color, Default::default());
        cx.run_until_parked();
        let seed = cx.update(|_, cx| view.read(cx).studio.draft.seed.rgb());
        let plane = cx.debug_bounds("color-plane").expect("color popup plane");
        let strip = cx.debug_bounds("color-hue").expect("color popup hue");
        cx.update(|w, cx| {
            assert!(!w.has_active_dialog(cx));
            assert!(plane.top() >= px(0.) && strip.bottom() <= w.viewport_size().height);
        });
        cx.simulate_click(plane.center(), Default::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            let s = view.read(cx);
            let d = &s.studio.draft;
            assert_eq!(d.seed.rgb(), seed);
            assert_eq!(d.tune.contrast, 100);
            assert!(d.tune.overrides[s.i.dark as usize][5].is_some());
        });
        let format = cx.debug_bounds("color-format").expect("format selector");
        cx.simulate_click(format.center(), Default::default());
        cx.run_until_parked();
        let rgb = cx.debug_bounds("color-RGB").expect("RGB");
        cx.simulate_click(rgb.center(), Default::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("color-value-2").is_some());
        assert!(cx.debug_bounds("reset-swatch").is_none());
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|_, cx| {
            view.update(cx, |v, cx| {
                assert!(v.studio.picker.is_none());
                assert!(v.studio.editing.is_some());
                assert!(v.studio.draft.tune.overrides[v.i.dark as usize][5].is_some());
                v.studio.draft.tune.overrides = [[Some(0x203040); 6]; 2];
                cx.notify();
            });
        });
        cx.run_until_parked();
        let reset = cx
            .debug_bounds("reset-mode-overrides")
            .expect("mode reset")
            .center();
        cx.simulate_click(reset, Default::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            let v = view.read(cx);
            let active = usize::from(v.i.dark);
            assert_eq!(v.studio.draft.tune.overrides[active], [None; 6]);
            assert_eq!(
                v.studio.draft.tune.overrides[1 - active],
                [Some(0x203040); 6]
            );
            assert_eq!(v.studio.draft.tune.contrast, 100);
            assert_eq!(v.studio.draft.seed.rgb(), seed);
        });
    }

    #[gpui_kit::test]
    fn closing_asks_once_and_cancel_keeps_the_decision_open(cx: &mut TestAppContext) {
        use gpui_kit::{component::WindowExt, px, size};
        let tmp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
        let (db, cfg) = Store::open(tmp.path().to_owned()).unwrap();
        cx.update(gpui_kit::init);
        let mut subject = None;
        let window = cx.open_window(size(px(1216.), px(780.)), |w, cx| {
            let view = cx.new(|cx| Center::new(db, cfg, w, cx));
            subject = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = subject.unwrap();
        window
            .update(cx, |_, w, cx| {
                view.update(cx, |s, cx| {
                    assert_eq!(s.c.minimize_to_tray, None);
                    s.close_requested(w, cx);
                    assert!(!w.has_active_dialog(cx));
                });
            })
            .unwrap();
        cx.run_until_parked();
        let prompt = cx.update(|cx| super::decision::current(cx));
        assert_eq!(cx.update(|cx| cx.windows().len()), 1);
        cx.simulate_keystrokes(prompt, "escape");
        cx.run_until_parked();
        cx.update(|cx| {
            assert!(!super::decision::raise(cx));
            view.update(cx, |s, cx| {
                assert_eq!(s.c.minimize_to_tray, None);
                for choice in [true, false] {
                    assert!(s.remember_close(choice, cx));
                    let saved = Store::read_settings(&s.db.root).unwrap().unwrap();
                    assert_eq!(saved.minimize_to_tray, Some(choice));
                }
            });
        });
    }

    #[gpui_kit::test]
    fn tray_quit_on_write_failure_can_cancel_or_exit_without_restoring(cx: &mut TestAppContext) {
        use gpui_kit::{component::WindowExt, px, size};
        let tmp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
        let (db, cfg) = Store::open(tmp.path().to_owned()).unwrap();
        std::fs::create_dir(db.root.join("waveleaf.db")).unwrap();
        cx.update(gpui_kit::init);
        let mut subject = None;
        let window = cx.open_window(size(px(1216.), px(780.)), |w, cx| {
            let view = cx.new(|cx| Center::new(db, cfg, w, cx));
            subject = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = subject.unwrap();
        for (keys, count) in [("escape", 1), ("enter", 1), ("tab enter", 0)] {
            window
                .update(cx, |_, w, cx| {
                    view.update(cx, |s, cx| {
                        s.transport.unsaved = 1;
                        s.tray_action(super::lifecycle::Action::Exit, w, cx);
                        assert!(!w.has_active_dialog(cx));
                    });
                })
                .unwrap();
            cx.run_until_parked();
            let prompt = cx.update(|cx| super::decision::current(cx));
            assert_eq!(cx.update(|cx| cx.windows().len()), 2);
            cx.simulate_keystrokes(prompt, keys);
            cx.run_until_parked();
            assert_eq!(cx.update(|cx| cx.windows().len()), count);
        }
    }

    #[gpui_kit::test]
    async fn playback_write_failure_notifies_the_window_and_recovers(cx: &mut TestAppContext) {
        let tmp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
        let (db, cfg) = Store::open(tmp.path().to_owned()).unwrap();
        // A directory at the file destination prevents the atomic rename on
        // both Windows and macOS without changing permissions or user files.
        let obstacle = db.root.join("waveleaf.db");
        std::fs::create_dir(&obstacle).unwrap();
        cx.update(gpui_kit::init);
        let mut subject = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| Center::new(db, cfg, w, cx));
            subject = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = subject.unwrap();
        cx.executor().allow_parking();
        view.update(cx, |s, _| {
            s.c.volume = 42;
            s.save();
        });
        use gpui_kit::component::WindowExt;
        let window = cx.update(|w, _| w.window_handle());
        cx.condition(&view, |s, cx| {
            // The next paint drains the error into the root overlay.
            matches!(s.notice, Some(super::Message::Error(_)))
                || window
                    .update(cx, |_, w, cx| !w.notifications(cx).is_empty())
                    .unwrap()
        })
        .await;
        cx.run_until_parked();
        cx.update(|w, cx| assert_eq!(w.notifications(cx).len(), 1));
        view.update(cx, |s, _| {
            assert!(s.db.flush().is_err());
            assert!(obstacle.is_dir());
            std::fs::remove_dir(&obstacle).unwrap();
            s.db.flush().unwrap();
            assert_eq!(
                Store::read_settings(&s.db.root).unwrap().unwrap().volume,
                42
            );
            assert!(s.db.take_save_error().is_none());
        });
        cx.executor().forbid_parking();
    }
}
