//! The setup window uses the same labels and GPUI locale as the player.
use super::*;
use crate::i18n::{self, Language};
use gpui_kit::component::{
    Disableable, Sizable,
    button::{Button, ButtonCustomVariant, ButtonVariants},
};

pub(super) fn title() -> &'static str {
    tr(ui::NAME)
}

impl Wizard {
    pub(super) fn locked(&self) -> bool {
        self.step.busy() || self.saving_language
    }

    pub(super) fn language_picker(&self, ink: Ink, cx: &Cx) -> impl IntoElement + use<> {
        let selected = self.choices.language.unwrap_or_default();
        let target = cx.weak_entity();
        let button = Button::new("setup-language")
            .custom(
                ButtonCustomVariant::new(cx)
                    .foreground(rgb(ink.sub).into())
                    .hover_foreground(rgb(ink.accent).into()),
            )
            .small()
            .compact()
            .cursor_pointer()
            .accessibility_label(tr("界面语言"))
            .tooltip(tr("界面语言"))
            .child(
                row()
                    .gap(px(6.))
                    .h(px(30.))
                    .text_size(px(14.))
                    .child(icon("languages", 16., ink.sub))
                    .child(i18n::active_name())
                    .child(icon("chevron-down", 13., ink.sub)),
            );
        if self.locked() {
            return button.disabled(true).into_any_element();
        }
        button
            .on_click(move |e, w, cx| {
                let mut anchor = e.position();
                anchor.x -= px(178.);
                anchor.y += px(18.);
                let items = Language::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(n, language)| {
                        let weak = target.clone();
                        ui::popup::Item::new(
                            format!("setup-locale-{n}"),
                            "languages",
                            language.label(),
                            move |w, cx| {
                                let _ = weak.update(cx, |s, cx| s.select_language(language, w, cx));
                            },
                        )
                        .checked(language == selected)
                    })
                    .collect();
                ui::popup::open(anchor, items, ink.menu(), w, cx);
            })
            .into_any_element()
    }

    pub(super) fn select_language(&mut self, language: Language, w: &mut Window, cx: &mut Cx) {
        if self.locked() || self.choices.language == Some(language) {
            return;
        }
        self.choices.language = Some(language);
        language.activate();
        component::set_locale(i18n::tag());
        self.inputs.music.update(cx, |input, cx| {
            input.set_placeholder(tr("暂不添加"), w, cx);
        });
        w.set_window_title(title());
        self.error = None;
        // Upgrades and removal only preview the selection in this window.
        if self.step == Step::Finished && !self.remove && !preview_mode() {
            // The installer already committed the other choices. Only update the
            // language, without repeating login or file-association requests.
            let spec = self.spec.clone();
            self.saving_language = true;
            cx.spawn_in(w, async move |view, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move { integration::save_language(&spec, language) })
                    .await;
                let _ = view.update(cx, |s, cx| {
                    s.saving_language = false;
                    if let Err(error) = result {
                        s.error = Some(tf(
                            "无法保存安装选项 · {0}",
                            &[&crate::i18n::user_error(&error)],
                        ));
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        cx.notify();
    }
}
