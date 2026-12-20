//! The setup and uninstall apps share code, not bundle IDs or signatures.
#[cfg(target_os = "macos")]
#[path = "../i18n/launcher.rs"]
mod i18n;
#[cfg(target_os = "macos")]
mod launch;
#[cfg(target_os = "macos")]
mod mac_bundle;
#[cfg(target_os = "macos")]
mod mac_launch;

#[cfg(target_os = "macos")]
use crate::i18n::tr;

#[cfg(target_os = "macos")]
fn install(exe: &std::path::Path) -> anyhow::Result<std::process::ExitCode> {
    use anyhow::{Context, ensure};
    use std::{fs, process::Command};
    let setup = exe.ancestors().nth(3).context(tr("请使用完整的安装包"))?;
    mac_bundle::open(exe)?;
    mac_bundle::verify(setup, "dev.waveleaf.setup")?;
    let tmp = tempfile::Builder::new()
        .prefix("Waveleaf-setup-")
        .tempdir()?;
    let home = tmp.path().canonicalize()?;
    for name in ["Waveleaf", "Uninstall"] {
        let payload = setup.join(format!("Contents/Resources/{name}.zip"));
        mac_bundle::open(&payload).context(tr("安装资源不可用"))?;
        // Separate extraction roots prevent either archive from replacing the other.
        let unpack = home.join(name);
        fs::create_dir(&unpack)?;
        let result = Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .arg(payload)
            .arg(&unpack)
            .status()?;
        ensure!(result.success(), "{}", tr("无法解压安装资源"));
        let bundle = format!("{name}.app");
        let source = unpack.join(&bundle);
        mac_bundle::directory(&source)?;
        fs::rename(source, home.join(bundle))?;
    }
    for file in mac_bundle::paths()? {
        mac_bundle::open(&home.join(file))?;
    }
    mac_bundle::verify_pair(&home)?;
    let child = launch::wizard(&home.join(mac_bundle::PLAYER), &home).status()?;
    launch::outcome(child.code(), tr("安装向导意外退出"))
}

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;
    let mut title = tr("听澜");
    let mut run = || -> anyhow::Result<ExitCode> {
        let exe = std::env::current_exe()?;
        match mac_launch::role(&exe)? {
            mac_launch::Role::Setup => {
                title = tr("听澜安装向导");
                install(&exe)
            }
            mac_launch::Role::Uninstall => {
                mac_launch::uninstall(&exe, mac_bundle::verify_pair)?.spawn()?;
                Ok(ExitCode::SUCCESS)
            }
        }
    };
    run().unwrap_or_else(|error| {
        rfd::MessageDialog::new()
            .set_title(title)
            .set_level(rfd::MessageLevel::Error)
            .set_description(error.to_string())
            .show();
        ExitCode::FAILURE
    })
}

// Cargo checks all optional binaries on the Windows packaging host as well.
#[cfg(not(target_os = "macos"))]
fn main() {}
