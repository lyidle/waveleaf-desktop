pub mod database;
#[cfg(windows)]
pub(crate) mod desktop_icons;
pub mod diagnostics;
pub mod files;
pub mod library;
mod location;
pub mod operations;
pub(crate) mod profile;
mod tag_index;
mod writer;
use crate::domain::config::Config;
use crate::i18n::{Message, tf};
use anyhow::{Context, Result, ensure};
pub(crate) use location::Location;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

pub const FLAG: &str = "data/portable.flag";

// A dangling link is an invalid entry, not a missing marker or preference.
pub(crate) fn entry(path: &Path) -> std::io::Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn program_dir(exe: &Path) -> Result<PathBuf> {
    if exe.ends_with("Contents/MacOS/Waveleaf") {
        return Ok(exe
            .ancestors()
            .nth(4)
            .with_context(|| Message::new("无法定位应用目录"))?
            .to_owned());
    }
    Ok(exe
        .parent()
        .with_context(|| Message::new("无法定位程序目录"))?
        .to_owned())
}
pub fn data_dir() -> Result<PathBuf> {
    data_location()?.resolve()
}

fn data_location() -> Result<Location> {
    if let Some(custom) = env::var_os("WAVELEAF_DATA") {
        let path = PathBuf::from(custom);
        ensure!(
            path.is_absolute(),
            Message::new("WAVELEAF_DATA 需要使用绝对路径")
        );
        return Ok(Location::standalone(path));
    }
    location_for(&env::current_exe()?)
}

fn location_for(exe: &Path) -> Result<Location> {
    let home = program_dir(exe)?;
    let flag = home.join(FLAG);
    if let Some(meta) = entry(&flag)? {
        ensure!(
            entry(&home.join(crate::installer::RECEIPT))?.is_none(),
            Message::new("安装目录中检测到便携版，请将两者分开放置并恢复原安装文件")
        );
        ensure!(
            meta.is_file()
                && meta.len() == 1
                && !home.join("data").is_symlink()
                && fs::read(flag)? == b"1",
            Message::new("便携数据目录不可用")
        );
        return Ok(Location::standalone(home.join("data")));
    }
    #[cfg(not(target_os = "linux"))]
    if let Some(location) = crate::installer::installed_location(&home)? {
        return Ok(location);
    }
    if cfg!(debug_assertions) {
        return Ok(Location::standalone(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("local")
                .join("dev-data"),
        ));
    }
    // An unpackaged release uses a sibling data directory just like the
    // installed app. Never follow a redirected data directory.
    let data = if cfg!(target_os = "linux") {
        directories::BaseDirs::new()
            .context("XDG_DATA_HOME")?
            .data_local_dir()
            .join("waveleaf")
    } else {
        home.join("data")
    };
    if fs::symlink_metadata(&data).is_ok() {
        ensure!(
            data.is_dir() && !data.is_symlink() && normal_path(&data)? == data,
            Message::new("数据目录无效")
        );
    }
    if cfg!(target_os = "linux") {
        Ok(Location::standalone(data))
    } else {
        Ok(Location::installed(data, home))
    }
}

