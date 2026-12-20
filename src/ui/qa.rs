use super::*;
use gpui_kit::base::ElementExt;
use std::path::PathBuf;
pub(crate) fn dest() -> PathBuf {
    // Keep a tour in its starting language's folder even when the tour
    // exercises a live change of language in Settings.
    static DEST: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DEST.get_or_init(|| {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/qa");
        match crate::i18n::tag() {
            "zh-CN" => base,
            tag => base.join(tag),
        }
    })
    .clone()
}
#[cfg(windows)]
pub(crate) fn size_hidden(w: &mut Window, target: Size<Pixels>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{
        Foundation::{HWND, RECT},
        UI::WindowsAndMessaging::*,
    };
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(w).unwrap().as_raw() else {
        unreachable!()
    };
    let hwnd = handle.hwnd.get() as HWND;
    let device = |p: Pixels| (f32::from(p) * w.scale_factor()).round() as i32;
    let mut frame = RECT::default();
    let mut client = RECT::default();
    // Only the hidden test window owned by this process is touched.
    unsafe {
        assert_eq!(IsWindowVisible(hwnd), 0);
        assert_ne!(GetWindowRect(hwnd, &mut frame), 0);
        assert_ne!(GetClientRect(hwnd, &mut client), 0);
        assert_ne!(
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                device(target.width) + frame.right - frame.left - client.right,
                device(target.height) + frame.bottom - frame.top - client.bottom,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOMOVE
            ),
            0
        );
    }
}

#[cfg(not(windows))]
pub(crate) fn size_hidden(w: &mut Window, target: Size<Pixels>) {
    w.resize(target);
}

pub(crate) fn tap(w: &mut gpui_kit::Window, cx: &mut gpui_kit::App, x: f32, y: f32) {
    use gpui_kit::*;
    let position = point(px(x), px(y));
    w.simulate_mouse_move(position, cx);
    w.dispatch_event(
        PlatformInput::MouseDown(MouseDownEvent {
            position,
            button: MouseButton::Left,
            modifiers: Default::default(),
            click_count: 1,
            first_mouse: false,
        }),
        cx,
    );
    w.dispatch_event(
        PlatformInput::MouseUp(MouseUpEvent {
            position,
            button: MouseButton::Left,
            modifiers: Default::default(),
            click_count: 1,
        }),
        cx,
    );
}

use std::time::Duration;
#[derive(Default)]
pub(super) struct Positions(std::collections::HashMap<String, Bounds<Pixels>>);
impl Global for Positions {}
pub(super) fn measure(item: Stateful<Div>, id: SharedString) -> Stateful<Div> {
    item.on_prepaint(move |bounds, _, cx| {
        cx.default_global::<Positions>()
            .0
            .insert(id.to_string(), bounds);
    })
}
fn press(w: &mut Window, cx: &mut App, id: &str) {
    let b = cx
        .global::<Positions>()
        .0
        .get(id)
        .unwrap_or_else(|| panic!("missing control {id}"));
    let p = b.center();
    eprintln!("press {id} at {p:?}");
    tap(w, cx, f32::from(p.x), f32::from(p.y));
}

