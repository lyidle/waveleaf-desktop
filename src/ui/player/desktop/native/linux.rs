use super::{Flags, Window};
use crate::linux::{above, map, with_window};
use anyhow::Result;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::ClipOrdering;

pub(super) fn apply(w: &Window, next: Flags, previous: Option<Flags>) -> Result<()> {
    if matches!(
        HasWindowHandle::window_handle(w)?.as_raw(),
        RawWindowHandle::Wayland(_)
    ) {
        // The compositor owns stacking and input routing on native Wayland.
        if previous.is_none_or(|p| p.show != next.show) {
            if next.show {
                w.activate_window();
            } else {
                w.minimize_window();
            }
        }
        return Ok(());
    }
    if previous.is_none_or(|p| p.show != next.show) {
        map(w, next.show)?;
    }
    if previous.is_none_or(|p| p.top != next.top || (!p.show && next.show)) {
        above(w, next.top)?;
    }
    if previous.is_none_or(|p| p.locked != next.locked) {
        with_window(w, |c, id| {
            if next.locked {
                c.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, id, 0, 0, &[])?
                    .check()?;
            } else {
                c.shape_mask(SO::SET, SK::INPUT, id, 0, 0, x11rb::NONE)?
                    .check()?;
            }
            Ok(())
        })?;
    }
    Ok(())
}