pub struct Store {
    pub root: PathBuf,
    // Drop the writer (and join it) while the profile is still locked.
    writer: Option<writer::Writer>,
    _lock: fs::File,
}
impl Store {
    pub fn mark_running(&self) -> bool {
        crate::incident::mark(&self.root, &self._lock)
    }
    pub fn open(root: PathBuf) -> Result<(Self, Config)> {
        fs::create_dir_all(&root).with_context(|| Message::new("无法创建数据目录"))?;
        let root = normal_path(&root)?;
        ensure!(
            !root.join("waveleaf.lock").is_symlink(),
            Message::new("锁文件路径已改变")
        );
        let lock = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("waveleaf.lock"))?;
        fs2::FileExt::try_lock_exclusive(&lock)
            .with_context(|| Message::new("此数据目录已由另一个听澜窗口使用"))?;
        let settings = Self::read_settings(&root)
            .inspect_err(|_| diagnostics::record(&root, diagnostics::Event::SettingsFailed))?
            .unwrap_or_default();
        Ok((
            Self {
                root,
                writer: None,
                _lock: lock,
            },
            settings,
        ))
    }
    pub(crate) fn read_settings(root: &Path) -> Result<Option<Config>> {
        let path = root.join(database::NAME);
        profile::load(&path)
            .with_context(|| Message::value("无法读取设置，原文件已保留 · {0}", path.display()))
    }
    pub(crate) fn save_moved(
        &mut self,
        cfg: &Config,
        moves: &std::collections::HashMap<PathBuf, PathBuf>,
    ) -> Result<()> {
        if moves.is_empty() {
            return self.save(cfg);
        }
        // End coalescing before the rename transaction. A queued playback
        // update must never reinsert the old filename.
        drop(self.writer.take());
        profile::save(&self.root, cfg, moves, false)
    }
    pub fn save(&self, cfg: &Config) -> Result<()> {
        if let Some(writer) = &self.writer {
            return writer.sync(Some(cfg));
        }
        Self::write_settings(&self.root, cfg)
    }
    pub fn save_playback(
        &mut self,
        cfg: &Config,
        failures: &async_channel::Sender<()>,
    ) -> Result<()> {
        if let Some(writer) = &self.writer {
            return writer.enqueue(cfg);
        }
        let root = self.root.clone();
        let mut previous = None;
        let writer = writer::Writer::start(cfg.clone(), failures.clone(), move |cfg, full| {
            if let Some(last) = previous.as_ref().filter(|_| !full) {
                profile::playback(&root, cfg, last)?;
            } else {
                Self::write_settings(&root, cfg)?;
            }
            previous = Some(profile::Playback::new(cfg));
            Ok(())
        })?;
        writer.enqueue(cfg)?;
        self.writer = Some(writer);
        Ok(())
    }
    pub fn take_save_error(&self) -> Option<anyhow::Error> {
        self.writer.as_ref()?.take_error()
    }
    pub fn flush(&self) -> Result<()> {
        if let Some(writer) = &self.writer {
            writer.sync(None)?;
        }
        Ok(())
    }
    fn write_settings(root: &Path, cfg: &Config) -> Result<()> {
        profile::save(root, cfg, &Default::default(), false)
    }
}
pub fn normal_path(path: &Path) -> Result<PathBuf> {
    let path = path.canonicalize()?;
    #[cfg(windows)]
    if let Some(s) = path.to_str().and_then(|s| s.strip_prefix(r"\\?\"))
        && !s.starts_with("UNC")
    {
        return Ok(s.into());
    }
    Ok(path)
}
pub fn size_label(n: u64) -> String {
    if n < 1024 {
        tf("{0} B", &[&n])
    } else if n < 1024 * 1024 {
        tf("{0} KB", &[&format!("{:.1}", n as f64 / 1024.)])
    } else {
        tf("{0} MB", &[&format!("{:.1}", n as f64 / 1048576.)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_portable_flag_must_be_valid_and_exclusive() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let home = normal_path(tmp.path())?;
        let flag = home.join(FLAG);
        fs::create_dir(home.join("data"))?;
        for exe in [
            home.join("Waveleaf.exe"),
            home.join("Waveleaf.app/Contents/MacOS/Waveleaf"),
        ] {
            fs::write(&flag, b"10")?;
            assert!(location_for(&exe).is_err());
            fs::write(&flag, b"1")?;
            assert_eq!(location_for(&exe)?.resolve()?, home.join("data"));
            let receipt = home.join(crate::installer::RECEIPT);
            fs::write(&receipt, b"preserve")?;
            assert!(location_for(&exe).is_err());
            assert_eq!(fs::read(&receipt)?, b"preserve");
            fs::remove_file(receipt)?;
        }
        assert_eq!(fs::read_dir(home.join("data"))?.count(), 1);
        Ok(())
    }
}
