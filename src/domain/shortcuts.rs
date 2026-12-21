//! One command catalog drives menus, hints, recording, validation and dispatch.
use crate::i18n::{tf, tr};
use anyhow::{Result, bail, ensure};
use gpui_kit::Keystroke;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Cmd {
    Toggle,
    PlayGlobal,
    PrevGlobal,
    NextGlobal,
    Lyrics,
    LockLyrics,
    Play,
    Previous,
    Next,
    Louder,
    Softer,
    Mute,
    Queue,
    Equalizer,
    EnableEq,
    Output,
    Favorite,
    Cycle,
    Playlist,
    AddRoot,
    Rescan,
    Detail,
    Find,
    Settings,
    Theme,
}
impl Cmd {
    pub const ALL: &'static [Self] = &[
        Self::Toggle,
        Self::PlayGlobal,
        Self::PrevGlobal,
        Self::NextGlobal,
        Self::Lyrics,
        Self::LockLyrics,
        Self::Play,
        Self::Previous,
        Self::Next,
        Self::Louder,
        Self::Softer,
        Self::Mute,
        Self::Queue,
        Self::Equalizer,
        Self::EnableEq,
        Self::Output,
        Self::Favorite,
        Self::Cycle,
        Self::Playlist,
        Self::AddRoot,
        Self::Rescan,
        Self::Detail,
        Self::Find,
        Self::Settings,
        Self::Theme,
    ];
    pub fn global(self) -> bool {
        matches!(
            self,
            Self::Toggle | Self::PlayGlobal | Self::PrevGlobal | Self::NextGlobal | Self::Lyrics
        )
    }
    pub fn label(self) -> &'static str {
        tr(match self {
            Self::Toggle => "显示或隐藏主窗口",
            Self::PlayGlobal => "播放或暂停",
            Self::PrevGlobal => "上一首",
            Self::NextGlobal => "下一首",
            Self::Lyrics => "显示或隐藏桌面歌词",
            Self::LockLyrics => "锁定或解锁桌面歌词",
            Self::Play => "播放或暂停",
            Self::Previous => "上一首",
            Self::Next => "下一首",
            Self::Louder => "增大音量",
            Self::Softer => "减小音量",
            Self::Mute => "静音或取消静音",
            Self::Queue => "播放队列",
            Self::Equalizer => "均衡器",
            Self::EnableEq => "开启或关闭均衡器",
            Self::Output => "播放设备",
            Self::Favorite => "收藏或取消收藏",
            Self::Cycle => "切换播放模式",
            Self::Playlist => "新建歌单",
            Self::AddRoot => "添加文件夹",
            Self::Rescan => "重新扫描",
            Self::Detail => "播放详情",
            Self::Find => "搜索音乐",
            Self::Settings => "设置",
            Self::Theme => "切换明暗主题",
        })
    }
    pub fn default_key(self) -> &'static str {
        match self {
            Self::Toggle => {
                if cfg!(target_os = "macos") {
                    "Ctrl + Shift + W"
                } else {
                    "Ctrl + Alt + M"
                }
            }
            Self::PlayGlobal => {
                if cfg!(target_os = "macos") {
                    "Ctrl + Shift + K"
                } else {
                    "Ctrl + Alt + Space"
                }
            }
            Self::PrevGlobal => {
                if cfg!(target_os = "macos") {
                    "Ctrl + Shift + J"
                } else {
                    "Ctrl + Alt + Left"
                }
            }
            Self::NextGlobal => {
                if cfg!(target_os = "macos") {
                    "Ctrl + Shift + L"
                } else {
                    "Ctrl + Alt + Right"
                }
            }
            Self::LockLyrics => {
                if cfg!(target_os = "macos") {
                    "Cmd + Shift + D"
                } else {
                    "Ctrl + Shift + D"
                }
            }
            Self::Lyrics => {
                if cfg!(target_os = "macos") {
                    "Ctrl + Shift + D"
                } else {
                    "Ctrl + Alt + L"
                }
            }
            Self::Play => "Space",
            Self::Previous => "Left",
            Self::Next => "Right",
            Self::Louder => "Up",
            Self::Softer => "Down",
            Self::Mute => {
                if cfg!(target_os = "macos") {
                    "Cmd + Shift + M"
                } else {
                    "Ctrl + M"
                }
            }
            Self::Equalizer => {
                if cfg!(target_os = "macos") {
                    "Cmd + E"
                } else {
                    "Ctrl + E"
                }
            }
            Self::EnableEq => {
                if cfg!(target_os = "macos") {
                    "Cmd + Shift + E"
                } else {
                    "Ctrl + Shift + E"
                }
            }
            Self::Output => {
                if cfg!(target_os = "macos") {
                    "Cmd + D"
                } else {
                    "Ctrl + D"
                }
            }
            Self::Favorite => {
                if cfg!(target_os = "macos") {
                    "Cmd + Shift + F"
                } else {
                    "Ctrl + Shift + F"
                }
            }
            Self::Cycle => {
                if cfg!(target_os = "macos") {
                    "Cmd + Shift + P"
                } else {
                    "Ctrl + Shift + P"
                }
            }
            Self::Playlist => {
                if cfg!(target_os = "macos") {
                    "Cmd + Shift + N"
                } else {
                    "Ctrl + Shift + N"
                }
            }
            Self::AddRoot => {
                if cfg!(target_os = "macos") {
                    "Cmd + O"
                } else {
                    "Ctrl + O"
                }
            }
            Self::Rescan => {
                if cfg!(target_os = "macos") {
                    "Cmd + R"
                } else {
                    "Ctrl + R"
                }
            }
            Self::Queue => {
                if cfg!(target_os = "macos") {
                    "Cmd + J"
                } else {
                    "Ctrl + J"
                }
            }
            Self::Detail => {
                if cfg!(target_os = "macos") {
                    "Cmd + Enter"
                } else {
                    "Ctrl + Enter"
                }
            }
            Self::Find => {
                if cfg!(target_os = "macos") {
                    "Cmd + F"
                } else {
                    "Ctrl + F"
                }
            }
            Self::Settings => {
                if cfg!(target_os = "macos") {
                    "Cmd + ,"
                } else {
                    "Ctrl + ,"
                }
            }
            Self::Theme => {
                if cfg!(target_os = "macos") {
                    "Cmd + Shift + L"
                } else {
                    "Ctrl + Shift + L"
                }
            }
        }
    }
    pub fn plain_allowed(self, k: &Keystroke) -> bool {
        !self.global()
            && !k.modifiers.modified()
            && matches!(
                k.key.as_str(),
                "up" | "down" | "left" | "right" | "space" | "enter"
            )
    }
}
pub fn chord(k: &Keystroke) -> Option<String> {
    if k.key.is_empty() || k.is_modifier_key() {
        return None;
    }
    let m = k.modifiers;
    let mut result = String::with_capacity(24);
    for (on, word) in [
        (m.control, "Ctrl"),
        (
            m.platform,
            if cfg!(target_os = "macos") {
                "Cmd"
            } else {
                "Win"
            },
        ),
        (
            m.alt,
            if cfg!(target_os = "macos") {
                "Option"
            } else {
                "Alt"
            },
        ),
        (m.shift, "Shift"),
    ] {
        if on {
            result.push_str(word);
            result.push_str(" + ");
        }
    }
    let at = result.len();
    result.push_str(&k.key);
    result[at..].make_ascii_lowercase();
    if let Some(first) = result.get_mut(at..at + 1) {
        first.make_ascii_uppercase();
    }
    Some(result)
}

