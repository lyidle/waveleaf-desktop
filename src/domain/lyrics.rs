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
            size: 23,
            gap: 9,
            x: 0,
            y: 0,
            align: Align::Left,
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
pub const PRESETS: [(&str, [Colors; 2]); 4] = [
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
    pub topmost: bool,
    pub background: u32,
    pub transparency: u8,
    pub hide_full: bool,
    pub hide_paused: bool,
    pub progressive: bool,
    pub locked: bool,
    pub remember: bool,
    pub offset: i32,
    pub mode: u8,
    pub fonts: [String; 2],
    pub layouts: [Layout; 2],
    pub themes: Vec<Theme>,
    pub selected: Option<String>,
}
impl Default for Desktop {
    fn default() -> Self {
        Self {
            topmost: true,
            background: 0x647ea8,
            transparency: 42,
            hide_full: true,
            hide_paused: false,
            progressive: true,
            locked: false,
            remember: false,
            offset: 0,
            mode: 0,
            fonts: Default::default(),
            layouts: [Layout::new(false), Layout::new(true)],
            themes: vec![],
            selected: None,
        }
    }
}
impl Desktop {
    pub fn hover_background(&self, hover: f32) -> u32 {
        let opacity = if self.locked {
            0.
        } else {
            (100 - self.transparency.min(100)) as f32 * 0.01 * hover.clamp(0., 1.)
        };
        (self.background << 8) | (255. * opacity).round() as u32
    }

    pub fn validate(&self) -> Result<()> {
        let mut seen = std::collections::HashSet::new();
        ensure!(
            self.offset.unsigned_abs() <= 10000
                && self.background <= 0xffffff
                && self.transparency <= 100
                && self.mode <= 2
                && self
                    .fonts
                    .iter()
                    .all(|f| f.len() <= 160 && !f.chars().any(char::is_control))
                && self.layouts.iter().all(|p| p.valid())
                && self.themes.len() <= 120
                && self
                    .selected
                    .as_deref()
                    .is_none_or(|name| self.palettes().any(|(key, _)| key == name))
                && self.themes.iter().all(|t| {
                    let name = t.name.trim();
                    !name.is_empty()
                        && name == t.name
                        && name.chars().count() <= 60
                        && !name.chars().any(char::is_control)
                        && !PRESETS.iter().any(|p| crate::i18n::is_label(p.0, name))
                        && seen.insert(name.to_lowercase())
                        && t.colors.iter().all(|c| c.valid())
                }),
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
    // Preset names are stable keys. Translating them is a presentation detail.
    fn palettes(&self) -> impl Iterator<Item = (&str, [Colors; 2])> {
        PRESETS
            .iter()
            .copied()
            .chain(self.themes.iter().map(|t| (t.name.as_str(), t.colors)))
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
    pub fn choose_palette(&mut self, index: usize) {
        let choice = self
            .palettes()
            .nth(index)
            .map(|(key, colors)| (key.to_owned(), colors));
        if let Some((name, colors)) = choice {
            self.selected = Some(name);
            for (layout, palette) in self.layouts.iter_mut().zip(colors) {
                layout.colors = palette;
            }
        }
    }
    pub fn remove_theme(&mut self, index: usize) {
        if index < self.themes.len() {
            let removed = self.themes.remove(index);
            if self.selected.as_ref() == Some(&removed.name) {
                self.selected = None;
            }
        }
    }
    pub fn add_theme(&mut self, name: &str) -> Result<()> {
        self.themes.push(Theme {
            name: name.trim().into(),
            colors: self.layouts.map(|l| l.colors),
        });
        if let Err(e) = self.validate() {
            self.themes.pop();
            return Err(e);
        }
        self.selected = Some(name.trim().into());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        d.add_theme("Water")?;
        d.add_theme("Ink")?;
        let mut d: Desktop = serde_json::from_slice(&serde_json::to_vec(&d)?)?;
        assert_eq!(d.active_palette(), Some(PRESETS.len() + 1));
        d.remove_theme(0);
        assert_eq!(d.active_palette(), Some(PRESETS.len()));
        d.choose_palette(0);
        assert_eq!(d.active_palette(), Some(0));
        d.choose_palette(PRESETS.len());
        d.remove_theme(0);
        assert_eq!(d.active_palette(), Some(0));
        assert!(d.add_theme("morning MIST").is_err());
        d.validate()
    }

    #[test]
    fn display_profiles_validate_both_modes_and_keep_deleted_colors() {
        let mut d = Desktop::default();
        d.layouts[1].colors.next = 0x112233;
        d.add_theme("night").unwrap();
        assert!(d.add_theme("Night").is_err());
        assert!(d.add_theme("").is_err());
        assert_eq!(d.themes[0].colors[1].next, 0x112233);
        d.remove_theme(0);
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
    assert_eq!(d.hover_background(0.), 0x42648600);
    assert_eq!(d.hover_background(0.5), 0x42648666);
    assert_eq!(d.hover_background(1.), 0x426486cc);
    d.locked = true;
    assert_eq!(d.hover_background(1.) & 255, 0);
    d.locked = false;
    d.transparency = 101;
    assert!(d.validate().is_err());
    d.transparency = 0;
    d.background = 0x01000000;
    assert!(d.validate().is_err());
}
