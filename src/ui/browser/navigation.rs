use super::*;
use crate::ui::library::Sections;

const WIDTH: f32 = 34.;
const BUTTON: f32 = 32.;
const BUTTON_GAP: f32 = 8.;
const INSET: f32 = 3.;
// Keep the duration column stable while the controls appear and disappear.
pub(super) const GUTTER: f32 = WIDTH + INSET + 2. * BUTTON + BUTTON_GAP + 8.;
const END_PAD: f32 = 6.;

impl Center {
    // Resolve after the list so its current viewport (including the player,
    // notices and window scale) determines which controls are useful.
    pub(super) fn navigation(&self, cx: &Cx) -> impl IntoElement + use<> {
        let owner = cx.entity();
        col()
            .control("index-trigger")
            .absolute()
            .top_0()
            .bottom_0()
            .right(px(RAIL))
            .w(px(WIDTH))
            .child(
                canvas(
                    move |bounds, w, cx| {
                        let mut panel = owner.update(cx, |s, cx| {
                            s.library.near_edge = bounds.contains(&w.mouse_position());
                            s.navigation_panel(w, cx).into_any_element()
                        });
                        panel.prepaint_as_root(
                            bounds.origin,
                            bounds.size.map(AvailableSpace::Definite),
                            w,
                            cx,
                        );
                        panel
                    },
                    |bounds, mut panel, w, cx| {
                        let inside = bounds.contains(&w.mouse_position());
                        w.on_mouse_event(move |e: &MouseMoveEvent, phase, w, _| {
                            if phase.capture() && inside != bounds.contains(&e.position) {
                                w.refresh();
                            }
                        });
                        panel.paint(w, cx);
                    },
                )
                .size_full(),
            )
    }

    fn navigation_panel(&mut self, w: &mut Window, cx: &Cx) -> Div {
        let i = self.i;
        let lib = &mut self.library;
        let scrollable = !lib.visible.is_empty() && lib.scroll.is_scrollable();
        let scrolled = scrollable && lib.scroll.0.borrow().base_handle.offset().y < px(-2.);
        lib.floats.set(scrolled);
        lib.rail
            .set(scrollable && lib.sections.is_some() && (lib.near_edge || lib.dragging.is_some()));
        let alpha = lib.rail.frame(w, cx);
        let slide = lib.floats.frame(w, cx);
        let mut panel = col()
            .size_full()
            .relative()
            .items_center()
            .justify_center()
            .py(px(6.));
        let floating = |button: Stateful<Div>| {
            row()
                .size(px(BUTTON))
                .rounded(px(10.))
                .bg(rgb(i.card))
                .shadow_sm()
                .child(button.size_full().rounded(px(10.)).occlude())
        };
        if scrollable
            && alpha > 0.
            && let Some(sections) = &lib.sections
        {
            let n = sections.marks.len();
            let label = if lib.sort == Sort::Folder {
                tr("按歌名排序并定位")
            } else {
                tr("按首字母定位")
            };
            let owner = cx.entity();
            let rail = div()
                .control("song-index")
                .aria_label(label)
                .cursor_pointer()
                .occlude()
                .relative()
                .left(px((1. - alpha) * 30.))
                .opacity(alpha)
                .w(px(26.))
                .h_full()
                .max_h(px(n as f32 * 18. + END_PAD * 2.))
                .rounded_full()
                .border_1()
                .border_color(rgb(i.border))
                .bg(rgb(blend(i.card, i.accent, 3)))
                .shadow_sm()
                .hover(move |v| v.border_color(rgb(blend(i.border, i.accent, 24))))
                .child(
                    canvas(
                        |bounds, w, _| w.insert_hitbox(bounds, HitboxBehavior::Normal),
                        move |bounds, hitbox, w, cx| {
                            let rail = Rail::new(bounds, n);
                            owner.update(cx, |s, cx| {
                                if let Some(sections) = &s.library.sections {
                                    rail.paint(s, sections, w, cx);
                                }
                            });
                            rail.listen(owner, hitbox, w);
                        },
                    )
                    .size_full(),
                );
            let rail = if lib.dragging.is_none() && lib.sort == Sort::Folder {
                rail.menu_hint(move |w, cx| Tooltip::new(label).build(w, cx))
            } else {
                rail
            };
            panel = panel.child(
                col()
                    .flex_1()
                    .min_h_0()
                    .items_center()
                    .justify_center()
                    .child(rail),
            );
        }
        let mut controls = row()
            .absolute()
            .right(px(WIDTH + INSET))
            .bottom(px(12. - (1. - slide) * 8.))
            .flex_shrink_0()
            .gap(px(BUTTON_GAP))
            .opacity(slide);
        if slide > 0. {
            controls = controls.child(floating(
                icon_button(
                    "back-to-top",
                    "arrow-up",
                    18.,
                    tr("回到顶部"),
                    i.sub,
                    i.accent,
                )
                .on_click(cx.listener(|s, _, w, cx| {
                    s.focus.focus(w, cx);
                    s.library
                        .scroll
                        .scroll_to_item_strict(0, ScrollStrategy::Top);
                    cx.notify();
                })),
            ));
        }
        if slide > 0. && self.transport.current.is_some() {
            controls = controls.child(floating(
                icon_button(
                    "locate",
                    "locate-fixed",
                    18.,
                    tr("定位当前歌曲"),
                    i.accent,
                    i.accent,
                )
                .on_click(cx.listener(|s, _, w, cx| s.locate(w, cx))),
            ));
        }
        panel.child(controls)
    }

