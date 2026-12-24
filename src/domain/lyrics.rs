//! Local display preferences. A desktop window is never opened by an import.
use crate::i18n::tr;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    Left,
    #[default]
    Center,
    Right,
    Stagger,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerStyle {
    #[serde(default)]
    pub typeface: super::typeface::Typeface,
    pub size: i32,
    pub gap: i32,
    pub x: i32,
    pub y: i32,
    pub align: Align,
    pub translation: bool,
    pub roman: bool,
}
impl Default for PlayerStyle {
    fn default() -> Self {
        Self {
            typeface: Default::default(),
            size: 23,
            gap: 9,
            x: 0,
            y: 0,
            align: Align::Center,
            translation: true,
            roman: false,
        }
    }
}
impl PlayerStyle {
    pub fn valid(self) -> bool {
        (12..=46).contains(&self.size)
            && (0..=34).contains(&self.gap)
            && self.x.unsigned_abs() <= 180
            && self.y.unsigned_abs() <= 160
            && self.align != Align::Stagger
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Colors {
    pub current: u32,
    pub next: u32,
    pub stroke: u32,
    pub shadow: u32,
}
impl Colors {
    fn valid(self) -> bool {
        [self.current, self.next, self.stroke, self.shadow]
            .into_iter()
            .all(|v| v <= 0xffffff)
    }
}
pub const PRESETS: [(&str, [Colors; 2]); 5] = [
    (
        "朱砂",
        [
            Colors {
                current: 0xd02d36,
                next: 0x402e38,
                stroke: 0xfffaf8,
                shadow: 0xe4b9b8,
            },
            Colors {
                current: 0xff8580,
                next: 0xfff8f6,
                stroke: 0x381722,
                shadow: 0x180911,
            },
        ],
    ),
    (
        "晨雾",
        [
            Colors {
                current: 0x354dcd,
                next: 0x33415b,
                stroke: 0xfafaff,
                shadow: 0xb5c1db,
            },
            Colors {
                current: 0xbac8ff,
                next: 0xffffff,
                stroke: 0x151939,
                shadow: 0x05081a,
            },
        ],
    ),
    (
        "浅滩",
        [
            Colors {
                current: 0x05796f,
                next: 0x0c3c45,
                stroke: 0xe6fffa,
                shadow: 0xb3dcd5,
            },
            Colors {
                current: 0x6bf1df,
                next: 0xf2faff,
                stroke: 0x0e303e,
                shadow: 0x021417,
            },
        ],
    ),
    (
        "落日",
        [
            Colors {
                current: 0xc25316,
                next: 0x4f3529,
                stroke: 0xfff9ee,
                shadow: 0xe9b798,
            },
            Colors {
                current: 0xffcb83,
                next: 0xfff6ed,
                stroke: 0x402631,
                shadow: 0x1e1019,
            },
        ],
    ),
    (
        "樱花",
        [
            Colors {
                current: 0xb3285a,
                next: 0x51274d,
                stroke: 0xfff9fc,
                shadow: 0xebbed5,
            },
            Colors {
                current: 0xffaccd,
                next: 0xfff3f9,
                stroke: 0x321b38,
                shadow: 0x180826,
            },
        ],
    ),
];
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub name: String,
    pub colors: [Colors; 2],
}
impl Theme {
    pub fn original(name: &str) -> Option<Self> {
        PRESETS
            .iter()
            .find(|(key, _)| *key == name)
            .map(|&(key, colors)| Self {
                name: key.into(),
                colors,
            })
    }

    pub fn caption(&self) -> &str {
        PRESETS
            .iter()
            .find(|(key, _)| *key == self.name)
            .map_or(self.name.as_str(), |&(key, _)| tr(key))
    }

    pub fn preset(&self) -> bool {
        PRESETS.iter().any(|(key, _)| *key == self.name)
    }

