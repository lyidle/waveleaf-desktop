//! The native wizard runs from a verified copy of the same program that
//! is installed. Setup launchers themselves never handle document open events.
mod cleanup;
mod deploy;
mod discovery;
pub(crate) mod files;
mod integration;
#[cfg(test)]
mod launch;
#[cfg(any(target_os = "macos", test))]
mod mac_bundle;
#[cfg(any(target_os = "macos", test))]
mod mac_desktop;
#[cfg(any(target_os = "macos", test))]
mod mac_install;
#[cfg(test)]
mod mac_launch;
mod maintenance;
pub(crate) mod running;
#[cfg(windows)]
mod windows;
mod wizard;
use crate::{
    i18n::{tf, tr},
    storage,
};
use anyhow::{Context, Result, ensure};
pub(crate) use cleanup::copy_data_owner;
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    path::{Path, PathBuf},
};
pub use wizard::show;

const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RECEIPT: &str = ".waveleaf-install.json";

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
pub struct Install {
    dir: PathBuf,
    data: Option<PathBuf>,
    desktop: bool,
    menu: bool,
}
#[derive(PartialEq, Serialize, Deserialize, Debug)]
struct Receipt {
    #[cfg(target_os = "macos")]
    desktop_id: Option<mac_desktop::LinkId>,
    app: String,
    version: String,
    spec: Install,
    sha256: String,
    #[cfg(target_os = "macos")]
    mac_files_sha256: String,
    #[cfg(windows)]
    shortcut_name: String,
}
fn executable(dir: &Path) -> PathBuf {
    if cfg!(windows) {
        dir.join("Waveleaf.exe")
    } else {
        dir.join("Waveleaf.app/Contents/MacOS/Waveleaf")
    }
}
#[cfg(windows)]
fn uninstaller(dir: &Path) -> PathBuf {
    dir.join("Uninstall.exe")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Removal {
    program: bool,
    system: bool,
    data: bool,
}
impl Default for Removal {
    fn default() -> Self {
        Self {
            program: true,
            system: true,
            data: false,
        }
    }
}
impl Removal {
    fn valid(self) -> bool {
        (self.system || self.data) && (!self.program || self.system)
    }

    fn set_program(&mut self, on: bool) {
        self.program = on;
        self.system |= on;
    }
}

impl Install {
    fn suggested() -> Result<Self> {
        let base = directories::BaseDirs::new().context(tr("未找到用户目录"))?;
        let dir = if cfg!(windows) {
            base.data_local_dir().join("Programs")
        } else {
            base.home_dir().join("Applications")
        }
        .join("Waveleaf");
        Ok(Self::fresh(dir))
    }
    fn fresh(dir: PathBuf) -> Self {
        Self {
            dir,
            data: None,
            desktop: true,
            menu: cfg!(windows),
        }
    }
    fn data_anchor(&self) -> Result<PathBuf> {
        // None follows the chosen installation, including a different parent.
        ensure!(self.dir.is_absolute(), tr("数据目录无效"));
        Ok(self.data.clone().unwrap_or_else(|| self.dir.join("data")))
    }
    fn location(&self) -> Result<storage::Location> {
        Ok(storage::Location::installed(
            self.data_anchor()?,
            self.dir.clone(),
        ))
    }
    fn data_dir(&self) -> Result<PathBuf> {
        self.location()?.resolve()
    }
}
impl Receipt {
    fn read(home: &Path) -> Result<Self> {
        files::directory(home)?;
        files::directory(&home.join("data"))?;
        ensure!(
            fs::symlink_metadata(home.join(storage::FLAG))
                .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound),
            tr("安装目录中检测到便携版，请将两者分开放置并恢复原安装文件")
        );
        let file = home.join(RECEIPT);
        let meta = files::regular(&file)?.context(tr("没有安装记录，请从已安装的听澜运行卸载"))?;
        ensure!(
            meta.is_file() && meta.len() <= 65536,
            "{}",
            tr("安装记录不可用")
        );
        let r: Self = serde_json::from_slice(&fs::read(file)?)?;
        ensure!(
            r.app == "dev.waveleaf.desktop" && r.spec.dir == home && home.is_absolute(),
            "{}",
            tr("安装记录与目录不符")
        );
        ensure!(
            r.spec
                .data
                .as_ref()
                .is_none_or(|d| d.is_absolute() && !d.starts_with(home) && !home.starts_with(d)),
            "{}",
            tr("数据目录无效")
        );
        #[cfg(windows)]
        ensure!(
            windows::valid_shortcut_name(&r.shortcut_name),
            tr("安装记录不可用")
        );
        Ok(r)
    }
}
pub fn installed_here() -> bool {
    deploy::current().is_ok()
}
pub(super) fn installed_location(home: &Path) -> Result<Option<storage::Location>> {
    if storage::entry(&home.join(RECEIPT))?.is_none() {
        return Ok(None);
    }
    Ok(Some(Receipt::read(home)?.spec.location()?))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_install_defaults_to_desktop_and_windows_start_menu() -> Result<()> {
        let spec = Install::suggested()?;
        assert_eq!((spec.desktop, spec.menu), (true, cfg!(windows)));
        Ok(())
    }

    #[test]
    fn suggested_paths_use_native_separators() -> Result<()> {
        let spec = Install::suggested()?;
        let parent = if cfg!(windows) {
            "Programs"
        } else {
            "Applications"
        };
        assert!(spec.dir.ends_with(Path::new(parent).join("Waveleaf")));
        assert_eq!(spec.data_anchor()?, spec.dir.join("data"));
        for path in [&spec.dir, &spec.data_anchor()?, &executable(&spec.dir)] {
            assert!(path.is_absolute());
            #[cfg(windows)]
            assert!(!path.to_string_lossy().contains('/'), "{}", path.display());
        }
        Ok(())
    }
}
