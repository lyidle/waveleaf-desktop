use super::*;
use crate::domain::catalog::reorder;
use std::{cell::Cell, rc::Rc, time::Instant};

#[derive(Clone)]
struct Held {
    from: usize,
    revision: u64,
    scope: Scope,
    moving: Rc<Cell<bool>>,
}

struct Ghost {
    ink: Ink,
    text: SharedString,
    offset: Point<Pixels>,
}
impl Render for Ghost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let i = self.ink;
        row()
            .relative()
            .left(self.offset.x + px(9.))
            .top(self.offset.y + px(10.))
            .shadow_lg()
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(i.border))
            .bg(rgb(i.card))
            .px(px(15.))
            .py(px(10.))
            .child(
                title(self.text.clone(), 14., i.accent)
                    .max_w(px(275.))
                    .truncate(),
            )
    }
}

impl Center {
    fn valid_drag(&self, drag: &Held) -> bool {
        let l = &self.library;
        drag.revision == self.selection.revision
            && drag.scope == l.scope
            && !l.busy
            && l.sort == Sort::Custom
            && !self.selection.active
    }
    fn rows(&self) -> &[usize] {
        if self.library.scope.group_list() {
            &self.library.group_rows
        } else {
            &self.library.visible
        }
    }
    pub(super) fn sortable_row(
        &mut self,
        slot: usize,
        album: bool,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Option<Div> {
        let lib = &mut self.library;
        if !cx.has_active_drag() {
            lib.flip.clear();
        }
        let grouped = lib.scope.group_list();
        let h = px(if grouped { 70. } else { 63. });
        let row = lib.flip.projected(slot);
        let rows = if grouped {
            &lib.group_rows
        } else {
            &lib.visible
        };
        let &index = rows.get(row)?;
        let custom =
            lib.sort == Sort::Custom && !lib.busy && !self.selection.active && rows.len() > 1;
        let shift = if custom {
            lib.flip.offset(index, slot, 1, point(px(0.), h), w, cx).y
        } else {
            px(0.)
        };
        let card = if grouped {
            self.folder_card(index, cx)
        } else {
            self.song(slot, index, album, cx)
        };
        if !custom {
            return Some(card);
        }
        let lib = &self.library;
        let i = self.i;
        let caption = if grouped {
            lib.groups()[index].name.clone()
        } else {
            lib.tracks[index].tags.title.clone()
        };
        let placeholder = lib.flip.slots().is_some_and(|(_, to)| slot == to);
        let drag = Held {
            from: slot,
            scope: lib.scope,
            revision: self.selection.revision,
            moving: Default::default(),
        };
        let owner = cx.weak_entity();
        let body = div()
            .w_full()
            .h(h)
            .id(("reorder", slot))
            .child(
                card.relative()
                    .top(shift)
                    .when(placeholder, |c| c.opacity(0.22)),
            )
            .on_drag(drag, move |held, offset, _, cx| {
                let _ = owner.update(cx, |s, cx| {
                    if s.valid_drag(held) {
                        s.library.flip.begin(held.from);
                        cx.notify();
                    }
                });
                cx.new(|_| Ghost {
                    ink: i,
                    text: caption.clone().into(),
                    offset,
                })
            });
        Some(div().w_full().h(h).child(body))
    }
    pub(super) fn drop_area(&self, body: Div, cx: &Cx) -> Div {
        if self.library.sort != Sort::Custom {
            return body;
        }
        body.on_drag_move::<Held>(cx.listener(|s, ev: &DragMoveEvent<Held>, w, cx| {
            let drag = &ev.drag(cx).clone();
            if s.valid_drag(drag) && !drag.moving.get() {
                s.hover_slot(drag, Instant::now(), w, cx);
            }
        }))
        .on_drop(cx.listener(|s, drag: &Held, w, cx| {
            if !s.valid_drag(drag) {
                return;
            }
            if let Some(dest) = s.destination(w.mouse_position()) {
                s.reorder_view(drag.from, dest, cx);
            }
            s.library.flip.clear();
            cx.notify();
        }))
    }
    fn destination(&self, pos: Point<Pixels>) -> Option<usize> {
        let n = self.rows().len();
        let list = self.library.scroll.0.borrow();
        let area = list.base_handle.bounds();
        if n == 0 || !area.contains(&pos) {
            return None;
        }
        let step = list.last_item_size?.contents.height / n as f32;
        if step <= px(0.) {
            return None;
        }
        Some((((pos.y - area.top() - list.base_handle.offset().y) / step) as usize).min(n - 1))
    }
    fn hover_slot(&mut self, drag: &Held, prev: Instant, w: &mut Window, cx: &mut Cx) {
        drag.moving.set(false);
        if !cx.has_active_drag() || !self.valid_drag(drag) {
            return;
        }
        let pos = w.mouse_position();
        let Some(dest) = self.destination(pos) else {
            return;
        };
        if self.library.flip.slots() != Some((drag.from, dest)) {
            self.library.flip.target(dest);
            cx.notify();
        }
        let handle = self.library.scroll.0.borrow().base_handle.clone();
        let bounds = handle.bounds();
        let speed = (32. - f32::from(pos.y - bounds.top())).max(0.)
            - (32. - f32::from(bounds.bottom() - pos.y)).max(0.);
        let dt = prev.elapsed().as_secs_f32().clamp(1. / 240., 1. / 30.);
        let offset = handle.offset();
        let y = (offset.y + px(32. * speed * dt)).clamp(-handle.max_offset().y.abs(), px(0.));
        if y == offset.y {
            return;
        }
        handle.set_offset(point(offset.x, y));
        let weak = cx.weak_entity();
        let held = drag.clone();
        held.moving.set(true);
        let now = Instant::now();
        w.on_next_frame(move |w, cx| {
            let _ = weak.update(cx, |s, cx| s.hover_slot(&held, now, w, cx));
        });
        w.refresh();
    }
    pub(super) fn reorder_view(&mut self, source: usize, dest: usize, cx: &mut Cx) {
        let lib = &self.library;
        if lib.sort != Sort::Custom || lib.busy || source == dest {
            return;
        }
        let rows = self.rows();
        let (Some(&a), Some(&b)) = (rows.get(source), rows.get(dest)) else {
            return;
        };
        let mut next = self.c.clone();
        let after = source < dest;
        if lib.scope.group_list() {
            let groups = lib.groups();
            let order = if lib.scope == Scope::Artists {
                &mut next.catalog.artists
            } else {
                &mut next.catalog.albums
            };
            reorder(
                order,
                groups.iter().map(|g| g.key.clone()),
                &groups[a].key,
                &groups[b].key,
                after,
            );
        } else {
            let order = next.catalog.orders.entry(lib.key(&self.c)).or_default();
            let path = |n: usize| &lib.tracks[n].path;
            reorder(
                order,
                lib.unfiltered(&self.c).into_iter().map(|n| path(n).clone()),
                path(a),
                path(b),
                after,
            );
        }
        if self.commit(next) {
            self.library.filter(&self.c, false);
        }
        cx.notify();
    }
}
