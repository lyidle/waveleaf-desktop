//! Shared by the signed macOS launchers and the installer. Only these paths
//! may enter an installation or be removed from one.
use crate::i18n::tr;
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub(super) const PLAYER: &str = "Waveleaf.app/Contents/MacOS/Waveleaf";
pub(super) const UNINSTALL: &str = "Uninstall.app/Contents/MacOS/Uninstall";
const INVALID: &str = "应用签名或资源校验失败";

pub(super) fn paths() -> Result<Vec<PathBuf>> {
    let mut resources = vec![
        PathBuf::from("Contents/Info.plist"),
        PathBuf::from("Contents/Resources/Waveleaf.icns"),
        PathBuf::from("Contents/_CodeSignature/CodeResources"),
    ];
    // Mirror mac-resources.mjs. The receipt never supplies paths to delete.
    let mut codes = std::collections::HashSet::new();
    for row in include_str!("../../locales/languages.tsv").lines().skip(1) {
        let tag = row.split('\t').nth(1).context(tr(INVALID))?;
        let code = if tag == "zh-CN" { "zh-Hans" } else { tag };
        let mut parts = code.split('-');
        let language = parts.next().unwrap();
        ensure!(
            (2..=8).contains(&language.len())
                && language.bytes().all(|b| b.is_ascii_alphabetic())
                && parts.all(|part| (1..=8).contains(&part.len())
                    && part.bytes().all(|b| b.is_ascii_alphanumeric()))
                && codes.insert(code.to_ascii_lowercase()),
            tr(INVALID)
        );
        resources.push(format!("Contents/Resources/{code}.lproj/InfoPlist.strings").into());
    }
    ensure!(!codes.is_empty(), tr(INVALID));
    let mut paths = Vec::new();
    for exe in [PLAYER, UNINSTALL] {
        let app = Path::new(exe).ancestors().nth(3).unwrap();
        paths.push(PathBuf::from(exe));
        paths.extend(resources.iter().map(|file| app.join(file)));
    }
    Ok(paths)
}

pub(super) fn directory(path: &Path) -> Result<()> {
    ensure!(
        path.is_absolute() && fs::symlink_metadata(path)?.is_dir() && path.canonicalize()? == path,
        tr(INVALID)
    );
    Ok(())
}

pub(super) fn non_portable(home: &Path) -> Result<()> {
    directory(home)?;
    let data = home.join("data");
    if data.try_exists()? || data.is_symlink() {
        directory(&data)?;
        ensure!(
            fs::symlink_metadata(data.join("portable.flag"))
                .is_err_and(|e| e.kind() == io::ErrorKind::NotFound),
            tr(INVALID)
        );
    }
    Ok(())
}

pub(super) type Identity = (u64, u64);

#[cfg(any(unix, test))]
fn safe_mode(mode: u32, executable: bool) -> bool {
    // No elevated bits or writes by group/others. Preserve owner-only umasks.
    mode & 0o6022 == 0
        && mode & 0o400 != 0
        && if executable {
            mode & 0o100 != 0
        } else {
            mode & 0o111 == 0
        }
}

#[cfg(unix)]
fn identity(file: &fs::File, executable: bool) -> Result<Identity> {
    use std::os::unix::fs::MetadataExt;
    let meta = file.metadata()?;
    ensure!(
        meta.is_file() && meta.nlink() == 1 && safe_mode(meta.mode(), executable),
        tr(INVALID)
    );
    Ok((meta.dev(), meta.ino()))
}

// Exercise the same replacement and hard-link cases on the Windows test host.
#[cfg(all(test, windows))]
fn identity(file: &fs::File, _: bool) -> Result<Identity> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the handle stays open and info is a writable structure of the expected size.
    ensure!(
        unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } != 0
            && info.nNumberOfLinks == 1,
        tr(INVALID)
    );
    Ok((
        info.dwVolumeSerialNumber.into(),
        (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
    ))
}

pub(super) fn open(path: &Path) -> Result<(fs::File, Identity)> {
    ensure!(
        path.is_absolute() && fs::symlink_metadata(path)?.is_file() && path.canonicalize()? == path,
        tr(INVALID)
    );
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let file = options.open(path)?;
    let exe =
        path.ends_with("Contents/MacOS/Waveleaf") || path.ends_with("Contents/MacOS/Uninstall");
    let id = identity(&file, exe)?;
    Ok((file, id))
}

pub(super) struct Inventory {
    pub player: String,
    pub seal: String,
    pub files: Vec<(PathBuf, Identity)>,
}

impl Inventory {
    pub fn read(home: &Path) -> Result<Self> {
        directory(home)?;
        let mut result = Self {
            player: String::new(),
            seal: String::new(),
            files: vec![],
        };
        let mut seal = Sha256::new();
        for relative in paths()? {
            let path = home.join(&relative);
            let (mut file, id) = open(&path)?;
            let mut sha = Sha256::new();
            io::copy(&mut file, &mut sha)?;
            let digest = sha.finalize();
            if relative == Path::new(PLAYER) {
                result.player = format!("{digest:x}");
            }
            // A same-volume rename preserves file numbers. A copied bundle is
            // not the installed instance, even when its bytes are identical.
            seal.update(relative.as_os_str().as_encoded_bytes());
            seal.update(id.1.to_le_bytes());
            seal.update(digest);
            result.files.push((path, id));
        }
        result.seal = format!("{:x}", seal.finalize());
        Ok(result)
    }

    pub fn matches(&self, player: &str, seal: &str) -> bool {
        self.player == player && self.seal == seal
    }
}

#[cfg(target_os = "macos")]
pub(super) fn verify(app: &Path, identifier: &str) -> Result<()> {
    directory(app)?;
    let result = std::process::Command::new("/usr/bin/codesign")
        .args(["--verify", "--strict"])
        .arg(format!("-R=identifier \"{identifier}\""))
        .arg(app)
        .output()?;
    ensure!(result.status.success(), tr(INVALID));
    Ok(())
}

#[cfg(target_os = "macos")]
pub(super) fn verify_pair(home: &Path) -> Result<()> {
    verify(&home.join("Waveleaf.app"), "dev.waveleaf.desktop")?;
    verify(&home.join("Uninstall.app"), "dev.waveleaf.uninstall")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_executables_may_run_and_only_the_owner_may_write() {
        assert!(safe_mode(0o755, true) && safe_mode(0o700, true));
        assert!(safe_mode(0o644, false) && safe_mode(0o600, false));
        for bad in [0o4755, 0o2755, 0o777, 0o775, 0o644, 0o111] {
            assert!(!safe_mode(bad, true));
        }
        assert!(!safe_mode(0o755, false));
    }
}
