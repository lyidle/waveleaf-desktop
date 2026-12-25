//! A playback order belongs to the view in which playback started.
//! Searching or changing folders does not silently change the next song.
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PlayMode {
    Sequential,
    #[default]
    RepeatAll,
    RepeatOne,
    Shuffle,
}
impl PlayMode {
    pub fn shuffled(self) -> bool {
        self == Self::Shuffle
    }
}

#[derive(Default)]
pub struct Queue {
    tracks: Vec<PathBuf>,
    order: Vec<usize>,
    cursor: usize,
}

impl Queue {
    pub fn new(tracks: Vec<PathBuf>, current: &Path, shuffle: bool) -> Self {
        let mut q = Self {
            tracks,
            ..Default::default()
        };
        let index = q.tracks.iter().position(|x| x == current).unwrap_or(0);
        q.reorder(index, shuffle);
        q
    }
    pub fn shuffle(&mut self, on: bool) {
        let idx = self.order.get(self.cursor).copied().unwrap_or(0);
        self.reorder(idx, on);
    }
    fn reorder(&mut self, index: usize, shuffle: bool) {
        self.order = (0..self.tracks.len()).collect();
        self.cursor = index;
        if shuffle && !self.is_empty() {
            self.order.swap(0, index);
            fastrand::shuffle(&mut self.order[1..]);
            self.cursor = 0;
        }
    }
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
    pub fn len(&self) -> usize {
        self.order.len()
    }
    pub fn cursor(&self) -> usize {
        self.cursor
    }
    pub fn at(&self, n: usize) -> Option<&Path> {
        self.tracks.get(*self.order.get(n)?).map(PathBuf::as_path)
    }
    pub fn select(&mut self, n: usize) -> Option<&Path> {
        if n >= self.len() {
            return None;
        }
        self.cursor = n;
        self.current()
    }
    /// Both orders must lose the entry, otherwise turning shuffle off would
    /// restore it. When the current song goes away, select its successor.
    pub fn remove_at(&mut self, position: usize) -> bool {
        if position >= self.len() {
            return false;
        }
        let removed = self.order.remove(position);
        self.tracks.remove(removed);
        self.cursor -= usize::from(position < self.cursor);
        if self.cursor >= self.len() {
            self.cursor = 0;
        }
        for index in &mut self.order {
            *index -= usize::from(*index > removed);
        }
        true
    }
    pub fn insert(&mut self, paths: Vec<PathBuf>, next: bool) {
        let mut seen = std::collections::HashSet::new();
        let paths: Vec<_> = paths
            .into_iter()
            .filter(|p| Some(p.as_path()) != self.current() && seen.insert(p.clone()))
            .collect();
        if paths.is_empty() {
            return;
        }
        self.retain(|p| !seen.contains(p));
        let at = if next {
            (self.cursor + 1).min(self.len())
        } else {
            self.len()
        };
        let start = self.tracks.len();
        self.tracks.extend(paths);
        self.order.splice(at..at, start..self.tracks.len());
    }
    pub fn move_paths(&mut self, changes: &std::collections::HashMap<PathBuf, PathBuf>) {
        for p in &mut self.tracks {
            if let Some(new) = changes.get(p) {
                p.clone_from(new);
            }
        }
    }
    pub fn current(&self) -> Option<&Path> {
        Some(self.tracks[*self.order.get(self.cursor)?].as_path())
    }
    pub fn step(&mut self, back: bool) -> Option<&Path> {
        let n = self.order.len();
        if n == 0 {
            return None;
        }
        self.cursor = if back {
            (self.cursor + n - 1) % n
        } else {
            (self.cursor + 1) % n
        };
        self.current()
    }
    pub fn advance(
        &mut self,
        back: bool,
        mode: PlayMode,
        playable: impl Fn(&Path) -> bool,
    ) -> Option<&Path> {
        if mode == PlayMode::RepeatOne && self.current().is_some_and(&playable) {
            return self.current();
        }
        if mode == PlayMode::Sequential {
            let target = if back {
                (0..self.cursor)
                    .rev()
                    .find(|&n| self.at(n).is_some_and(&playable))
            } else {
                (self.cursor + 1..self.len()).find(|&n| self.at(n).is_some_and(&playable))
            };
            return self.select(target?);
        }
        for _ in 0..self.order.len() {
            if self.step(back).is_some_and(&playable) {
                return self.current();
            }
        }
        None
    }
    pub fn retain(&mut self, mut exists: impl FnMut(&Path) -> bool) {
        let mut next = Self::default();
        let mut indices = vec![usize::MAX; self.tracks.len()];
        for (idx, path) in std::mem::take(&mut self.tracks).into_iter().enumerate() {
            if exists(&path) {
                indices[idx] = next.tracks.len();
                next.tracks.push(path);
            }
        }
        for (k, &old) in self.order.iter().enumerate() {
            if k == self.cursor {
                next.cursor = next.order.len();
            }
            if indices[old] != usize::MAX {
                next.order.push(indices[old]);
            }
        }
        if next.cursor >= next.order.len() {
            next.cursor = 0;
        }
        *self = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn queue(shuffle: bool) -> Queue {
        Queue::new(
            ["a", "b", "c"].map(PathBuf::from).into(),
            Path::new("b"),
            shuffle,
        )
    }
    #[test]
    fn removing_queue_rows_preserves_the_playing_track_in_both_orders() {
        for shuffle in [true, false] {
            let mut q = queue(shuffle);
            let song = q.select(1).unwrap().to_owned();
            assert!(!q.remove_at(3));
            assert!(q.remove_at(0));
            assert_eq!(q.cursor(), 0);
            assert!(q.remove_at(1));
            q.shuffle(!shuffle);
            assert_eq!(q.len(), 1);
            assert_eq!(q.current(), Some(song.as_path()));
            assert!(q.remove_at(0));
            assert!(q.is_empty());
            assert_eq!(q.current(), None);
            assert!(!q.remove_at(0));
        }
    }
    #[test]
    fn removing_current_advances_then_wraps_without_changing_order() {
        let mut q = queue(false);
        assert!(q.remove_at(1));
        assert_eq!(q.current(), Some(Path::new("c")));
        assert!(q.remove_at(1));
        assert_eq!(q.current(), Some(Path::new("a")));
    }
    #[test]
    fn play_next_and_append_preserve_current_and_unique_order() {
        let mut q = queue(false);
        q.insert(vec!["a".into(), "a".into(), "b".into()], true);
        assert_eq!(q.current(), Some(Path::new("b")));
        assert_eq!(q.step(false), Some(Path::new("a")));
        q.insert(vec!["d".into(), "c".into()], false);
        assert_eq!(q.len(), 4);
        assert_eq!(q.cursor(), 1);
        assert_eq!(q.at(3), Some(Path::new("c")));
        assert_eq!(q.select(2), Some(Path::new("d")));
    }
    #[test]
    fn previous_next_wrap_and_repeat() {
        let mut q = queue(false);
        for (back, expected) in [(true, "a"), (true, "c"), (false, "a"), (false, "b")] {
            assert_eq!(q.step(back), Some(Path::new(expected)));
        }
        assert_eq!(
            q.advance(false, PlayMode::RepeatOne, |_| true),
            Some(Path::new("b"))
        );
        assert_eq!(
            q.advance(false, PlayMode::RepeatAll, |_| true),
            Some(Path::new("c"))
        );
    }
    #[test]
    fn broken_tracks_are_skipped_without_an_endless_loop() {
        let mut q = queue(false);
        assert_eq!(
            q.advance(false, PlayMode::RepeatAll, |p| p != Path::new("c")),
            Some(Path::new("a"))
        );
        assert!(q.advance(true, PlayMode::RepeatAll, |_| false).is_none());
    }
    #[test]
    fn sequential_stops_at_the_last_playable_item_without_wrapping() {
        let mut q = queue(false);
        assert_eq!(q.current(), Some(Path::new("b")));
        assert!(
            q.advance(false, PlayMode::Sequential, |p| p != Path::new("c"))
                .is_none()
        );
        assert_eq!(q.current(), Some(Path::new("b")));
        assert_eq!(
            q.advance(false, PlayMode::Sequential, |_| true),
            Some(Path::new("c"))
        );
        assert!(q.advance(false, PlayMode::Sequential, |_| true).is_none());
        assert_eq!(
            q.advance(false, PlayMode::RepeatAll, |_| true),
            Some(Path::new("a"))
        );
    }
    #[test]
    fn shuffle_is_reversible_and_keeps_current() {
        let mut q = queue(true);
        assert_eq!(q.current(), Some(Path::new("b")));
        let other = q.step(false).unwrap().to_owned();
        assert_ne!(other, Path::new("b"));
        assert_eq!(q.step(true), Some(Path::new("b")));
        q.shuffle(false);
        assert_eq!(q.step(false), Some(Path::new("c")));
        q.retain(|p| p != Path::new("b"));
        assert_eq!(q.current(), Some(Path::new("c")));
        assert_eq!(q.step(true), Some(Path::new("a")));
        q.retain(|_| false);
        assert!(q.step(false).is_none());
    }
}
