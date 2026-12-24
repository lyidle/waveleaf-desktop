//! The lyric window is entirely click-through while locked. A separate,
//! non-activating, icon-sized window stays at the visible toolbar position.
//! No global mouse hook or polling is required on either platform.
use super::*;
use crate::ui::motion::Motion;

// Windows reports WM_MOUSELEAVE and WM_NCMOUSELEAVE through the
// window's hover flag, without dispatching a MouseExitEvent.
pub(super) fn hover_frame(motion: &mut Motion, w: &mut Window, cx: &mut App) -> f32 {
    #[cfg(windows)]
    {
        let live = !capturing();
        let inside =
            (live && w.is_window_hovered()) || native::keep_hover(w, live && motion.target());
        if inside || live {
            if inside && !motion.target() {
                crate::ui::motion::sync_system(cx);
            }
            motion.set(inside);
        }
    }
    motion.frame(w, cx)
}

// The controls occlude the draggable surface. Track the whole window in
// capture phase so moving between a button and the lyric never fades it.
// Listen for a real exit too, even when there is no final mouse move.
pub(super) fn pointer<T: 'static>(
    owner: Entity<T>,
    motion: fn(&mut T) -> &mut Motion,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, w, _| {
            // The live Windows renderer already refreshes on both hover
            // transitions. Hidden QA windows use synthetic pointer events.
            #[cfg(windows)]
            if !capturing() {
                return;
            }
            let update = move |inside, cx: &mut App| {
                owner.update(cx, |s, cx| {
                    let fade = motion(s);
                    if fade.target() != inside {
                        if inside {
                            crate::ui::motion::sync_system(cx);
                        }
                        fade.set(inside);
                        cx.notify();
                    }
                });
            };
            let moved = update.clone();
            w.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                if phase.capture() {
                    moved(bounds.contains(&e.position), cx);
                }
            });
            w.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
                if phase.capture() {
                    update(false, cx);
                }
            });
        },
    )
    .absolute()
    .inset_0()
}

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

// Keep the toolbar centered until it would be clipped. The lock target
// follows the same anchor even when the text extends beyond the monitor.
fn toolbar(frame: Bounds<Pixels>, work: Bounds<Pixels>) -> Bounds<Pixels> {
    let visible = frame.intersect(&work);
    let width = px(native::TOOLBAR_WIDTH as f32).min(visible.size.width);
    let left = (frame.center().x - width / 2.).clamp(
        visible.left(),
        (visible.right() - width).max(visible.left()),
    );
    Bounds::new(point(left, visible.top()), size(width, px(42.)))
}

fn toolbar_on_screen(w: &Window, cx: &App) -> Bounds<Pixels> {
    let frame = w.bounds();
    let work = w.display(cx).map_or(frame, |d| d.visible_bounds());
    toolbar(frame, work)
}

impl Overlay {
    pub(super) fn controls(&self, amount: f32, playing: bool, w: &Window, cx: &App) -> Div {
        let bar = toolbar_on_screen(w, cx);
        let local = bar.origin - w.bounds().origin;
        let [lock, prev, play, next, close] = std::array::from_fn(|_| self.owner.clone());
        let split = || div().w(px(1.)).h(px(16.)).mx(px(3.)).bg(rgba(0xffffff48));
        let (icon, name) = if playing {
            ("pause-solid", tr("暂停"))
        } else {
            ("play-solid", tr("播放"))
        };
        row()
            .absolute()
            .left(local.x)
            .w(bar.size.width)
            .top(local.y + px(6. * amount))
            .opacity(amount * amount)
            .justify_center()
            .child(
                row()
                    .occlude()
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
                    #[cfg(windows)]
                    crate::ui::qa::check_popup(w, false, false);
                    w.bounds_changed(cx);
                    w.draw(cx).clear(cx);
                    let size = w.viewport_size();
                    eprintln!("unlock handle size: {size:?}");
                    assert!(size.width <= px(50.) && size.height <= px(44.));
                    crate::ui::qa::capture_popup(w, "unlock-idle", false);
                    w.simulate_mouse_move(point(px(21.), px(20.)), cx);
                    w.draw(cx).clear(cx);
                    crate::ui::qa::capture_popup(w, "unlock", true);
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
            let b = toolbar_on_screen(w, cx);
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
                inactive_frame_interval: None,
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
                    hover: Motion::hover(),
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
        let amount = hover_frame(&mut self.hover, w, cx);
        row()
            .control("unlock-lyrics")
            .role(Role::Button)
            .aria_label(tr("解除锁定"))
            .size_full()
            .justify_center()
            .cursor_pointer()
            // AppKit ignores fully clear pixels during hit testing.
            .when(cfg!(target_os = "macos") && !capturing(), |v| {
                v.bg(rgba(0x00000001))
            })
            .relative()
            .child(pointer(cx.entity(), |s| &mut s.hover))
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
                    .opacity(amount * amount)
                    .mt(px(4. * amount))
                    .size(px(34.))
                    .rounded(px(11.))
                    .justify_center()
                    .bg(rgba(0x213759d8))
                    .child(glyph("lock", 17., 0xffffff)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::toolbar;
    use gpui_kit::{Bounds, point, px, size};

    #[test]
    fn toolbar_and_unlock_follow_the_visible_part_of_the_lyrics() {
        let screen = Bounds::new(point(px(-1200.), px(-80.)), size(px(1200.), px(800.)));
        for (x, y) in [(-1700., -154.), (-800., 400.), (-216., 656.)] {
            let frame = Bounds::new(point(px(x), px(y)), size(px(900.), px(175.)));
            let area = toolbar(frame, screen);
            assert_eq!(area.size, size(px(216.), px(42.)));
            assert_eq!(area.intersect(&frame), area);
            assert_eq!(area.intersect(&screen), area);
            if x == -800. {
                assert_eq!(area.center().x, frame.center().x);
            }
        }
    }
}
