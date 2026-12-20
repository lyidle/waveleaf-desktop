use super::*;
use crate::installer::{
    mac_bundle::{UNINSTALL, paths},
    mac_launch::{self, Role},
};
use serde_json::json;
use std::{cell::Cell, path::PathBuf};

fn source() -> Result<(tempfile::TempDir, PathBuf)> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().canonicalize()?.join("setup files");
    for path in paths()? {
        let file = root.join(&path);
        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(&file, path.to_string_lossy().as_bytes())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let exec = path == Path::new(PLAYER) || path == Path::new(UNINSTALL);
            fs::set_permissions(
                file,
                fs::Permissions::from_mode(if exec { 0o755 } else { 0o644 }),
            )?;
        }
    }
    Ok((tmp, root))
}

fn fixture() -> Result<(tempfile::TempDir, PathBuf, Inventory)> {
    let (tmp, source) = source()?;
    let parent = tmp.path().canonicalize()?;
    let home = parent.join("Waveleaf");
    let stage = parent.join("staged");
    fs::create_dir(&stage)?;
    let count = Cell::new(0);
    let inventory = copy(&source.join(PLAYER), &stage, |dir| {
        assert_eq!(dir, if count.get() == 0 { &source } else { &stage });
        count.set(count.get() + 1);
        Ok(())
    })?;
    assert_eq!(count.get(), 2);
    let receipt = stage.join(RECEIPT);
    fs::write(
        &receipt,
        serde_json::to_vec(&json!({
            "app": "dev.waveleaf.desktop",
            "version": env!("CARGO_PKG_VERSION"),
            "spec": { "dir": home, "data": null, "menu": false, "desktop": false },
            "sha256": inventory.player,
            "mac_files_sha256": inventory.seal,
        }))?,
    )?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(receipt, fs::Permissions::from_mode(0o600))?;
    }
    fs::rename(stage, &home)?;
    Ok((tmp, home, inventory))
}

#[test]
fn finder_requests_only_the_installed_players_confirmation_wizard() -> Result<()> {
    let (_tmp, home, files) = fixture()?;
    let exe = home.join(UNINSTALL);
    let setup = home.join("Waveleaf Setup.app/Contents/MacOS/Waveleaf");
    assert_eq!(mac_launch::role(&setup)?, Role::Setup);
    assert_eq!(mac_launch::role(&exe)?, Role::Uninstall);
    assert!(mac_launch::role(&home.join(PLAYER)).is_err());
    assert!(mac_launch::role(Path::new(UNINSTALL)).is_err());
    assert!(mac_launch::role(&home.join("Uninstall")).is_err());
    let cmd = mac_launch::uninstall(&exe, |dir| {
        assert_eq!(dir, home);
        Ok(())
    })?;
    assert_eq!(cmd.get_program(), home.join(PLAYER));
    assert_eq!(cmd.get_current_dir(), Some(home.as_path()));
    assert!(cmd.get_args().eq(["--uninstall"]));
    assert!(
        cmd.get_envs()
            .any(|(k, v)| k == "WAVELEAF_DATA" && v.is_none())
    );
    assert!(Inventory::read(&home)?.matches(&files.player, &files.seal));
    Ok(())
}

#[test]
fn source_and_copy_must_both_pass_verification() -> Result<()> {
    let (tmp, source) = source()?;
    let stage = tmp.path().canonicalize()?.join("stage");
    fs::create_dir(&stage)?;
    assert!(copy(&source.join(UNINSTALL), &stage, |_| Ok(())).is_err());
    assert!(
        copy(&source.join(PLAYER), &stage, |_| anyhow::bail!(
            "bad source"
        ))
        .is_err()
    );
    assert_eq!(fs::read_dir(&stage)?.count(), 0);
    let flag = source.join("data/portable.flag");
    fs::create_dir(source.join("data"))?;
    fs::write(&flag, b"1")?;
    assert!(copy(&source.join(PLAYER), &stage, |_| Ok(())).is_err());
    assert_eq!(fs::read_dir(&stage)?.count(), 0);
    fs::remove_file(flag)?;
    assert!(
        copy(&source.join(PLAYER), &stage, |dir| {
            ensure!(dir == source, "bad destination");
            Ok(())
        })
        .is_err()
    );
    assert!(!stage.join(RECEIPT).exists());
    assert!(!stage.with_file_name("Waveleaf").exists());
    Ok(())
}

