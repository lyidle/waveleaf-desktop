//! The same Mach-O has two independently signed roles. Never infer the
//! operation from caller-supplied arguments or from the working directory.
use super::mac_bundle::{self, Inventory, PLAYER, UNINSTALL};
use crate::i18n::tr;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Role {
    Setup,
    Uninstall,
}

pub(super) fn role(exe: &Path) -> Result<Role> {
    ensure!(exe.is_absolute(), tr("请使用完整的安装包"));
    if exe.ends_with(UNINSTALL) {
        return Ok(Role::Uninstall);
    }
    ensure!(
        exe.ends_with("Waveleaf Setup.app/Contents/MacOS/Waveleaf"),
        tr("请使用完整的安装包")
    );
    Ok(Role::Setup)
}

// Only the wizard interprets the data location, preferences and removal choices.
#[derive(Deserialize)]
struct Installed {
    app: String,
    version: String,
    spec: Location,
    sha256: String,
    mac_files_sha256: String,
}

#[derive(Deserialize)]
struct Location {
    dir: PathBuf,
}

pub(super) fn uninstall(exe: &Path, verify: impl Fn(&Path) -> Result<()>) -> Result<Command> {
    let invalid = tr("应用签名或资源校验失败");
    let home = exe.ancestors().nth(4).context(invalid)?;
    ensure!(
        home.ends_with("Waveleaf") && exe == home.join(UNINSTALL),
        invalid
    );
    mac_bundle::non_portable(home)?;
    let (receipt, _) = mac_bundle::open(&home.join(".waveleaf-install.json"))?;
    ensure!(receipt.metadata()?.len() <= 65536, invalid);
    let record: Installed = serde_json::from_reader(receipt)?;
    ensure!(
        record.app == "dev.waveleaf.desktop"
            && record.version == env!("CARGO_PKG_VERSION")
            && record.spec.dir == home,
        invalid
    );
    let files = Inventory::read(home)?;
    ensure!(
        files.matches(&record.sha256, &record.mac_files_sha256),
        invalid
    );
    verify(home)?;
    for (path, id) in files.files {
        ensure!(mac_bundle::open(&path)?.1 == id, invalid);
    }
    let mut cmd = Command::new(home.join(PLAYER));
    cmd.current_dir(home)
        .env_remove("WAVELEAF_DATA")
        .arg("--uninstall");
    Ok(cmd)
}