pub fn validate(key: &Keystroke) -> Result<String> {
    let k = chord(key).ok_or_else(|| anyhow::anyhow!("{}", tr("需要一个主键")))?;
    let m = key.modifiers;
    let function = key
        .key
        .strip_prefix('f')
        .and_then(|s| s.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n));
    ensure!(
        m.control || m.alt || m.platform || function,
        "{}",
        tr("请使用组合键或 F1–F24，避免影响正常输入")
    );
    ensure!(
        !matches!(
            k.as_str(),
            "Alt + F4"
                | "Alt + Tab"
                | "Ctrl + Alt + Delete"
                | "Cmd + Q"
                | "Cmd + Tab"
                | "Cmd + Space"
                | "Cmd + H"
                | "Win + L"
        ),
        "{}",
        tr("该组合由系统保留")
    );
    Ok(k)
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct Bindings(BTreeMap<Cmd, String>);
impl Bindings {
    // A missing entry inherits its default. Preserve explicit unbindings on disk.
    pub fn cleared() -> Self {
        Self(
            Cmd::ALL
                .iter()
                .copied()
                .map(|cmd| (cmd, String::new()))
                .collect(),
        )
    }
    pub fn key(&self, c: Cmd) -> &str {
        self.0
            .get(&c)
            .map(String::as_str)
            .unwrap_or_else(|| c.default_key())
    }
    pub fn lookup(&self, key: &str) -> Option<Cmd> {
        Cmd::ALL
            .iter()
            .copied()
            .find(|&c| !key.is_empty() && self.key(c) == key)
    }
    fn conflict(&self, cmd: Cmd, key: &str) -> Option<Cmd> {
        if key.is_empty() {
            return None;
        }
        Cmd::ALL
            .iter()
            .copied()
            .find(|&c| c != cmd && self.key(c) == key)
    }
    pub fn set(&mut self, cmd: Cmd, key: String) -> Result<()> {
        if let Some(other) = self.conflict(cmd, &key) {
            bail!("{}", tf("与「{0}」冲突，原快捷键已保留", &[&other.label()]))
        }
        if key == cmd.default_key() {
            self.0.remove(&cmd);
        } else {
            self.0.insert(cmd, key);
        }
        Ok(())
    }

