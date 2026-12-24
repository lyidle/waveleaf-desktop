//! Copy only player-owned preferences and the replaceable metadata index.
//! The source profile and all music files remain untouched on every path.
use super::*;
use crate::i18n::tr;

const LOCATION: &str = ".waveleaf-location.json";

// Keep the anchor stable across moves. Only the program and its receipt are
// removed on uninstall, so a later install can follow the same pointer.
pub(crate) struct Location {
    anchor: PathBuf,
    program: Option<PathBuf>,
}
impl Location {
    pub(super) fn standalone(anchor: PathBuf) -> Self {
        Self {
            anchor,
            program: None,
        }
    }
    pub(crate) fn installed(anchor: PathBuf, program: PathBuf) -> Self {
        Self {
            anchor,
            program: Some(program),
        }
    }
    fn check(&self, path: &Path) -> Result<()> {
        ensure!(path.is_absolute() && !path.is_symlink(), tr("数据目录无效"));
        if let Some(dir) = &self.program {
            ensure!(
                (path == self.anchor && path == dir.join("data"))
                    || (!path.starts_with(dir) && !dir.starts_with(path)),
                tr("请选择独立的数据目录")
            );
        }
        Ok(())
    }
    pub(crate) fn resolve(&self) -> Result<PathBuf> {
        self.check(&self.anchor)?;
        let mut folder = self.anchor.clone();
        // A reinstall can select a previously moved profile directly. Its
        // next move then creates another hop from the original anchor.
        let mut visited = Vec::new();
        loop {
            let pointer = folder.join(LOCATION);
            let Some(meta) = entry(&pointer)? else {
                return Ok(folder);
            };
            ensure!(
                meta.is_file() && meta.len() < 65536 && visited.len() < 32,
                tr("数据目录无效")
            );
            let next: PathBuf =
                serde_json::from_slice(&fs::read(pointer)?).context(tr("数据目录无效"))?;
            self.check(&next)?;
            visited.push(folder);
            ensure!(
                visited
                    .iter()
                    .all(|previous| !next.starts_with(previous) && !previous.starts_with(&next))
                    && next.is_dir()
                    && normal_path(&next)? == next
                    && entry(&next.join(database::NAME))?.is_some_and(|m| m.is_file()),
                tr("数据目录无效")
            );
            folder = next;
        }
    }
    #[cfg(any(not(target_os = "linux"), test))]
    pub(crate) fn select(folder: &Path) -> Result<PathBuf> {
        ensure!(folder.is_dir() && !folder.is_symlink(), tr("数据目录无效"));
        let folder = normal_path(folder)?;
        let anchor = if entry(&folder.join("waveleaf.lock"))?.is_some()
            || entry(&folder.join(LOCATION))?.is_some()
        {
            folder
        } else {
            folder.join("Waveleaf Data")
        };
        let active = Self::standalone(anchor.clone()).resolve()?;
        if active.try_exists()? {
            ensure!(active.is_dir(), tr("数据目录与文件同名"));
            if fs::read_dir(&active)?.next().is_some() {
                ensure!(
                    fs::symlink_metadata(active.join("waveleaf.lock")).is_ok_and(|m| m.is_file()),
                    tr("数据目录无效")
                );
                Store::read_settings(&active)?;
            }
        }
        Ok(anchor)
    }
}

fn point_to(anchor: &Path, target: &Path) -> Result<()> {
    files::save_file(&anchor.join(LOCATION), |file| {
        serde_json::to_writer(file, target)?;
        Ok(())
    })
}

impl Store {
    pub fn relocate(&mut self, cfg: &Config, folder: &Path) -> Result<()> {
        self.relocate_from(cfg, folder, &data_location()?)
    }

