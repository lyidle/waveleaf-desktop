//! GPUI also visits ancestors of a notified view. Keep expensive siblings
//! behind independent cache boundaries and leave layout and input on Center.
use super::*;

pub(super) struct Region {
    owner: WeakEntity<Center>,
    draw: fn(&mut Center, &mut Window, &mut Cx) -> Div,
    #[cfg(test)]
    pub(super) renders: usize,
}

impl Render for Region {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.renders += 1;
        }
        self.owner
            .update(cx, |s, cx| (self.draw)(s, w, cx))
            .unwrap_or_else(|_| div())
    }
}

pub(super) struct Regions {
    pub title: Entity<Region>,
    pub library: Entity<Region>,
    pub timeline: Entity<Region>,
    pub controls: Entity<Region>,
    pub cover: Entity<Region>,
    pub details: Entity<Region>,
    pub expansion: f32,
    visible: bool,
}

impl Regions {
    pub fn position_view(&self, view: &Entity<Region>, style: StyleRefinement) -> AnyElement {
        if self.visible {
            return view.clone().cached(style).into_any_element();
        }
        // Hidden windows don't receive clock invalidations. An explicit draw
        // (e.g. an offscreen render) must still pick up the latest position.
        let mut slot = div();
        *slot.style() = style;
        slot.child(view.clone()).into_any_element()
    }

    pub fn new(w: &mut Window, cx: &mut Cx) -> Self {
        cx.observe_window_visibility(w, |s, _, w, cx| {
            s.regions.visible = w.is_visible();
            if s.regions.visible && s.page == Page::Library {
                cx.notify();
            }
        })
        .detach();
        let owner = cx.entity();
        let mut region = |draw: fn(&mut Center, &mut Window, &mut Cx) -> Div| {
            cx.new(|cx| {
                // All non-clock state still follows the existing Center notifications.
                cx.observe(&owner, |_, _, cx| cx.notify()).detach();
                Region {
                    owner: owner.downgrade(),
                    draw,
                    #[cfg(test)]
                    renders: 0,
                }
            })
        };
        Self {
            title: region(|s, _, cx| div().size_full().child(s.title_bar(cx))),
            library: region(Center::library_body),
            timeline: region(Center::timeline),
            controls: region(Center::controls),
            cover: region(Center::cover),
            details: region(Center::details),
            expansion: 0.,
            visible: w.is_visible(),
        }
    }
}

impl Center {
    pub(super) fn displayed_position(&self) -> u64 {
        if self.transport.drag == Some(Drag::Seek) {
            self.transport.target
        } else {
            self.transport.position
        }
    }

    pub(super) fn refresh_position(&self, previous: u64, cx: &mut Cx) {
        let position = self.displayed_position();
        if previous != position {
            self.update_overlay(previous, position, cx);
        }
        if previous == position
            || self.page != Page::Library
            || self.transport.current.is_none()
            || !self.regions.visible
        {
            return;
        }
        App::notify(cx, self.regions.timeline.entity_id());
        if self.regions.expansion > 0.
            && self.detail.line_at(self.c.desktop.position(previous))
                != self.detail.line_at(self.c.desktop.position(position))
        {
            App::notify(cx, self.regions.details.entity_id());
        }
    }
}
