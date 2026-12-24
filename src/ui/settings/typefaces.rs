//! All three selectors share labels and layout, with independent preferences.
use super::*;
use crate::ui::font::{self, Typeface};

#[derive(Clone, Copy)]
pub(in crate::ui) enum FontTarget {
    Interface,
    Player,
    Desktop,
}

impl FontTarget {
    fn value(self, c: &mut Config) -> &mut Typeface {
        match self {
            Self::Interface => &mut c.typeface,
            Self::Player => &mut c.player_style.typeface,
            Self::Desktop => &mut c.desktop.typeface,
        }
    }
}

impl Center {
    pub(in crate::ui) fn font_selector(&self, target: FontTarget, i: Ink, cx: &Cx) -> Div {
        let (id, label, selected) = match target {
            FontTarget::Interface => ("interface", tr("界面字体"), self.c.typeface),
            FontTarget::Player => ("player", tr("歌词字体"), self.c.player_style.typeface),
            FontTarget::Desktop => ("desktop", tr("歌词字体"), self.c.desktop.typeface),
        };
        let interface = matches!(target, FontTarget::Interface);
        let mut faces = segments(SharedString::from(format!("{id}-font")), i)
            .aria_label(label)
            .w(px(if interface { 316. } else { 238. }))
            .min_w_0();
        for face in Typeface::ALL {
            let active = selected == face;
            let name = if face == Typeface::WenKai {
                tr("霞鹜文楷")
            } else {
                face.family()
            };
            faces = faces.item(
                active,
                choice(format!("{id}-{}", face.id()), name, "", i, active)
                    .flex_1()
                    .h(px(if interface { 36. } else { 30. }))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if active {
                            return;
                        }
                        s.preference(cx, |c| *target.value(c) = face);
                        if interface {
                            font::activate(cx, s.c.typeface);
                        }
                    })),
            );
        }
        row()
            .w_full()
            .gap(px(8.))
            .justify_between()
            .child(if interface {
                title(label, 16., i.ink)
            } else {
                text(label, 14., i.ink)
            })
            .child(faces)
    }
}