    pub(crate) fn relocate_from(
        &mut self,
        cfg: &Config,
        folder: &Path,
        location: &Location,
    ) -> Result<()> {
        ensure!(!folder.is_symlink(), tr("数据目录无效"));
        let target = normal_path(folder)?;
        if target == self.root {
            return self.flush();
        }
        location.check(&target)?;
        let anchor = normal_path(&location.anchor)?;
        ensure!(
            normal_path(&location.resolve()?)? == self.root
                && !target.starts_with(&anchor)
                && !anchor.starts_with(&target),
            tr("数据目录无效")
        );
        let next = self.copy_profile(cfg, &target, |root| point_to(&anchor, root))?;
        *self = next;
        Ok(())
    }

    fn copy_profile(
        &self,
        cfg: &Config,
        folder: &Path,
        finish: impl FnOnce(&Path) -> Result<()>,
    ) -> Result<Self> {
        ensure!(
            folder.is_absolute()
                && folder.is_dir()
                && !folder.is_symlink()
                && !folder.starts_with(&self.root)
                && !self.root.starts_with(folder),
            tr("数据目录无效")
        );
        ensure!(
            fs::read_dir(folder)?.next().is_none(),
            tr("请选择一个空文件夹，原数据将保留")
        );
        self.flush()?;
        let (next, _) = Self::open(folder.to_owned())?;
        ensure!(
            next.root == folder && !next.root.join(database::NAME).try_exists()?,
            tr("数据目录无效")
        );
        // Use a consistent SQLite snapshot, even if a tag scan is finishing.
        if let Some(source) = database::open(&self.root.join(database::NAME))? {
            let to = next.root.join(database::NAME);
            let file = tempfile::NamedTempFile::new_in(folder)?.into_temp_path();
            let mut copy = rusqlite::Connection::open(&file)?;
            rusqlite::backup::Backup::new(&source, &mut copy)?.run_to_completion(
                512,
                std::time::Duration::from_millis(5),
                None,
            )?;
            drop(copy);
            file.persist_noclobber(&to)?;
        }
        next.save(cfg)?;
        ensure!(database::check(&next.root)?, tr("数据目录无效"));
        #[cfg(not(target_os = "linux"))]
        crate::installer::copy_data_owner(&self.root, &next.root)?;
        finish(&next.root)?;
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_flushes_old_profile_before_copy_and_redirects_future_saves() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let home = normal_path(tmp.path())?;
        let original = home.join("original");
        let target = home.join("new");
        fs::create_dir(&target)?;
        let location = Location::standalone(original.clone());
        let (mut db, mut cfg) = Store::open(original.clone())?;
        db.save(&cfg)?;
        let (failures, _errors) = async_channel::bounded(1);
        let mut invalid = cfg.clone();
        invalid.volume = 101;
        db.save_playback(&invalid, &failures)?;
        assert!(db.relocate_from(&cfg, &target, &location).is_err());
        assert_eq!(db.root, original);
        assert_eq!(location.resolve()?, original);
        assert!(fs::read_dir(&target)?.next().is_none());

        cfg.volume = 37;
        db.save_playback(&cfg, &failures)?;
        db.relocate_from(&cfg, &target, &location)?;
        assert_eq!(location.resolve()?, target);
        assert_eq!(Store::read_settings(&target)?.unwrap().volume, 37);
        cfg.volume = 71;
        db.save_playback(&cfg, &failures)?;
        db.flush()?;
        assert_eq!(Store::read_settings(&target)?.unwrap().volume, 71);
        assert_eq!(Store::read_settings(&original)?.unwrap().volume, 37);
        Ok(())
    }

