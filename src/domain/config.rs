use super::themes::Library;
use crate::{
    i18n::{Language, tr},
    storage::normal_path,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashSet},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum IndexMode {
    Off,
    #[default]
    Demand,
    Auto,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MotionMode {
    System,
    #[default]
    On,
    Off,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SingleClick {
    pub tracks: bool,
    pub lists: bool,
    pub cards: bool,
}

impl Default for SingleClick {
    fn default() -> Self {
        Self {
            tracks: false,
            lists: false,
            cards: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub eq: std::sync::Arc<super::equalizer::Equalizer>,
    pub index_mode: IndexMode,
    pub chart_mono: bool,
    pub player_style: super::lyrics::PlayerStyle,
    pub desktop: super::lyrics::Desktop,
    pub pinned: bool,
    pub keys: super::shortcuts::Bindings,
    pub catalog: super::catalog::Catalog,
    pub listening: std::sync::Arc<super::listening::Listening>,
    pub plugins: std::sync::Arc<super::plugins::Registry>,
    pub language: Language,
    pub login: crate::platform::login::Login,
    pub login_owner: Option<String>,
    /// None until the main window is closed or the user sets a preference.
    pub minimize_to_tray: Option<bool>,
    pub single_click_open: SingleClick,
    #[serde(default)]
    pub typeface: super::typeface::Typeface,
    pub motion_mode: MotionMode,
    pub output: String,
    pub mode: u8,
    pub colors: Library,
    pub roots: Vec<PathBuf>,
    pub favorites: BTreeSet<PathBuf>,
    pub recent: Vec<PathBuf>,
    pub volume: u8,
    pub play_mode: crate::domain::queue::PlayMode,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            eq: Default::default(),
            index_mode: IndexMode::Demand,
            chart_mono: false,
            player_style: Default::default(),
            desktop: Default::default(),
            pinned: true,
            catalog: Default::default(),
            listening: Default::default(),
            plugins: Default::default(),
            language: Language::System,
            keys: Default::default(),
            login: Default::default(),
            login_owner: None,
            minimize_to_tray: None,
            single_click_open: SingleClick::default(),
            typeface: Default::default(),
            motion_mode: MotionMode::default(),
            output: String::new(),
            mode: 0,
            colors: Library::default(),
            roots: vec![],
            favorites: BTreeSet::new(),
            recent: vec![],
            volume: Config::DEFAULT_VOLUME,
            play_mode: Default::default(),
        }
    }
}

const MAX_RECENT: usize = 100;
impl Config {
    pub const DEFAULT_VOLUME: u8 = 100;

    pub fn login_for(&self, exe: &Path) -> crate::platform::login::Login {
        if self.login_owner.as_deref() == Some(&crate::platform::login::identity(exe)) {
            self.login
        } else {
            crate::platform::login::Login::Off
        }
    }
    pub fn caption_mode(&self) -> u8 {
        self.desktop.mode.unwrap_or(self.mode)
    }

    pub fn set_caption_mode(&mut self, mode: u8, linked: bool) {
        self.desktop.mode = (!linked).then_some(mode);
        if linked {
            self.mode = mode;
        }
    }

    pub fn set_login(&mut self, exe: &Path, mode: crate::platform::login::Login) {
        self.login = mode;
        self.login_owner = (mode != crate::platform::login::Login::Off)
            .then(|| crate::platform::login::identity(exe));
    }
    pub fn validate(&self) -> Result<()> {
        self.eq.validate()?;
        self.catalog.validate()?;
        self.desktop.validate()?;
        ensure!(self.player_style.valid(), tr("歌词样式超出范围"));
        ensure!(self.listening.valid_paths(), tr("音乐库路径应为绝对路径"));
        self.colors.validate()?;
        self.keys.validate_all()?;
        ensure!(
            self.mode <= 2
                && self.volume <= 100
                && self.output.len() <= 2048
                && !self.output.chars().any(char::is_control),
            tr("设置值超出范围")
        );
        ensure!(
            self.recent.len() <= MAX_RECENT
                && self.roots.iter().collect::<HashSet<_>>().len() == self.roots.len(),
            tr("音乐库配置无效")
        );
        ensure!(
            self.roots
                .iter()
                .chain(&self.recent)
                .chain(&self.favorites)
                .all(|p| p.is_absolute()),
            tr("音乐库路径应为绝对路径")
        );
        Ok(())
    }
    pub fn add_root(&mut self, path: &Path) -> Result<bool> {
        let path = normal_path(path)?;
        ensure!(
            path.is_dir() && path.to_str().is_some(),
            tr("请选择可访问的音乐文件夹")
        );
        if self.roots.contains(&path) {
            return Ok(false);
        }
        self.roots.push(path);
        Ok(true)
    }
    pub fn remember(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_owned());
        self.recent.truncate(MAX_RECENT);
    }
    pub fn toggle_favorite(&mut self, path: &Path) {
        if !self.favorites.remove(path) {
            self.favorites.insert(path.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Store;

    #[test]
    fn fresh_settings_use_full_volume_and_linked_lyrics() {
        let mut c = Config::default();
        assert_eq!(c.volume, 100);
        assert_eq!(c.desktop.mode, None);
        c.mode = 2;
        assert_eq!(c.caption_mode(), 2);
        c.set_caption_mode(1, true);
        assert_eq!((c.mode, c.caption_mode()), (1, 1));
        c.set_caption_mode(0, false);
        assert_eq!((c.mode, c.caption_mode()), (1, 0));
    }

    #[test]
    fn round_trip_and_single_writer() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let home = tmp.path().join("dev");
        let (store, mut c) = Store::open(home.clone())?;
        assert!(Store::open(home.clone()).is_err());
        assert!(c.add_root(tmp.path())?);
        assert!(!c.add_root(tmp.path())?);
        for i in 0..120 {
            c.remember(&tmp.path().join(format!("{i}.mp3")));
        }
        let last = tmp.path().join("30.mp3");
        c.remember(&last);
        c.toggle_favorite(&last);
        c.mode = 2;
        c.volume = 0;
        c.language = Language::Japanese;
        c.colors.active = super::super::themes::PRESETS[5].name.to_owned();
        store.save(&c)?;
        drop(store);
        let (_, copy) = Store::open(home)?;
        assert_eq!(copy.colors, c.colors);
        assert_eq!(copy.language, c.language);
        assert_eq!(copy.mode, 2);
        assert_eq!(copy.volume, 0);
        assert_eq!(copy.recent.len(), 100);
        assert_eq!(copy.recent[0], last);
        assert!(copy.favorites.contains(&last));
        assert_eq!(copy.roots, c.roots);
        Ok(())
    }
    #[test]
    fn touching_invalid_settings_is_refused() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let file = tmp.path().join("waveleaf.db");
        for data in [
            "{",
            r#"{"volume":101}"#,
            r#"{"mode":3}"#,
            r#"{"roots":["."]}"#,
        ] {
            std::fs::write(&file, data)?;
            assert!(Store::open(tmp.path().to_owned()).is_err());
            assert_eq!(std::fs::read_to_string(&file)?, data);
        }
        Ok(())
    }
}
