//! Setup saves preferences using the same exclusive lock as the player.
//! Nothing is created inside the selected music folder.
use super::*;
use crate::i18n::Language;
use crate::platform::login::{self, Login};
use gpui_kit::BackgroundExecutor;

#[derive(Clone, Default)]
pub(super) struct Choices {
    pub login: Login,
    // None preserves the existing language. Choosing System explicitly resets it.
    pub language: Option<Language>,
    pub music: Option<PathBuf>,
}
#[derive(Default)]
pub(super) struct Summary {
    pub settings_error: Option<String>,
}
impl Choices {
    fn save_with(
        &self,
        spec: &Install,
        mut apply: impl FnMut(&Path, Login, Login) -> Result<()>,
    ) -> Result<()> {
        let data = spec.data_dir()?;
        if self.login == Login::Off
            && self.language.unwrap_or_default() == Language::System
            && self.music.is_none()
            && storage::entry(&data.join("settings.json"))?.is_none()
        {
            return Ok(());
        }
        let (store, mut cfg) = storage::Store::open(data)?;
        let mut changed = false;
        if let Some(language) = self.language
            && language != cfg.language
        {
            cfg.language = language;
            changed = true;
        }
        if let Some(path) = &self.music {
            changed |= cfg.add_root(path)?;
        }
        let exe = executable(&spec.dir);
        // Uninstall removes the OS entry but keeps the profile. A saved mode
        // is not evidence that this newly installed program is registered.
        if cfg.login_for(&exe) != self.login {
            cfg.set_login(&exe, self.login);
            changed = true;
        }
        if self.login != Login::Off {
            apply(&exe, Login::Off, self.login)?;
        }
        if changed && let Err(error) = store.save(&cfg) {
            if self.login != Login::Off {
                apply(&exe, self.login, Login::Off).context(tr("恢复原登录项失败"))?;
            }
            return Err(error);
        }
        Ok(())
    }
    pub async fn apply(&self, spec: &Install, pool: &BackgroundExecutor) -> Summary {
        let options = self.clone();
        let install = spec.clone();
        let result = pool
            .spawn(async move { options.save_with(&install, login::apply) })
            .await;
        Summary {
            settings_error: result
                .err()
                .map(|e| tf("无法保存安装选项 · {0}", &[&crate::i18n::user_error(&e)])),
        }
    }
}

// A change on the completion page must not replay any installation actions.
pub(super) fn save_language(spec: &Install, language: Language) -> Result<()> {
    ensure!(
        Receipt::read(&spec.dir)?.spec == *spec,
        tr("安装记录不可用")
    );
    let locations = cleanup::locations(spec)?;
    let (store, mut cfg) = storage::Store::open(locations.active)?;
    if cfg.language != language {
        cfg.language = language;
        store.save(&cfg)?;
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn installed_login(data: &Path, exe: &Path) -> Login {
    storage::Store::read_settings(data)
        .ok()
        .flatten()
        .map_or(Login::Off, |cfg| cfg.login_for(exe))
}

// Use the installed preference when removing the app. An unreadable or
// missing profile should never block uninstallation or be overwritten.
pub(super) fn installed_language(spec: &Install) -> Option<Language> {
    #[derive(Deserialize)]
    struct Preference {
        language: Language,
    }
    let path = spec.data_dir().ok()?.join("settings.json");
    let info = fs::symlink_metadata(&path).ok()?;
    if !info.is_file() || info.len() >= 16 * 1024 * 1024 {
        return None;
    }
    Some(
        serde_json::from_slice::<Preference>(&fs::read(path).ok()?)
            .ok()?
            .language,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn test_spec(parent: &Path) -> Install {
        Install {
            dir: parent.join("Waveleaf"),
            data: Some(parent.join("data")),
            desktop: false,
            menu: false,
        }
    }

    #[test]
    fn reinstall_registers_explicit_login_even_when_the_profile_already_records_it() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let spec = test_spec(tmp.path());
        let exe = executable(&spec.dir);
        for mode in [Login::Normal, Login::Priority] {
            let (store, mut cfg) = storage::Store::open(spec.data_dir()?)?;
            cfg.language = Language::Japanese;
            cfg.set_login(&exe, mode);
            store.save(&cfg)?;
            drop(store);
            let mut calls = vec![];
            let choices = Choices {
                login: mode,
                ..Default::default()
            };
            choices.save_with(&spec, |path, previous, next| {
                assert_eq!(path, exe);
                calls.push((previous, next));
                Ok(())
            })?;
            assert_eq!(calls, [(Login::Off, mode)]);
            assert_eq!(installed_login(&spec.data_dir()?, &exe), mode);
            Choices::default().save_with(&spec, |_, _, _| unreachable!())?;
            assert_eq!(installed_login(&spec.data_dir()?, &exe), Login::Off);
            assert_eq!(installed_language(&spec), Some(Language::Japanese));
        }
        let reset = Choices {
            language: Some(Language::System),
            ..Default::default()
        };
        reset.save_with(&spec, |_, _, _| unreachable!())?;
        assert_eq!(installed_language(&spec), Some(Language::System));
        Ok(())
    }

    #[test]
    fn install_preference_failures_do_not_leave_a_new_login() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let spec = test_spec(tmp.path());
        let prefs = Choices {
            login: Login::Priority,
            ..Default::default()
        };
        let path = spec.data_dir()?.join("settings.json");
        assert!(
            prefs
                .save_with(&spec, |_, _, _| anyhow::bail!("registration failed"))
                .is_err()
        );
        assert!(!path.exists());
        let mut calls = vec![];
        let result = prefs.save_with(&spec, |_, from, to| {
            calls.push((from, to));
            if to == Login::Priority {
                fs::create_dir(&path)?;
            }
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(
            calls,
            [(Login::Off, Login::Priority), (Login::Priority, Login::Off)]
        );
        assert!(path.is_dir());
        Ok(())
    }

    #[test]
    fn default_install_does_not_overwrite_another_copys_preferences() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let spec = test_spec(tmp.path());
        let (store, mut cfg) = storage::Store::open(spec.data_dir()?)?;
        cfg.set_login(&executable(&tmp.path().join("other")), Login::Normal);
        cfg.language = Language::English;
        store.save(&cfg)?;
        let file = store.root.join("settings.json");
        let before = fs::read(&file)?;
        drop(store);
        Choices::default().save_with(&spec, |_, _, _| unreachable!())?;
        assert_eq!(before, fs::read(file)?);
        Ok(())
    }

    #[test]
    fn setup_preferences_are_optional_and_never_touch_music() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let spec = test_spec(tmp.path());
        Choices::default().save_with(&spec, |_, _, _| unreachable!())?;
        assert!(!spec.data_dir()?.exists());
        let dir = tmp.path().join("music");
        fs::create_dir(&dir)?;
        let prefs = Choices {
            language: Some(Language::Japanese),
            login: Default::default(),
            music: Some(dir.clone()),
        };
        prefs.save_with(&spec, |_, _, _| unreachable!())?;
        prefs.save_with(&spec, |_, _, _| unreachable!())?;
        assert_eq!(installed_language(&spec), Some(Language::Japanese));
        let (_, cfg) = storage::Store::open(spec.data_dir()?)?;
        assert_eq!(cfg.login, crate::platform::login::Login::Off);
        assert_eq!(cfg.roots, vec![storage::normal_path(&dir)?]);
        assert_eq!(fs::read_dir(dir)?.count(), 0);
        Ok(())
    }
}
