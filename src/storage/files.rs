use crate::i18n::tr;
use anyhow::{Context, Result, ensure};
use std::{fs::File, path::Path};

/// Write a complete replacement beside the destination. A failed write never
/// truncates existing preferences or an earlier successful export.
pub fn save_file(dest: &Path, write: impl FnOnce(&mut File) -> Result<()>) -> Result<()> {
    let parent = dest.parent().context(tr("缺少父目录"))?;
    ensure!(!dest.is_symlink(), tr("文件路径已重定向"));
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    write(file.as_file_mut())?;
    file.as_file().sync_all()?;
    file.persist(dest).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn preserves_original_on_write_error() -> anyhow::Result<()> {
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("file");
        std::fs::write(&path, "keep")?;
        assert!(super::save_file(&path, |_| anyhow::bail!("synthetic")).is_err());
        assert_eq!(std::fs::read_to_string(path)?, "keep");
        Ok(())
    }
}
