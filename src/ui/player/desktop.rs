//! A separately rendered native window. Playback advances the lyric line
//! even while the library is hidden. The clock never schedules idle frames.
use super::*;
use crate::domain::lyrics::Layout;

mod controls;
mod native;
mod paint;
pub(in crate::ui) use paint::{Phrase, caption};

#[derive(Default)]
pub(in crate::ui) struct Desk {
    window: Option<WindowHandle<Overlay>>,
    pending: bool,
    generation: u64,
    pub(in crate::ui) tab: usize,
    placement: Option<(Bounds<Pixels>, f32)>,
    full: bool,
}
impl Desk {
    pub(in crate::ui) fn enabled(&self) -> bool {
        self.pending || self.window.is_some()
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
            AnyWindowHandle::from(win)
                .update(cx, |_, w, cx| {
                    #[cfg(windows)]
                    {
                        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                        use windows_sys::Win32::UI::WindowsAndMessaging::*;
                        let RawWindowHandle::Win32(h) =
                            HasWindowHandle::window_handle(w).unwrap().as_raw()
                        else {
                            unreachable!()
                        };
                        let hwnd = h.hwnd.get() as windows_sys::Win32::Foundation::HWND;
                        // SAFETY: only the hidden GPUI test window created above.
                        unsafe {
                            assert_eq!(IsWindowVisible(hwnd), 0);
                            let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                            assert_eq!(style & WS_EX_TOPMOST != 0, !locked);
                            assert_ne!(style & WS_EX_NOACTIVATE, 0);
                            assert_eq!(style & WS_EX_TRANSPARENT != 0, locked);
                            assert_eq!(style & WS_EX_LAYERED != 0, locked);
                        }
                    }
                    w.bounds_changed(cx);
                    w.draw(cx).clear(cx);
                    if !locked {
                        w.simulate_mouse_move(point(w.viewport_size().width / 2., px(59.)), cx);
                        w.draw(cx).clear(cx);
                    }
                    w.render_to_image()
                        .unwrap()
                        .save(crate::ui::qa::dest().join(format!("{name}.png")))
                        .unwrap();
                    if name == "desktop-open" {
                        crate::ui::qa::press(w, cx, "lock-lyrics");
                    }
                })
                .unwrap();
            let overlay = win.entity(cx).unwrap();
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
    let block =
        l.size as f32 * 1.34 + 3. + sub as f32 * ((l.size as f32 * 0.64).max(12.) * 1.34 + 3.);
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
    pub(in crate::ui) fn toggle_desktop(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.desk.enabled() {
            self.desk.close(cx);
            cx.notify();
            return;
        }
        let display = w.display(cx);
        let screen = display
            .as_ref()
            .map_or_else(|| w.bounds(), |d| d.visible_bounds());
        let layout = self.c.desktop.layouts[usize::from(dark(self.c.desktop.mode, w))];
        let height = requested_height(layout).min(screen.size.height);
        let width = px(990.).min(screen.size.width * 0.9);
        let (bounds, scale) = self
            .desk
            .placement
            .filter(|(b, _)| {
                cx.displays()
                    .iter()
                    .any(|d| d.visible_bounds().contains(&b.center()))
            })
            .map(|(b, scale)| (Bounds::new(b.origin, size(b.size.width, height)), scale))
            .unwrap_or_else(|| {
                (
                    Bounds::new(
                        point(
                            screen.center().x - width / 2.,
                            (screen.bottom() - height - px(52.)).max(screen.top()),
                        ),
                        size(width, height),
                    ),
                    w.scale_factor(),
                )
            });
        #[cfg(not(windows))]
        let _ = scale;
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            focus: false,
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
    unlock: controls::Unlock,
    #[cfg(windows)]
    watch: Option<native::Watch>,
}
impl Overlay {
    fn new(owner: WeakEntity<Center>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        if let Some(view) = owner.upgrade() {
            cx.observe_in(&view, w, |s, _, w, cx| s.sync(w, cx))
                .detach();
            cx.observe_release_in(&view, w, |_, _, w, _| w.remove_window())
                .detach();
        }
        cx.observe_window_bounds(w, |s, w, cx| {
            let _ = s.owner.update(cx, |center, _| {
                center.desk.placement = Some((w.bounds(), w.scale_factor()))
            });
            if let Some(flags) = s.flags {
                s.unlock.sync(flags, w, cx);
            }
        })
        .detach();
        cx.observe_window_appearance(w, |s, w, cx| s.sync(w, cx))
            .detach();
        cx.on_release(|s, cx| s.unlock.close(cx)).detach();
        let weak = owner.clone();
        w.on_window_should_close(cx, move |_, cx| {
            let _ = weak.update(cx, |s, cx| {
                s.desk.window = None;
                cx.notify();
            });
            true
        });
        Self {
            owner,
            outside_full: false,
            flags: None,
            hover: Default::default(),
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
        #[cfg(windows)]
        self.watch(owner.read(cx).c.desktop.hide_full && !capturing(), w, cx);
        let center = owner.read(cx);
        let d = &center.c.desktop;
        let layout = d.layouts[usize::from(dark(d.mode, w))];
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
            if next.locked || !show {
                self.hover = Default::default();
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
        let center = owner.read(cx);
        let d = &center.c.desktop;
        let dark = dark(d.mode, w);
        let layout = d.layouts[usize::from(dark)];
        let amount = self.hover.frame(w, cx);
        let mut body = col()
            .control("caption-overlay")
            .size_full()
            .font_family(if d.fonts[usize::from(dark)].is_empty() {
                font::FAMILY.to_owned()
            } else {
                d.fonts[usize::from(dark)].clone()
            })
            .relative()
            .px(px(19.))
            .pt(px(46.))
            .pb(px(12.))
            .overflow_hidden()
            .rounded(px(16.))
            .justify_center()
            .bg(rgba(d.hover_background(amount)))
            .child(caption(layout, center.phrases(layout)));
        if !d.locked {
            body = body
                .on_hover(cx.listener(|s, over: &bool, _, cx| {
                    s.hover.set(*over);
                    cx.notify();
                }))
                .on_mouse_down(MouseButton::Left, |_, w, _| w.start_window_move());
            if amount > 0. {
                body = body.child(self.controls(amount, center.transport.playing()));
            }
        }
        div().size_full().child(body)
    }
}
