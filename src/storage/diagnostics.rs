//! Local diagnostic events contain event codes and source positions, never
//! library paths, names, listening history, lyric contents or panic payloads.
use crate::i18n::tr;
use anyhow::{Result, ensure};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

const MAX: u64 = 512 * 1024;
pub(crate) const NAMES: [&str; 2] = ["previous.log", "events.log"];
static ACCESS: Mutex<()> = Mutex::new(());
#[derive(Debug, Clone, Copy)]
pub enum Event {
    Start,
    Interrupted,
    ScanComplete,
    SettingsFailed,
    FileOpenFailed,
    DecodeFailed,
    SeekFailed,
    OutputFailed,
    MediaSessionFailed,
    Warning,
    Error,
    Panic,
}

pub fn directory(root: &Path) -> Result<PathBuf> {
    let dir = root.join("logs");
    if !dir.try_exists()? {
        fs::create_dir(&dir)?;
    }
    ensure!(
        !dir.is_symlink()
            && dir.is_dir()
            && dir.canonicalize()?.parent() == Some(&root.canonicalize()?),
        tr("日志目录已重定向")
    );
    Ok(dir)
}
fn files(root: &Path) -> Result<[PathBuf; 2]> {
    let dir = directory(root)?;
    let names = NAMES.map(|name| dir.join(name));
    for path in &names {
        ensure!(
            !path.is_symlink() && (!path.try_exists()? || fs::symlink_metadata(path)?.is_file()),
            tr("日志文件已重定向")
        );
    }
    Ok(names)
}
#[track_caller]
pub fn record(root: &Path, event: Event) {
    let _ = append(root, event, &crate::incident::caller());
}
pub fn panic_at(root: &Path, location: &str) {
    let _ = append(root, Event::Panic, location);
}
fn append(root: &Path, event: Event, location: &str) -> Result<()> {
    let Ok(_guard) = ACCESS.try_lock() else {
        return Ok(());
    };
    let [previous, active] = files(root)?;
    let line = format!(
        "{} v{} {} {} {event:?} {location}\n",
        chrono::Local::now().format("%F %T"),
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    if active
        .metadata()
        .is_ok_and(|m| m.len() + line.len() as u64 > MAX)
    {
        if previous.try_exists()? {
            fs::remove_file(&previous)?;
        }
        fs::rename(&active, previous)?;
    }
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(active)?
        .write_all(line.as_bytes())?;
    Ok(())
}
pub fn clear(root: &Path) -> Result<()> {
    let _guard = ACCESS.lock().unwrap_or_else(|e| e.into_inner());
    for path in files(root)? {
        if path.try_exists()? {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}
pub fn snapshot(root: &Path) -> Result<String> {
    let _guard = ACCESS.lock().unwrap_or_else(|e| e.into_inner());
    let mut data = String::new();
    for path in files(root)? {
        if path.try_exists()? {
            fs::File::open(path)?.take(MAX).read_to_string(&mut data)?;
        }
    }
    Ok(data)
}
pub fn export(root: &Path, dest: &Path) -> Result<()> {
    ensure!(
        dest != root.join(super::database::NAME)
            && dest
                .parent()
                .context(tr("请选择文件位置"))?
                .canonicalize()?
                != directory(root)?.canonicalize()?
            && !dest.is_symlink(),
        tr("请选择日志目录以外的位置")
    );
    let data = snapshot(root)?;
    super::files::save_file(dest, |f| {
        f.write_all(data.as_bytes())?;
        Ok(())
    })
}
use anyhow::Context as _;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotate_export_clear_and_never_follow_foreign_directories() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let dir = directory(root)?;
        fs::write(dir.join("events.log"), vec![b'a'; MAX as usize])?;
        fs::write(dir.join("keep.log"), "unrelated")?;
        append(root, Event::Panic, "view.rs:123")?;
        assert_eq!(fs::metadata(dir.join("previous.log"))?.len(), MAX);
        let dest = root.join("report.txt");
        export(root, &dest)?;
        let report = fs::read_to_string(&dest)?;
        assert!(report.contains("Panic view.rs:123") && !report.contains("unrelated"));
        assert!(export(root, &dir.join("events.log")).is_err());
        record(root, Event::Warning);
        let rows = snapshot(root)?;
        assert!(rows.contains("Warning diagnostics.rs:"));
        assert!(!rows.contains(env!("CARGO_MANIFEST_DIR")));
        clear(root)?;
        assert!(snapshot(root)?.is_empty() && dir.join("keep.log").exists());
        fs::create_dir(dir.join("events.log"))?;
        assert!(clear(root).is_err());
        Ok(())
    }
}
