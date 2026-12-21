//! Inline time entry for the expanded player. The clock only invalidates
//! the control row when a displayed second changes.
use super::*;
use gpui_kit::component::input::InputState;

fn parse_time(raw: &str, duration: u64) -> Option<u64> {
    let clean = raw.trim().replace('：', ":");
    let fields: Vec<_> = clean.split(':').collect();
    if !(2..=3).contains(&fields.len()) {
        return None;
    }
    let mut seconds = 0u64;
    for (part, field) in fields.into_iter().enumerate() {
        if field.is_empty() || !field.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let n = field.parse::<u64>().ok()?;
        if part > 0 && (field.len() > 2 || n >= 60) {
            return None;
        }
        seconds = seconds.checked_mul(60)?.checked_add(n)?;
    }
    let ms = seconds.checked_mul(1000)?;
    (ms <= duration).then_some(ms)
}

pub(super) struct Entry {
    input: Entity<InputState>,
    rejected: Option<SharedString>,
}

impl Center {
    pub(in crate::ui) fn editing_time(&self, w: &Window, cx: &App) -> bool {
        self.detail
            .time
            .as_ref()
            .is_some_and(|e| e.input.focus_handle(cx).is_focused(w))
    }
    pub(in crate::ui) fn cancel_time(&mut self, w: &mut Window, cx: &mut Cx) {
        self.detail.time = None;
        self.focus.focus(w, cx);
        cx.notify();
    }
    fn edit_time(&mut self, w: &mut Window, cx: &mut Cx) {
        if self.duration() == 0 {
            return;
        }
        let current = clock(self.displayed_position());
        let input = cx.new(|cx| InputState::new(w, cx).default_value(current));
        cx.subscribe_in(&input, w, |s, field, event: &InputEvent, w, cx| {
            if s.detail.time.as_ref().is_none_or(|t| &t.input != field) {
                return;
            }
            match event {
                InputEvent::PressEnter { .. } => {
                    if let Some(ms) = parse_time(&field.read(cx).value(), s.duration()) {
                        s.cancel_time(w, cx);
                        s.detail.scroll.follow();
                        s.seek(ms, cx);
                    } else {
                        if let Some(t) = s.detail.time.as_mut() {
                            t.rejected = Some(field.read(cx).value());
                        }
                        cx.notify();
                    }
                }
                InputEvent::Change => {
                    if let Some(e) = s.detail.time.as_mut()
                        // A single-line input can emit Change with the same
                        // value immediately after PressEnter.
                        && e.rejected.as_ref().is_some_and(|old| *old != field.read(cx).value())
                    {
                        e.rejected = None;
                        cx.notify();
                    }
                }
                InputEvent::Blur => {
                    s.detail.time = None;
                    cx.notify();
                }
                InputEvent::Focus => {}
            }
        })
        .detach();
        input.update(cx, |f, cx| {
            f.focus(w, cx);
            f.select_all(w, cx)
        });
        self.detail.time = Some(Entry {
            input,
            rejected: None,
        });
        cx.notify();
    }

    pub(super) fn time_view(&self, i: Ink, cx: &Cx) -> Div {
        let total = self.duration();
        let label = tr("跳转到指定时间");
        let panel = col().min_w_0();
        if let Some(entry) = &self.detail.time {
            return panel
                .gap(px(3.))
                .w(px(159.))
                .child(
                    TextField::path(&entry.input, label, false)
                        .invalid(i.red, entry.rejected.is_some()),
                )
                .when(entry.rejected.is_some(), |d| {
                    d.child(
                        text(tr("请输入曲长内的分:秒或时:分:秒"), 11., 0xffb9b9)
                            .control("time-error"),
                    )
                });
        }
        let value = row()
            .control("time-entry")
            .role(Role::Button)
            .aria_label(label)
            .rounded(px(7.))
            .px(px(5.))
            .py(px(6.))
            .gap(px(6.))
            .when(total > 0, |d| {
                d.cursor_pointer().hover(|s| s.bg(rgba(0xffffff16)))
            })
            .child(title(clock(self.displayed_position()), 16., i.ink))
            .child(text("/", 13., i.sub))
            .child(text(
                if total == 0 {
                    "–:––".into()
                } else {
                    clock(total)
                },
                14.,
                i.sub,
            ))
            .menu_hint(move |w, cx| Tooltip::new(label).build(w, cx))
            .on_click(cx.listener(|s, _, w, cx| s.edit_time(w, cx)));
        panel.child(value)
    }
}

#[cfg(test)]
mod tests {
    use super::parse_time;
    #[test]
    fn time_entry_accepts_minutes_or_hours_and_bounds_checks_seconds() {
        for (input, seconds) in [
            ("0:00", 0),
            ("1:02", 62),
            ("62:01", 3721),
            (" 1：02：01 ", 3721),
        ] {
            assert_eq!(parse_time(input, 3721000), Some(seconds * 1000));
        }
        for input in [
            "",
            ":01",
            "1::23",
            "10",
            "1:60",
            "0:60:00",
            "-1:00",
            "0:123",
            "62:02",
            "1:2:3:4",
            "18446744073709551615:00",
        ] {
            assert_eq!(parse_time(input, 3721000), None, "{input}");
        }
    }
}
