use super::color::Tuning;
use crate::i18n::tr;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs, path::Path};

const SCHEMA: &str = "desktop.colors/1";
const MAX_FILE: u64 = 512 * 1024;
pub const GROUPS: [&str; 4] = ["经典", "莫奈", "Catppuccin", "自定义"];
pub use super::tones::{DEFAULT, PRESETS, Preset};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Scheme {
    pub name: String,
    pub color: u32,
    pub tune: Tuning,
}
pub fn original(name: &str) -> Option<Preset> {
    PRESETS.iter().find(|p| p.name == name).copied()
}
impl Preset {
    pub fn scheme(self) -> Scheme {
        Scheme {
            name: self.name.into(),
            color: self.seed,
            tune: Default::default(),
        }
    }
}
impl Scheme {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.name.is_empty()
                && self.name == self.name.trim()
                && self.name.chars().count() <= 36
                && !self.name.chars().any(char::is_control),
            tr("请输入 1–36 个字符的配色名称")
        );
        ensure!(
            self.color <= 0xffffff
                && self
                    .tune
                    .overrides
                    .iter()
                    .flatten()
                    .flatten()
                    .all(|&v| v <= 0xffffff)
                && self.tune.tone <= 3
                && self.tune.format <= 2
                && (-100..=100).contains(&self.tune.contrast),
            tr("颜色或调色参数无效")
        );
        Ok(())
    }
    pub fn sample(&self) -> [u32; 3] {
        if let Some(p) = original(&self.name)
            && p.seed == self.color
            && self.tune.tone == 0
            && !self.tune.flip
            && self.tune.overrides.iter().flatten().all(Option::is_none)
        {
            return p.sample;
        }
        let p = super::tones::Surface::new(self.color, self.tune, None, false);
        [p.text, p.accent, p.tint]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    pub active: String,
    saved: Vec<Scheme>,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            active: DEFAULT.into(),
            saved: vec![],
        }
    }
}
impl Library {
    pub fn get(&self, name: &str) -> Option<Scheme> {
        self.saved
            .iter()
            .find(|s| s.name == name)
            .cloned()
            .or_else(|| original(name).map(Preset::scheme))
    }
    pub fn active(&self) -> Scheme {
        self.get(&self.active).expect("validated scheme")
    }
    pub fn items(&self) -> Vec<Scheme> {
        PRESETS
            .iter()
            .map(|p| self.get(p.name).unwrap())
            .chain(
                self.saved
                    .iter()
                    .filter(|s| original(&s.name).is_none())
                    .cloned(),
            )
            .collect()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(self.saved.len() <= 200, tr("最多可保存 200 项配色设置"));
        let mut names = HashSet::new();
        for scheme in &self.saved {
            scheme.validate()?;
            ensure!(
                names.insert(scheme.name.to_lowercase())
                    && !PRESETS
                        .iter()
                        .any(|p| p.name.to_lowercase() == scheme.name.to_lowercase()
                            && p.name != scheme.name),
                tr("配色名称重复")
            );
        }
        ensure!(self.get(&self.active).is_some(), tr("找不到当前配色"));
        Ok(())
    }
    pub fn save(&mut self, previous: &str, value: Scheme) -> Result<()> {
        value.validate()?;
        ensure!(
            previous.is_empty() || self.get(previous).is_some(),
            tr("配色已移除")
        );
        ensure!(
            original(previous).is_none() || previous == value.name,
            tr("预设配色不能改名")
        );
        ensure!(
            previous == value.name || self.get(&value.name).is_none(),
            tr("名称已被使用，请更换名称")
        );
        let mut next = self.clone();
        next.saved.retain(|s| s.name != previous);
        next.active = value.name.clone();
        if original(&value.name).is_none_or(|p| p.scheme() != value) {
            next.saved.push(value);
        }
        next.validate()?;
        *self = next;
        Ok(())
    }
    pub fn remove(&mut self, name: &str) -> Result<()> {
        ensure!(original(name).is_none(), tr("预设配色只能重置"));
        self.saved.retain(|s| s.name != name);
        if self.active == name {
            self.active = DEFAULT.into();
        }
        self.validate()
    }
    pub fn unique(&self, name: &str) -> String {
        let names = self
            .items()
            .iter()
            .map(|s| s.name.to_lowercase())
            .collect::<HashSet<_>>();
        if !names.contains(&name.to_lowercase()) {
            return name.to_string();
        }
        let prefix = name.chars().take(30).collect::<String>();
        (2..)
            .map(|k| format!("{prefix} {k}"))
            .find(|n| !names.contains(&n.to_lowercase()))
            .unwrap()
    }
    pub fn import(&mut self, src: &Path) -> Result<usize> {
        use std::io::Read;
        let mut bytes = Vec::new();
        let input = fs::File::open(src)?;
        ensure!(input.metadata()?.is_file(), tr("不支持的配色文件"));
        input.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() as u64 <= MAX_FILE,
            tr("配色文件不能超过 512 KB")
        );
        let file: Exchange = serde_json::from_slice(&bytes).context(tr("请选择配色 JSON 文件"))?;
        ensure!(
            file.schema == SCHEMA && (1..=200 + PRESETS.len()).contains(&file.schemes.len()),
            tr("不支持的配色文件")
        );
        let mut updated = self.clone();
        let mut count = 0;
        for mut s in file.schemes {
            s.validate()?;
            if updated.get(&s.name).is_some_and(|v| v == s) {
                continue;
            }
            s.name = updated.unique(&s.name);
            updated.saved.push(s);
            count += 1;
        }
        updated.validate()?;
        *self = updated;
        Ok(count)
    }
    pub fn export(&self, name: Option<&str>, dest: &Path) -> Result<()> {
        use std::io::Write;
        ensure!(
            dest.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("json")),
            tr("请选择配色 JSON 文件")
        );
        let schemes = match name {
            None => self.items(),
            Some(n) => vec![self.get(n).context("配色已不存在")?],
        };
        let file = Exchange {
            schema: SCHEMA.into(),
            schemes,
        };
        let body = serde_json::to_vec_pretty(&file)?;
        crate::storage::files::save_file(dest, |out| {
            out.write_all(&body)?;
            Ok(())
        })
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Exchange {
    schema: String,
    schemes: Vec<Scheme>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presets_can_be_edited_reset_and_never_deleted() -> Result<()> {
        let mut lib = Library::default();
        let mut totals = [0; 3];
        for p in PRESETS {
            totals[p.group] += 1;
            let mut value = p.scheme();
            value.tune.flip = true;
            lib.save(p.name, value.clone())?;
            assert_eq!(lib.active(), value);
            assert!(lib.remove(p.name).is_err());
            lib.save(p.name, p.scheme())?;
            assert_eq!(lib.active().sample(), p.sample);
        }
        assert_eq!(totals, [7, 6, 4]);
        assert!(lib.saved.is_empty());
        Ok(())
    }
    #[test]
    fn shared_palette_preserves_both_modes_and_rejects_incomplete_colors() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let file = tmp.path().join("palette.json");
        let source = serde_json::json!({
            "schema": "desktop.colors/1",
            "schemes": [{"name":"Daybreak","color":4592789,"tune":{
                "tone":2,"format":1,"contrast":17,"flip":true,
                "overrides":[[null,123,null,null,null,null],[null,null,null,null,null,456]]
            }}]
        });
        fs::write(&file, serde_json::to_vec(&source)?)?;
        let mut lib = Library::default();
        assert_eq!(lib.import(&file)?, 1);
        lib.export(Some("Daybreak"), &file)?;
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&fs::read(&file)?)?,
            source
        );
        let unchanged = lib.clone();
        for field in ["tone", "format", "contrast", "flip", "overrides"] {
            let mut broken = source.clone();
            broken["schemes"][0]["tune"]
                .as_object_mut()
                .unwrap()
                .remove(field);
            fs::write(&file, serde_json::to_vec(&broken)?)?;
            assert!(lib.import(&file).is_err());
            assert_eq!(lib, unchanged);
        }
        let mut unknown = source;
        unknown["schemes"][0]["tune"]["unrecognized"] = true.into();
        fs::write(&file, serde_json::to_vec(&unknown)?)?;
        assert!(lib.import(&file).is_err());
        assert_eq!(lib, unchanged);
        Ok(())
    }
    #[test]
    fn file_merge_validates_and_does_not_replace_existing_schemes() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dest = tmp.path().join("one.json");
        let mut lib = Library::default();
        let mut custom = lib.active();
        custom.name = "苔绿".into();
        custom.color = 0x397d56;
        lib.save("", custom.clone())?;
        lib.export(Some("苔绿"), &dest)?;
        assert_eq!(lib.import(&dest)?, 0);
        custom.color = 0x111111;
        lib.save("苔绿", custom.clone())?;
        assert_eq!(lib.import(&dest)?, 1);
        assert_eq!(lib.active(), custom);
        assert_eq!(lib.get("苔绿 2").unwrap().color, 0x397d56);
        let before = lib.clone();
        fs::write(
            &dest,
            r#"{"schema":"desktop.colors/1","schemes":[{"name":"X","color":16777216,"tune":{}}]}"#,
        )?;
        assert!(lib.import(&dest).is_err());
        assert_eq!(lib, before);
        custom.name = "松绿".into();
        lib.save("苔绿", custom)?;
        lib.remove("松绿")?;
        assert_eq!(lib.active, DEFAULT);
        lib.export(None, &dest)?;
        assert_eq!(Library::default().import(&dest)?, 1);
        Ok(())
    }
}
