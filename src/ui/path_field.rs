//! Single-line folder editors shared by General and the setup wizard.
use super::*;
use crate::ui::popup::MenuHint as _;
use gpui_kit::component::{input::InputState, tooltip::Tooltip};
use std::path::{Component, Path, PathBuf};

pub(crate) fn parse(text: &str) -> Result<PathBuf> {
    // Explorer's “Copy as path” wraps the path in double quotes.
    let text = text.trim_start();
    let text = text
        .strip_prefix('"')
        .and_then(|s| s.trim_end().strip_suffix('"'))
        .unwrap_or(text);
    let path = Path::new(text);
    ensure!(
        path.is_absolute()
            && !text.chars().any(char::is_control)
            && !path.components().any(|p| p == Component::ParentDir),
        tr("请输入完整的绝对路径，不要包含 ..")
    );
    Ok(path.components().collect())
}

pub(crate) fn new(path: &Path, w: &mut Window, cx: &mut App) -> Entity<InputState> {
    cx.new(|cx| InputState::new(w, cx).default_value(path.display().to_string()))
}

pub(crate) fn set(input: &Entity<InputState>, path: &Path, w: &mut Window, cx: &mut App) -> bool {
    let text = path.display().to_string();
    if input.read(cx).value().as_str() == text {
        return false;
    }
    input.update(cx, |state, cx| state.set_value(text, w, cx));
    true
}

pub(crate) fn field(
    id: &'static str,
    title: &'static str,
    input: &Entity<InputState>,
    readonly: bool,
    error: Option<u32>,
) -> Stateful<Div> {
    let value = input.clone();
    div()
        .control(id)
        .flex_1()
        .min_w_0()
        .menu_hint(move |w, cx| {
            Tooltip::new(value.read(cx).value())
                .max_w(px(550.))
                .whitespace_normal()
                .build(w, cx)
        })
        .child(
            TextField::path(input, title, readonly)
                .invalid(error.unwrap_or_default(), error.is_some()),
        )
}

pub(crate) fn choose(id: &'static str, i: Ink) -> Stateful<Div> {
    button(id, tr("选择文件夹"), "folder-open", i, false)
        .tab_index(0)
        .focus_visible(move |v| v.border_color(rgb(i.accent)))
}

pub(crate) fn picker(
    title: &'static str,
    input: &Entity<InputState>,
    cx: &App,
) -> super::picker::Picker {
    super::picker::Picker::folder(title).at(input.read(cx).value().as_str())
}
