use super::*;
use anyhow::bail;
use sha2::{Digest, Sha256};
use std::io::{self, Write};

#[cfg(windows)]
const UNINSTALLER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/Uninstall.exe"));

#[cfg(windows)]
pub(super) fn uninstaller_hash() -> String {
    format!("{:x}", Sha256::digest(UNINSTALLER))
}

pub(super) fn hash(file: &Path) -> Result<String> {
    let mut digest = Sha256::new();
    io::copy(&mut fs::File::open(file)?, &mut digest)?;
    Ok(format!("{:x}", digest.finalize()))
}

#[cfg(windows)]
fn copy_binary(exe: &Path, stage: &Path) -> Result<()> {
    let mut program = fs::File::create_new(executable(stage))?;
    io::copy(&mut fs::File::open(exe)?, &mut program)?;
    program.sync_all()?;
    drop(program);
    let path = uninstaller(stage);
    let mut launcher = fs::File::create_new(&path)?;
    launcher.write_all(UNINSTALLER)?;
    launcher.sync_all()?;
    drop(launcher);
    ensure!(
        UNINSTALLER.starts_with(b"MZ") && hash(&path)? == uninstaller_hash(),
        tr("复制校验失败，未写入安装目录")
    );
    Ok(())
}

mod upgrade;

pub(super) fn check_upgrade_arch(dir: &std::path::Path) -> anyhow::Result<()> {
    upgrade::same_arch(dir)
}

pub(super) fn upgrade(item: &super::discovery::Existing) -> anyhow::Result<super::Install> {
    upgrade::run(item)
}

// Shared by fresh installs and upgrades. This only writes into an empty
// staging area. Profile initialization and system integration stay separate.
fn payload(spec: Install, source: &Path, tmp: &Path) -> Result<Receipt> {
    #[cfg(windows)]
    let sha256 = {
        copy_binary(source, tmp)?;
        hash(&executable(tmp))?
    };
    #[cfg(target_os = "macos")]
    let copied = mac_install::copy(source, tmp, mac_bundle::verify_pair)?;
    #[cfg(target_os = "macos")]
    let sha256 = copied.player;
    ensure!(
        sha256 == hash(source)?,
        "{}",
        tr("复制校验失败，未写入安装目录")
    );
    Ok(Receipt {
        #[cfg(target_os = "macos")]
        desktop_id: None,
        app: "dev.waveleaf.desktop".into(),
        version: VERSION.into(),
        spec,
        sha256,
        #[cfg(target_os = "macos")]
        mac_files_sha256: copied.seal,
        #[cfg(windows)]
        shortcut_name: tr(crate::ui::NAME).to_owned(),
    })
}

fn write_receipt(tmp: &Path, receipt: &Receipt) -> Result<()> {
    let mut file = fs::File::create_new(tmp.join(RECEIPT))?;
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(&serde_json::to_vec_pretty(receipt)?)?;
    file.sync_all()?;
    Ok(())
}

mod publish;

/// Publish an entire new program tree, or just the staged application
/// entries beside an authenticated data directory left by removal.
fn stage(mut spec: Install, source: &Path) -> Result<Receipt> {
    ensure!(
        spec.dir.is_absolute() && spec.dir.file_name().is_some_and(|f| f == "Waveleaf"),
        "{}",
        tr("请选择安装父目录")
    );
    let parent = spec.dir.parent().context(tr("缺少父目录"))?;
    files::create_directory(parent)?;
    let parent = storage::normal_path(parent)?;
    spec.dir = parent.join("Waveleaf");
    let retained = cleanup::retained(&spec)?;
    cleanup::locations(&spec)?;
    let scratch = tempfile::Builder::new()
        .prefix(".waveleaf-setup-")
        .tempdir_in(&parent)?;
    let tmp = scratch.path();
    let receipt = payload(spec, source, tmp)?;
    #[cfg(target_os = "macos")]
    let (receipt, link) = {
        let link = receipt
            .spec
            .desktop
            .then(|| mac_desktop::prepare(&receipt.spec.dir))
            .transpose()
            .context(tr(
                "无法创建桌面快捷方式。请检查桌面权限和同名项目，或关闭选项后重试。",
            ))?;
        let desktop_id = link.as_ref().map(|entry| entry.id);
        (
            Receipt {
                desktop_id,
                ..receipt
            },
            link,
        )
    };
    write_receipt(tmp, &receipt)?;
    ensure!(
        receipt.spec.dir.parent() == Some(&parent) && cleanup::retained(&receipt.spec)? == retained,
        tr("安装路径已改变")
    );
    publish::install(scratch, &receipt.spec.dir, retained)?;
    #[cfg(target_os = "macos")]
    if let Some(link) = link {
        link.commit();
    }
    Ok(receipt)
}