    fn validate(&self) -> Result<()> {
        let name = self.name.as_str();
        ensure!(
            !name.is_empty()
                && name.trim() == name
                && name.chars().count() <= 60
                && !name.chars().any(char::is_control),
            tr("请输入 1–60 个字符的配色名称")
        );
        ensure!(
            self.preset()
                || !PRESETS
                    .iter()
                    .any(|(key, _)| crate::i18n::is_label(key, name)),
            tr("配色名称重复")
        );
        ensure!(
            self.colors.iter().all(|c| c.valid()),
            tr("颜色或调色参数无效")
        );
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub size: i32,
    pub gap: i32,
    pub opacity: i32,
    pub depth: i32,
    pub shadow: bool,
    pub align: Align,
    pub translation: bool,
    pub roman: bool,
    pub double: bool,
    pub colors: Colors,
}
impl Layout {
    pub fn new(dark: bool) -> Self {
        Self {
            size: 32,
            gap: 6,
            opacity: 100,
            depth: 1,
            shadow: true,
            align: Align::Center,
            translation: true,
            roman: false,
            double: true,
            colors: PRESETS[0].1[usize::from(dark)],
        }
    }
    fn valid(self) -> bool {
        (16..=68).contains(&self.size)
            && (0..=36).contains(&self.gap)
            && (10..=100).contains(&self.opacity)
            && (0..=5).contains(&self.depth)
            && self.colors.valid()
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Desktop {
    #[serde(default)]
    pub typeface: super::typeface::Typeface,
    pub topmost: bool,
    pub background: u32,
    pub transparency: u8,
    pub hide_full: bool,
    pub hide_paused: bool,
    pub progressive: bool,
    pub locked: bool,
    pub remember: bool,
    pub offset: i32,
    /// None links the desktop to the app. Some(0) follows the OS independently.
    pub mode: Option<u8>,
    pub layouts: [Layout; 2],
    pub themes: Vec<Theme>,
    pub selected: Option<String>,
}
impl Default for Desktop {
    fn default() -> Self {
        Self {
            typeface: Default::default(),
            topmost: true,
            background: 0x647ea8,
            transparency: 42,
            hide_full: true,
            hide_paused: true,
            progressive: true,
            locked: false,
            remember: true,
            offset: 0,
            mode: None,
            layouts: [Layout::new(false), Layout::new(true)],
            themes: vec![],
            selected: None,
        }
    }
}
impl Desktop {
    pub fn hover_background(&self, hover: f32, background: u32) -> u32 {
        let opacity = if self.locked {
            0.
        } else {
            (100 - self.transparency.min(100)) as f32 * 0.01 * hover.clamp(0., 1.)
        };
        (background << 8) | (255. * opacity).round() as u32
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.themes.len() <= 120 + PRESETS.len() && self.custom_count() <= 120,
            tr("最多可保存 120 项歌词配色")
        );
        let mut seen = std::collections::HashSet::new();
        for theme in &self.themes {
            theme.validate()?;
            ensure!(seen.insert(theme.name.to_lowercase()), tr("配色名称重复"));
        }
        ensure!(
            self.offset.unsigned_abs() <= 10000
                && self.background <= 0xffffff
                && self.transparency <= 100
                && self.mode.is_none_or(|m| m <= 2)
                && self.layouts.iter().all(|p| p.valid())
                && self
                    .selected
                    .as_deref()
                    .is_none_or(|name| self.palettes().any(|(key, _)| key == name)),
            tr("桌面歌词设置或配色名称无效")
        );
        Ok(())
    }
    pub fn visible(&self, playing: bool, fullscreen: bool) -> bool {
        !(self.hide_paused && !playing || self.hide_full && fullscreen)
    }
    pub fn position(&self, position: u64) -> u64 {
        position.saturating_add_signed(i64::from(self.offset))
    }
    // The four built-ins keep their stable keys and order. Only changed
    // presets and user palettes occupy storage.
    pub fn palettes(&self) -> impl Iterator<Item = (&str, [Colors; 2])> {
        PRESETS
            .iter()
            .map(|&(name, original)| {
                let colors = self
                    .themes
                    .iter()
                    .find(|t| t.name == name)
                    .map_or(original, |t| t.colors);
                (name, colors)
            })
            .chain(
                self.themes
                    .iter()
                    .filter(|t| !t.preset())
                    .map(|t| (t.name.as_str(), t.colors)),
            )
    }

    pub fn palette(&self, name: &str) -> Option<Theme> {
        self.themes
            .iter()
            .find(|t| t.name == name)
            .cloned()
            .or_else(|| Theme::original(name))
    }

    pub fn active_palette(&self) -> Option<usize> {
        let current = self.layouts.map(|l| l.colors);
        let mut first = None;
        for (index, (name, colors)) in self.palettes().enumerate() {
            if colors != current {
                continue;
            }
            if self.selected.as_deref() == Some(name) {
                return Some(index);
            }
            first.get_or_insert(index);
        }
        first
    }

    fn apply_palette(&mut self, theme: Theme) {
        self.selected = Some(theme.name);
        for (layout, colors) in self.layouts.iter_mut().zip(theme.colors) {
            layout.colors = colors;
        }
    }

    pub fn choose_palette(&mut self, name: &str) -> Result<()> {
        let theme = self
            .palette(name)
            .ok_or_else(|| anyhow::anyhow!(tr("配色已不存在")))?;
        self.apply_palette(theme);
        Ok(())
    }

    pub fn remove_theme(&mut self, name: &str) -> Result<()> {
        ensure!(Theme::original(name).is_none(), tr("预设配色只能重置"));
        let index = self
            .themes
            .iter()
            .position(|t| t.name == name)
            .ok_or_else(|| anyhow::anyhow!(tr("配色已不存在")))?;
        self.themes.remove(index);
        if self.selected.as_deref() == Some(name) {
            self.selected = None;
        }
        Ok(())
    }

    pub fn save_theme(&mut self, previous: &str, theme: Theme) -> Result<()> {
        theme.validate()?;
        let preset = Theme::original(previous);
        ensure!(
            preset.is_none() || previous == theme.name,
            tr("预设配色不能改名")
        );
        ensure!(
            previous == theme.name || !theme.preset(),
            tr("配色名称重复")
        );
        let index = self.themes.iter().position(|t| t.name == previous);
        ensure!(
            previous.is_empty() || preset.is_some() || index.is_some(),
            tr("配色已不存在")
        );
        let key = theme.name.to_lowercase();
        ensure!(
            !self
                .themes
                .iter()
                .any(|t| t.name != previous && t.name.to_lowercase() == key),
            tr("配色名称重复")
        );
        if preset.as_ref() == Some(&theme) {
            if let Some(index) = index {
                self.themes.remove(index);
            }
        } else if let Some(index) = index {
            self.themes[index] = theme.clone();
        } else {
            ensure!(
                theme.preset() || self.custom_count() < 120,
                tr("最多可保存 120 项歌词配色")
            );
            self.themes.push(theme.clone());
        }
        self.apply_palette(theme);
        Ok(())
    }

    fn custom_count(&self) -> usize {
        self.themes.iter().filter(|t| !t.preset()).count()
    }

    // Validate the complete import on a candidate. Never silently replace a
    // locally modified preset or select the last item in a bulk import.
    pub fn import_themes(&mut self, themes: &[Theme]) -> Result<()> {
        let mut next = self.clone();
        let active = self
            .active_palette()
            .and_then(|k| self.palettes().nth(k).map(|(name, _)| name));
        let mut names = std::collections::HashSet::new();
        for theme in themes {
            theme.validate()?;
            ensure!(names.insert(theme.name.to_lowercase()), tr("配色名称重复"));
            if let Some(existing) = next.themes.iter().find(|t| t.name == theme.name) {
                ensure!(existing == theme, tr("配色名称重复"));
            } else if Theme::original(&theme.name).as_ref() != Some(theme) {
                ensure!(
                    next.themes.len() < 120 + PRESETS.len(),
                    tr("最多可保存 120 项歌词配色")
                );
                next.themes.push(theme.clone());
                if active == Some(theme.name.as_str()) {
                    next.apply_palette(theme.clone());
                }
            }
        }
        next.validate()?;
        *self = next;
        Ok(())
    }

    pub fn reset_behavior(&mut self) {
        let defaults = Self::default();
        self.topmost = defaults.topmost;
        self.hide_full = defaults.hide_full;
        self.hide_paused = defaults.hide_paused;
        self.progressive = defaults.progressive;
        self.locked = defaults.locked;
        self.remember = defaults.remember;
    }

    pub fn reset_background(&mut self) {
        let defaults = Self::default();
        self.background = defaults.background;
        self.transparency = defaults.transparency;
    }

    pub fn reset_layout(&mut self, mode: usize) {
        self.typeface = Default::default();
        self.layouts[mode] = Layout {
            colors: self.layouts[mode].colors,
            ..Layout::new(mode == 1)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn add(d: &mut Desktop, name: &str) -> Result<()> {
        d.save_theme(
            "",
            Theme {
                name: name.into(),
                colors: d.layouts.map(|l| l.colors),
            },
        )
    }
    #[test]
    fn defaults_are_centered_and_the_red_lyrics_have_two_independent_layouts() -> Result<()> {
        let mut d = Desktop::default();
        assert_eq!(PlayerStyle::default().align, Align::Center);
        assert_eq!(d.mode, None);
        assert_eq!(d.layouts.map(|l| l.colors), PRESETS[0].1);
        assert_eq!(PRESETS[0].0, "朱砂");
        for layout in &d.layouts {
            assert_eq!(layout.align, Align::Center);
            let color = layout.colors.current;
            assert!(color >> 16 > ((color >> 8) & 255) && color >> 16 > (color & 255));
        }
        d.mode = Some(3);
        assert!(d.validate().is_err());
        d.mode = Some(0);
        d.choose_palette("浅滩")?;
        d.background = 0x102030;
        d.transparency = 70;
        d.offset = -420;
        d.topmost = false;
        d.layouts[0].size = 47;
        d.layouts[1].gap = 25;
        let original = d.clone();
        d.reset_behavior();
        assert_eq!(
            d,
            Desktop {
                topmost: true,
                ..original.clone()
            }
        );
        d.reset_background();
        assert_eq!((d.background, d.transparency), (0x647ea8, 42));
        assert_eq!(d.offset, -420);
        assert_eq!(d.mode, Some(0));
        assert_eq!(d.layouts, original.layouts);
        d.reset_layout(0);
        assert_eq!(d.layouts[0].size, 32);
        assert_eq!(d.layouts[1], original.layouts[1]);
        assert_eq!(
            d.layouts.map(|l| l.colors),
            original.layouts.map(|l| l.colors)
        );
        assert!(
            !serde_json::to_value(&d)?
                .as_object()
                .unwrap()
                .contains_key("fonts")
        );
        d.validate()
    }

    #[test]
    fn presets_are_editable_and_custom_themes_can_be_renamed_without_losing_their_place()
    -> Result<()> {
        let mut d = Desktop::default();
        let original = Theme::original("朱砂").unwrap();
        let mut adjusted = original.clone();
        adjusted.colors[1].next = 0x110022;
        d.save_theme("朱砂", adjusted.clone())?;
        assert_eq!(d.active_palette(), Some(0));
        assert_eq!(d.palette("朱砂"), Some(adjusted.clone()));
        assert!(d.remove_theme("朱砂").is_err());
        add(&mut d, "Lake")?;
        add(&mut d, "Summer")?;
        adjusted.name = "Waves".into();
        assert!(d.save_theme("朱砂", adjusted.clone()).is_err());
        d.save_theme("Lake", adjusted.clone())?;
        assert_eq!(d.active_palette(), Some(PRESETS.len()));
        assert_eq!(d.selected.as_deref(), Some("Waves"));
        let before = d.clone();
        for name in ["summer", "朱砂", "vErMiLiOn", "朱色", "", "  Lake"] {
            adjusted.name = name.into();
            assert!(d.save_theme("Waves", adjusted.clone()).is_err(), "{name}");
            assert_eq!(d, before);
        }
        d.save_theme("朱砂", original)?;
        assert_eq!(d.active_palette(), Some(0));
        assert!(d.themes.iter().all(|t| !t.preset()));
        assert_eq!(d.layouts.map(|l| l.colors), PRESETS[0].1);
        d.validate()
    }

    #[test]
    fn desktop_behavior_defaults_and_reset_only_leave_position_unlocked() {
        let defaults = Desktop::default();
        assert!(defaults.topmost && defaults.hide_full && defaults.hide_paused);
        assert!(defaults.progressive && defaults.remember);
        assert!(!defaults.locked);

        let mut custom = Desktop {
            topmost: false,
            hide_full: false,
            hide_paused: false,
            progressive: false,
            remember: false,
            locked: true,
            ..defaults.clone()
        };
        custom.reset_behavior();
        assert_eq!(custom, defaults);
    }

    #[test]
    fn hide_rules_are_independent_of_each_other_and_of_lock() {
        let mut d = Desktop::default();
        for mask in 0..32 {
            d.locked = mask & 1 != 0;
            d.hide_full = mask & 2 != 0;
            d.hide_paused = mask & 4 != 0;
            let playing = mask & 8 != 0;
            let full = mask & 16 != 0;
            assert_eq!(
                d.visible(playing, full),
                (playing || !d.hide_paused) && (!full || !d.hide_full)
            );
        }
    }

    #[test]
    fn copied_presets_have_one_selected_row_even_after_reopening() -> Result<()> {
        let mut d = Desktop::default();
        assert_eq!(d.active_palette(), Some(0));
        add(&mut d, "Water")?;
        add(&mut d, "Ink")?;
        let mut d: Desktop = serde_json::from_slice(&serde_json::to_vec(&d)?)?;
        assert_eq!(d.active_palette(), Some(PRESETS.len() + 1));
        d.remove_theme("Water")?;
        assert_eq!(d.active_palette(), Some(PRESETS.len()));
        d.choose_palette(PRESETS[0].0)?;
        assert_eq!(d.active_palette(), Some(0));
        d.choose_palette("Ink")?;
        d.remove_theme("Ink")?;
        assert_eq!(d.active_palette(), Some(0));
        assert!(add(&mut d, "morning MIST").is_err());
        d.validate()
    }

    #[test]
    fn display_profiles_validate_both_modes_and_keep_deleted_colors() {
        let mut d = Desktop::default();
        d.layouts[1].colors.next = 0x112233;
        add(&mut d, "night").unwrap();
        assert!(add(&mut d, "Night").is_err());
        assert!(add(&mut d, "").is_err());
        assert_eq!(d.themes[0].colors[1].next, 0x112233);
        d.remove_theme("night").unwrap();
        assert_eq!(d.layouts[1].colors.next, 0x112233);
        d.layouts[0].opacity = 0;
        assert!(d.validate().is_err());
        d.offset = -2000;
        assert_eq!(d.position(1000), 0);
    }
}

#[cfg(test)]
#[test]
fn caption_background_follows_hover_and_never_blocks_when_locked() {
    let mut d = Desktop {
        background: 0x426486,
        transparency: 20,
        ..Desktop::default()
    };
    assert_eq!(d.hover_background(0., d.background), 0x42648600);
    assert_eq!(d.hover_background(0.5, d.background), 0x42648666);
    assert_eq!(d.hover_background(1., d.background), 0x426486cc);
    d.locked = true;
    assert_eq!(d.hover_background(1., d.background) & 255, 0);
    d.locked = false;
    d.transparency = 101;
    assert!(d.validate().is_err());
    d.transparency = 0;
    d.background = 0x01000000;
    assert!(d.validate().is_err());
}
