use super::*;
use crate::domain::catalog::{self, Rule};

#[derive(Default)]
pub(in crate::ui) struct Group {
    pub key: String,
    pub name: String,
    pub artist: String,
    pub items: Vec<usize>,
    pub millis: u64,
    pub(super) latest: u64,
    pub(super) year: u16,
    query: String,
}
impl Group {
    fn push(&mut self, index: usize, t: &Track) {
        self.items.push(index);
        self.latest = self.latest.max(t.tags.added);
        self.year = self.year.max(t.tags.year);
        self.millis = self.millis.saturating_add(t.tags.millis);
    }
}
pub(in crate::ui) fn artists(t: &Track) -> Vec<&str> {
    // Never split e.g. AC/DC. Delimiters with spaces are intentional here.
    let mut names = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for artist in t
        .tags
        .artist
        .split(['、', ';', '；', '\0'])
        .flat_map(|s| s.split(" / "))
        .flat_map(|s| s.split(" feat. "))
    {
        let artist = artist.trim();
        if !artist.is_empty() && seen.insert(artist.to_lowercase()) {
            names.push(artist);
        }
    }
    if names.is_empty() {
        names.push("");
    }
    names
}
pub(super) fn album_artist(t: &Track) -> &str {
    if t.tags.album.is_empty() {
        // All untagged tracks remain accessible in one unnamed collection.
        ""
    } else if t.tags.album_artist.is_empty() {
        &t.tags.artist
    } else {
        &t.tags.album_artist
    }
}
pub(in crate::ui) fn album_id(t: &Track) -> String {
    format!(
        "{}\u{1f}{}",
        t.tags.album.to_lowercase(),
        album_artist(t).to_lowercase()
    )
}
impl Scope {
    pub fn can_unlist(self) -> bool {
        matches!(self, Self::Favorites | Self::Recent | Self::Playlist(_))
    }
    pub fn group_list(self) -> bool {
        matches!(self, Self::Artists | Self::Albums)
    }
    pub fn parent(self) -> Self {
        match self {
            Self::Artist(_) => Self::Artists,
            Self::Album(_) => Self::Albums,
            _ => self,
        }
    }
}
impl Library {
    pub fn group(&self) -> Option<&Group> {
        match self.scope {
            Scope::Artist(k) => self.artists.get(k),
            Scope::Album(k) => self.albums.get(k),
            _ => None,
        }
    }
    pub fn groups(&self) -> &[Group] {
        if self.scope == Scope::Artists {
            &self.artists
        } else {
            &self.albums
        }
    }
    pub fn key(&self, c: &Config) -> String {
        match self.scope {
            Scope::Folder(k) => c
                .roots
                .get(k)
                .map(|p| catalog::scoped_path("folder", p))
                .unwrap_or_default(),
            Scope::Playlist(k) => c
                .catalog
                .playlists
                .get(k)
                .map(|p| p.key())
                .unwrap_or_default(),
            Scope::Artist(_) => format!(
                "artist:{}",
                self.group().map(|g| g.key.as_str()).unwrap_or("")
            ),
            Scope::Album(_) => format!(
                "album:{}",
                self.group().map(|g| g.key.as_str()).unwrap_or("")
            ),
            s => format!("{s:?}"),
        }
    }
    pub fn load_rule(&mut self, c: &Config) {
        let Rule { sort, descending } = sorting::rule(self.scope, c, &self.key(c));
        self.sort = sort;
        self.desc = descending;
    }
    // A card plays the same order as opening it and pressing Play all.
    pub fn group_tracks(&self, k: usize, c: &Config) -> Vec<usize> {
        let Some(group) = self.groups().get(k) else {
            return vec![];
        };
        let (scope, key) = if self.scope == Scope::Artists {
            (Scope::Artist(k), format!("artist:{}", group.key))
        } else {
            (Scope::Album(k), format!("album:{}", group.key))
        };
        let mut rows = group.items.clone();
        sorting::sort_tracks(
            &self.tracks,
            &mut rows,
            sorting::rule(scope, c, &key),
            c,
            &key,
        );
        rows
    }
    pub fn rebuild_collections(&mut self) {
        let key = self.group().map(|g| g.key.clone());
        self.artists.clear();
        self.albums.clear();
        self.artist_ids.clear();
        self.album_ids.clear();
        for (idx, t) in self.tracks.iter().enumerate() {
            for name in artists(t) {
                let key = name.to_lowercase();
                let k = *self.artist_ids.entry(key.clone()).or_insert_with(|| {
                    self.artists.push(Group {
                        name: name.into(),
                        query: key.clone(),
                        key,
                        ..Group::default()
                    });
                    self.artists.len() - 1
                });
                self.artists[k].push(idx, t);
            }
            let key = album_id(t);
            let k = *self.album_ids.entry(key.clone()).or_insert_with(|| {
                self.albums.push(Group {
                    name: t.tags.album.clone(),
                    artist: album_artist(t).into(),
                    query: key.clone(),
                    key,
                    ..Group::default()
                });
                self.albums.len() - 1
            });
            self.albums[k].push(idx, t);
        }
        if let Some(key) = key {
            self.scope = match self.scope {
                Scope::Artist(_) => self
                    .artist_ids
                    .get(&key)
                    .map_or(Scope::Artists, |&id| Scope::Artist(id)),
                _ => self
                    .album_ids
                    .get(&key)
                    .map_or(Scope::Albums, |&id| Scope::Album(id)),
            };
        }
    }
    pub(super) fn group_filter(&mut self, c: &Config) {
        let artists = self.scope == Scope::Artists;
        let groups = if artists { &self.artists } else { &self.albums };
        let terms = self.query.split_whitespace().collect::<Vec<_>>();
        self.group_rows = groups
            .iter()
            .enumerate()
            .filter(|(_, g)| terms.iter().all(|q| g.query.contains(q)))
            .map(|(n, _)| n)
            .collect();
        sorting::sort_groups(
            groups,
            &mut self.group_rows,
            Rule {
                sort: self.sort,
                descending: self.desc,
            },
            c,
            artists,
            &self.tracks,
        );
        self.sections = None;
        self.visible.clear();
        self.invalid = 0;
        self.dragging = None;
    }
}