pub(super) fn install(spec: Install) -> Result<Install> {
    #[cfg(windows)]
    let register = windows::register;
    #[cfg(target_os = "macos")]
    let register = |_: &Receipt| Ok(());
    install_with(spec, &env::current_exe()?, register)
}

fn install_with(
    spec: Install,
    source: &Path,
    register: impl FnOnce(&Receipt) -> Result<()>,
) -> Result<Install> {
    let receipt = stage(spec, source)?;
    let setup = || -> Result<()> {
        check(&receipt)?;
        let profile = cleanup::initialize(&receipt.spec)?;
        if let Err(error) = register(&receipt) {
            profile.rollback()?;
            return Err(error);
        }
        Ok(())
    };
    if let Err(e) = setup() {
        let details = remove_checked(&receipt);
        if details.is_err() {
            bail!(tf(
                "注册失败。请检查已复制的文件 {0} · {1}",
                &[&receipt.spec.dir.display(), &crate::i18n::user_error(&e)],
            ))
        }
        return Err(e);
    }
    Ok(receipt.spec)
}
fn check(r: &Receipt) -> Result<()> {
    let home = &r.spec.dir;
    ensure!(
        home.is_absolute()
            && home.file_name().is_some_and(|f| f == "Waveleaf")
            && !home.is_symlink()
            && storage::normal_path(home)? == *home,
        "{}",
        tr("安装目录已改变")
    );
    #[cfg(windows)]
    {
        let exe = executable(home);
        ensure!(
            files::regular(&exe)?.is_some() && hash(&exe)? == r.sha256,
            "{}",
            tr("程序文件已更改，未执行删除")
        );
    }
    let disk = Receipt::read(home)?;
    ensure!(disk == *r, "{}", tr("安装记录已改变"));
    #[cfg(windows)]
    {
        let launcher = uninstaller(home);
        ensure!(
            files::regular(&launcher)?.is_some_and(|m| m.len() == UNINSTALLER.len() as u64)
                && hash(&launcher)? == uninstaller_hash(),
            tr("卸载程序已更改，请恢复原文件后重试")
        );
    }
    #[cfg(target_os = "macos")]
    ensure!(
        mac_bundle::Inventory::read(home)?.matches(&r.sha256, &r.mac_files_sha256),
        tr("程序文件已更改，未执行删除")
    );
    Ok(())
}
#[cfg(target_os = "macos")]
fn remove_desktop(r: &Receipt) -> Result<()> {
    mac_desktop::remove(&r.spec.dir, r.desktop_id)
        .context(tr("无法移除桌面快捷方式。请检查桌面权限后重试。"))
}

fn remove_checked(r: &Receipt) -> Result<()> {
    #[cfg(target_os = "macos")]
    let receipt_id = mac_bundle::open(&r.spec.dir.join(RECEIPT))?.1;
    check(r)?;
    let dir = &r.spec.dir;
    #[cfg(windows)]
    {
        fs::remove_file(uninstaller(dir))?;
        fs::remove_file(executable(dir))?;
    }
    #[cfg(target_os = "macos")]
    {
        remove_desktop(r)?;
        mac_install::remove(dir, &r.sha256, &r.mac_files_sha256, receipt_id)?;
    }
    fs::remove_file(dir.join(RECEIPT))?;
    let _ = fs::remove_dir(dir);
    Ok(())
}
pub(super) fn current() -> Result<Receipt> {
    let exe = env::current_exe()?;
    ensure!(
        files::regular(&exe)?.is_some(),
        tr("请使用已安装的应用卸载")
    );
    let root = storage::program_dir(&exe)?;
    let receipt = Receipt::read(&root)?;
    ensure!(executable(&root) == exe, "{}", tr("请使用已安装的应用卸载"));
    Ok(receipt)
}
#[cfg(target_os = "macos")]
fn remove_login(exe: &Path) -> Result<()> {
    let agents = directories::BaseDirs::new()
        .context(tr("未找到用户目录"))?
        .home_dir()
        .join("Library/LaunchAgents");
    let id = crate::platform::login::identity(exe);
    let path = agents.join(format!("{id}.plist"));
    let Some(meta) = files::regular(&path)? else {
        return Ok(());
    };
    ensure!(meta.len() < 65536, tr("登录项已变更，未移除"));
    use crate::platform::login::{self, Login};
    // A plist is present even if the saved login preference has been cleared.
    login::apply(exe, Login::Normal, Login::Off)
}