    pub fn validate_all(&self) -> Result<()> {
        for &cmd in Cmd::ALL {
            let key = self.key(cmd);
            if key.is_empty() {
                continue;
            }
            self.check(cmd)?;
            if key == cmd.default_key() {
                continue;
            }
            let mut stroke = Keystroke::default();
            let mut parts = key.rsplit(" + ");
            let base = parts.next().unwrap_or("");
            ensure!(
                !base.is_empty() && base.len() <= 32 && !base.chars().any(char::is_whitespace),
                "{}",
                tr("快捷键格式无效")
            );
            stroke.key = base.to_ascii_lowercase();
            for p in parts {
                match p {
                    "Ctrl" => stroke.modifiers.control = true,
                    "Shift" => stroke.modifiers.shift = true,
                    "Cmd" | "Win" => stroke.modifiers.platform = true,
                    "Alt" | "Option" => stroke.modifiers.alt = true,
                    _ => bail!("{}", tr("快捷键格式无效")),
                }
            }
            ensure!(
                chord(&stroke).as_deref() == Some(key),
                "{}",
                tr("快捷键格式无效")
            );
            if !cmd.plain_allowed(&stroke) {
                validate(&stroke)?;
            }
        }
        Ok(())
    }
    pub fn check(&self, cmd: Cmd) -> Result<()> {
        let k = self.key(cmd);
        ensure!(!k.is_empty(), "{}", tr("未绑定快捷键"));
        ensure!(self.conflict(cmd, k).is_none(), "{}", tr("快捷键冲突"));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_all_survives_reload_and_restoring_one_keeps_the_rest_unbound() {
        let saved = serde_json::to_string(&Bindings::cleared()).unwrap();
        let cleared: Bindings = serde_json::from_str(&saved).unwrap();
        cleared.validate_all().unwrap();
        assert!(Cmd::ALL.iter().all(|&cmd| cleared.key(cmd).is_empty()));
        for global in [false, true] {
            let mut restored = cleared.clone();
            let cmd = Cmd::ALL
                .iter()
                .copied()
                .find(|c| c.global() == global && !c.default_key().is_empty())
                .unwrap();
            restored.set(cmd, cmd.default_key().to_owned()).unwrap();
            restored.validate_all().unwrap();
            for &c in Cmd::ALL {
                assert_eq!(restored.key(c), if cmd == c { c.default_key() } else { "" });
            }
        }
    }
    #[test]
    fn unique_scopes_and_atomic_rebind() {
        let mut b = Bindings::default();
        b.validate_all().unwrap();
        for &c in Cmd::ALL {
            assert_eq!(b.lookup(c.default_key()), Some(c));
        }
        let old = b.clone();
        assert!(b.set(Cmd::Theme, Cmd::Toggle.default_key().into()).is_err());
        assert_eq!(old, b);
        b.set(Cmd::Theme, String::new()).unwrap();
        assert_eq!(b.lookup(""), None);
        b.validate_all().unwrap();
    }
}
