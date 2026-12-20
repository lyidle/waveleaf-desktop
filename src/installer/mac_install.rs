//! Stage both signed applications together and never merge an existing tree.
use super::{
    RECEIPT,
    mac_bundle::{self, Identity, Inventory, PLAYER},
};
use crate::i18n::tr;
use anyhow::{Context, Result, ensure};
use std::{collections::BTreeSet, fs, io, path::Path};

#[cfg(test)]
mod tests;

pub(super) fn copy(
    exe: &Path,
    stage: &Path,
    verify: impl Fn(&Path) -> Result<()>,
) -> Result<Inventory> {
    let source = exe.ancestors().nth(4).context(tr("请使用完整的应用包"))?;
    ensure!(exe == source.join(PLAYER), tr("请使用完整的应用包"));
    mac_bundle::non_portable(source)?;
    mac_bundle::directory(stage)?;
    // Hold the validated source files open across signature verification.
    let mut inputs = vec![];
    let mut dirs = BTreeSet::new();
    for relative in mac_bundle::paths()? {
        let (file, _) = mac_bundle::open(&source.join(&relative)).context(tr("源文件已重定向"))?;
        for parent in relative
            .ancestors()
            .skip(1)
            .filter(|p| !p.as_os_str().is_empty())
        {
            dirs.insert(stage.join(parent));
        }
        inputs.push((relative, file));
    }
    verify(source)?;
    // Parents sort before their children. Refuse even an existing empty folder.
    for dir in dirs {
        fs::create_dir(&dir)?;
        mac_bundle::directory(&dir)?;
    }
    for (relative, mut input) in inputs {
        let path = stage.join(relative);
        mac_bundle::directory(path.parent().unwrap())?;
        let mut file = fs::File::create_new(path)?;
        io::copy(&mut input, &mut file)?;
        file.set_permissions(input.metadata()?.permissions())?;
        file.sync_all()?;
    }
    verify(stage).context(tr("安装副本签名校验失败"))?;
    Inventory::read(stage)
}

pub(super) fn remove(home: &Path, player: &str, seal: &str, receipt_id: Identity) -> Result<()> {
    let receipt = home.join(RECEIPT);
    let files = Inventory::read(home)?;
    ensure!(
        files.matches(player, seal),
        tr("程序文件已更改，未执行删除")
    );
    ensure!(
        mac_bundle::open(&receipt)?.1 == receipt_id,
        tr("安装记录已改变")
    );
    let mut dirs = BTreeSet::new();
    for (path, id) in files.files {
        ensure!(mac_bundle::open(&path)?.1 == id, tr("应用文件已重定向"));
        fs::remove_file(&path)?;
        for dir in path.ancestors().skip(1).take_while(|dir| *dir != home) {
            dirs.insert(dir.to_owned());
        }
    }
    // Only empty parents of allowlisted files can disappear. A user's
    // additions, including unrecognized files inside either .app, survive.
    for dir in dirs.into_iter().rev() {
        if mac_bundle::directory(&dir).is_ok() {
            let _ = fs::remove_dir(dir);
        }
    }
    ensure!(
        mac_bundle::open(&receipt)?.1 == receipt_id,
        tr("安装记录已改变")
    );
    Ok(())
}
