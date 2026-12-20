use gpui_kit::{
    component::{Theme, ThemeMode},
    prelude::FluentBuilder,
    *,
};
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Ink {
    pub bg: u32,
    pub card: u32,
    pub ink: u32,
    pub sub: u32,
    pub border: u32,
    pub accent: u32,
    pub tint: u32,
    pub white: u32,
    pub green: u32,
    pub red: u32,
    pub orange: u32,
    pub dark: bool,
}
pub(crate) use crate::domain::color::blend;
fn luminance(c: u32) -> f32 {
    let f = |s: u32| {
        let v = ((c >> s) & 255) as f32 / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0)
}
fn contrast(a: u32, b: u32) -> f32 {
    let x = luminance(a);
    let y = luminance(b);
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
impl Ink {
    pub fn new(color: u32, dark: bool) -> Self {
        let neutral = if dark { 0xffffff } else { 0x000000 };
        let card = if dark { 0x1d202a } else { 0xffffff };
        let mut primary = color;
        for i in 0..=20 {
            primary = blend(color, neutral, i * 5);
            if contrast(primary, card) >= 4.6 {
                break;
            }
        }
        let tint = blend(card, color, if dark { 20 } else { 10 });
        Self {
            bg: blend(
                if dark { 0x11141c } else { 0xf7f8fb },
                color,
                if dark { 3 } else { 1 },
            ),
            card,
            ink: if dark { 0xe8eaf1 } else { 0x192236 },
            sub: if dark { 0xa5adbf } else { 0x657188 },
            border: if dark { 0x323744 } else { 0xe4e8ef },
            accent: primary,
            tint,
            white: if dark { 0x10131a } else { 0xffffff },
            green: if dark { 0x46d6af } else { 0x108563 },
            red: if dark { 0xff858b } else { 0xc1424d },
            orange: if dark { 0xeab662 } else { 0xb75c0c },
            dark,
        }
    }
    pub fn apply(&self, cx: &mut App) {
        if Theme::global(cx).is_dark() != self.dark {
            Theme::change(
                if self.dark {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                },
                None,
                cx,
            );
        }
        Theme::update(cx, |theme| {
            theme.font_family = super::font::FAMILY.into();
            theme.mono_font_family = super::font::FAMILY.into();
            theme.colors.title_bar = rgb(self.card).into();
            theme.colors.title_bar_border = rgb(self.border).into();
            theme.colors.primary = rgb(self.accent).into();
            theme.colors.primary_foreground = rgb(self.white).into();
            theme.colors.ring = rgb(self.accent).into();
            theme.colors.background = rgb(self.card).into();
            theme.colors.foreground = rgb(self.ink).into();
            theme.colors.border = rgb(self.border).into();
            theme.colors.tab_foreground = rgb(self.sub).into();
            theme.colors.tab_active_foreground = rgb(self.accent).into();
        });
    }
}
/// Fade and lift only after actual navigation. No task or tick survives
/// the transition, and changing a label or a progress value never restarts it.
#[derive(Default)]
pub(crate) struct PageMotion {
    page: Option<u8>,
    started: Option<std::time::Instant>,
}
impl PageMotion {
    pub fn apply(&mut self, page: u8, child: Div, w: &mut Window) -> Div {
        if self.page.replace(page).is_some_and(|old| old != page) {
            self.started = Some(std::time::Instant::now());
        }
        if let Some(start) = self.started {
            let t = start.elapsed().as_secs_f32() / 0.17;
            if t < 1. {
                w.request_animation_frame();
                let left = (1. - t).powi(3);
                return child
                    .relative()
                    .top(px(7. * left))
                    .opacity(1. - left * 0.32);
            }
            self.started = None;
        }
        child
    }
}

pub fn row() -> Div {
    div().flex().flex_row().items_center()
}
pub fn col() -> Div {
    div().flex().flex_col()
}
/// GPUI paints a 3 px focus ring outside the input. Extend the viewport on
/// all edges while leaving labels aligned with the surrounding page.
pub fn form_scroll(id: impl Into<ElementId>) -> Stateful<Div> {
    let gutter = px(5.);
    col()
        .id(id)
        .flex_1()
        .min_h_0()
        .m(-gutter)
        .p(gutter)
        .overflow_y_scroll()
}
pub fn grow() -> Div {
    div().flex_1().min_w_0()
}
pub fn text(t: impl Into<SharedString>, n: f32, color: u32) -> Div {
    div()
        .text_size(px(n))
        .text_color(rgb(color))
        .child(t.into())
}
pub fn title(t: impl Into<SharedString>, n: f32, color: u32) -> Div {
    text(t, n, color).font_weight(FontWeight::SEMIBOLD)
}
pub fn glyph(icon: &str, n: f32, color: u32) -> Svg {
    svg()
        .path(format!("icons/{icon}.svg"))
        .size(px(n))
        .text_color(rgb(color))
        .flex_shrink_0()
}
pub fn surface(i: Ink) -> Div {
    col()
        .rounded(px(13.))
        .border_1()
        .border_color(rgb(i.border))
        .bg(rgb(i.card))
}
pub fn clickable(id: impl Into<SharedString>, bg: u32, hover: u32) -> Stateful<Div> {
    let id = id.into();
    row()
        .control(id.clone())
        .rounded(px(7.))
        .cursor_pointer()
        .bg(rgb(bg))
        .hover(move |s| s.bg(rgb(hover)))
}
/// Action glyphs and captions share the same hit area and foreground transition.
/// Rows own selection/hover fills, an action never draws another rectangle over it.
pub fn action(
    id: impl Into<SharedString>,
    name: impl Into<SharedString>,
    icon: &str,
    fg: u32,
    hover: u32,
) -> Stateful<Div> {
    let id = id.into();
    let name = name.into();
    let mut view = row()
        .control(id.clone())
        .role(Role::Button)
        .aria_label(name.clone())
        .group(id.clone())
        .cursor_pointer()
        .justify_center()
        .flex_shrink_0()
        .rounded(px(7.))
        .h(px(30.))
        .px(px(8.))
        .gap(px(5.))
        .text_size(px(12.))
        .text_color(rgb(fg))
        .hover(move |v| v.text_color(rgb(hover)));
    if !icon.is_empty() {
        view = view
            .child(glyph(icon, 14., fg).group_hover(id.clone(), move |s| s.text_color(rgb(hover))));
    }
    if !name.is_empty() {
        view = view.child(div().min_w_0().truncate().child(name));
    }
    view
}

/// The installer only edits its draft. Settings apply the same control to this installation.
pub fn login_choices(
    current: crate::platform::login::Login,
    i: Ink,
    choose: impl Fn(crate::platform::login::Login, &mut App) + Clone + 'static,
) -> Div {
    use crate::{i18n::tr, platform::login::Login};
    let mut group = row()
        .id("startup-choices")
        .gap(px(2.))
        .flex_shrink_0()
        .role(Role::RadioGroup)
        .aria_label(tr("登录时启动"));
    for mode in Login::ALL {
        let selected = mode == current;
        let fg = if selected { i.accent } else { i.sub };
        let width = match mode {
            Login::Off => 50.,
            Login::Normal => 72.,
            Login::Priority => 104.,
        };
        let choose = choose.clone();
        group = group.child(
            clickable(
                format!("login-{mode:?}"),
                if selected { i.tint } else { i.card },
                i.bg,
            )
            .w(px(width))
            .h(px(30.))
            .rounded_full()
            .flex_shrink_0()
            .justify_center()
            .text_size(px(13.))
            .text_color(rgb(fg))
            .when(selected, |d| d.font_weight(FontWeight::SEMIBOLD))
            .role(Role::RadioButton)
            .aria_label(mode.label())
            .aria_toggled(selected.into())
            .child(mode.label())
            .on_click(move |_, _, cx| choose(mode, cx)),
        );
    }
    col()
        .child(
            row()
                .child(title(tr("登录时启动"), 16., i.ink))
                .child(grow())
                .child(group),
        )
        .child(
            row().min_h(px(49.)).child(
                text(tr(Login::DESCRIPTION), 14., i.sub)
                    .min_w_0()
                    .flex_1()
                    .line_height(px(20.)),
            ),
        )
}

pub fn choice(
    id: impl Into<SharedString>,
    name: impl Into<SharedString>,
    icon: &str,
    i: Ink,
    on: bool,
) -> Stateful<Div> {
    let (fg, over, bg) = if on {
        (i.accent, i.ink, i.tint)
    } else {
        (i.ink, i.accent, i.bg)
    };
    action(id, name, icon, fg, over)
        .bg(rgb(bg))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
}

pub fn button(
    id: impl Into<SharedString>,
    name: impl Into<SharedString>,
    icon: &str,
    i: Ink,
    main: bool,
) -> Stateful<Div> {
    let bg = if main { i.accent } else { i.card };
    let fg = if main { i.white } else { i.ink };
    let hover = if main { blend(fg, bg, 13) } else { i.accent };
    let mut d = action(id, name, icon, fg, hover)
        .bg(rgb(bg))
        .px(px(13.))
        .text_size(px(13.))
        .h(px(34.))
        .gap(px(7.))
        .font_weight(FontWeight::SEMIBOLD);
    if !main {
        d = d.border_1().border_color(rgb(i.border))
    }
    d
}
pub fn toggle(on: bool, i: Ink) -> Div {
    let mut d = row()
        .w(px(36.))
        .h(px(20.))
        .px(px(3.))
        .rounded_full()
        .bg(rgb(if on {
            i.accent
        } else {
            blend(i.card, i.sub, 40)
        }));
    if on {
        d = d.justify_end()
    }
    d.child(
        div()
            .size(px(14.))
            .rounded_full()
            .bg(rgb(if on { i.white } else { 0xffffff })),
    )
}
pub fn dark(mode: u8, w: &Window) -> bool {
    mode == 2
        || mode == 0
            && matches!(
                w.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            )
}
#[cfg(test)]
mod tests {
    #[test]
    fn foreground_contrast() {
        for color in [0, 0xfdfd84, 0x0088ee, 0xffffff] {
            for dark in [true, false] {
                let p = super::Ink::new(color, dark);
                assert!(super::contrast(p.accent, p.white) > 4.4)
            }
        }
    }
}

pub use {glyph as icon, text as label, title as strong, toggle as switch};
gpui_kit::assets::icon_assets!(
    pub KitIcons,
    [ArrowDown, ArrowUp, ArrowLeft, ArrowRight, ArrowUpDown, BookOpen, FileText, AudioLines, AudioWaveform, Check,
     ChevronDown, ChevronLeft, ChevronRight, ChevronUp, CircleAlert, CircleCheck, Clock, Close, Copy, Delete, Disc3, Download, Ellipsis, ExternalLink,
     Eye, EyeOff, Folder, FolderOpen, FolderPlus, HardDrive, Headphones, Heart, Info,
     Languages, ListMusic, Loader, LocateFixed, Maximize2, Minus, Monitor, Moon, Music, Music2, Palette, Pause, Pencil, Play, Plus, Power, RefreshCw,
     Repeat, Repeat1, RotateCcw, RotateCw, Search, Settings, Shuffle, SkipBack, SkipForward, Square, Sun,
     Trash, Upload, Volume1, Volume2, VolumeX, WindowClose, WindowMaximize, WindowMinimize, WindowRestore, X]
);

pub fn brand(i: Ink, n: f32) -> Div {
    let bar = |h: f32| {
        div()
            .w(px(n * 0.078))
            .h(px(h * n))
            .rounded_full()
            .bg(rgb(i.white))
    };
    row()
        .size(px(n))
        .flex_shrink_0()
        .rounded(px(n * 0.29))
        .bg(linear_gradient(
            140.,
            linear_color_stop(rgb(blend(i.accent, 0x98caff, 28)), 0.),
            linear_color_stop(rgb(i.accent), 0.93),
        ))
        .gap(px(n * 0.053))
        .justify_center()
        .child(bar(0.22))
        .child(bar(0.45))
        .child(bar(0.65))
        .child(bar(0.36))
        .child(bar(0.18))
}

pub fn hit(id: impl Into<SharedString>, i: Ink) -> Stateful<Div> {
    clickable(id, i.card, i.tint)
        .role(Role::Button)
        .flex_shrink_0()
        .justify_center()
}
pub fn tool(
    id: impl Into<SharedString>,
    glyph_name: &str,
    hint: impl Into<SharedString>,
    i: Ink,
) -> Stateful<Div> {
    let hint = hint.into();
    hit(id, i)
        .size(px(31.))
        .aria_label(hint.clone())
        .tooltip(move |w, cx| component::tooltip::Tooltip::new(hint.clone()).build(w, cx))
        .child(glyph(glyph_name, 16., i.sub))
}
pub fn panel(i: Ink) -> Div {
    surface(i).p(px(17.)).gap(px(14.)).flex_shrink_0()
}

pub const RAIL: f32 = 13.;
pub const MIN_THUMB: f32 = 34.;

/// The kit hides this rail when all items fit. Leave a wider hit target than
/// the resting thumb, and use the palette of this particular window.
pub fn with_bar<E: InteractiveElement + ParentElement>(
    parent: E,
    id: &'static str,
    handle: &(impl component::scroll::ScrollbarHandle + Clone),
    i: Ink,
) -> E {
    use component::scroll::{Scrollbar, ScrollbarAxis, ScrollbarMode};
    let bar = Scrollbar::vertical(handle)
        .id("vertical")
        .mode(ScrollbarMode::Always)
        .viewport_from_layout()
        .max_fps(60)
        .styles(|styles| {
            styles
                .track(|s| {
                    s.width(px(RAIL))
                        .bg(transparent_black())
                        .border_color(transparent_black())
                })
                .track_hover(|s| {
                    s.width(px(RAIL))
                        .bg(rgb(i.sub).opacity(0.08).into())
                        .border_color(transparent_black())
                })
                .track_active(|s| {
                    s.width(px(RAIL))
                        .bg(rgb(i.accent).opacity(0.09).into())
                        .border_color(transparent_black())
                })
                .thumb(|s| {
                    s.width(px(7.))
                        .inset(px(2.))
                        .radius(px(4.))
                        .min_length(px(MIN_THUMB))
                        .bg(rgb(blend(i.card, i.sub, 55)))
                })
                .thumb_hover(|s| s.width(px(9.)).inset(px(2.)).radius(px(5.)).bg(rgb(i.sub)))
                .thumb_active(|s| {
                    s.width(px(9.))
                        .inset(px(2.))
                        .radius(px(5.))
                        .bg(rgb(i.accent))
                })
        });
    Scrollbar::bind_scroll_parent(
        parent,
        std::rc::Rc::new(handle.clone()),
        ScrollbarAxis::Vertical,
    )
    .child(div().id(id).absolute().inset_0().child(bar))
}

pub struct Icons;
impl AssetSource for Icons {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        let data = match path {
            "icons/play-solid.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M6 4.2Q6 1.7 8.3 3L21 10.7Q23 12 21 13.3L8.3 21Q6 22.3 6 19.8Z"/></svg>"#
            }
            "icons/pause-solid.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="5" y="3" width="5" height="18" rx="1.4"/><rect x="14" y="3" width="5" height="18" rx="1.4"/></svg>"#
            }
            "icons/back-solid.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="3" y="4" width="3" height="16" rx="1.3"/><path d="M20 5Q20 3 18 4.3L7 11Q5.4 12 7 13L18 19.7Q20 21 20 19Z"/></svg>"#
            }
            "icons/next-solid.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="18" y="4" width="3" height="16" rx="1.3"/><path d="M4 5Q4 3 6 4.3L17 11Q18.6 12 17 13L6 19.7Q4 21 4 19Z"/></svg>"#
            }
            "icons/heart-solid.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M12 21C8 18 1.6 14 1.6 8.5C1.6 2.9 8.1.6 12 5.3C15.9.6 22.4 2.9 22.4 8.5C22.4 14 16 18 12 21Z"/></svg>"#
            }
            _ => return KitIcons.load(path),
        };
        Ok(Some(std::borrow::Cow::Borrowed(data.as_bytes())))
    }
    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        let mut names = KitIcons.list(path)?;
        for what in ["play", "pause", "back", "next", "heart"] {
            let file = format!("icons/{what}-solid.svg");
            if file.starts_with(path) {
                names.push(file.into());
            }
        }
        Ok(names)
    }
}

pub fn icon_button(
    id: impl Into<SharedString>,
    name: &str,
    size: f32,
    hint: impl Into<SharedString>,
    fg: u32,
    over: u32,
) -> Stateful<Div> {
    let hint = hint.into();
    let id = id.into();
    row()
        .control(id.clone())
        .role(Role::Button)
        .aria_label(hint.clone())
        .size(px(32.))
        .rounded_full()
        .flex_shrink_0()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(rgb(over)))
        .tooltip(move |w, cx| component::tooltip::Tooltip::new(hint.clone()).build(w, cx))
        .child(glyph(name, size, fg))
}

pub(super) trait Control {
    fn control(self, id: impl Into<SharedString>) -> Stateful<Div>;
}
impl Control for Div {
    fn control(self, id: impl Into<SharedString>) -> Stateful<Div> {
        let id = id.into();
        let item = self.id(id.clone());
        #[cfg(all(debug_assertions, feature = "qa"))]
        let item = super::qa::measure(item, id.clone());
        item.debug_selector(|| id.to_string())
    }
}
