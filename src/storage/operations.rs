//! Only explicit batch actions reach this module. A scan, rescan, removal
//! from a list or forgetting a library root never touches the music files.
use super::{
    library::{EXTENSIONS, Track},
    normal_path,
};
use crate::i18n::tr;
use anyhow::{Context, Result, ensure};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::PathBuf,
    time::UNIX_EPOCH,
};

#[derive(Clone, Debug)]
pub enum Operation {
    Copy(PathBuf),
    Move(PathBuf),
    Recycle,
}
#[derive(Clone)]
pub struct Source {
    pub path: PathBuf,
    size: u64,
    modified: u64,
}
impl From<&Track> for Source {
    fn from(t: &Track) -> Self {
        Self {
            path: t.path.clone(),
            size: t.size,
            modified: t.modified,
        }
    }
}
impl Source {
    fn check(&self, roots: &[PathBuf]) -> Result<()> {
        let p = &self.path;
        let meta = fs::symlink_metadata(p)?;
        let stamp = meta.modified()?.duration_since(UNIX_EPOCH)?.as_nanos() as u64;
        ensure!(
            p.is_absolute()
                && meta.is_file()
                && self.size == meta.len()
                && stamp == self.modified
                && stamp != 0
                && p.extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|e| EXTENSIONS.iter().any(|v| v.eq_ignore_ascii_case(e)))
                && roots.iter().any(|r| p.starts_with(r) && r != p)
                && normal_path(p)? == *p,
            tr("文件已变动或路径不安全，请刷新曲库")
        );
        Ok(())
    }
}
#[derive(Default)]
pub struct Outcome {
    pub moved: HashMap<PathBuf, PathBuf>,
    pub copied: Vec<PathBuf>,
    pub deleted: HashSet<PathBuf>,
    pub errors: Vec<(PathBuf, String)>,
    pub skipped: usize,
}
impl Outcome {
    pub fn done(&self) -> usize {
        self.moved.len() + self.copied.len() + self.deleted.len()
    }
}
#[cfg(test)]
fn batch(operation: Operation, sources: Vec<Source>, roots: Vec<PathBuf>) -> Outcome {
    run(operation, sources, roots, |_| true)
}
/// Stop at a file boundary. Already published changes still need applying
/// to playlists, statistics and the now playing queue.
pub fn run(
    operation: Operation,
    sources: Vec<Source>,
    roots: Vec<PathBuf>,
    mut proceed: impl FnMut(usize) -> bool,
) -> Outcome {
    let mut result = Outcome::default();
    let total = sources.len();
    for (index, file) in sources.into_iter().enumerate() {
        if !proceed(index) {
            result.skipped = total - index;
            break;
        }
        if let Err(error) = apply(&operation, &file, &roots, &mut result) {
            result.errors.push((file.path, error.to_string()));
        }
    }
    result
}
fn apply(op: &Operation, src: &Source, roots: &[PathBuf], result: &mut Outcome) -> Result<()> {
    src.check(roots)?;
    let p = &src.path;
    match op {
        Operation::Recycle => {
            // No permanent deletion fallback if the OS cannot recycle this file.
            trash::delete(p)?;
            result.deleted.insert(p.clone());
        }
        Operation::Copy(dir) | Operation::Move(dir) => {
            ensure!(
                dir.is_absolute() && dir.is_dir() && normal_path(dir)? == *dir,
                tr("文件路径已重定向")
            );
            let dest = dir.join(p.file_name().context(tr("文件路径无效"))?);
            ensure!(super::entry(&dest)?.is_none(), tr("目标中已有同名文件"));
            let mut input = fs::File::open(p)?;
            let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
            ensure!(
                io::copy(&mut input, &mut tmp)? == src.size,
                tr("文件已变动或路径不安全，请刷新曲库")
            );
            tmp.as_file().set_modified(input.metadata()?.modified()?)?;
            tmp.as_file().sync_all()?;
            drop(input);
            src.check(roots)?;
            // Publish the complete file without replacing anything that
            // appeared during a long or cross-volume copy.
            ensure!(normal_path(dir)? == *dir, tr("文件路径已重定向"));
            let published = tmp.persist_noclobber(&dest).map_err(|e| e.error)?;
            if matches!(op, Operation::Move(_)) {
                // A removable drive may have disconnected or the destination
                // directory may have been replaced during a multi-file copy.
                ensure!(
                    published.metadata()?.len() == src.size
                        && normal_path(&dest)? == dest
                        && fs::symlink_metadata(&dest)?.is_file()
                        && fs::metadata(&dest)?.len() == src.size,
                    tr("文件已变动或路径不安全，请刷新曲库")
                );
                src.check(roots)?;
                fs::remove_file(p)?;
                result.moved.insert(p.clone(), dest);
            } else {
                result.copied.push(dest);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn source(path: &std::path::Path) -> Source {
        let meta = fs::metadata(path).unwrap();
        Source {
            path: path.into(),
            size: meta.len(),
            modified: meta
                .modified()
                .unwrap()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos() as u64,
        }
    }
    #[test]
    fn cross_directory_copy_and_move_never_replace_an_existing_file() -> Result<()> {
        let tmp = tempfile::tempdir_in(env!("OUT_DIR"))?;
        let root = normal_path(tmp.path())?;
        let dest = root.join("album");
        fs::create_dir(&dest)?;
        let p = root.join("demo.wav");
        fs::write(&p, b"test audio")?;
        let roots = vec![root];
        let copy = batch(
            Operation::Copy(dest.clone()),
            vec![source(&p)],
            roots.clone(),
        );
        assert_eq!(copy.done(), 1);
        assert!(p.is_file());
        let first = dest.join("demo.wav");
        fs::write(&first, b"keep")?;
        assert_eq!(
            batch(
                Operation::Move(dest.clone()),
                vec![source(&p)],
                roots.clone()
            )
            .errors
            .len(),
            1
        );
        assert_eq!(fs::read(&first)?, b"keep");
        assert!(p.is_file());
        let alternate = roots[0].join("second");
        fs::create_dir(&alternate)?;
        let moved = batch(Operation::Move(alternate.clone()), vec![source(&p)], roots);
        assert_eq!(moved.moved.get(&p), Some(&alternate.join("demo.wav")));
        assert_eq!(fs::read(alternate.join("demo.wav"))?, b"test audio");
        assert!(!p.exists());
        Ok(())
    }
    #[test]
    fn cancel_keeps_completed_moves_and_does_not_start_the_next_file() -> Result<()> {
        let tmp = tempfile::tempdir_in(env!("OUT_DIR"))?;
        let root = normal_path(tmp.path())?;
        let dest = root.join("album");
        fs::create_dir(&dest)?;
        let a = root.join("one.wav");
        let b = root.join("two.wav");
        fs::write(&a, b"first")?;
        fs::write(&b, b"second")?;
        let stamp = fs::metadata(&a)?.modified()?;
        let report = run(
            Operation::Move(dest.clone()),
            vec![source(&a), source(&b)],
            vec![root],
            |done| done < 1,
        );
        assert_eq!(
            (report.done(), report.skipped, report.errors.len()),
            (1, 1, 0)
        );
        assert_eq!(fs::metadata(dest.join("one.wav"))?.modified()?, stamp);
        assert_eq!(fs::read(dest.join("one.wav"))?, b"first");
        assert_eq!(fs::read(b)?, b"second");
        assert!(!a.exists() && !dest.join("two.wav").exists());
        Ok(())
    }
    #[test]
    fn change_between_selection_and_execution_or_outside_root_aborts() -> Result<()> {
        let tmp = tempfile::tempdir_in(env!("OUT_DIR"))?;
        let root = normal_path(tmp.path())?;
        let path = root.join("track.flac");
        fs::write(&path, b"audio")?;
        let picked = source(&path);
        fs::write(&path, b"a new file")?;
        assert!(picked.check(std::slice::from_ref(&root)).is_err());
        assert!(source(&path).check(&[root.join("elsewhere")]).is_err());
        let note = root.join("other.txt");
        fs::write(&note, b"keep")?;
        assert!(source(&note).check(&[root]).is_err());
        Ok(())
    }
}