#[test]
fn swapping_the_player_during_signature_verification_blocks_launch() -> Result<()> {
    let (_tmp, home, _) = fixture()?;
    let player = home.join(PLAYER);
    let saved = home.join("original");
    let result = mac_launch::uninstall(&home.join(UNINSTALL), |_| {
        fs::rename(&player, &saved)?;
        fs::copy(&saved, &player)?;
        Ok(())
    });
    assert!(saved.is_file() && result.is_err());
    Ok(())
}

#[test]
fn no_launch_for_portable_missing_wrong_or_changed_receipt() -> Result<()> {
    let (_tmp, home, _) = fixture()?;
    let exe = home.join(UNINSTALL);
    assert!(mac_launch::uninstall(&exe, |_| anyhow::bail!("bad signature")).is_err());
    let command = || mac_launch::uninstall(&exe, |_| Ok(()));
    fs::create_dir(home.join("data"))?;
    let flag = home.join("data/portable.flag");
    fs::write(&flag, b"1")?;
    assert!(command().is_err());
    fs::remove_file(flag)?;
    let receipt = home.join(RECEIPT);
    let mut contents: serde_json::Value = serde_json::from_slice(&fs::read(&receipt)?)?;
    contents["spec"]["dir"] = json!(home.with_file_name("another"));
    fs::write(&receipt, serde_json::to_vec(&contents)?)?;
    assert!(command().is_err());
    fs::remove_file(receipt)?;
    assert!(command().is_err());
    assert!(exe.is_file() && home.join(PLAYER).is_file());
    Ok(())
}

#[test]
fn replacing_even_a_byte_identical_file_or_link_aborts_before_removal() -> Result<()> {
    let (_tmp, home, files) = fixture()?;
    let receipt = mac_bundle::open(&home.join(RECEIPT))?.1;
    let exe = home.join(UNINSTALL);
    let other = home.join("foreign");
    let check = || {
        assert!(mac_launch::uninstall(&exe, |_| Ok(())).is_err());
        assert!(remove(&home, &files.player, &files.seal, receipt).is_err());
        assert!(home.join(RECEIPT).exists() && home.join(PLAYER).is_file() && exe.is_file());
    };
    fs::hard_link(&exe, &other)?;
    check();
    fs::remove_file(&other)?;
    fs::rename(&exe, &other)?;
    fs::copy(&other, &exe)?;
    check();
    fs::remove_file(&exe)?;
    fs::rename(&other, &exe)?;
    fs::write(home.join("Uninstall.app/Contents/Info.plist"), "changed")?;
    check();
    Ok(())
}

#[test]
fn only_whitelisted_owned_files_are_removed() -> Result<()> {
    let (_tmp, home, files) = fixture()?;
    let receipt = mac_bundle::open(&home.join(RECEIPT))?.1;
    let extra = home.join("Uninstall.app/Contents/Resources/keep.flac");
    let note = home.join("private.txt");
    fs::write(&extra, "personal audio")?;
    fs::write(&note, "personal file")?;
    assert!(remove(&home, &files.player, &files.seal, (0, 0)).is_err());
    assert!(home.join(UNINSTALL).exists());
    remove(&home, &files.player, &files.seal, receipt)?;
    assert!(!home.join("Waveleaf.app").exists());
    assert!(!home.join(UNINSTALL).exists());
    assert_eq!(fs::read_to_string(extra)?, "personal audio");
    assert_eq!(fs::read_to_string(note)?, "personal file");
    assert!(home.join(RECEIPT).exists());
    Ok(())
}

#[cfg(unix)]
#[test]
fn reject_non_executable_and_redirected_sources() -> Result<()> {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let (tmp, root) = source()?;
    let stage = tmp.path().canonicalize()?.join("stage");
    fs::create_dir(&stage)?;
    let exe = root.join(UNINSTALL);
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o644))?;
    assert!(copy(&root.join(PLAYER), &stage, |_| Ok(())).is_err());
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o755))?;
    let outside = root.join("another");
    fs::rename(&exe, &outside)?;
    symlink(&outside, &exe)?;
    assert!(copy(&root.join(PLAYER), &stage, |_| Ok(())).is_err());
    assert_eq!(fs::read_dir(stage)?.count(), 0);
    Ok(())
}
