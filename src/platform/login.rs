//! User-scoped login integration. Never activated by restoring a configuration.
use anyhow::Result;
#[cfg(not(target_os = "linux"))]
use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Login {
    #[default]
    Off,
    Normal,
    Priority,
}
impl Login {
    pub const ALL: [Self; 3] = [Self::Off, Self::Normal, Self::Priority];
    pub fn label(self) -> &'static str {
        crate::i18n::tr(match self {
            Self::Off => "关闭",
            Self::Normal => "常规",
            Self::Priority => "高优先级",
        })
    }
    pub const DESCRIPTION: &'static str = if cfg!(target_os = "linux") {
        "支持提前启动的桌面会优先启动应用，其他桌面按常规方式启动。"
    } else if cfg!(target_os = "macos") {
        "高优先级使用当前用户的交互式 LaunchAgent，下次登录生效。"
    } else {
        "高优先级使用当前用户的登录任务，启动两秒后恢复普通优先级。"
    };
}
pub fn identity(exe: &Path) -> String {
    let mut path = exe.to_string_lossy().into_owned();
    if cfg!(windows) {
        path = path.to_lowercase()
    }
    let hash = format!("{:x}", Sha256::digest(path.as_bytes()));
    format!("dev.waveleaf.login.{}", &hash[..16])
}
#[cfg(windows)]
pub fn apply(exe: &Path, previous: Login, next: Login) -> Result<()> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    if previous == next {
        return Ok(());
    }
    ensure!(
        exe.is_absolute() && exe.is_file(),
        crate::i18n::tr("程序路径不可用")
    );
    let id = identity(exe);
    let (run, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")?;
    let current = match run.get_value::<String, _>(&id) {
        Ok(v) => Some(v),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let normal = format!("\"{}\" --login", exe.display());
    ensure!(
        current.as_ref().is_none_or(|v| v == &normal),
        crate::i18n::tr("已有其他登录项使用此名称")
    );
    let set_run = |enabled: bool| -> Result<()> {
        if enabled {
            run.set_value(&id, &normal)?;
        } else if let Err(e) = run.delete_value(&id)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            return Err(e.into());
        }
        Ok(())
    };
    set_run(next == Login::Normal)?;
    if previous == Login::Priority || next == Login::Priority {
        let update = (|| -> Result<()> {
            let powershell = std::path::PathBuf::from(
                std::env::var_os("SystemRoot").context(crate::i18n::tr("找不到系统目录"))?,
            )
            .join("System32/WindowsPowerShell/v1.0/powershell.exe");
            let result = crate::platform::hidden(powershell)
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    include_str!("login.ps1"),
                ])
                .env("WAVELEAF_LOGIN_ID", &id)
                .env("WAVELEAF_LOGIN_EXE", exe)
                .env(
                    "WAVELEAF_LOGIN_ON",
                    if next == Login::Priority { "1" } else { "0" },
                )
                .output()?;
            ensure!(
                result.status.success(),
                crate::i18n::tr("无法更新当前用户的登录任务，请检查任务计划程序权限")
            );
            Ok(())
        })();
        if update.is_err() {
            set_run(current.is_some()).context(crate::i18n::tr("恢复原登录项失败"))?;
        }
        update?;
    }
    Ok(())
}
#[cfg(any(target_os = "macos", test))]
fn plist(exe: &Path, mode: Login) -> String {
    let id = identity(exe);
    let path = exe
        .to_string_lossy()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let class = if mode == Login::Priority {
        "Interactive"
    } else {
        "Standard"
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>{id}</string>
<key>ProgramArguments</key><array><string>{path}</string><string>--login</string></array>
<key>ProcessType</key><string>{class}</string>
<key>LimitLoadToSessionType</key><string>Aqua</string>
<key>RunAtLoad</key><true/>
</dict></plist>"#
    )
}
#[cfg(target_os = "macos")]
pub fn apply(exe: &Path, previous: Login, next: Login) -> Result<()> {
    if previous == next {
        return Ok(());
    }
    ensure!(
        exe.is_absolute() && exe.is_file(),
        crate::i18n::tr("应用程序不可用")
    );
    let agents = directories::BaseDirs::new()
        .context("找不到主目录")?
        .home_dir()
        .join("Library/LaunchAgents");
    let file = agents.join(format!("{}.plist", identity(exe)));
    ensure!(!file.is_symlink(), crate::i18n::tr("登录项指向其他位置"));
    if file.try_exists()? {
        let raw = std::fs::read_to_string(&file)?;
        ensure!(
            raw == plist(exe, Login::Normal) || raw == plist(exe, Login::Priority),
            crate::i18n::tr("已存在其他同名登录项")
        );
        if next == Login::Off {
            std::fs::remove_file(&file)?;
        }
    }
    if next != Login::Off {
        std::fs::create_dir_all(&agents)?;
        crate::storage::files::save_file(&file, |f| {
            use std::io::Write;
            f.write_all(plist(exe, next).as_bytes())?;
            Ok(())
        })?;
    }
    Ok(())
}

#[cfg(windows)]
pub fn restore_priority() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(2));
        use windows_sys::Win32::System::Threading::{
            GetCurrentProcess, NORMAL_PRIORITY_CLASS, SetPriorityClass,
        };
        // SAFETY: the pseudo handle is always that of the current process.
        unsafe {
            SetPriorityClass(GetCurrentProcess(), NORMAL_PRIORITY_CLASS);
        }
    });
}
#[cfg(target_os = "linux")]
pub fn apply(exe: &Path, _: Login, next: Login) -> Result<()> {
    crate::linux::desktop_entry::autostart(
        exe,
        &identity(exe),
        next != Login::Off,
        next == Login::Priority,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn login_options_are_local_to_one_install() {
        let path = Path::new("/Applications/A & B/Waveleaf");
        let normal = plist(path, Login::Normal);
        assert!(
            normal.contains("A &amp; B")
                && normal.contains("Standard")
                && !normal.contains("KeepAlive")
        );
        assert!(plist(path, Login::Priority).contains("Interactive"));
        assert_ne!(identity(path), identity(Path::new("/Waveleaf")));
        let task = include_str!("login.ps1");
        assert!(task.contains("RunLevel = 0") && task.contains("Priority = 3"));
    }
}