pub(crate) fn screens() -> Result<()> {
    std::fs::create_dir_all(dest())?;
    let temp = tempfile::tempdir_in(dest())?;
    let (db, mut c) = Store::open(temp.path().to_owned())?;
    c.mode = 1;
    run(db, c);
    Ok(())
}
pub(super) fn capture(w: &mut Window, cx: &mut Cx) {
    let normal = size(px(1216.), px(780.));
    size_hidden(w, normal);
    let music = std::env::var_os("WAVELEAF_TEST_MUSIC")
        .map(PathBuf::from)
        .expect("set WAVELEAF_TEST_MUSIC");
    cx.spawn_in(w, async move |view, cx| {
        for name in [
            "empty",
            "general",
            "presets",
            "palette",
            "back",
            "library",
            "duplicate",
            "all",
            "playing",
            "expanded",
            "collapsed",
            "paused",
            "seek",
            "resume",
            "next",
            "previous",
            "favorite",
            "favorites",
            "all",
            "rapid",
            "dark",
            "volume",
            "volume-zero",
            "filter",
            "clear",
            "compact",
            "general",
            "appearance",
            "picker",
            "picker-dark",
            "custom",
            "saved",
            "language",
            "back",
            "autoplay",
            "repeat-one",
            "general",
            "about",
        ] {
            match name {
                "general" | "expanded" | "collapsed" => {
                    let id = if name == "general" {
                        "settings"
                    } else {
                        "now-cover"
                    };
                    cx.update(|w, cx| press(w, cx, id)).unwrap();
                }
                "presets" | "palette" | "back" => {
                    let id = match name {
                        "presets" => "open-palette",
                        "palette" => "color-action-0-0",
                        _ => "back-library",
                    };
                    cx.update(|w, cx| press(w, cx, id)).unwrap();
                }
                "duplicate" => {
                    view.update_in(cx, |s, w, cx| s.add_roots(vec![music.clone()], w, cx))
                        .unwrap();
                }
                "autoplay" | "repeat-one" => {
                    if name == "repeat-one" {
                        cx.update(|w, cx| press(w, cx, "repeat")).unwrap();
                    }
                    let request = view
                        .update(cx, |s, cx| {
                            assert_eq!(s.c.repeat_one, name == "repeat-one");
                            if !s.transport.playing() {
                                s.toggle_play(cx);
                            }
                            s.seek(s.duration().saturating_sub(700), cx);
                            s.transport.request
                        })
                        .unwrap();
                    for _ in 0..100 {
                        if view
                            .update(cx, |s, _| {
                                s.transport.request != request && s.transport.playing()
                            })
                            .unwrap()
                        {
                            break;
                        }
                        cx.background_executor()
                            .timer(Duration::from_millis(100))
                            .await;
                    }
                    view.update(cx, |s, _| {
                        assert_ne!(s.transport.request, request);
                        assert!(s.transport.playing());
                        assert_eq!(s.transport.current, Some(1));
                    })
                    .unwrap();
                }
                "library" => {
                    view.update_in(cx, |s, w, cx| s.add_roots(vec![music.clone()], w, cx))
                        .unwrap();
                    for _ in 0..1800 {
                        if !view.update(cx, |s, _| s.library.busy).unwrap() {
                            break;
                        }
                        cx.background_executor()
                            .timer(Duration::from_millis(100))
                            .await;
                    }
                    view.update(cx, |s, _| {
                        assert!(!s.library.busy && s.library.tracks.len() >= 2);
                        eprintln!(
                            "tracks {} unplayable {}",
                            s.library.tracks.len(),
                            s.library.invalid
                        );
                    })
                    .unwrap();
                }
                "playing" | "paused" | "next" | "previous" | "favorite" | "appearance"
                | "picker" | "picker-dark" | "about" => {
                    let id = match name {
                        "playing" | "paused" => "play",
                        "favorite" => "heart-0-true",
                        "appearance" => "open-palette",
                        "picker" => "color-action-0-0",
                        "picker-dark" => "mode2",
                        "about" => "open-info",
                        other => other,
                    };
                    cx.update(|w, cx| press(w, cx, id)).unwrap();
                }
                "seek" | "volume" | "custom" | "saved" | "favorites" | "all" => {
                    let id = match name {
                        "seek" => "timeline",
                        "volume" => "volume",
                        "custom" => "quick-3",
                        "saved" => "save-look",
                        "favorites" => "nav-1",
                        _ => "nav-0",
                    };
                    cx.update(|w, cx| press(w, cx, id)).unwrap();
                }
                "resume" => {
                    cx.update(|w, cx| {
                        w.dispatch_event(
                            PlatformInput::KeyDown(KeyDownEvent {
                                keystroke: Keystroke::parse("space").unwrap(),
                                is_held: false,
                                prefer_character_input: false,
                            }),
                            cx,
                        );
                    })
                    .unwrap();
                }
                "rapid" => {
                    cx.update(|w, cx| {
                        for id in ["next", "previous", "next", "previous", "next", "previous"] {
                            press(w, cx, id);
                            w.draw(cx).clear(cx);
                        }
                    })
                    .unwrap();
                }
                "volume-zero" => {
                    cx.update(|w, cx| {
                        let b = cx.global::<Positions>().0["volume"];
                        tap(w, cx, f32::from(b.left()) + 0.2, f32::from(b.center().y));
                    })
                    .unwrap();
                }
                "clear" => {
                    cx.update(|w, cx| {
                        w.dispatch_event(
                            PlatformInput::KeyDown(KeyDownEvent {
                                keystroke: Keystroke::parse("escape").unwrap(),
                                is_held: false,
                                prefer_character_input: false,
                            }),
                            cx,
                        );
                    })
                    .unwrap();
                }
                "filter" => {
                    view.update_in(cx, |s, w, cx| {
                        let q = s.library.tracks[1].tags.title.clone();
                        s.library.input.update(cx, |v, cx| {
                            v.focus(w, cx);
                            v.replace_text_in_range(None, &q, w, cx);
                        });
                    })
                    .unwrap();
                }
                "language" => {
                    view.update_in(cx, |s, w, cx| {
                        let original = i18n::tag();
                        for (language, tag) in [
                            (i18n::Language::English, "en"),
                            (i18n::Language::Japanese, "ja"),
                            (i18n::Language::Chinese, "zh-CN"),
                            (i18n::Language::System, original),
                        ] {
                            s.select_language(language, w, cx);
                            assert_eq!(i18n::tag(), tag);
                            assert_eq!(&*component::locale(), tag);
                            assert_eq!(
                                s.library
                                    .input
                                    .read(cx)
                                    .presentation()
                                    .placeholder()
                                    .as_str(),
                                tr("搜索歌曲、歌手、专辑")
                            );
                        }
                    })
                    .unwrap();
                }
                "dark" => {
                    view.update_in(cx, |s, w, cx| {
                        s.toggle_play(cx);
                        s.select_mode(2, w, cx);
                    })
                    .unwrap();
                }
                "compact" => {
                    cx.update(|w, _| size_hidden(w, size(px(920.), px(590.))))
                        .unwrap();
                }
                _ => {}
            }
            for delay in if name == "library" || name == "playing" {
                vec![300, 390, 790, 600]
            } else {
                vec![225, 365]
            } {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                cx.update(|w, cx| {
                    if name == "empty" || name == "compact" {
                        w.bounds_changed(cx);
                    }
                    w.draw(cx).clear(cx);
                })
                .unwrap();
            }
            view.update_in(cx, |s, w, cx| {
                let path = dest().join(format!("{name}.png"));
                if !matches!(
                    name,
                    "volume-zero"
                        | "back"
                        | "duplicate"
                        | "repeat-one"
                        | "resume"
                        | "rapid"
                        | "all"
                        | "language"
                        | "clear"
                ) {
                    w.render_to_image().unwrap().save(path).unwrap();
                }
                eprintln!(
                    "rendered {name} {:?} {:?} {}ms",
                    s.transport.phase, s.transport.current, s.transport.position
                );
                match name {
                    "playing" => {
                        assert!(s.transport.playing());
                        assert!(s.transport.position > 0);
                    }
                    "general" => assert!(s.page == Page::General),
                    "expanded" => assert!(
                        s.detail.open && s.detail.fraction() > 0.99 && s.transport.playing()
                    ),
                    "collapsed" => assert!(!s.detail.open && s.transport.playing()),
                    "presets" => assert!(s.page == Page::Appearance),
                    "palette" => assert!(s.studio.editing.is_some()),
                    "back" => assert!(s.page == Page::Library && s.studio.editing.is_none()),
                    "duplicate" => {
                        assert_eq!(s.library.scope, Scope::Folder(0));
                        assert_eq!(s.c.roots.len(), 1);
                    }
                    "paused" => assert_eq!(s.transport.phase, Phase::Paused),
                    "seek" => {
                        assert_eq!(s.transport.phase, Phase::Paused);
                        assert!(s.transport.position.abs_diff(s.duration() / 2) < 600);
                    }
                    "resume" => assert!(s.transport.playing()),
                    "favorites" => assert_eq!(s.library.visible.len(), 1),
                    "rapid" => {
                        assert_eq!(s.transport.current, Some(0));
                        assert!(s.transport.playing());
                    }
                    "volume" => assert_eq!(s.c.volume, 50),
                    "volume-zero" => assert_eq!(s.c.volume, 0),
                    "filter" => {
                        assert!(s.library.visible.contains(&1) && !s.library.query.is_empty())
                    }
                    "clear" => {
                        assert_eq!(s.library.visible.len(), s.library.tracks.len());
                        assert!(s.library.query.is_empty());
                    }
                    "custom" => assert_eq!(s.studio.draft.seed.rgb(), 0x059669),
                    "saved" => {
                        assert_eq!(s.c.colors.active().color, 0x059669);
                        assert_eq!(s.c.mode, 2);
                        let from_disk: Config = serde_json::from_slice(
                            &std::fs::read(s.db.root.join("settings.json")).unwrap(),
                        )
                        .unwrap();
                        assert_eq!(from_disk.colors, s.c.colors);
                        assert_eq!(from_disk.favorites, s.c.favorites);
                        assert_eq!(from_disk.roots, s.c.roots);
                        assert_eq!(from_disk.volume, 0);
                        assert_eq!(from_disk.mode, 2);
                        assert_eq!(from_disk.recent.len(), 2);
                    }
                    "next" => assert_eq!(s.transport.current, Some(1)),
                    "previous" => assert_eq!(s.transport.current, Some(0)),
                    "favorite" => assert_eq!(s.c.favorites.len(), 1),
                    "compact" => {
                        size_hidden(w, normal);
                        s.select_mode(1, w, cx);
                    }
                    "appearance" => assert!(s.page == Page::Appearance),
                    "picker" => assert!(s.studio.editing.is_some()),
                    "picker-dark" => assert!(s.i.dark),
                    "about" => {
                        assert!(s.page == Page::About);
                        cx.quit();
                    }
                    _ => {}
                }
            })
            .unwrap();
            if name == "compact" {
                cx.update(|w, cx| {
                    w.bounds_changed(cx);
                    w.draw(cx).clear(cx);
                })
                .unwrap();
            }
        }
    })
    .detach();
}
