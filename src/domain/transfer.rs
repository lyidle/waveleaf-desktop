//! A file explicitly identifies the app and section. Only a validated candidate
//! may be applied. Installation identity, caches and the audio index stay local.
use super::{
    catalog::Playlist,
    config::{Config, MotionMode, SingleClick},
    lyrics::{Desktop, PlayerStyle, Theme},
    shortcuts::Bindings,
};
use crate::{
    i18n::{Language, tr},
    platform::login::Login,
    storage::files,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};
const MAX: u64 = 16 * 1024 * 1024;
const FORMAT: &str = "waveleaf.settings/1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    All,
    General,
    Keys,
    Equalizer,
    Desktop,
    Player,
    Themes,
    Playlists,
}
impl Part {
    pub fn slug(self) -> &'static str {
        match self {
            Self::All => "settings",
            Self::General => "general",
            Self::Keys => "shortcuts",
            Self::Equalizer => "equalizer",
            Self::Desktop => "desktop-lyrics",
            Self::Player => "player-lyrics",
            Self::Themes => "lyric-colors",
            Self::Playlists => "playlists",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::All => tr("全部配置"),
            Self::General => tr("常规设置"),
            Self::Keys => tr("快捷键"),
            Self::Equalizer => tr("均衡器"),
            Self::Desktop => tr("桌面歌词"),
            Self::Player => tr("播放器歌词"),
            Self::Themes => tr("歌词配色"),
            Self::Playlists => tr("歌单"),
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Archive {
    format: String,
    payload: Payload,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(tag = "section", content = "data", deny_unknown_fields)]
pub enum Payload {
    All(Box<Config>),
    General {
        language: Language,
        login: Login,
        minimize_to_tray: Option<bool>,
        single_click_open: SingleClick,
        typeface: crate::domain::typeface::Typeface,
        motion_mode: MotionMode,
        output: String,
        volume: u8,
        pinned: bool,
        play_mode: crate::domain::queue::PlayMode,
        index_mode: super::config::IndexMode,
        chart_mono: bool,
    },
    Keys(Bindings),
    Equalizer(std::sync::Arc<super::equalizer::Equalizer>),
    Desktop(Box<Desktop>),
    Player(PlayerStyle),
    Themes(Vec<Theme>),
    Playlists(Vec<Playlist>),
}
impl Payload {
    pub fn from_config(c: &Config, part: Part) -> Self {
        match part {
            Part::All => {
                let mut copy = Box::new(c.clone());
                copy.login_owner = None;
                Self::All(copy)
            }
            Part::General => Self::General {
                language: c.language,
                login: c.login,
                minimize_to_tray: c.minimize_to_tray,
                single_click_open: c.single_click_open,
                typeface: c.typeface,
                motion_mode: c.motion_mode,
                output: c.output.clone(),
                volume: c.volume,
                pinned: c.pinned,
                play_mode: c.play_mode,
                index_mode: c.index_mode,
                chart_mono: c.chart_mono,
            },
            Part::Keys => Self::Keys(c.keys.clone()),
            Part::Equalizer => Self::Equalizer(c.eq.clone()),
            Part::Desktop => Self::Desktop(Box::new(c.desktop.clone())),
            Part::Player => Self::Player(c.player_style),
            Part::Themes => Self::Themes(
                c.desktop
                    .palettes()
                    .map(|(name, colors)| Theme {
                        name: name.to_owned(),
                        colors,
                    })
                    .collect(),
            ),
            Part::Playlists => Self::Playlists(c.catalog.playlists.clone()),
        }
    }
    pub fn part(&self) -> Part {
        match self {
            Self::All(_) => Part::All,
            Self::General { .. } => Part::General,
            Self::Keys(_) => Part::Keys,
            Self::Equalizer(_) => Part::Equalizer,
            Self::Desktop(_) => Part::Desktop,
            Self::Player(_) => Part::Player,
            Self::Themes(_) => Part::Themes,
            Self::Playlists(_) => Part::Playlists,
        }
    }
    pub fn export(&self, file: &Path) -> Result<()> {
        let bytes = serde_json::to_vec(&Archive {
            format: FORMAT.into(),
            payload: self.clone(),
        })?;
        ensure!(bytes.len() < MAX as usize, tr("设置项过多"));
        files::save_file(file, |f| {
            f.write_all(&bytes)?;
            Ok(())
        })
    }
    pub fn read(file: &Path, expected: Part) -> Result<Self> {
        let mut bytes = Vec::new();
        File::open(file)?.take(MAX).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() < MAX as usize,
            tr("设置文件过大，请先备份并检查设置")
        );
        let invalid = tr("文件不是对应的听澜配置");
        let archive: Archive = serde_json::from_slice(&bytes).context(invalid)?;
        ensure!(
            archive.format == FORMAT && archive.payload.part() == expected,
            invalid
        );
        if expected == Part::All {
            // Full snapshots include the nullable settings as well.
            let raw: serde_json::Value = serde_json::from_slice(&bytes)?;
            let data = raw["payload"]["data"].as_object().context(invalid)?;
            let required = serde_json::to_value(Config::default())?;
            ensure!(
                required
                    .as_object()
                    .context(invalid)?
                    .keys()
                    .all(|k| data.contains_key(k)),
                invalid
            );
        }
        Ok(archive.payload)
    }
    pub fn prepare(&self, current: &Config) -> Result<Config> {
        let mut next = current.clone();
        match self {
            Self::All(c) => {
                next = (**c).clone();
                next.login_owner = None;
            }
            &Self::General {
                language,
                login,
                minimize_to_tray,
                single_click_open,
                typeface,
                motion_mode,
                ref output,
                volume,
                pinned,
                play_mode,
                index_mode,
                chart_mono,
            } => {
                next.language = language;
                next.login = login;
                next.minimize_to_tray = minimize_to_tray;
                next.single_click_open = single_click_open;
                next.typeface = typeface;
                next.motion_mode = motion_mode;
                next.output = output.clone();
                next.volume = volume;
                next.pinned = pinned;
                next.play_mode = play_mode;
                next.index_mode = index_mode;
                next.chart_mono = chart_mono;
            }
            Self::Keys(keys) => next.keys = keys.clone(),
            Self::Equalizer(eq) => next.eq = eq.clone(),
            Self::Desktop(settings) => next.desktop = (**settings).clone(),
            Self::Player(style) => next.player_style = *style,
            Self::Themes(themes) => next.desktop.import_themes(themes)?,
            Self::Playlists(lists) => {
                for list in lists {
                    if let Some(prev) = next.catalog.playlists.iter().find(|p| p.name == list.name)
                        && prev.tracks == list.tracks
                    {
                        continue;
                    }
                    next.catalog.playlists.push(list.clone());
                }
            }
        }
        next.validate()?;
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_archives_exclude_device_ownership_and_reject_mixed_sections() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("backup.json");
        let mut c = Config {
            volume: 19,
            single_click_open: SingleClick {
                tracks: true,
                lists: true,
                cards: false,
            },
            typeface: crate::domain::typeface::Typeface::MochiMono,
            motion_mode: MotionMode::Off,
            login_owner: Some("local identity".into()),
            ..Default::default()
        };
        c.catalog
            .create("Favorites", vec![dir.path().join("private-song.wav")])?;
        c.desktop.save_theme(
            "",
            Theme {
                name: "Ink".into(),
                colors: c.desktop.layouts.map(|l| l.colors),
            },
        )?;
        for part in [
            Part::All,
            Part::General,
            Part::Keys,
            Part::Equalizer,
            Part::Desktop,
            Part::Player,
            Part::Themes,
            Part::Playlists,
        ] {
            let original = Payload::from_config(&c, part);
            original.export(&file)?;
            let bytes = std::fs::read_to_string(&file)?;
            assert!(!bytes.contains("local identity"));
            assert_eq!(
                bytes.contains("private-song.wav"),
                matches!(part, Part::All | Part::Playlists)
            );
            let decoded = Payload::read(&file, part)?;
            let destination = Config {
                volume: 42,
                ..Default::default()
            };
            let result = decoded.prepare(&destination)?;
            assert_eq!(
                result.single_click_open,
                if matches!(part, Part::All | Part::General) {
                    SingleClick {
                        tracks: true,
                        lists: true,
                        cards: false,
                    }
                } else {
                    SingleClick::default()
                }
            );
            assert_eq!(
                result.motion_mode,
                if matches!(part, Part::All | Part::General) {
                    MotionMode::Off
                } else {
                    MotionMode::On
                }
            );
            assert_eq!(
                result.volume,
                if matches!(part, Part::All | Part::General) {
                    c.volume
                } else {
                    destination.volume
                }
            );
            assert!(
                Payload::read(
                    &file,
                    if part == Part::Keys {
                        Part::All
                    } else {
                        Part::Keys
                    }
                )
                .is_err()
            );
            let twice = decoded.prepare(&result)?;
            assert_eq!(serde_json::to_value(&result)?, serde_json::to_value(twice)?);
        }
        Payload::from_config(&c, Part::All).export(&file)?;
        let mut raw: serde_json::Value = serde_json::from_slice(&std::fs::read(&file)?)?;
        let mut incomplete = raw.clone();
        incomplete["payload"]["data"]["catalog"]
            .as_object_mut()
            .unwrap()
            .remove("playlists");
        std::fs::write(&file, serde_json::to_vec(&incomplete)?)?;
        assert!(Payload::read(&file, Part::All).is_err());
        raw["payload"]["data"]
            .as_object_mut()
            .unwrap()
            .remove("keys");
        std::fs::write(&file, serde_json::to_vec(&raw)?)?;
        assert!(Payload::read(&file, Part::All).is_err());
        Ok(())
    }
    #[test]
    fn lyric_palette_import_is_atomic_and_does_not_change_unrelated_settings() -> Result<()> {
        let mut source = Config::default();
        let original = Theme::original("朱砂").unwrap();
        let mut red = original.clone();
        red.colors[1].next = 0xabcdee;
        source.desktop.save_theme("朱砂", red.clone())?;
        let mut extra = red.clone();
        extra.name = "Ruby".into();
        source.desktop.save_theme("", extra.clone())?;
        let mut destination = Config::default();
        destination.desktop.choose_palette("晨雾")?;
        destination.desktop.offset = 450;
        destination.desktop.mode = Some(1);
        destination.player_style.size = 28;
        let payload = Payload::from_config(&source, Part::Themes);
        let merged = payload.prepare(&destination)?;
        assert_eq!(merged.desktop.selected, destination.desktop.selected);
        assert_eq!(merged.desktop.layouts, destination.desktop.layouts);
        assert_eq!(merged.desktop.mode, Some(1));
        assert_eq!(merged.desktop.offset, 450);
        assert_eq!(merged.player_style.size, 28);
        assert_eq!(merged.desktop.palette("Ruby"), Some(extra.clone()));
        assert_eq!(merged.desktop.palette("朱砂"), Some(red.clone()));
        assert_eq!(payload.prepare(&merged)?.desktop, merged.desktop);
        assert!(Payload::Themes(vec![original]).prepare(&merged).is_err());
        let before = destination.desktop.clone();
        let mut conflict = extra.clone();
        conflict.name = "RUBY".into();
        assert!(
            destination
                .desktop
                .import_themes(&[red.clone(), extra, conflict])
                .is_err()
        );
        assert_eq!(destination.desktop, before);
        let initial = Config::default();
        let changed = Payload::Themes(vec![red.clone()]).prepare(&initial)?;
        assert_eq!(changed.desktop.layouts.map(|l| l.colors), red.colors);
        Ok(())
    }

    #[test]
    fn malformed_import_and_duplicate_names_do_not_touch_target() -> Result<()> {
        let mut before = Config::default();
        before.desktop.save_theme(
            "",
            Theme {
                name: "Sky".into(),
                colors: before.desktop.layouts.map(|l| l.colors),
            },
        )?;
        let unchanged = serde_json::to_value(&before)?;
        let mut bad = before.clone();
        bad.desktop.themes[0].colors[0].shadow = 1;
        assert!(
            Payload::from_config(&bad, Part::Themes)
                .prepare(&before)
                .is_err()
        );
        bad.volume = 101;
        assert!(
            Payload::from_config(&bad, Part::All)
                .prepare(&before)
                .is_err()
        );
        assert_eq!(serde_json::to_value(&before)?, unchanged);
        Ok(())
    }
}
