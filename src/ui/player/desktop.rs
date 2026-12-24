//! A separately rendered native window. Playback advances the lyric line
//! even while the library is hidden. The clock never schedules idle frames.
use super::*;
use crate::domain::lyrics::Layout;

mod controls;
mod native;
mod paint;
mod turn;
pub(in crate::ui) use paint::{Phrase, caption};

pub(in crate::ui) fn lock_control(locked: bool) -> (&'static str, &'static str) {
    if locked {
        (tr("解锁桌面歌词"), "lock")
    } else {
        (tr("锁定桌面歌词"), "lock-open")
    }
}

#[derive(Default)]
pub(in crate::ui) struct Desk {
    window: Option<WindowHandle<Overlay>>,
    pending: bool,
    generation: u64,
    placement: Option<(DisplayId, Bounds<Pixels>, f32)>,
    full: bool,
}
impl Desk {
    pub(in crate::ui) fn enabled(&self) -> bool {
        self.pending || self.window.is_some()
    }
    fn owns(&self, w: &Window) -> bool {
        self.window
            .is_some_and(|win| win.window_id() == w.window_handle().window_id())
    }
    #[cfg(all(windows, debug_assertions, feature = "qa"))]
    pub(in crate::ui) fn qa_window(&self) -> AnyWindowHandle {
        self.window.expect("caption window").into()
    }
    #[cfg(all(debug_assertions, feature = "qa"))]
    pub(in crate::ui) fn check_hidden(&self, name: &'static str, cx: &mut App) {
        assert!(capturing());
        let locked = name == "desktop-locked";
        let win = self.window.expect("caption window");
        let flags = win
            .entity(cx)
            .unwrap()
            .read(cx)
            .flags
            .expect("caption state");
        assert_eq!(
            (flags.locked, flags.top, flags.show),
            (locked, !locked, false)
        );
        cx.defer(move |cx| {
            let overlay = win.entity(cx).unwrap();
            AnyWindowHandle::from(win)
                .update(cx, |_, w, cx| {
                    #[cfg(windows)]
                    crate::ui::qa::check_popup(w, flags.top, locked);
                    w.bounds_changed(cx);
                    w.draw(cx).clear(cx);
                    if !locked {
                        w.simulate_mouse_move(point(w.viewport_size().width / 2., px(59.)), cx);
                        w.draw(cx).clear(cx);
                    }
                    crate::ui::qa::capture_popup(w, name, !locked);
                    if name == "desktop-open" {
                        for (label, t) in [
                            ("lyric-from", 0.),
                            ("lyric-fade", 0.13),
                            ("lyric-mid", 0.5),
                            ("lyric-to", 1.),
                        ] {
                            overlay.update(cx, |s, cx| {
                                s.turn.sample = Some(t);
                                cx.notify();
                            });
                            w.draw(cx).clear(cx);
                            crate::ui::qa::capture_popup(w, label, true);
                        }
                        overlay.update(cx, |s, cx| {
                            s.turn.sample = None;
                            cx.notify();
                        });
                        crate::ui::qa::press(w, cx, "lock-lyrics");
                    }
                })
                .unwrap();
            let handle = overlay.read(cx).unlock.window_handle_for_qa();
            controls::Unlock::check_handle(handle, locked, cx);
        });
    }
    fn close(&mut self, cx: &mut App) {
        self.generation = self.generation.wrapping_add(1);
        self.pending = false;
        if let Some(window) = self.window.take() {
            let _ = window.update(cx, |_, w, _| w.remove_window());
        }
    }
}
fn capturing() -> bool {
    #[cfg(all(debug_assertions, feature = "qa"))]
    return std::env::args_os().any(|v| v == "--snapshots");
    #[cfg(not(all(debug_assertions, feature = "qa")))]
    false
}

fn requested_height(l: Layout) -> Pixels {
    let sub = usize::from(l.translation) + usize::from(l.roman);
    let block = paint::block_height(l, sub);
    px(if l.double {
        block * 2. + l.gap as f32
    } else {
        block
    })
    .ceil()
        + px(62.)
}

