//! A playback order belongs to the view in which playback started.
//! Searching or changing folders does not silently change the next song.
use std::path::{Path, PathBuf};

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
        if shuffle && !self.order.is_empty() {
            self.order.swap(0, index);
            fastrand::shuffle(&mut self.order[1..]);
            self.cursor = 0;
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
        repeat_one: bool,
        playable: impl Fn(&Path) -> bool,
    ) -> Option<&Path> {
        if repeat_one && self.current().is_some_and(&playable) {
            return self.current();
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
    fn previous_next_wrap_and_repeat() {
        let mut q = queue(false);
        for (back, expected) in [(true, "a"), (true, "c"), (false, "a"), (false, "b")] {
            assert_eq!(q.step(back), Some(Path::new(expected)));
        }
        assert_eq!(q.advance(false, true, |_| true), Some(Path::new("b")));
        assert_eq!(q.advance(false, false, |_| true), Some(Path::new("c")));
    }
    #[test]
    fn broken_tracks_are_skipped_without_an_endless_loop() {
        let mut q = queue(false);
        assert_eq!(
            q.advance(false, false, |p| p != Path::new("c")),
            Some(Path::new("a"))
        );
        assert!(q.advance(true, false, |_| false).is_none());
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
