//! The lyric window is entirely click-through while locked. A separate,
//! non-activating, icon-sized window receives input only at the top center.
//! No global mouse hook or polling is required on either platform.
use super::*;
use crate::ui::motion::Motion;

fn tool(id: &'static str, icon: &str, label: &'static str) -> Stateful<Div> {
    row()
        .control(id)
        .role(Role::Button)
        .aria_label(label)
        .size(px(32.))
        .flex_shrink_0()
        .justify_center()
        .rounded(px(8.))
        .cursor_pointer()
        .hover(|s| s.bg(rgba(0xffffff34)))
        .child(glyph(icon, 16., 0xffffff))
}

impl Overlay {
    pub(super) fn controls(&self, amount: f32, playing: bool) -> Div {
        let [lock, prev, play, next, close] = std::array::from_fn(|_| self.owner.clone());
        let split = || div().w(px(1.)).h(px(16.)).mx(px(3.)).bg(rgba(0xffffff48));
        let (icon, name) = if playing {
            ("pause-solid", tr("暂停"))
        } else {
            ("play-solid", tr("播放"))
        };
        row()
            .absolute()
            .left_0()
            .right_0()
            .top(px(1. + 5. * amount))
            .opacity(amount)
            .justify_center()
            .child(
                row()
                    .gap(px(3.))
                    .px(px(5.))
                    .py(px(2.))
                    .rounded(px(12.))
                    .bg(rgba(0x1b2e50b0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        tool("lock-lyrics", "lock-open", tr("锁定位置并启用鼠标穿透")).on_click(
                            move |_, _, cx| {
                                let _ = lock.update(cx, |s, cx| {
                                    s.preference(cx, |c| c.desktop.locked = true)
                                });
                            },
                        ),
                    )
                    .child(split())
                    .child(tool("lyric-previous", "back-solid", tr("上一首")).on_click(
                        move |_, _, cx| {
                            let _ = prev.update(cx, |s, cx| s.skip(true, false, cx));
                        },
                    ))
                    .child(tool("lyric-play", icon, name).on_click(move |_, _, cx| {
                        let _ = play.update(cx, |s, cx| s.toggle_play(cx));
                    }))
                    .child(tool("lyric-next", "next-solid", tr("下一首")).on_click(
                        move |_, _, cx| {
                            let _ = next.update(cx, |s, cx| s.skip(false, false, cx));
                        },
                    ))
                    .child(split())
                    .child(tool("dismiss-lyrics", "x", tr("隐藏桌面歌词")).on_click(
                        move |_, w, cx| {
                            let _ = close.update(cx, |s, cx| {
                                s.desk.window = None;
                                cx.notify();
                            });
                            w.remove_window();
                        },
                    )),
            )
    }
}

#[derive(Default)]
pub(super) struct Unlock {
    position: Option<(Bounds<Pixels>, native::Flags, Option<DisplayId>)>,
    window: Option<WindowHandle<Handle>>,
    generation: u64,
}
impl Unlock {
    #[cfg(all(debug_assertions, feature = "qa"))]
    pub(super) fn window_handle_for_qa(&self) -> Option<AnyWindowHandle> {
        self.window.map(Into::into)
    }
    #[cfg(all(debug_assertions, feature = "qa"))]
    pub(super) fn check_handle(window: Option<AnyWindowHandle>, locked: bool, cx: &mut App) {
        if !locked {
            return;
        }
        if let Some(win) = window {
            cx.defer(move |cx| {
                win.update(cx, |_, w, cx| {
                    w.bounds_changed(cx);
                    w.draw(cx).clear(cx);
                    let size = w.viewport_size();
                    eprintln!("unlock handle size: {size:?}");
                    assert!(size.width <= px(50.) && size.height <= px(44.));
                    w.simulate_mouse_move(point(px(21.), px(20.)), cx);
                    w.draw(cx).clear(cx);
                    w.render_to_image()
                        .unwrap()
                        .save(crate::ui::qa::dest().join("unlock.png"))
                        .unwrap();
                    crate::ui::qa::press(w, cx, "unlock-lyrics");
                })
                .unwrap();
            });
        } else {
            panic!("missing unlock handle")
        }
    }
    pub(super) fn close(&mut self, cx: &mut App) {
        self.generation = self.generation.wrapping_add(1);
        self.position = None;
        if let Some(win) = self.window.take() {
            cx.defer(move |cx| {
                let _ = win.update(cx, |_, w, _| w.remove_window());
            });
        }
    }
    pub(super) fn sync(&mut self, flags: native::Flags, w: &Window, cx: &mut Context<Overlay>) {
        let target = (flags.locked && (flags.show || capturing())).then(|| {
            let b = w.bounds();
            let area = Bounds::new(
                point(b.center().x - px(24.), b.top()),
                size(px(48.), px(42.)),
            );
            (
                area,
                native::Flags {
                    locked: false,
                    ..flags
                },
                w.display(cx).map(|d| d.id()),
            )
        });
        if self.position == target {
            return;
        }
        self.close(cx);
        let Some((area, flags, display_id)) = target else {
            return;
        };
        self.position = target;
        let generation = self.generation;
        let overlay = cx.weak_entity();
        #[cfg(windows)]
        let scale = w.scale_factor();
        let opening = cx.open_window(
            WindowOptions {
                display_id,
                window_bounds: Some(WindowBounds::Windowed(area)),
                titlebar: None,
                focus: false,
                show: false,
                kind: WindowKind::PopUp,
                window_min_size: Some(area.size),
                is_resizable: false,
                is_minimizable: false,
                is_movable: false,
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            },
            move |w, cx| {
                w.set_window_title(tr("解除锁定"));
                cx.new(|_| Handle {
                    overlay,
                    hover: Motion::default(),
                })
            },
        );
        cx.spawn(async move |overlay, cx| {
            let opened = opening.await;
            let mut orphan = opened.as_ref().ok().copied();
            let _ = overlay.update(cx, |s, cx| {
                if s.unlock.generation != generation {
                    return;
                }
                let result = opened.and_then(|win| {
                    win.update(cx, |_, w, _| {
                        #[cfg(windows)]
                        native::place_hidden(w, area, scale)?;
                        native::apply(w, flags, None)
                    })??;
                    s.unlock.window = Some(win);
                    orphan = None;
                    Ok(())
                });
                if let Err(error) = result {
                    let _ = s.owner.update(cx, |center, cx| {
                        center.report(Err(error), "");
                        cx.notify();
                    });
                }
            });
            if let Some(win) = orphan {
                let _ = win.update(cx, |_, w, _| w.remove_window());
            }
        })
        .detach();
    }
}

struct Handle {
    overlay: WeakEntity<Overlay>,
    hover: Motion,
}
impl Render for Handle {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let amount = self.hover.frame(w, cx);
        row()
            .control("unlock-lyrics")
            .role(Role::Button)
            .aria_label(tr("解除锁定"))
            .size_full()
            .justify_center()
            .cursor_pointer()
            .bg(rgba(0x00000001))
            .on_hover(cx.listener(|s, over: &bool, _, cx| {
                s.hover.set(*over);
                cx.notify();
            }))
            .on_click(cx.listener(|s, _, _, cx| {
                if let Some(handle) = s.overlay.upgrade() {
                    let owner = handle.read(cx).owner.clone();
                    let _ = owner.update(cx, |center, cx| {
                        center.preference(cx, |c| c.desktop.locked = false)
                    });
                }
            }))
            .child(
                row()
                    .opacity(amount)
                    .mt(px(4. * amount))
                    .size(px(34.))
                    .rounded(px(11.))
                    .justify_center()
                    .bg(rgba(0x213759d8))
                    .child(glyph("lock", 17., 0xffffff)),
            )
    }
}