    #[test]
    fn repeated_moves_keep_one_anchor_and_reject_overlapping_paths() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let parent = normal_path(tmp.path())?;
        let program = parent.join("Waveleaf");
        let anchor = Location::select(&parent)?;
        assert_eq!(anchor, parent.join("Waveleaf Data"));
        let location = Location::installed(anchor.clone(), program.clone());
        fs::create_dir(&program)?;
        let (mut db, mut cfg) = Store::open(location.resolve()?)?;
        cfg.volume = 21;
        db.save(&cfg)?;
        let source = fs::read(anchor.join(database::NAME))?;
        let first = parent.join("first");
        let second = parent.join("second");
        let nested = program.join("unsafe");
        for path in [&first, &second, &nested] {
            fs::create_dir(path)?;
        }
        assert!(db.relocate_from(&cfg, &nested, &location).is_err());
        assert_eq!(fs::read_dir(&nested)?.count(), 0);
        db.relocate_from(&cfg, &first, &location)?;
        cfg.volume = 31;
        db.relocate_from(&cfg, &second, &location)?;
        assert_eq!(fs::read(anchor.join(database::NAME))?, source);
        assert!(!first.join(LOCATION).exists());
        drop(db);
        assert_eq!(location.resolve()?, second);
        assert_eq!(Location::select(&anchor)?, anchor);
        assert_eq!(Location::select(&second)?, second);
        assert_eq!(Store::open(location.resolve()?)?.1.volume, 31);
        Ok(())
    }

    #[test]
    fn a_reselected_profile_can_move_again_without_losing_the_original_anchor() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let parent = normal_path(tmp.path())?;
        let home = parent.join("Waveleaf");
        let original = Location::installed(parent.join("source"), home.clone());
        let middle = parent.join("middle");
        let last = parent.join("last");
        fs::create_dir(&middle)?;
        fs::create_dir(&last)?;
        let (mut db, cfg) = Store::open(original.resolve()?)?;
        db.save(&cfg)?;
        db.relocate_from(&cfg, &middle, &original)?;
        let reselected = Location::installed(Location::select(&middle)?, home);
        db.relocate_from(&cfg, &last, &reselected)?;
        assert_eq!(original.resolve()?, last);
        assert_eq!(reselected.resolve()?, last);
        point_to(&last, &original.anchor)?;
        assert!(original.resolve().is_err());
        assert!(reselected.resolve().is_err());
        Ok(())
    }

    #[test]
    fn bad_or_stale_destination_never_falls_back_or_overwrites() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let parent = normal_path(tmp.path())?;
        let anchor = parent.join("source");
        let location = Location::standalone(anchor.clone());
        let (mut db, cfg) = Store::open(anchor.clone())?;
        let dest = parent.join("destination");
        fs::create_dir(&dest)?;
        point_to(&anchor, &parent.join("missing"))?;
        assert!(location.resolve().is_err());
        assert!(db.relocate_from(&cfg, &dest, &location).is_err());
        assert_eq!(fs::read_dir(&dest)?.count(), 0);
        let unknown = parent.join("Waveleaf Data");
        fs::create_dir(&unknown)?;
        fs::write(unknown.join(database::NAME), b"foreign")?;
        assert!(Location::select(&parent).is_err());
        assert_eq!(fs::read(unknown.join(database::NAME))?, b"foreign");
        assert!(!unknown.join("waveleaf.lock").exists());
        Ok(())
    }

    #[test]
    fn move_data_keeps_source_and_only_switches_on_success() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let (db, mut c) = Store::open(temp.path().join("original"))?;
        c.volume = 37;
        db.save(&c)?;

        fs::write(db.root.join("music.mp3"), b"private")?;
        let target = normal_path(temp.path())?.join("new");
        fs::create_dir(&target)?;
        let db2 = db.copy_profile(&c, &target, |dest| point_to(&db.root, dest))?;
        let location = Location::standalone(db.root.clone());
        assert_eq!(location.resolve()?, target);
        assert!(db.root.join(database::NAME).is_file());
        assert!(!target.join("music.mp3").exists());
        assert!(database::check(&target)?);
        assert!(Store::open(target.clone()).is_err());
        drop(db2);
        assert!(db.copy_profile(&c, &target, |_| Ok(())).is_err());
        assert_eq!(Store::open(target.clone())?.1.volume, 37);
        let failed = target.with_file_name("failed");
        fs::create_dir(&failed)?;
        assert!(
            db.copy_profile(&c, &failed, |_| anyhow::bail!("blocked"))
                .is_err()
        );
        assert_eq!(location.resolve()?, target);
        Ok(())
    }
}
