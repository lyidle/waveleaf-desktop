//! Shared by the Windows and macOS setup launchers.
use std::{
    path::Path,
    process::{Command, ExitCode},
};

pub fn wizard(exe: &Path, folder: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.current_dir(folder).arg("--install");
    cmd
}

// A normal startup error has already been shown by the wizard. Signals,
// panics and loader failures still need a diagnostic from the launcher.
pub fn outcome(code: Option<i32>, unexpected: &'static str) -> anyhow::Result<ExitCode> {
    match code {
        Some(0) => Ok(ExitCode::SUCCESS),
        Some(1) => Ok(ExitCode::FAILURE),
        _ => anyhow::bail!(unexpected),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_launchers_request_setup_explicitly_and_forward_its_status() -> anyhow::Result<()> {
        let tmp = tempfile::tempdir()?;
        for path in ["Waveleaf.exe", "Waveleaf.app/Contents/MacOS/Waveleaf"] {
            let exe = tmp.path().join(path);
            let cmd = wizard(&exe, tmp.path());
            assert_eq!(cmd.get_program(), exe);
            assert_eq!(cmd.get_current_dir(), Some(tmp.path()));
            assert!(cmd.get_args().eq(["--install"]));
        }
        assert_eq!(outcome(Some(0), "unexpected")?, ExitCode::SUCCESS);
        assert_eq!(outcome(Some(1), "unexpected")?, ExitCode::FAILURE);
        for code in [None, Some(101), Some(-1)] {
            assert!(outcome(code, "unexpected").is_err());
        }
        Ok(())
    }
}