impl Center {
    pub(in crate::ui) fn monitor_lyrics(w: &mut Window, cx: &mut Cx) {
        cx.observe_window_bounds(w, |s, w, cx| {
            if s.desk.full != w.is_fullscreen() {
                s.desk.full = w.is_fullscreen();
                if s.desk.enabled() {
                    cx.notify();
                }
            }
        })
        .detach();
        cx.observe_self(|s, cx| {
            if s.desk.enabled()
                && let Some(index) = s.transport.current
            {
                s.load_lyrics(index, cx);
            }
        })
        .detach();
        cx.on_release(|s, cx| s.desk.close(cx)).detach();
    }
    pub(in crate::ui) fn toggle_lyrics_lock(&mut self, cx: &mut Cx) {
        self.preference(cx, |c| c.desktop.locked ^= true);
    }
    pub(in crate::ui) fn toggle_desktop(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.desk.enabled() {
            self.desk.close(cx);
            cx.notify();
            return;
        }
        let remembered = self.desk.placement.and_then(|(id, bounds, scale)| {
            cx.displays()
                .into_iter()
                .find(|d| d.id() == id)
                .map(|display| (display, bounds, scale))
        });
        let display = remembered
            .as_ref()
            .map(|(d, _, _)| d.clone())
            .or_else(|| w.display(cx));
        let screen = display
            .as_ref()
            .map_or_else(|| w.bounds(), |d| d.visible_bounds());
        let layout = self.c.desktop.layouts[usize::from(dark(self.c.caption_mode(), w))];
        let height = requested_height(layout).min(screen.size.height);
        let width = px(990.).min(screen.size.width * 0.9);
        let (bounds, scale) = if let Some((_, saved, scale)) = remembered {
            let width = saved.size.width.min(screen.size.width);
            let axis = |pos: Pixels, extent: Pixels, start: Pixels, span: Pixels, grip| {
                let f = |v| f64::from(f32::from(v));
                px(native::recover_axis(f(pos), f(extent), f(start), f(span), grip) as f32)
            };
            let origin = point(
                axis(
                    saved.left(),
                    width,
                    screen.left(),
                    screen.size.width,
                    native::TOOLBAR_WIDTH,
                ),
                axis(
                    saved.top(),
                    height,
                    screen.top(),
                    screen.size.height,
                    native::GRAB_HEIGHT,
                ),
            );
            (Bounds::new(origin, size(width, height)), scale)
        } else {
            let origin = point(
                screen.center().x - width / 2.,
                (screen.bottom() - height - px(52.)).max(screen.top()),
            );
            (Bounds::new(origin, size(width, height)), w.scale_factor())
        };
        #[cfg(not(windows))]
        let _ = scale;
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            focus: false,
            display_id: display.as_ref().map(|d| d.id()),
            app_owns_titlebar_drag: true,
            inactive_frame_interval: None,
            // Apply the correct lock, position and visibility before showing.
            show: false,
            kind: WindowKind::PopUp,
            is_resizable: false,
            is_minimizable: false,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };
        let owner = cx.weak_entity();
        self.desk.full = w.is_fullscreen();
        self.desk.pending = true;
        self.desk.generation = self.desk.generation.wrapping_add(1);
        let version = self.desk.generation;
        let job = cx.open_window(opts, move |w, cx| {
            #[cfg(target_os = "linux")]
            crate::linux::use_app_title(w, false);
            w.set_window_title(tr("桌面歌词"));
            cx.new(|cx| Overlay::new(owner, w, cx))
        });
        cx.spawn(async move |weak, cx| {
            let opened = job.await;
            let mut accepted = false;
            let handle = opened.as_ref().ok().copied();
            #[cfg(windows)]
            let opened = opened.and_then(|win| {
                win.update(cx, |_, w, _| native::place_hidden(w, bounds, scale))??;
                Ok(win)
            });
            let _ = weak.update(cx, |s, cx| {
                if s.desk.generation != version {
                    return;
                }
                s.desk.pending = false;
                match opened {
                    Ok(win) => {
                        accepted = true;
                        s.desk.window = Some(win);
                    }
                    Err(e) => s.report(Err(e), ""),
                }
                cx.notify();
            });
            if !accepted && let Some(win) = handle {
                let _ = win.update(cx, |_, w, _| w.remove_window());
            }
        })
        .detach();
        cx.notify();
    }
    pub(in crate::ui) fn update_overlay(&self, old: u64, new: u64, cx: &mut Cx) {
        if let Some(win) = self.desk.window
            && let Ok(overlay) = win.entity(cx)
            && overlay.read(cx).flags.is_some_and(|f| f.show)
            && self.lyric_changed(old, new, self.c.desktop.progressive)
        {
            App::notify(cx, overlay.entity_id());
        }
    }
}
struct Overlay {
    owner: WeakEntity<Center>,
    outside_full: bool,
    flags: Option<native::Flags>,
    hover: motion::Motion,
    turn: turn::Turn,
    #[cfg(target_os = "macos")]
    grab: Option<Point<Pixels>>,
    unlock: controls::Unlock,
    #[cfg(windows)]
    watch: Option<native::Watch>,
}
impl Overlay {
    #[cfg(target_os = "macos")]
    fn track_drag(&mut self, w: &mut Window, cx: &Context<Self>) {
        let Some(grab) = self.grab else { return };
        let owner = cx.entity();
        w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
            if !phase.capture() {
                return;
            }
            if e.pressed_button == Some(MouseButton::Left) {
                native::drag(w, grab);
            } else {
                owner.update(cx, |s, cx| {
                    s.grab = None;
                    cx.notify();
                });
            }
        });
        let owner = cx.entity();
        w.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
            if phase.capture() && e.button == MouseButton::Left {
                owner.update(cx, |s, cx| {
                    s.grab = None;
                    s.hover.set(
                        Bounds::new(Point::default(), w.viewport_size()).contains(&e.position),
                    );
                    cx.notify();
                });
            }
        });
    }
    fn new(owner: WeakEntity<Center>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        if let Some(view) = owner.upgrade() {
            cx.observe_in(&view, w, |s, _, w, cx| s.sync(w, cx))
                .detach();
            cx.observe_release_in(&view, w, |_, _, w, _| w.remove_window())
                .detach();
        }
        cx.observe_window_bounds(w, |s, w, cx| {
            let display = w.display(cx);
            let _ = s.owner.update(cx, |center, _| {
                if center.desk.owns(w)
                    && let Some(display) = display
                {
                    center.desk.placement = Some((display.id(), w.bounds(), w.scale_factor()));
                }
            });
            if let Some(flags) = s.flags {
                s.unlock.sync(flags, w, cx);
                if !flags.locked && s.hover.target() {
                    cx.notify();
                }
            }
        })
        .detach();
        cx.observe_window_appearance(w, |s, w, cx| s.sync(w, cx))
            .detach();
        cx.on_release(|s, cx| s.unlock.close(cx)).detach();
        let weak = owner.clone();
        w.on_window_should_close(cx, move |w, cx| {
            let _ = weak.update(cx, |s, cx| {
                if s.desk.owns(w) {
                    s.desk.window = None;
                    cx.notify();
                }
            });
            true
        });
        Self {
            owner,
            outside_full: false,
            flags: None,
            hover: motion::Motion::hover(),
            turn: Default::default(),
            #[cfg(target_os = "macos")]
            grab: None,
            unlock: Default::default(),
            #[cfg(windows)]
            watch: None,
        }
    }
    #[cfg(windows)]
    fn watch(&mut self, enabled: bool, w: &mut Window, cx: &mut Context<Self>) {
        if enabled == self.watch.is_some() {
            return;
        }
        self.outside_full = false;
        self.watch = enabled.then(|| {
            let (tx, rx) = async_channel::unbounded();
            let watcher = native::Watch::new(tx);
            let window = w.window_handle();
            cx.spawn(async move |weak, cx| {
                while let Ok(state) = rx.recv().await {
                    if window
                        .update(cx, |_, w, cx| {
                            let _ = weak.update(cx, |s, cx| {
                                s.outside_full = state;
                                s.sync(w, cx);
                            });
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
            watcher
        });
    }
    fn sync(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(owner) = self.owner.upgrade() else {
            w.remove_window();
            return;
        };
        // Playback can notify observers while open_window is still pending.
        // The owner only adopts this generation after native placement.
        if !owner.read(cx).desk.owns(w) {
            return;
        }
        #[cfg(windows)]
        self.watch(owner.read(cx).c.desktop.hide_full && !capturing(), w, cx);
        let center = owner.read(cx);
        let d = &center.c.desktop;
        let layout = d.layouts[usize::from(dark(center.c.caption_mode(), w))];
        let capturing = capturing();
        let show = !capturing
            && d.visible(
                center.transport.playing(),
                self.outside_full || center.desk.full,
            );
        let next = native::Flags {
            locked: d.locked,
            top: d.topmost,
            hide_full: d.hide_full,
            show,
        };
        let height = requested_height(layout);
        let height = w
            .display(cx)
            .map_or(height, |d| height.min(d.visible_bounds().size.height));
        if (w.viewport_size().height - height).abs() >= px(1.) {
            native::fit_height(w, height);
        }
        if self.flags != Some(next) {
            if let Err(error) = native::apply(w, next, self.flags) {
                let _ = self.owner.update(cx, |s, cx| {
                    s.report(Err(error.into()), "");
                    cx.notify();
                });
            }
            self.flags = Some(next);
            if !show {
                self.turn = Default::default();
            }
            if next.locked || !show {
                self.hover = motion::Motion::hover();
                #[cfg(target_os = "macos")]
                {
                    self.grab = None;
                }
            }
        }
        self.unlock.sync(next, w, cx);
        if show || capturing {
            cx.notify();
        }
    }
}
impl Render for Overlay {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div();
        };
        #[cfg(target_os = "macos")]
        if self.grab.is_some() {
            self.hover.set(true);
            self.track_drag(w, cx);
        }
        let face = owner.read(cx).c.desktop.typeface;
        font::registered(cx, face);
        let amount = if owner.read(cx).c.desktop.locked {
            0.
        } else {
            controls::hover_frame(&mut self.hover, w, cx)
        };
        let center = owner.read(cx);
        let d = &center.c.desktop;
        let dark = dark(center.c.caption_mode(), w);
        let layout = d.layouts[usize::from(dark)];
        let mut body = col()
            .control("caption-overlay")
            .size_full()
            .font_family(font::family(cx))
            .relative()
            .px(px(19.))
            .pt(px(46.))
            .pb(px(12.))
            .overflow_hidden()
            .rounded(px(16.))
            .justify_center()
            .bg(rgba(
                d.hover_background(amount, center.preview_background()),
            ))
            .child(
                self.turn
                    .render(center, layout, w, cx)
                    .font_family(face.family()),
            );
        if !d.locked {
            // Windows starts a native move on a caption hit. Its GPUI
            // start_window_move implementation is empty. The toolbar
            // occludes this hitbox so a button press can never start a drag.
            body = body.child(controls::pointer(cx.entity(), |s| &mut s.hover));
            #[cfg(target_os = "linux")]
            {
                body = body.on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move());
            }
            #[cfg(windows)]
            {
                body = body.window_control_area(WindowControlArea::Drag);
            }
            #[cfg(target_os = "macos")]
            {
                body = body.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, e: &MouseDownEvent, _, cx| {
                        s.grab = Some(e.position);
                        s.hover.set(true);
                        cx.notify();
                    }),
                );
            }
            if amount > 0. || self.hover.target() {
                body = body.child(self.controls(amount, center.transport.playing(), w, cx));
            }
        }
        div().size_full().child(body)
    }
}
