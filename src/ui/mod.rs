mod appearance;
mod artwork;
mod browser;
mod library;
mod lifecycle;
mod player;
mod regions;
mod shell;
mod transport;
mod tray;
use artwork::Artwork;
use library::{Library, Scope, Sort};
use transport::{Drag, Phase, Transport, clock};
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Library,
    General,
    Appearance,
    About,
}

pub mod font;
pub(crate) mod path_field;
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

struct Notice {
    message: String,
    error: bool,
}

struct Center {
    db: Store,
    profile: Entity<component::input::InputState>,
    save_failures: async_channel::Sender<()>,
    c: Config,
    i: Ink,
    studio: Studio,
    notice: Option<Notice>,
    library: Library,
    transport: Transport,
    regions: regions::Regions,
    art: Artwork,
    page: Page,
    focus: FocusHandle,
    installed: bool,
    setting_busy: bool,
    page_motion: PageMotion,
    license: Option<(bool, SharedString)>,
    detail: player::Detail,
}

pub(crate) fn window_options() -> WindowOptions {
    let mut opts = TitleBar::window_options();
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
    let _instance = crate::installer::running::register();
    let app = gpui_kit::application().with_assets(Icons);
    app.on_reopen(tray::reopen);
    app.run(move |cx| {
        if let Err(e) = font::init(cx) {
            crate::startup_failed(e);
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
                    && let Err(error) = view.read(cx).db.flush()
                {
                    crate::startup_error(&error);
                }
                std::future::ready(())
            })
            .detach();
            lifecycle::install(&center, w, cx);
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
    fn new(db: Store, c: Config, w: &mut Window, cx: &mut Cx) -> Self {
        let studio = Studio::new(&c, w, cx);
        let i = studio.draft.ink(dark(c.mode, w));
        i.apply(cx);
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
        let profile = Self::profile_input(&db.root, w, cx);
        let mut s = Self {
            db,
            profile,
            save_failures,
            c,
            i,
            studio,
            notice: None,
            library: Library::new(w, cx),
            transport,
            regions: regions::Regions::new(w, cx),
            setting_busy: false,
            page_motion: Default::default(),
            license: None,
            detail: player::Detail::default(),
            art: Artwork::new(),
            page: Page::Library,
            focus,
            installed: crate::installer::installed_here(),
        };
        if !s.c.roots.is_empty() {
            s.scan(cx);
        }
        s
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
    fn problem(&mut self, key: &'static str) {
        self.notice = Some(Notice {
            message: tr(key).into(),
            error: true,
        });
    }
    fn show_page(&mut self, page: Page, w: &mut Window, cx: &mut Cx) {
        if self.studio.editing.is_some() {
            self.load_look(w, cx);
        }
        self.notice = None;
        self.detail = player::Detail::default();
        if page == Page::General {
            self.transport.refresh_devices();
        }
        self.license = None;
        self.page = page;
        self.focus.focus(w, cx);
        cx.notify();
    }
    fn report(&mut self, result: Result<()>, success: &str) {
        self.notice = match result {
            Ok(()) if success.is_empty() => None,
            Ok(()) => Some(Notice {
                message: success.to_owned(),
                error: false,
            }),
            Err(e) => Some(Notice {
                message: i18n::user_error(&e),
                error: true,
            }),
        }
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
        let owner = owner.clone();
        let action = action.clone();
        a.confirm()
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
mod tests {
    use super::{Center, Store};
    use gpui_kit::{AppContext, TestAppContext, base::Root};

    #[gpui_kit::test]
    fn closing_asks_once_and_cancel_keeps_the_decision_open(cx: &mut TestAppContext) {
        use gpui_kit::component::WindowExt;
        let tmp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
        let (db, cfg) = Store::open(tmp.path().to_owned()).unwrap();
        cx.update(gpui_kit::init);
        let mut subject = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| Center::new(db, cfg, w, cx));
            subject = Some(view.clone());
            Root::new(view, w, cx)
        });
        let view = subject.unwrap();
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                assert_eq!(s.c.minimize_to_tray, None);
                s.close_requested(w, cx);
                assert!(w.has_active_dialog(cx));
                w.close_dialog(cx);
                assert!(!w.has_active_dialog(cx));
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
    async fn playback_write_failure_notifies_the_window_and_recovers(cx: &mut TestAppContext) {
        let tmp = tempfile::tempdir_in(env!("OUT_DIR")).unwrap();
        let (db, cfg) = Store::open(tmp.path().to_owned()).unwrap();
        // A directory at the file destination prevents the atomic rename on
        // both Windows and macOS without changing permissions or user files.
        let obstacle = db.root.join("settings.json");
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
        cx.condition(&view, |s, _| s.notice.as_ref().is_some_and(|n| n.error))
            .await;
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
