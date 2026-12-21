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

/// All drag math uses the fixed cell geometry, even while the cover and
/// text of a sibling are still travelling between two rows of the grid.
#[derive(Clone, Copy)]
pub(super) struct Cards {
    pub columns: usize,
    pub height: f32,
    edge: f32,
    album: bool,
}
impl Cards {
    pub(super) fn songs(album: bool) -> Self {
        Self {
            columns: 1,
            height: 63.,
            edge: 0.,
            album,
        }
    }
    pub(super) fn grid(width: f32, artists: bool) -> Self {
        let columns = ((width / if artists { 158. } else { 172. }).floor() as usize).max(1);
        let edge = (width / columns as f32 - if artists { 38. } else { 26. })
            .clamp(64., if artists { 154. } else { 182. })
            .floor();
        Self {
            columns,
            edge,
            height: edge + 84.,
            album: false,
        }
    }
}

struct Ghost {
    owner: WeakEntity<Center>,
    drag: Held,
    layout: Cards,
    size: Size<Pixels>,
    ink: Ink,
}
impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let card = self
            .owner
            .update(cx, |s, cx| {
                if !s.valid_drag(&self.drag) {
                    return None;
                }
                let index = *s.rows().get(self.drag.from)?;
                Some(s.row_card(self.drag.from, index, self.layout, cx))
            })
            .ok()
            .flatten();
        // GPUI applies the grab offset. Retain the item's complete visual
        // content and measured width instead of following it with a label.
        div()
            .control("reorder-preview")
            .relative()
            .w(self.size.width)
            .h(self.size.height)
            .rounded(px(12.))
            .shadow_lg()
            .bg(rgb(self.ink.card))
            .children(card)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(rgb(self.ink.accent)),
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
    fn row_card(&mut self, slot: usize, index: usize, layout: Cards, cx: &mut Cx) -> Div {
        if self.library.scope.group_list() {
            self.folder_card(index, layout.edge, cx)
        } else {
            self.song(slot, index, layout.album, cx)
        }
    }
    pub(super) fn sortable_row(
        &mut self,
        slot: usize,
        layout: Cards,
        w: &mut Window,
        cx: &mut Cx,
    ) -> Option<Div> {
        if !cx.has_active_drag() {
            self.library.flip.clear();
        }
        let row = self.library.flip.projected(slot);
        let rows = self.rows();
        let &index = rows.get(row)?;
        let lib = &self.library;
        let custom =
            lib.sort == Sort::Custom && !lib.busy && !self.selection.active && rows.len() > 1;
        if !custom {
            return Some(self.row_card(slot, index, layout, cx));
        }
        let i = self.i;
        let h = px(layout.height);
        let width = lib.scroll.0.borrow().base_handle.bounds().size.width / layout.columns as f32;
        let placeholder = lib.flip.slots().is_some_and(|(_, to)| slot == to);
        let drag = Held {
            from: slot,
            scope: lib.scope,
            revision: self.selection.revision,
            moving: Default::default(),
        };
        let shift = self
            .library
            .flip
            .offset(index, slot, layout.columns, point(width, h), w, cx);
        let card = if placeholder {
            div().relative().size_full().child(
                div()
                    .control("reorder-placeholder")
                    .absolute()
                    .inset(px(3.))
                    .rounded(px(11.))
                    .border_1()
                    .border_dashed()
                    .border_color(rgb(i.accent))
                    .bg(rgba((i.accent << 8) | 0x16)),
            )
        } else {
            self.row_card(slot, index, layout, cx)
                .relative()
                .top(shift.y)
                .left(shift.x)
        };
        let owner = cx.weak_entity();
        let body = div()
            .w_full()
            .h(h)
            .control(format!("reorder-slot-{slot}"))
            .child(card)
            .on_drag(drag, move |held, _, _, cx| {
                let _ = owner.update(cx, |s, cx| {
                    if s.valid_drag(held) {
                        s.library.flip.begin(held.from);
                        cx.notify();
                    }
                });
                cx.new(|_| Ghost {
                    owner: owner.clone(),
                    drag: held.clone(),
                    layout,
                    size: size(width, h),
                    ink: i,
                })
            });
        Some(div().w_full().h(h).child(body))
    }
    pub(super) fn drop_area(&self, body: Div, layout: Cards, cx: &Cx) -> Div {
        if self.library.sort != Sort::Custom {
            return body;
        }
        body.on_drag_move::<Held>(cx.listener(move |s, ev: &DragMoveEvent<Held>, w, cx| {
            let drag = &ev.drag(cx).clone();
            if s.valid_drag(drag) && !drag.moving.get() {
                s.hover_slot(drag, layout, Instant::now(), w, cx);
            }
        }))
        .on_drop(cx.listener(move |s, drag: &Held, w, cx| {
            if !s.valid_drag(drag) {
                return;
            }
            if let Some(dest) = s.destination(w.mouse_position(), layout) {
                s.reorder_view(drag.from, dest, cx);
            }
            s.library.flip.clear();
            cx.notify();
        }))
    }
    fn destination(&self, pos: Point<Pixels>, layout: Cards) -> Option<usize> {
        let n = self.rows().len();
        let list = self.library.scroll.0.borrow();
        let area = list.base_handle.bounds();
        if n == 0 || !area.contains(&pos) {
            return None;
        }
        let step = list.last_item_size?.contents.height / n.div_ceil(layout.columns) as f32;
        if step <= px(0.) {
            return None;
        }
        let row = ((pos.y - area.top() - list.base_handle.offset().y) / step) as usize;
        let column = (((pos.x - area.left()) / area.size.width) * layout.columns as f32) as usize;
        Some((row * layout.columns + column.min(layout.columns - 1)).min(n - 1))
    }
    fn hover_slot(
        &mut self,
        drag: &Held,
        layout: Cards,
        prev: Instant,
        w: &mut Window,
        cx: &mut Cx,
    ) {
        drag.moving.set(false);
        if !cx.has_active_drag() || !self.valid_drag(drag) {
            return;
        }
        let pos = w.mouse_position();
        let Some(dest) = self.destination(pos, layout) else {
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
            let _ = weak.update(cx, |s, cx| s.hover_slot(&held, layout, now, w, cx));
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