    pub(super) fn with_index_preview(&self, body: Div) -> Div {
        let Some(slot) = self.library.dragging else {
            return body;
        };
        let Some(mark) = self
            .library
            .sections
            .as_ref()
            .and_then(|s| s.marks.get(slot))
        else {
            return body;
        };
        let i = self.i;
        body.child(
            row().absolute().inset_0().justify_center().child(
                row()
                    .debug_selector(|| "song-index-preview".to_owned())
                    .size(px(76.))
                    .justify_center()
                    .rounded(px(22.))
                    .shadow_lg()
                    .bg(rgb(i.accent))
                    .child(title(mark.label, 40., i.white).line_height(px(50.))),
            ),
        )
    }
}

#[derive(Clone, Copy)]
struct Rail {
    bounds: Bounds<Pixels>,
    count: usize,
    step: Pixels,
}

impl Rail {
    fn new(bounds: Bounds<Pixels>, count: usize) -> Self {
        let height = (bounds.size.height - px(2. * END_PAD)).max(px(1.));
        Self {
            bounds,
            count,
            step: height / count as f32,
        }
    }

    fn slot(self, y: Pixels) -> usize {
        let offset = y - self.bounds.top() - px(END_PAD);
        ((offset / self.step) as usize).min(self.count - 1)
    }

    fn paint(self, s: &Center, sections: &Sections, w: &mut Window, cx: &mut App) {
        let i = s.i;
        let active = s.library.active_section();
        // In a short window leave a dot between labels. Every slot remains
        // draggable, with exactly the same geometry as the painted marks.
        let stride = (px(11.5) / self.step).ceil() as usize;
        let font_size = if stride == 1 {
            (self.step - px(1.)).min(px(12.))
        } else {
            px(10.5)
        };
        let mut run = w.text_style().to_run(1);
        run.font.weight = FontWeight::SEMIBOLD;
        let dim = blend(i.card, i.sub, 40);
        for (slot, mark) in sections.marks.iter().enumerate() {
            let selected = Some(slot) == active;
            let y = self.bounds.top() + px(END_PAD) + self.step * (slot as f32 + 0.5);
            let x = self.bounds.center().x;
            let dot = |w: &mut Window, diameter: Pixels, color| {
                let radius = diameter / 2.;
                let rect = Bounds::new(point(x - radius, y - radius), size(diameter, diameter));
                w.paint_quad(fill(rect, rgb(color)).corner_radii(radius));
            };
            if slot != self.count - 1 && (slot % stride != 0 || slot + stride >= self.count) {
                if selected {
                    dot(w, px(4.), i.accent);
                } else if stride == 2 {
                    dot(w, px(1.6), dim);
                }
                continue;
            }
            let color = if selected {
                dot(w, (self.step * stride as f32).min(px(17.)), i.accent);
                i.white
            } else if mark.row.is_some() {
                i.sub
            } else {
                dim
            };
            run.color = rgb(color).into();
            let line = w.text_system().shape_line(
                mark.label.into(),
                font_size,
                std::slice::from_ref(&run),
                None,
            );
            let origin = point(x - line.width / 2., y - font_size / 2.);
            let _ = line.paint(origin, font_size, TextAlign::Left, None, w, cx);
        }
    }

    fn listen(self, owner: Entity<Center>, hitbox: Hitbox, w: &mut Window) {
        let down = owner.clone();
        w.on_mouse_event(move |e: &MouseDownEvent, phase, w, cx| {
            if phase.bubble() && e.button == MouseButton::Left && hitbox.is_hovered(w) {
                down.update(cx, |s, cx| {
                    s.focus.focus(w, cx);
                    if s.library.jump_to_section(self.slot(e.position.y)) {
                        cx.notify();
                    }
                });
                cx.stop_propagation();
            }
        });
        // These listeners live only for the painted frame. Capture also sees
        // releases outside the rail, before a row or the player can eat them.
        let moving = owner.clone();
        w.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
            if phase.capture() && moving.read(cx).library.dragging.is_some() {
                moving.update(cx, |s, cx| {
                    if e.pressed_button != Some(MouseButton::Left) {
                        s.library.dragging = None;
                        cx.notify();
                    } else if s.library.jump_to_section(self.slot(e.position.y)) {
                        cx.notify();
                    }
                });
                cx.stop_propagation();
            }
        });
        w.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
            if phase.capture()
                && e.button == MouseButton::Left
                && owner.read(cx).library.dragging.is_some()
            {
                owner.update(cx, |s, cx| {
                    s.library.dragging = None;
                    cx.notify();
                });
                cx.stop_propagation();
            }
        });
    }
}
