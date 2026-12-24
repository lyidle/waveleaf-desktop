//! Distribution packages install a read-only binary. Mutable state belongs to the user.
use crate::{i18n::tr, storage};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[path = "files.rs"]
pub(crate) mod files;

pub const RECEIPT: &str = ".waveleaf-install.json";

pub fn installed_here() -> bool {
    // No application-owned uninstall wizard. System packages belong to the package manager.
    false
}
