#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod audio;
mod domain;
mod i18n;
mod incident;
#[cfg_attr(target_os = "linux", path = "installer/linux.rs")]
mod installer;
#[cfg(target_os = "linux")]
mod linux;
mod native_report;
mod packed;
mod platform;
mod storage;
mod ui;

use anyhow::Result;
use std::{env, process::ExitCode};
fn startup_error(e: &anyhow::Error) {
    eprintln!("{e:#}");
    if !incident::silent() {
        native_report::show(
            i18n::tr(ui::NAME),
            &i18n::user_error(e),
            i18n::tr("关闭窗口"),
        );
    }
}
// AppKit can terminate from inside the event loop. Report startup failure
// before leaving it so a launcher gets a non-zero status in either mode.
fn startup_failed(error: anyhow::Error) -> ! {
    startup_error(&error);
    std::process::exit(1)
}

fn check_window<T: 'static>(opening: gpui_kit::Task<Result<T>>, cx: &mut gpui_kit::App) {
    cx.spawn(async move |_| {
        if let Err(error) = opening.await {
            startup_failed(error);
        }
    })
    .detach();
}

fn start() -> Result<()> {
    i18n::Language::System.activate();
    if incident::init() {
        return Ok(());
    }
    #[cfg(any(not(target_os = "linux"), all(debug_assertions, feature = "qa")))]
    let has = |arg: &str| env::args_os().skip(1).any(|v| v == arg);
    #[cfg(all(debug_assertions, feature = "qa"))]
    if has("--snapshots") {
        return ui::qa::screens();
    }
    #[cfg(all(debug_assertions, feature = "qa"))]
    #[cfg(not(target_os = "linux"))]
    if has("--snap-setup") {
        return installer::show(false);
    }
    #[cfg(windows)]
    if has("--login-early") {
        platform::login::restore_priority();
    }
    #[cfg(not(target_os = "linux"))]
    if has("--uninstall") {
        return installer::show(true);
    }
    #[cfg(not(target_os = "linux"))]
    if has("--install") {
        return installer::show(false);
    }
    let (db, mut cfg) = storage::Store::open(storage::data_dir()?)?;
    cfg.language.activate();
    let mut changed = false;
    for path in env::args_os()
        .skip(1)
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_dir())
    {
        changed |= cfg.add_root(&path)?;
    }
    if changed {
        db.save(&cfg)?;
    }
    ui::run(db, cfg);
    Ok(())
}
fn startup_status(result: Result<()>, report: impl FnOnce(&anyhow::Error)) -> ExitCode {
    if let Err(error) = result {
        report(&error);
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
fn main() -> ExitCode {
    startup_status(start(), startup_error)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_failure_reaches_the_launcher_without_opening_a_test_window() {
        let mut message = String::new();
        let status = startup_status(Err(anyhow::anyhow!("window error")), |e| {
            message = e.to_string()
        });
        assert_eq!(status, ExitCode::FAILURE);
        assert_eq!(message, "window error");
        assert_eq!(
            startup_status(Ok(()), |_| unreachable!()),
            ExitCode::SUCCESS
        );
    }
}
