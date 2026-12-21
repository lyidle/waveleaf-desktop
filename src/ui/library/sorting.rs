//! Sort once per filter change. Reading tags or the filesystem here would make
//! opening a large artist or adding an album to the queue block on disk.
use super::{Config, Group, Scope, Sort, Track, collections::album_artist, index::initial};
use crate::domain::catalog::{self, Rule};
use std::cmp::Reverse;

pub(super) fn rule(scope: Scope, c: &Config, key: &str) -> Rule {
    c.catalog.rules.get(key).copied().unwrap_or(Rule {
        sort: match scope {
            Scope::Artists | Scope::Albums => Sort::Title,
            Scope::Artist(_) => Sort::Album,
            Scope::Album(_) => Sort::TrackNumber,
            _ => Sort::Folder,
        },
        descending: false,
    })
}

// Keep untitled/undated items below the known values in either direction.
// Reverse only the requested key, not the sequence of tracks within an album.
fn ordered<K: Ord, T: Ord>(rows: &mut [usize], desc: bool, key: impl Fn(usize) -> (bool, K, T)) {
    if desc {
        rows.sort_by_cached_key(|&id| {
            let (unknown, value, tie) = key(id);
            (unknown, Reverse(value), tie)
        });
    } else {
        rows.sort_by_cached_key(|&id| key(id));
    }
}
fn letter(name: &str) -> (usize, String) {
    (initial(name), name.to_lowercase())
}

fn sequence(t: &Track) -> (bool, u32, u32) {
    (t.tags.number == 0, t.tags.disc.max(1), t.tags.number)
}

pub(super) fn titles(tracks: &[Track], rows: &mut [usize], desc: bool) {
    ordered(rows, desc, |id| {
        let title = &tracks[id].tags.title;
        (title.is_empty(), letter(title), ())
    })
}

pub(super) fn sort_tracks(tracks: &[Track], rows: &mut [usize], rule: Rule, c: &Config, key: &str) {
    let desc = rule.descending;
    match rule.sort {
        Sort::Folder => {}
        Sort::Custom => {
            if let Some(order) = c.catalog.orders.get(key) {
                catalog::order(rows, order.iter(), |id| &tracks[id].path);
            }
        }
        Sort::Title => titles(tracks, rows, desc),
        Sort::Artist => ordered(rows, desc, |id| {
            let t = &tracks[id];
            (
                initial(&t.tags.artist) == initial(""),
                letter(&t.tags.artist),
                (
                    t.tags.album.is_empty(),
                    letter(&t.tags.album),
                    album_artist(t).to_lowercase(),
                    sequence(t),
                ),
            )
        }),
        Sort::Album => ordered(rows, desc, |id| {
            let t = &tracks[id];
            (
                initial(&t.tags.album) == initial(""),
                (letter(&t.tags.album), album_artist(t).to_lowercase()),
                sequence(t),
            )
        }),
        Sort::TrackNumber => ordered(rows, desc, |id| {
            let (unknown, disc, track) = sequence(&tracks[id]);
            (unknown, (disc, track), ())
        }),
        Sort::FolderTitle => ordered(rows, desc, |id| {
            let t = &tracks[id];
            (false, (t.path.parent(), letter(&t.tags.title)), ())
        }),
        Sort::FileName => ordered(rows, desc, |id| {
            let name = tracks[id]
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            (name.is_empty(), letter(&name), ())
        }),
        Sort::Added | Sort::Modified | Sort::Year | Sort::Duration | Sort::Size | Sort::Plays => {
            ordered(rows, desc, |id| {
                let t = &tracks[id];
                let n = match rule.sort {
                    Sort::Added => t.tags.added,
                    Sort::Modified => t.modified,
                    Sort::Year => u64::from(t.tags.year),
                    Sort::Duration => t.tags.millis,
                    Sort::Size => t.size,
                    Sort::Plays => c.listening.plays(&t.path),
                    _ => unreachable!(),
                };
                (n == 0 && rule.sort != Sort::Plays, n, ())
            })
        }
        Sort::Count => {}
    }
}

