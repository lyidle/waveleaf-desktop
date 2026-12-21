//! User-owned library organization. Rebuilding the tag index must not erase it.
use crate::i18n::tr;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    hash::Hash,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    #[default]
    Folder,
    Title,
    Artist,
    Album,
    Duration,
    Added,
    Modified,
    Custom,
    Count,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub sort: Sort,
    pub descending: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Playlist {
    pub name: String,
    pub tracks: Vec<PathBuf>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub playlists: Vec<Playlist>,
    pub excluded: BTreeSet<PathBuf>,
    pub rules: BTreeMap<String, Rule>,
    pub orders: BTreeMap<String, Vec<PathBuf>>,
    pub artists: Vec<String>,
    pub albums: Vec<String>,
}
fn unique<T: Eq + Hash>(v: &[T]) -> bool {
    let mut seen = HashSet::with_capacity(v.len());
    v.iter().all(|t| seen.insert(t))
}
impl Catalog {
    pub fn validate(&self) -> Result<()> {
        let valid = |paths: &[PathBuf]| paths.iter().all(|p| p.is_absolute()) && unique(paths);
        let mut seen = HashSet::new();
        ensure!(
            self.playlists.iter().all(|p| valid_name(&p.name)
                && seen.insert(p.name.to_lowercase())
                && valid(&p.tracks))
                && self.excluded.iter().all(|p| p.is_absolute())
                && self.orders.values().all(|p| valid(p))
                && unique(&self.artists)
                && unique(&self.albums),
            tr("歌单或排序数据无效")
        );
        Ok(())
    }
    pub fn create(&mut self, name: &str, paths: Vec<PathBuf>) -> Result<usize> {
        let name = name.trim();
        ensure!(valid_name(name), tr("歌单名需为 1–80 个字符"));
        ensure!(
            !self
                .playlists
                .iter()
                .any(|p| p.name.to_lowercase() == name.to_lowercase()),
            tr("歌单名已存在")
        );
        let idx = self.playlists.len();
        self.playlists.push(Playlist {
            name: name.into(),
            tracks: Vec::new(),
        });
        self.playlists[idx].append(paths);
        Ok(idx)
    }
    pub fn forget(&mut self, paths: &HashSet<PathBuf>) {
        for list in self
            .orders
            .values_mut()
            .chain(self.playlists.iter_mut().map(|p| &mut p.tracks))
        {
            list.retain(|p| !paths.contains(p));
        }
        self.excluded.retain(|p| !paths.contains(p));
    }
    pub fn relocate(&mut self, changes: &HashMap<PathBuf, PathBuf>) {
        for list in self
            .orders
            .values_mut()
            .chain(self.playlists.iter_mut().map(|p| &mut p.tracks))
        {
            remap(list, changes);
        }
        self.excluded.retain(|p| !changes.contains_key(p));
        for new in changes.values() {
            self.excluded.remove(new);
        }
    }
}
pub fn remap(list: &mut Vec<PathBuf>, changes: &HashMap<PathBuf, PathBuf>) {
    let mut seen = HashSet::new();
    list.retain_mut(|p| {
        if let Some(new) = changes.get(p) {
            p.clone_from(new);
        }
        seen.insert(p.clone())
    });
}
fn valid_name(s: &str) -> bool {
    !s.trim().is_empty()
        && s == s.trim()
        && s.chars().count() <= 80
        && !s.chars().any(char::is_control)
}
impl Playlist {
    pub fn append(&mut self, paths: Vec<PathBuf>) {
        let mut seen: HashSet<_> = self.tracks.iter().cloned().collect();
        self.tracks
            .extend(paths.into_iter().filter(|p| seen.insert(p.clone())));
    }
    pub fn key(&self) -> String {
        format!("playlist:{}", self.name)
    }
}
pub fn order<'a, T: Eq + Hash + ?Sized + 'a>(
    rows: &mut [usize],
    existing: impl Iterator<Item = &'a T>,
    key: impl Fn(usize) -> &'a T,
) {
    let rank: HashMap<_, _> = existing.enumerate().map(|(k, name)| (name, k)).collect();
    rows.sort_by_key(|&id| rank.get(key(id)).copied().unwrap_or(usize::MAX));
}
/// Move between visible neighbours without losing filtered or temporarily
/// unavailable entries. The caller supplies the complete order on first use.
pub fn reorder<T: Clone + Eq + Hash>(
    saved: &mut Vec<T>,
    all: impl Iterator<Item = T>,
    from: &T,
    to: &T,
    after: bool,
) {
    if from == to {
        return;
    }
    let mut seen: HashSet<_> = saved.iter().cloned().collect();
    saved.extend(all.filter(|p| seen.insert(p.clone())));
    if !seen.contains(from) || !seen.contains(to) {
        return;
    }
    saved.retain(|p| p != from);
    let dest = saved.iter().position(|p| p == to).unwrap() + usize::from(after);
    saved.insert(dest, from.clone());
}
pub fn scoped_path(prefix: &str, path: &Path) -> String {
    format!("{prefix}:{}", path.display())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_order_keeps_hidden_entries_and_new_arrivals() {
        let mut items = vec![1, 2, 3, 4];
        reorder(&mut items, 1..=5, &1, &4, true);
        assert_eq!(items, [2, 3, 4, 1, 5]);
        reorder(&mut items, 1..=5, &4, &2, false);
        assert_eq!(items, [4, 2, 3, 1, 5]);
    }
    #[test]
    fn playlist_append_and_move_are_idempotent() {
        let root = std::env::current_dir().unwrap();
        let (a, b) = (root.join("one.wav"), root.join("two.wav"));
        let mut c = Catalog::default();
        let id = c
            .create("list", vec![a.clone(), a.clone(), b.clone()])
            .unwrap();
        assert!(c.create("List", vec![]).is_err());
        assert_eq!(c.playlists[id].tracks.len(), 2);
        c.relocate(&HashMap::from([(a, b.clone())]));
        c.validate().unwrap();
        assert_eq!(c.playlists[id].tracks, [b]);
    }
}
