use super::*;
#[cfg(windows)]
mod system;
use gpui_kit::base::ElementExt;
use std::path::PathBuf;
#[cfg(windows)]
pub(super) use system::check_popup;
pub(crate) fn dest() -> PathBuf {
    // Keep a tour in its starting language's folder even when the tour
    // exercises a live change of language in Settings.
    static DEST: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DEST.get_or_init(|| {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/qa");
        let base = match std::env::var("WAVELEAF_QA_RUN") {
            Ok(run)
                if !run.is_empty()
                    && run.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') =>
            {
                base.join(run)
            }
            _ => base,
        };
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
    click(w, cx, point(px(x), px(y)), 1);
}
fn click(w: &mut Window, cx: &mut App, position: Point<Pixels>, click_count: usize) {
    use gpui_kit::*;
    w.simulate_mouse_move(position, cx);
    w.dispatch_event(
        PlatformInput::MouseDown(MouseDownEvent {
            position,
            button: MouseButton::Left,
            modifiers: Default::default(),
            click_count,
            first_mouse: false,
        }),
        cx,
    );
    w.dispatch_event(
        PlatformInput::MouseUp(MouseUpEvent {
            position,
            button: MouseButton::Left,
            modifiers: Default::default(),
            click_count,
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
pub(crate) fn press(w: &mut Window, cx: &mut App, id: &str) {
    let b = cx
        .global::<Positions>()
        .0
        .get(id)
        .unwrap_or_else(|| panic!("missing control {id}"));
    let p = b.center();
    eprintln!("press {id} at {p:?}");
    tap(w, cx, f32::from(p.x), f32::from(p.y));
}

pub(super) fn capture_popup(w: &mut Window, name: &str, hovered: bool) {
    let image = w.render_to_image().unwrap();
    let (width, height) = image.dimensions();
    for x in [0, width - 1] {
        for y in [0, height - 1] {
            assert_eq!(image.get_pixel(x, y)[3], 0, "opaque corner in {name}");
        }
    }
    assert_eq!(
        image.get_pixel(width / 2, height / 4)[3] > 0,
        hovered,
        "{name}"
    );
    image.save(dest().join(format!("{name}.png"))).unwrap();
}

pub(crate) fn screens() -> Result<()> {
    std::fs::create_dir_all(dest())?;
    let temp = tempfile::tempdir_in(dest())?;
    let (db, mut c) = Store::open(temp.path().to_owned())?;
    c.mode = 1;
    run(db, c);
    Ok(())
}
// Exercise real hourly, weekly and monthly buckets in the temporary QA
// library. The tour never opens a configured profile.
fn listening_sample(s: &mut Center) {
    use chrono::{Duration, Local};
    use std::sync::Arc;
    let now = Local::now();
    let history = Arc::make_mut(&mut s.c.listening);
    let tracks = &s.library.tracks;
    for n in (1..=58).rev() {
        let date = now.date_naive() - Duration::days(n);
        for (i, hour) in [8, 12, 18, 20, 21].into_iter().enumerate() {
            if (n + i as i64) % 4 == 0 {
                continue;
            }
            let Some(end) = date
                .and_hms_opt(hour + (n % 3) as u32, 32, 0)
                .and_then(|t| t.and_local_timezone(Local).earliest())
            else {
                continue;
            };
            let track = &tracks[(n as usize + 3 * i) % tracks.len()];
            let ms =
                (91000 + ((n as u64 * 971 + i as u64 * 13_571) % 125000)).min(track.tags.millis);
            history.add_at(&track.path, ms, true, end);
        }
    }
}

pub(super) fn capture(w: &mut Window, cx: &mut Cx) {
    let normal = size(px(1216.), px(780.));
    size_hidden(w, normal);
    let music = std::env::var_os("WAVELEAF_TEST_MUSIC")
        .map(PathBuf::from)
        .expect("set WAVELEAF_TEST_MUSIC");
    #[cfg(windows)]
    if std::env::args_os().any(|arg| arg == "--check-session") {
        let view = cx.entity();
        super::media::install(&view, w, cx);
        system::check(w, music, cx);
        return;
    }
    cx.spawn_in(w, async move |view, cx| {
        #[cfg(not(target_os = "linux"))]
        cx.update(|_, cx| super::tray::capture(dest(), cx))
            .unwrap()
            .await;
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
            "navigation",
            "expanded",
            "lyric-panel",
            "lyric-close",
            "collapsed",
            "paused",
            "desktop-open",
            "desktop-locked",
            "desktop-unlocked",
            "desktop-close",
            "seek",
            "resume",
            "next",
            "previous",
            "favorite",
            "favorites",
            "all",
            "rapid",
            "dark",
            "volume-panel",
            "volume-bridge",
            "volume",
            "volume-zero",
            "output-flyout",
            "flyout-away",
            "filter",
            "clear",
            "track-menu",
            "track-details",
            "selection",
            "artists",
            "albums",
            "album-sort",
            "statistics",
            "stats-hover",
            "format-chart",
            "quality-chart",
            "chart-mono",
            "chart-light",
            "chart-color",
            "chart-dark",
            "collapse-chart",
            "range-week",
            "range-month",
            "range-year",
            "range-all",
            "return-all",
            "queue-panel",
            "queue-locate",
            "queue-close",
            "eq-open",
            "equalizer",
            "eq-drag",
            "eq-advanced",
            "eq-headphones",
            "eq-close",
            "eq-small",
            "compact",
            "general",
            "player-lyrics",
            "desk-settings",
            "desk-layout",
            "desk-palettes",
            "desk-palettes-dark",
            "desk-editor",
            "desk-dark",
            "desk-swatch",
            "desk-new",
            "keys",
            "plugins",
            "storage",
            "locations",
            "activity",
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
                "desktop-open" => cx.update(|w, cx| press(w, cx, "desktop-lyrics")).unwrap(),
                "desktop-close" => cx
                    .update(|w, cx| {
                        let center = view.upgrade().unwrap();
                        assert!(!center.read(cx).transport.playing());
                        // While paused the overlay itself offers no unlock handle.
                        for (id, enabled, locked) in [
                            ("desktop-lyrics-lock", true, true),
                            ("desktop-lyrics-lock", true, false),
                            ("desktop-lyrics-lock", true, true),
                            ("desktop-lyrics", false, true),
                            ("desktop-lyrics-lock", false, false),
                        ] {
                            press(w, cx, id);
                            let s = center.read(cx);
                            assert_eq!((s.desk.enabled(), s.c.desktop.locked), (enabled, locked));
                            assert!(s.c.desktop.topmost && !s.c.desktop.visible(false, false));
                        }
                    })
                    .unwrap(),
                "desktop-locked" | "desktop-unlocked" => view
                    .update(cx, |s, cx| {
                        let d = &mut s.c.desktop;
                        assert_eq!(d.locked, name == "desktop-locked");
                        d.topmost = !d.locked;
                        d.mode = Some(if d.locked { 2 } else { 1 });
                        d.layouts[1].size = 44;
                        d.layouts[1].roman = true;
                        d.layouts[1].align = crate::domain::lyrics::Align::Stagger;
                        cx.notify();
                    })
                    .unwrap(),
                "output-flyout" | "flyout-away" => {
                    cx.update(|w, cx| {
                        press(w, cx, "devices");
                        w.simulate_mouse_move(point(px(311.), px(90.)), cx);
                    })
                    .unwrap();
                }
                "track-menu" => cx
                    .update(|w, cx| {
                        let position = cx.global::<Positions>().0["song-0"].center();
                        w.simulate_mouse_move(position, cx);
                        w.dispatch_event(
                            PlatformInput::MouseDown(MouseDownEvent {
                                button: MouseButton::Right,
                                position,
                                click_count: 1,
                                first_mouse: false,
                                modifiers: Default::default(),
                            }),
                            cx,
                        );
                        w.dispatch_event(
                            PlatformInput::MouseUp(MouseUpEvent {
                                button: MouseButton::Right,
                                position,
                                click_count: 1,
                                modifiers: Default::default(),
                            }),
                            cx,
                        );
                    })
                    .unwrap(),
                "selection" => cx
                    .update(|w, cx| {
                        assert!(w.has_active_dialog(cx));
                        w.close_dialog(cx);
                        w.draw(cx).clear(cx);
                    })
                    .unwrap(),
                "artists" | "albums" | "statistics" | "return-all" | "track-details"
                | "queue-panel" | "queue-locate" | "queue-close" | "lyric-panel"
                | "lyric-close" | "album-sort" | "player-lyrics" | "desk-settings" | "keys"
                | "plugins" | "storage" => {
                    if name == "statistics" {
                        view.update(cx, |s, _| listening_sample(s)).unwrap();
                    }
                    let id = match name {
                        "artists" => "nav-3",
                        "albums" => "nav-4",
                        "statistics" => "nav-5",
                        "return-all" => "nav-0",
                        "album-sort" => "sort-options",
                        "queue-panel" => "queue",
                        "queue-locate" => "queue-locate",
                        "lyric-panel" => "lyric-style",
                        "track-details" => "menu-details",
                        "player-lyrics" => "open-sliders-horizontal",
                        "desk-settings" => "open-captions",
                        "keys" => "open-keyboard",
                        "plugins" => "open-puzzle",
                        "storage" => "open-hard-drive",
                        _ => "close-player-panel",
                    };
                    use crate::domain::lyrics::Align;
                    if name == "lyric-close" {
                        view.update(cx, |s, _| assert_eq!(s.c.player_style.align, Align::Center))
                            .unwrap();
                        cx.update(|w, cx| {
                            press(w, cx, "align-2");
                            w.draw(cx).clear(cx);
                        })
                        .unwrap();
                    }
                    cx.update(|w, cx| press(w, cx, id)).unwrap();
                    if name == "player-lyrics" {
                        view.update(cx, |s, _| assert_eq!(s.c.player_style.align, Align::Right))
                            .unwrap();
                        cx.update(|w, cx| {
                            w.draw(cx).clear(cx);
                            press(w, cx, "align-1");
                        })
                        .unwrap();
                    }
                }
                "stats-hover" => cx
                    .update(|w, cx| {
                        let b = cx.global::<Positions>().0["chart-hours"];
                        w.simulate_mouse_move(b.center(), cx);
                    })
                    .unwrap(),
                "chart-light" | "chart-dark" => view
                    .update_in(cx, |s, w, cx| {
                        assert_eq!(s.c.chart_mono, name == "chart-light");
                        s.select_mode(if name == "chart-light" { 1 } else { 2 }, w, cx);
                    })
                    .unwrap(),
                "chart-mono" | "chart-color" | "format-chart" | "quality-chart"
                | "collapse-chart" | "range-week" | "range-month" | "range-year" | "range-all" => {
                    cx.update(|w, cx| press(w, cx, name)).unwrap()
                }
                "eq-small" => {
                    cx.update(|w, cx| {
                        size_hidden(w, size(px(920.), px(590.)));
                        w.bounds_changed(cx);
                        w.draw(cx).clear(cx);
                        press(w, cx, "equalizer");
                    })
                    .unwrap();
                }
                "eq-drag" => cx
                    .update(|w, cx| {
                        let b = cx.global::<Positions>().0["eq-chart"];
                        let p = point(
                            b.left() + b.size.width * (1. / 3.0_f32) * ((31. / 20.0_f32).log10()),
                            b.center().y,
                        );
                        let q = point(p.x, b.top() + b.size.height * 0.25);
                        w.dispatch_event(
                            PlatformInput::MouseDown(MouseDownEvent {
                                position: p,
                                button: MouseButton::Left,
                                modifiers: Default::default(),
                                click_count: 1,
                                first_mouse: false,
                            }),
                            cx,
                        );
                        w.dispatch_event(
                            PlatformInput::MouseMove(MouseMoveEvent {
                                position: q,
                                pressed_button: Some(MouseButton::Left),
                                modifiers: Default::default(),
                            }),
                            cx,
                        );
                        w.dispatch_event(
                            PlatformInput::MouseUp(MouseUpEvent {
                                position: q,
                                button: MouseButton::Left,
                                modifiers: Default::default(),
                                click_count: 1,
                            }),
                            cx,
                        );
                    })
                    .unwrap(),
                "eq-open" | "equalizer" | "eq-advanced" | "eq-headphones" | "eq-close" => {
                    if name == "eq-headphones" {
                        view.update(cx, |s, cx| {
                            let mut cfg = s.c.clone();
                            let e = std::sync::Arc::make_mut(&mut cfg.eq);
                            e.headphones.insert(
                                "Studio 20".into(),
                                crate::domain::equalizer::Curve::preset(2),
                            );
                            e.choose(Some("Studio 20".into()));
                            e.remember();
                            assert!(s.commit(cfg));
                            s.transport.audio.equalize(s.c.eq.clone(), false);
                            cx.notify();
                        })
                        .unwrap();
                    }
                    let id = match name {
                        "eq-open" => "equalizer",
                        "equalizer" => "eq-factory-1",
                        "eq-advanced" => "eq-tab-3",
                        "eq-headphones" => "eq-tab-1",
                        _ => "close-player-panel",
                    };
                    cx.update(|w, cx| press(w, cx, id)).unwrap();
                }
                "desk-palettes-dark" => cx.update(|w, cx| press(w, cx, "caption-mode-2")).unwrap(),
                "desk-editor" | "desk-dark" | "desk-swatch" => cx
                    .update(|w, cx| {
                        press(
                            w,
                            cx,
                            match name {
                                "desk-editor" => "color-action-0-0",
                                "desk-dark" => "caption-mode-2",
                                _ => "ink-0",
                            },
                        );
                    })
                    .unwrap(),
                "desk-new" => {
                    view.update_in(cx, |s, w, cx| {
                        s.cancel_caption(w, cx);
                    })
                    .unwrap();
                    cx.update(|w, cx| {
                        w.draw(cx).clear(cx);
                        press(w, cx, "new-caption-theme");
                    })
                    .unwrap();
                }
                "locations" | "desk-layout" | "desk-palettes" | "activity" => view
                    .update(cx, |s, cx| {
                        if name == "locations" {
                            s.storage_tab = 1;
                        } else if name == "activity" {
                            s.storage_tab = 2;
                            s.load_diagnostics(cx);
                        } else {
                            s.captions.tab = if name == "desk-layout" { 1 } else { 2 };
                        }
                        cx.notify();
                    })
                    .unwrap(),
                "navigation" => {
                    let scrolling = view
                        .update(cx, |s, cx| {
                            if !s.library.scroll.is_scrollable() || s.library.sections.is_none() {
                                return false;
                            }
                            s.library
                                .scroll
                                .scroll_to_item_strict(6, ScrollStrategy::Top);
                            cx.notify();
                            true
                        })
                        .unwrap();
                    if !scrolling {
                        continue;
                    }
                    cx.update(|w, cx| {
                        let edge = cx.global::<Positions>().0["index-trigger"].center();
                        w.simulate_mouse_move(edge, cx);
                        w.draw(cx).clear(cx);
                    })
                    .unwrap();
                }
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
                        cx.update(|w, cx| press(w, cx, "play-mode")).unwrap();
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(220))
                            .await;
                        cx.update(|w, cx| {
                            w.draw(cx).clear(cx);
                            press(w, cx, "mode-repeat-one");
                        })
                        .unwrap();
                    }
                    let request = view
                        .update(cx, |s, cx| {
                            assert_eq!(
                                s.c.play_mode == crate::domain::queue::PlayMode::RepeatOne,
                                name == "repeat-one"
                            );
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
                "paused" => {
                    let index = view
                        .update(cx, |s, _| s.transport.current.unwrap())
                        .unwrap();
                    let at = cx
                        .update(|w, cx| {
                            let at = cx.global::<Positions>().0[&format!("song-{index}")].center();
                            click(w, cx, at, 1);
                            w.draw(cx).clear(cx);
                            at
                        })
                        .unwrap();
                    view.update(cx, |s, _| {
                        assert!(s.transport.playing());
                        assert_eq!(s.library.picked, Some(BrowseItem::Track(index)));
                    })
                    .unwrap();
                    cx.update(|w, cx| click(w, cx, at, 2)).unwrap();
                }
                "playing" | "next" | "previous" | "favorite" | "appearance" | "picker"
                | "picker-dark" | "about" => {
                    let id = match name {
                        "playing" => "play",
                        "favorite" => "heart-0-true",
                        "appearance" => "open-palette",
                        "picker" => "color-action-0-0",
                        "picker-dark" => "mode2",
                        "about" => "open-info",
                        other => other,
                    };
                    cx.update(|w, cx| press(w, cx, id)).unwrap();
                }
                "custom" => {
                    view.update_in(cx, |s, w, cx| {
                        s.studio.fields[0].update(cx, |entry, cx| {
                            entry.focus(w, cx);
                            entry.replace_text_in_range(
                                Some(0..entry.value().len()),
                                "#059669",
                                w,
                                cx,
                            );
                        });
                    })
                    .unwrap();
                }
                "volume-panel" | "volume-bridge" => cx
                    .update(|w, cx| {
                        let controls = &cx.global::<Positions>().0;
                        let button = controls["volume-button"];
                        let mut at = button.center();
                        if name == "volume-bridge" {
                            at.y = (button.top() + controls["player-panel"].bottom()) / 2.;
                        }
                        w.simulate_mouse_move(at, cx);
                    })
                    .unwrap(),
                "volume" => cx
                    .update(|w, cx| {
                        let center = view.upgrade().unwrap();
                        press(w, cx, "volume");
                        w.dispatch_event(
                            PlatformInput::KeyDown(KeyDownEvent {
                                keystroke: Keystroke::parse("up").unwrap(),
                                is_held: false,
                                prefer_character_input: false,
                            }),
                            cx,
                        );
                        assert_eq!(center.read(cx).volume(), 55);
                        w.dispatch_event(
                            PlatformInput::Scroll(ScrollEvent {
                                position: cx.global::<Positions>().0["volume"].center(),
                                delta: ScrollDelta::Pixels(point(px(0.), px(-120.))),
                                ..Default::default()
                            }),
                            cx,
                        );
                        assert_eq!(center.read(cx).volume(), 50);
                        for expected in [0, 50] {
                            press(w, cx, "volume-button");
                            let s = center.read(cx);
                            assert_eq!((s.volume(), s.c.volume), (expected, 50));
                            assert!(s.bar.is_open());
                        }
                    })
                    .unwrap(),
                "seek" | "saved" | "favorites" | "all" => {
                    let id = match name {
                        "seek" => "timeline",
                        "saved" => "save-look",
                        "favorites" => "nav-1",
                        _ => "nav-0",
                    };
                    cx.update(|w, cx| {
                        if name == "all" {
                            w.clear_notifications(cx);
                        }
                        press(w, cx, id)
                    })
                    .unwrap();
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
                        let center = view.upgrade().unwrap();
                        tap(w, cx, f32::from(b.center().x), f32::from(b.bottom()) - 0.2);
                        assert_eq!(center.read(cx).volume(), 0);
                        press(w, cx, "volume-button");
                        assert_eq!(center.read(cx).volume(), 50);
                        tap(w, cx, f32::from(b.center().x), f32::from(b.bottom()) - 0.2);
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
                                tr("搜索歌曲、艺术家、专辑")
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
                    cx.update(|w, cx| {
                        press(w, cx, "close-player-panel");
                        size_hidden(w, size(px(920.), px(590.)))
                    })
                    .unwrap();
                }
                _ => {}
            }
            if name == "selection" {
                cx.background_executor()
                    .timer(Duration::from_millis(340))
                    .await;
                cx.update(|w, cx| {
                    for id in ["batch", "song-0", "song-1"] {
                        w.draw(cx).clear(cx);
                        press(w, cx, id);
                    }
                })
                .unwrap();
            }
            for delay in if matches!(
                name,
                "statistics"
                    | "format-chart"
                    | "quality-chart"
                    | "stats-hover"
                    | "chart-mono"
                    | "chart-light"
                    | "chart-color"
                    | "chart-dark"
            ) {
                // Offscreen windows receive no compositor frames. Advance the plot's
                // real entrance and hover transitions before capturing their final state.
                vec![38; 24]
            } else if name == "library" || name == "playing" {
                vec![300, 390, 790, 600]
            } else {
                vec![225, 365]
            } {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                cx.update(|w, cx| {
                    if matches!(
                        name,
                        "statistics"
                            | "format-chart"
                            | "quality-chart"
                            | "stats-hover"
                            | "chart-mono"
                            | "chart-light"
                            | "chart-color"
                            | "chart-dark"
                    ) {
                        w.simulate_next_frame(cx);
                    }
                    if name == "empty" || name == "compact" {
                        w.bounds_changed(cx);
                    }
                    w.draw(cx).clear(cx);
                })
                .unwrap();
            }
            if name == "empty" {
                cx.update(|w, cx| {
                    super::reveal::samples::rapid_switch(
                        &view.upgrade().unwrap(),
                        &dest(),
                        w,
                        cx,
                        |w, cx| press(w, cx, "mode"),
                    );
                })
                .unwrap();
            }
            #[cfg(windows)]
            if matches!(name, "desktop-open" | "desktop-unlocked") {
                let popup = view.update(cx, |s, _| s.desk.qa_window()).unwrap();
                system::check_drag(popup, name == "desktop-open", cx);
            }
            if name.starts_with("desktop-") {
                // Both windows render the same Center. Borrow only the
                // entity here so the popup can be queried independently.
                view.update(cx, |s, cx| {
                    if name == "desktop-close" {
                        assert!(!s.desk.enabled());
                        s.c.desktop = Default::default();
                        cx.notify();
                    } else {
                        s.desk.check_hidden(name, cx);
                    }
                })
                .unwrap();
                continue;
            }
            if matches!(name, "artists" | "albums") {
                cx.update(|w, cx| {
                    let card = cx.global::<Positions>().0["collection-0"];
                    let cover = card.center() - point(px(0.), px(26.));
                    w.simulate_mouse_move(cover, cx);
                    w.draw(cx).clear(cx);
                    let positions = &cx.global::<Positions>().0;
                    assert!(!positions.contains_key("collection-play-0"));
                    assert!(!positions.contains_key("collection-menu-0"));
                })
                .unwrap();
            }
            view.update_in(cx, |s, w, cx| {
                let path = dest().join(format!("{name}.png"));
                if !matches!(
                    name,
                    "volume-bridge"
                        | "volume-zero"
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
                    "volume-panel" | "volume-bridge" => {
                        assert!(s.bar.is_open());
                        assert_eq!(s.volume(), Config::DEFAULT_VOLUME);
                    }
                    "volume-zero" => {
                        assert_eq!(s.c.volume, 0);
                        assert_eq!(s.transport.current, Some(0));
                    }
                    "flyout-away" => assert!(!s.bar.is_open()),
                    "equalizer" => {
                        assert_eq!(s.c.eq.session.current.personal.preset_id(), Some(1));
                        assert!(s.c.eq.session.current.enabled);
                    }
                    "eq-drag" => assert_eq!(s.c.eq.session.current.personal.bands[0].gain, 6.),
                    "eq-small" | "eq-advanced" | "eq-headphones" => {
                        assert!(s.bar.is_open());
                        let p = cx.global::<Positions>().0["player-panel"];
                        assert!(p.top() > px(30.) && p.bottom() < w.viewport_size().height);
                    }
                    "eq-close" => assert!(!s.bar.is_open()),
                    "output-flyout" | "lyric-panel" => assert!(s.bar.is_open()),
                    "queue-panel" | "queue-locate" => {
                        assert!(s.bar.queue_open());
                        let p = cx.global::<Positions>().0["player-panel"];
                        assert!((w.viewport_size().width - p.right()).abs() < px(1.));
                        assert!(p.size.height > w.viewport_size().height * 0.55);
                        assert!(p.size.width <= px(425.));
                    }
                    "queue-close" => assert!(!s.bar.is_open()),
                    "track-menu" | "album-sort" => {
                        assert!(popup::active(w, cx));
                    }
                    "selection" => assert!(s.selection.active && s.selection.selected.len() == 2),
                    "artists" => assert_eq!(s.library.scope, Scope::Artists),
                    "albums" => assert_eq!(s.library.scope, Scope::Albums),
                    "statistics" => assert_eq!(s.library.scope, Scope::Stats),
                    "player-lyrics" => {
                        assert!(s.page == Page::PlayerLyrics);
                        assert_eq!(s.c.player_style.align, crate::domain::lyrics::Align::Center);
                    }
                    "desk-settings" => assert!(s.page == Page::Desktop),
                    "keys" => assert!(s.page == Page::Keys),
                    "plugins" => assert!(s.page == Page::Plugins),
                    "activity" => assert!(s.page == Page::Storage && s.log_rows.is_some()),
                    "playing" => {
                        assert!(s.transport.playing());
                        assert!(s.transport.position > 0);
                    }
                    "navigation" => {
                        let bounds = &cx.global::<Positions>().0;
                        let (top, locate, index) = (
                            bounds["back-to-top"],
                            bounds["locate"],
                            bounds["song-index"],
                        );
                        assert!(top.right() < locate.left() && locate.right() < index.left());
                        assert!(
                            (index.center().y - bounds["index-trigger"].center().y).abs() <= px(1.)
                        );
                        s.library
                            .scroll
                            .scroll_to_item_strict(0, ScrollStrategy::Top);
                        cx.notify();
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
                        let from_disk = crate::storage::Store::read_settings(&s.db.root)
                            .unwrap()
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
                        let positions = &cx.global::<Positions>().0;
                        assert!(
                            positions["add-playlist"].right()
                                <= positions["add-root"].right() + px(1.)
                        );
                        size_hidden(w, normal);
                        s.select_mode(1, w, cx);
                    }
                    "desk-palettes-dark" => {
                        assert!(s.i.dark && s.c.desktop.mode.is_none());
                        assert_eq!(s.c.caption_mode(), 2);
                        s.select_mode(1, w, cx);
                    }
                    "desk-editor" | "desk-dark" | "desk-swatch" | "desk-new" => {
                        assert!(s.captions.draft.is_some())
                    }
                    "appearance" => assert!(s.page == Page::Appearance),
                    "picker" => assert!(s.studio.editing.is_some()),
                    "picker-dark" => assert!(s.i.dark),
                    "about" => {
                        assert!(s.page == Page::About);
                        assert!(!tray::shown(w));
                        s.tray_action(lifecycle::Action::Exit, w, cx);
                        assert!(!tray::shown(w));
                    }
                    _ => {}
                }
            })
            .unwrap();
            if matches!(name, "player-lyrics" | "desk-layout") {
                use crate::ui::font::Typeface::{MochiMono, WenKai};
                let player = name == "player-lyrics";
                let id = if player { "player" } else { "desktop" };
                cx.update(|w, cx| {
                    press(w, cx, &format!("{id}-mochi-mono"));
                    w.draw(cx).clear(cx);
                    w.render_to_image()
                        .unwrap()
                        .save(dest().join(format!("{id}-mochi.png")))
                        .unwrap();
                })
                .unwrap();
                view.update(cx, |s, _| {
                    assert_eq!(s.c.typeface, WenKai);
                    assert_eq!(
                        s.c.player_style.typeface,
                        if player { MochiMono } else { WenKai }
                    );
                    assert_eq!(
                        s.c.desktop.typeface,
                        if player { WenKai } else { MochiMono }
                    );
                })
                .unwrap();
                cx.update(|w, cx| {
                    press(w, cx, &format!("{id}-wen-kai"));
                    w.draw(cx).clear(cx);
                })
                .unwrap();
            }
            if name == "general" {
                use crate::domain::config::MotionMode;
                use crate::ui::font::{Typeface, family};
                cx.update(|w, cx| {
                    assert_eq!(family(cx), "LXGW WenKai");
                    let before = cx.text_system().resolve_font(&gpui_kit::font(family(cx)));
                    press(w, cx, "interface-mochi-mono");
                    w.draw(cx).clear(cx);
                    assert_eq!(family(cx), "Mochi Mono");
                    assert_ne!(
                        before,
                        cx.text_system().resolve_font(&gpui_kit::font(family(cx)))
                    );
                    w.render_to_image()
                        .unwrap()
                        .save(dest().join("font-mochi.png"))
                        .unwrap();
                })
                .unwrap();
                view.update(cx, |s, _| {
                    assert_eq!(s.c.typeface, Typeface::MochiMono);
                })
                .unwrap();
                cx.update(|w, cx| {
                    press(w, cx, "interface-wen-kai");
                    w.draw(cx).clear(cx);
                    assert_eq!(family(cx), "LXGW WenKai");
                })
                .unwrap();
                for (id, mode) in [
                    ("motion-off", MotionMode::Off),
                    ("motion-system", MotionMode::System),
                    ("motion-on", MotionMode::On),
                ] {
                    cx.update(|w, cx| {
                        press(w, cx, id);
                        w.draw(cx).clear(cx);
                        if mode != MotionMode::System {
                            assert_eq!(cx.reduce_motion(), mode == MotionMode::Off);
                        }
                    })
                    .unwrap();
                    view.update(cx, |s, _| assert_eq!(s.c.motion_mode, mode))
                        .unwrap();
                }
            }
            if name == "picker" {
                cx.update(|w, cx| {
                    press(w, cx, "preview-color-1");
                    w.draw(cx).clear(cx);
                    w.render_to_image()
                        .unwrap()
                        .save(dest().join("theme-swatch.png"))
                        .unwrap();
                })
                .unwrap();
                view.update(cx, |s, cx| {
                    assert!(s.studio.picker.is_some());
                    s.close_color(cx);
                })
                .unwrap();
            }
            if matches!(
                name,
                "player-lyrics"
                    | "desk-swatch"
                    | "desk-palettes"
                    | "desk-editor"
                    | "desk-new"
                    | "desk-layout"
                    | "keys"
                    | "plugins"
                    | "storage"
                    | "locations"
            ) {
                cx.update(|w, cx| {
                    size_hidden(w, size(px(920.), px(590.)));
                    w.bounds_changed(cx);
                    w.draw(cx).clear(cx);
                    w.render_to_image()
                        .unwrap()
                        .save(dest().join(format!("{name}-compact.png")))
                        .unwrap();
                    size_hidden(w, normal);
                    w.bounds_changed(cx);
                    w.draw(cx).clear(cx);
                })
                .unwrap();
            }
            if name == "expanded" {
                cx.update(|w, cx| {
                    let collapse = cx.global::<Positions>().0["collapse-track"].center();
                    w.simulate_mouse_move(collapse, cx);
                    w.draw(cx).clear(cx);
                    w.render_to_image()
                        .unwrap()
                        .save(dest().join("expanded-hover.png"))
                        .unwrap();
                })
                .unwrap();
            }
            if name == "album-sort" {
                cx.update(|w, cx| {
                    w.dispatch_event(
                        PlatformInput::KeyDown(KeyDownEvent {
                            keystroke: Keystroke::parse("escape").unwrap(),
                            is_held: false,
                            prefer_character_input: false,
                        }),
                        cx,
                    );
                    w.draw(cx).clear(cx);
                })
                .unwrap();
            }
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