pub(super) async fn uninstall(
    spec: Install,
    selection: Removal,
    displayed: PathBuf,
    pool: &gpui_kit::BackgroundExecutor,
) -> Result<Install> {
    let (receipt, plan) = pool
        .spawn(async move {
            let receipt = current()?;
            ensure!(receipt.spec == spec, tr("安装记录已改变"));
            check(&receipt)?;
            let plan = cleanup::Plan::prepare(&spec, selection, &displayed)?;
            Ok::<_, anyhow::Error>((receipt, plan))
        })
        .await?;

    pool.spawn(async move {
        check(&receipt)?;
        if selection.system {
            #[cfg(windows)]
            windows::unregister(&receipt)?;
            #[cfg(target_os = "macos")]
            {
                if !selection.program {
                    remove_desktop(&receipt)?;
                }
                remove_login(&executable(&receipt.spec.dir))?;
            }
        }
        plan.apply(&receipt.spec)?;
        if selection.program {
            check(&receipt)?;
            #[cfg(windows)]
            windows::finish(&receipt)?;
            #[cfg(target_os = "macos")]
            remove_checked(&receipt)?;
        }
        Ok(receipt.spec)
    })
    .await
}
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires the Windows release executable"]
    fn measure_release_install() -> Result<()> {
        let target = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target");
        // The test executable embeds its own architecture's uninstall launcher.
        // Never count its bytes towards a different architecture's installation.
        let cpu = match std::env::consts::ARCH {
            "x86" => "i686",
            other => other,
        };
        let exe = target.join(format!("{cpu}-pc-windows-msvc/package/waveleaf.exe"));
        ensure!(exe.try_exists()?, "请先构建 Windows {cpu} 发布版");
        let tmp = tempfile::tempdir_in(target)?;
        let parent = storage::normal_path(tmp.path())?;
        let folder = parent.join("Waveleaf");
        let data = parent.join("Waveleaf Data");
        let receipt = stage(
            Install {
                dir: folder.clone(),
                data: Some(data.clone()),
                desktop: false,
                menu: false,
            },
            &exe,
        )?;
        check(&receipt)?;
        assert_eq!(fs::read_dir(&folder)?.count(), 3);
        let installed =
            executable(&folder).metadata()?.len() + uninstaller(&folder).metadata()?.len();
        let metadata = folder.join(RECEIPT).metadata()?.len();
        println!(
            "install {cpu} · binary {installed} B + receipt {metadata} B = {} B · {:.3} MiB",
            installed + metadata,
            (installed + metadata) as f64 / 1048576.
        );
        fs::create_dir(&data)?;
        fs::write(data.join("保留.flac"), "我的歌曲")?;
        remove_checked(&receipt)?;
        assert!(!folder.exists());
        assert_eq!(fs::read_to_string(data.join("保留.flac"))?, "我的歌曲");
        Ok(())
    }

    #[test]
    fn moved_profile_survives_removal_and_reinstall() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let parent = storage::normal_path(tmp.path())?;
        let binary = parent.join("payload.exe");
        fs::write(&binary, b"MZ one")?;
        let spec = Install {
            dir: parent.join("Waveleaf"),
            data: Some(storage::Location::select(&parent)?),
            desktop: false,
            menu: false,
        };
        let initial = stage(spec.clone(), &binary)?;
        let receipt = fs::read(spec.dir.join(RECEIPT))?;
        let location = installed_location(&spec.dir)?.unwrap();
        let (mut db, mut cfg) = storage::Store::open(location.resolve()?)?;
        cfg.volume = 22;
        db.save(&cfg)?;
        let anchor = db.root.clone();
        let active = parent.join("My preferences");
        fs::create_dir(&active)?;
        db.relocate_from(&cfg, &active, &location)?;
        cfg.volume = 47;
        cfg.language = crate::i18n::Language::Japanese;
        db.save(&cfg)?;
        drop(db);
        assert_eq!(fs::read(spec.dir.join(RECEIPT))?, receipt);
        assert_eq!(initial.spec.data_dir()?, active);
        assert_eq!(
            integration::installed_language(&initial.spec),
            Some(cfg.language)
        );
        remove_checked(&initial)?;
        assert!(!spec.dir.exists());
        assert_eq!(storage::Store::open(anchor.clone())?.1.volume, 22);
        fs::write(&binary, b"MZ two")?;
        for selected in [parent.as_path(), active.as_path()] {
            let next = stage(
                Install {
                    data: Some(storage::Location::select(selected)?),
                    ..spec.clone()
                },
                &binary,
            )?;
            let root = installed_location(&spec.dir)?.unwrap().resolve()?;
            assert_eq!(root, active);
            assert_eq!(storage::Store::open(root)?.1.volume, 47);
            remove_checked(&next)?;
        }
        Ok(())
    }

    #[test]
    fn local_profile_reinstall_and_cleanup_keep_original_files() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let parent = storage::normal_path(temp.path())?;
        let source = parent.join("setup.exe");
        fs::write(&source, b"MZ test payload")?;
        let spec = Install {
            desktop: false,
            menu: false,
            ..Install::fresh(parent.join("Waveleaf"))
        };
        let root = spec.dir.join("data");
        assert_eq!(spec.data_anchor()?, root);
        let fail = |_: &Receipt| -> Result<()> { anyhow::bail!("registration failed") };
        assert!(install_with(spec.clone(), &source, fail).is_err());
        assert!(!spec.dir.exists());
        install_with(spec.clone(), &source, |_| Ok(()))?;
        assert_eq!(installed_location(&spec.dir)?.unwrap().resolve()?, root);
        let (store, cfg) = storage::Store::open(root.clone())?;
        store.save(&cfg)?;
        let original = root.join("untouched.flac");
        fs::write(&original, b"personal")?;
        drop(store);
        let db = root.join(storage::database::NAME);
        let before = fs::read(&db)?;
        let remove = || -> Result<()> { remove_checked(&Receipt::read(&spec.dir)?) };
        remove()?;
        assert_eq!(fs::read(&db)?, before);
        fs::write(spec.dir.join("unrelated"), b"keep")?;
        assert!(stage(spec.clone(), &source).is_err());
        fs::remove_file(spec.dir.join("unrelated"))?;
        fs::write(spec.dir.join(storage::FLAG), b"1")?;
        assert!(stage(spec.clone(), &source).is_err());
        fs::remove_file(spec.dir.join(storage::FLAG))?;
        assert!(install_with(spec.clone(), &source, fail).is_err());
        assert_eq!(fs::read(&db)?, before);
        assert!(!executable(&spec.dir).exists());
        install_with(spec.clone(), &source, |_| Ok(()))?;
        assert_eq!(fs::read(&db)?, before);
        let plan = cleanup::Plan::prepare(
            &spec,
            Removal {
                data: true,
                ..Default::default()
            },
            &root,
        )?;
        plan.apply(&spec)?;
        drop(plan);
        remove()?;
        assert!(!db.exists());
        assert_eq!(fs::read(&original)?, b"personal");
        install_with(spec, &source, |_| Ok(()))?;
        assert_eq!(fs::read(&original)?, b"personal");
        Ok(())
    }

    #[test]
    fn failed_registration_removes_both_binaries_and_only_new_data() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let parent = storage::normal_path(tmp.path())?;
        let source = parent.join("setup.exe");
        fs::write(&source, b"fixture")?;
        let data = parent.join("profile");
        let spec = Install {
            dir: parent.join("Waveleaf"),
            data: Some(data.clone()),
            desktop: false,
            menu: false,
        };
        let fail = |r: &Receipt| -> Result<()> {
            assert_eq!(fs::read(uninstaller(&r.spec.dir))?, UNINSTALLER);
            assert!(data.is_dir());
            anyhow::bail!("registration failed")
        };
        assert!(install_with(spec.clone(), &source, fail).is_err());
        assert!(!spec.dir.exists() && !data.exists());
        fs::create_dir(&data)?;
        let keep = data.join("song.flac");
        fs::write(&keep, b"personal")?;
        assert!(install_with(spec.clone(), &source, fail).is_err());
        assert!(!spec.dir.exists());
        assert_eq!(fs::read(keep)?, b"personal");
        assert_eq!(fs::read_dir(data)?.count(), 1);
        Ok(())
    }

    #[test]
    fn finish_language_only_changes_the_installed_profile() -> Result<()> {
        use crate::i18n::Language;
        let tmp = tempfile::tempdir()?;
        let base = storage::normal_path(tmp.path())?;
        let binary = base.join("setup-source.exe");
        fs::write(&binary, b"MZ sample")?;
        let spec = Install {
            dir: base.join("Waveleaf"),
            data: Some(base.join("data")),
            desktop: false,
            menu: false,
        };
        let receipt = stage(spec, &binary)?;
        let spec = &receipt.spec;
        let data = spec.data_dir()?;
        {
            let (store, mut cfg) = storage::Store::open(data.clone())?;
            cfg.minimize_to_tray = Some(false);
            cfg.language = Language::Chinese;
            store.save(&cfg)?;
        }
        crate::installer::integration::save_language(spec, Language::Japanese)?;
        {
            let (_store, cfg) = storage::Store::open(data.clone())?;
            assert_eq!(cfg.language, Language::Japanese);
            assert_eq!(cfg.minimize_to_tray, Some(false));
        }
        let mut changed = spec.clone();
        changed.data = Some(base.join("other-profile"));
        assert!(crate::installer::integration::save_language(&changed, Language::English).is_err());
        assert!(!changed.data_dir()?.exists());
        crate::installer::integration::save_language(spec, Language::System)?;
        assert_eq!(storage::Store::open(data)?.1.language, Language::System);
        Ok(())
    }

    #[test]
    fn sandbox_deploy_and_remove() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let parent = storage::normal_path(tmp.path())?;
        let binary = parent.join("payload.exe");
        fs::write(&binary, b"MZ test")?;
        let spec = Install {
            dir: parent.join("Waveleaf"),
            data: Some(parent.join("听澜数据")),
            desktop: false,
            menu: false,
        };
        let r = stage(spec.clone(), &binary)?;
        assert!(spec.dir.join(RECEIPT).is_file());
        let launcher = uninstaller(&spec.dir);
        assert_eq!(fs::read(&launcher)?, UNINSTALLER);
        assert_eq!(
            windows::uninstall_string(&spec.dir),
            format!(r#""{}""#, launcher.display())
        );
        let mut damaged = UNINSTALLER.to_vec();
        damaged[0] ^= 1;
        fs::write(&launcher, damaged)?;
        assert!(remove_checked(&r).is_err());
        assert!(spec.dir.join(RECEIPT).exists() && executable(&spec.dir).exists());
        fs::write(&launcher, UNINSTALLER)?;
        let alias = parent.join("other-launcher.exe");
        fs::hard_link(&launcher, &alias)?;
        assert!(remove_checked(&r).is_err());
        fs::remove_file(alias)?;
        check(&r)?;
        assert!(!spec.dir.join("data").exists());
        assert_eq!(
            installed_location(&spec.dir)?.unwrap().resolve()?,
            spec.data_dir()?
        );
        assert!(stage(spec.clone(), &binary).is_err());
        fs::write(spec.dir.join("song.flac"), b"mine")?;
        fs::write(executable(&spec.dir), b"foreign")?;
        assert!(remove_checked(&r).is_err());
        fs::copy(&binary, executable(&spec.dir))?;
        remove_checked(&r)?;
        assert!(
            !launcher.exists()
                && !executable(&spec.dir).exists()
                && !spec.dir.join(RECEIPT).exists()
        );
        assert_eq!(fs::read(spec.dir.join("song.flac"))?, b"mine");
        Ok(())
    }
}