pub(super) fn sort_groups(
    groups: &[Group],
    rows: &mut [usize],
    rule: Rule,
    c: &Config,
    artists: bool,
    tracks: &[Track],
) {
    let desc = rule.descending;
    match rule.sort {
        Sort::Custom => {
            let existing = if artists {
                &c.catalog.artists
            } else {
                &c.catalog.albums
            };
            catalog::order(rows, existing.iter(), |n| &groups[n].key);
        }
        Sort::Artist => ordered(rows, desc, |n| {
            let g = &groups[n];
            (g.artist.is_empty(), letter(&g.artist), &g.key)
        }),
        Sort::Year | Sort::Duration | Sort::Added | Sort::Count | Sort::Plays => {
            ordered(rows, desc, |n| {
                let g = &groups[n];
                let value = match rule.sort {
                    Sort::Year => u64::from(g.year),
                    Sort::Duration => g.millis,
                    Sort::Added => g.latest,
                    Sort::Count => g.items.len() as u64,
                    Sort::Plays => g.items.iter().fold(0u64, |total, &id| {
                        total.saturating_add(c.listening.plays(&tracks[id].path))
                    }),
                    _ => unreachable!(),
                };
                (value == 0 && rule.sort != Sort::Plays, value, &g.key)
            })
        }
        _ => ordered(rows, desc, |n| {
            let g = &groups[n];
            (g.name.is_empty(), (initial(&g.name), &g.key), ())
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::library::Tags;
    fn fixtures() -> Vec<Track> {
        [
            ("A", 2, 1, 2016),
            ("A", 1, 8, 2016),
            ("B", 0, 1, 2025),
            ("A", 0, 2, 2016),
            ("A", 0, 0, 0),
        ]
        .into_iter()
        .enumerate()
        .map(|(id, (album, disc, number, year))| Track {
            path: format!("folder/{id}.flac").into(),
            size: id as u64 + 1,
            modified: 1,
            tags: Tags {
                artist: "Stella".into(),
                album: album.into(),
                disc,
                number,
                year,
                ..Default::default()
            },
            search: String::new(),
        })
        .collect()
    }
    fn sorted(sort: Sort, descending: bool) -> Vec<usize> {
        let tracks = fixtures();
        let mut c = Config::default();
        std::sync::Arc::make_mut(&mut c.listening).add(&tracks[3].path, 60000, true);
        let mut rows = (0..tracks.len()).collect::<Vec<_>>();
        sort_tracks(&tracks, &mut rows, Rule { sort, descending }, &c, "All");
        rows
    }
    #[test]
    fn album_direction_does_not_reverse_its_disc_or_track_sequence() {
        assert_eq!(sorted(Sort::Album, false), [3, 1, 0, 4, 2]);
        assert_eq!(sorted(Sort::Artist, true), [3, 1, 0, 4, 2]);
        assert_eq!(sorted(Sort::Album, true), [2, 3, 1, 0, 4]);
        assert_eq!(sorted(Sort::Year, true), [2, 0, 1, 3, 4]);
        assert_eq!(sorted(Sort::Year, false), [0, 1, 3, 2, 4]);
        assert_eq!(sorted(Sort::Plays, true), [3, 0, 1, 2, 4]);
        assert_eq!(sorted(Sort::Size, true), [4, 3, 2, 1, 0]);
        assert_eq!(sorted(Sort::FileName, false), [0, 1, 2, 3, 4]);
    }
    #[test]
    fn album_detail_and_custom_order_are_isolated_per_collection() {
        let tracks = fixtures();
        let mut c = Config::default();
        let mut rows = vec![0, 1, 3, 4];
        let defaults = rule(Scope::Album(0), &c, "album:a");
        sort_tracks(&tracks, &mut rows, defaults, &c, "album:a");
        assert_eq!(rows, [3, 1, 0, 4]);
        sort_tracks(
            &tracks,
            &mut rows,
            Rule {
                descending: true,
                ..defaults
            },
            &c,
            "album:a",
        );
        assert_eq!(rows, [0, 1, 3, 4]);
        c.catalog.rules.insert(
            "album:a".into(),
            Rule {
                sort: Sort::Custom,
                descending: false,
            },
        );
        c.catalog.orders.insert(
            "album:a".into(),
            vec![tracks[4].path.clone(), tracks[1].path.clone()],
        );
        sort_tracks(
            &tracks,
            &mut rows,
            rule(Scope::Album(0), &c, "album:a"),
            &c,
            "album:a",
        );
        assert_eq!(rows, [4, 1, 0, 3]);
        assert_eq!(rule(Scope::Album(1), &c, "album:b"), defaults);
        assert_eq!(
            rule(Scope::Artist(0), &c, "artist:stella").sort,
            Sort::Album
        );
    }
}
