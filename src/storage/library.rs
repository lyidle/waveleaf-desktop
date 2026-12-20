//! Discover paths first. The UI can play an item as soon as its path is known.
//! Expensive tag reads are batched and never run on GPUI's foreground thread.
use super::files;
use async_channel::Sender;
use lofty::{
    config::{ParseOptions, ParsingMode},
    file::{AudioFile, TaggedFileExt},
    prelude::Accessor,
    probe::Probe,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, UNIX_EPOCH},
};
use walkdir::WalkDir;

pub const EXTENSIONS: &[&str] = &["mp3", "flac", "wav", "ogg", "oga", "m4a", "mp4"];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Tags {
    pub unreadable: bool,
    pub partial: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub millis: u64,
    pub rate: u32,
    pub bits: u8,
    pub kbps: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Track {
    pub path: PathBuf,
    pub size: u64,
    pub modified: u64,
    pub tags: Tags,
    #[serde(skip)]
    pub search: String,
}

impl Track {
    fn refresh_search(&mut self) {
        self.search = format!(
            "{}\n{}\n{}\n{}",
            self.tags.title,
            self.tags.artist,
            self.tags.album,
            self.path.file_stem().unwrap_or_default().to_string_lossy()
        )
        .to_lowercase();
    }
    pub fn apply(&mut self, tags: Tags) {
        self.tags = tags;
        self.refresh_search();
    }
    pub fn format(&self) -> String {
        self.path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_uppercase()
    }
    fn read(&self) -> Option<Tags> {
        let opts = ParseOptions::new()
            .read_cover_art(false)
            .parsing_mode(ParsingMode::Relaxed);
        let file = Probe::open(&self.path).ok()?.options(opts).read().ok()?;
        let info = file.properties();
        let mut tags = self.tags.clone();
        tags.millis = info.duration().as_millis() as u64;
        tags.rate = info.sample_rate().unwrap_or(0);
        if let Some(available) =
            crate::audio::length::available_ms(&self.path, self.size, tags.rate)
            && available < tags.millis
        {
            tags.millis = available;
            tags.partial = true;
            tags.unreadable = available == 0;
        }
        tags.bits = info.bit_depth().unwrap_or(0);
        tags.kbps = info.audio_bitrate().unwrap_or(0);
        if let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) {
            if let Some(title) = tag.title().filter(|v| !v.trim().is_empty()) {
                tags.title = clean(&title);
            }
            if let Some(artist) = tag.artist().filter(|v| !v.trim().is_empty()) {
                tags.artist = clean(&artist);
            }
            if let Some(album) = tag.album() {
                tags.album = clean(&album);
            }
        }
        Some(tags)
    }
}

fn clean(s: &str) -> String {
    s.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(512)
        .collect()
}
fn fallback(path: &Path) -> Tags {
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let (artist, title) = name
        .split_once(" - ")
        .filter(|(_, t)| !t.trim().is_empty())
        .unwrap_or(("", &name));
    Tags {
        title: clean(title),
        artist: clean(artist),
        ..Default::default()
    }
}

pub enum Update {
    Found {
        tracks: Vec<Track>,
        pending: usize,
        skipped: usize,
    },
    Details {
        rows: Vec<(usize, Tags)>,
        done: usize,
    },
    Finished {
        cached: bool,
    },
}

type Cache = HashMap<PathBuf, (u64, u64, Tags)>;

fn cache(path: &Path) -> Option<Cache> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > 64 * 1024 * 1024 {
        return None;
    }
    let items: Vec<Track> = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    let count = items.len();
    let cache: Cache = items
        .into_iter()
        .map(|t| (t.path, (t.size, t.modified, t.tags)))
        .collect();
    (cache.len() == count).then_some(cache)
}

/// Only background workers take the lock. A newer scan must observe any
/// replacement already in progress before deciding its index is up to date.
#[derive(Default)]
pub struct Scanner {
    latest: AtomicU64,
    index: Mutex<()>,
}

impl Scanner {
    pub fn begin(&self) -> u64 {
        self.latest.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
    }

    pub fn current(&self, id: u64) -> bool {
        self.latest.load(Ordering::Relaxed) == id
    }

    pub fn scan(&self, id: u64, roots: Vec<PathBuf>, home: PathBuf, send: Sender<Update>) {
        let cancelled = || send.is_closed() || !self.current(id);
        let index = home.join("index.json");
        let cached = {
            let _guard = self.index.lock().unwrap_or_else(|e| e.into_inner());
            if cancelled() {
                return;
            }
            cache(&index)
        };
        let missing = cached.is_none();
        let mut cache = cached.unwrap_or_default();
        let mut tracks = Vec::with_capacity(cache.len());
        let overlapping = roots.len() > 1;
        let mut seen = HashSet::new();
        let mut skipped = 0;
        let mut pending = 0;
        for root in roots {
            if cancelled() {
                return;
            }
            if !root.is_dir() || root.is_symlink() {
                skipped += 1;
                continue;
            }
            for entry in WalkDir::new(&root)
                .follow_links(false)
                .follow_root_links(false)
            {
                if cancelled() {
                    return;
                }
                let Ok(entry) = entry else {
                    skipped += 1;
                    continue;
                };
                let path = entry.path();
                if !entry.file_type().is_file()
                    || !path
                        .extension()
                        .and_then(|s| s.to_str())
                        .is_some_and(|ext| EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(ext)))
                {
                    continue;
                }
                if path.to_str().is_none() {
                    skipped += 1;
                    continue;
                }
                if overlapping && !seen.insert(path.to_owned()) {
                    continue;
                }
                let Ok(meta) = entry.metadata() else {
                    skipped += 1;
                    continue;
                };
                let size = meta.len();
                let modified = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(0);
                let (path, tags) = match cache.remove_entry(path) {
                    Some((path, (len, stamp, tags)))
                        if stamp == modified && modified != 0 && len == size && tags.millis > 0 =>
                    {
                        (path, tags)
                    }
                    _ => {
                        pending += 1;
                        let tags = fallback(path);
                        (entry.into_path(), tags)
                    }
                };
                let mut track = Track {
                    path,
                    size,
                    modified,
                    tags,
                    search: String::new(),
                };
                track.refresh_search();
                tracks.push(track);
            }
        }
        drop(seen);
        let removed = !cache.is_empty();
        drop(cache);
        tracks.sort_unstable_by(|a, b| a.path.cmp(&b.path));
        if cancelled() {
            return;
        }
        let persist = |tracks: &[Track]| {
            let _guard = self.index.lock().unwrap_or_else(|e| e.into_inner());
            if cancelled() {
                return false;
            }
            files::save_file(&index, |file| {
                let mut buffer = std::io::BufWriter::new(file);
                serde_json::to_writer(&mut buffer, tracks)?;
                std::io::Write::flush(&mut buffer)?;
                Ok(())
            })
            .is_ok()
        };
        if pending == 0 {
            // Deletions change the index even when every remaining track hit.
            let cached = (!missing && !removed) || persist(&tracks);
            if !cancelled()
                && send
                    .send_blocking(Update::Found {
                        tracks,
                        pending,
                        skipped,
                    })
                    .is_ok()
            {
                let _ = send.send_blocking(Update::Finished { cached });
            }
            return;
        }
        if send
            .send_blocking(Update::Found {
                tracks: tracks.clone(),
                pending,
                skipped,
            })
            .is_err()
        {
            return;
        }
        let mut start = Instant::now();
        let mut rows = vec![];
        let mut done = 0;
        for (slot, t) in tracks.iter_mut().enumerate() {
            if cancelled() {
                return;
            }
            if t.tags.millis != 0 {
                continue;
            }
            let mut tags = t.read().unwrap_or_else(|| t.tags.clone());
            if tags.millis == 0 && !tags.unreadable {
                // Tag readers and playback decoders support different levels of
                // damaged headers. Mark an item unavailable only if decoding fails.
                use rodio::Source;
                if let Some(mut decoder) = fs::File::open(&t.path)
                    .ok()
                    .and_then(|f| rodio::Decoder::try_from(f).ok())
                {
                    tags.millis = decoder
                        .total_duration()
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0);
                    tags.unreadable = decoder.next().is_none();
                } else {
                    tags.unreadable = true;
                }
            }
            t.tags = tags.clone();
            rows.push((slot, tags));
            done += 1;
            if rows.len() >= 96 || done == pending || start.elapsed() >= Duration::from_millis(160)
            {
                if send
                    .send_blocking(Update::Details {
                        rows: std::mem::take(&mut rows),
                        done,
                    })
                    .is_err()
                {
                    return;
                }
                start = Instant::now();
            }
        }
        let cached = persist(&tracks);
        if !cancelled() {
            let _ = send.send_blocking(Update::Finished { cached });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::tests::wav;
    use anyhow::Result;

    fn read(roots: Vec<PathBuf>, data: &Path) -> (Vec<Track>, usize, usize) {
        let (tx, rx) = async_channel::unbounded();
        let scanner = Scanner::default();
        scanner.scan(scanner.begin(), roots, data.to_owned(), tx);
        let Update::Found {
            mut tracks,
            pending,
            skipped,
        } = rx.recv_blocking().unwrap()
        else {
            panic!()
        };
        let mut finished = false;
        while let Ok(update) = rx.recv_blocking() {
            match update {
                Update::Details { rows, .. } => {
                    assert_ne!(pending, 0);
                    for (n, tags) in rows {
                        tracks[n].apply(tags);
                    }
                }
                Update::Finished { cached } => {
                    assert!(cached);
                    finished = true;
                }
                _ => panic!(),
            }
        }
        assert!(finished);
        (tracks, pending, skipped)
    }

    #[cfg(feature = "qa")]
    #[test]
    fn warm_scan_keeps_the_5000_track_index_untouched() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().join("album");
        fs::create_dir(&root)?;
        let audio = wav(160);
        for i in 0..5000 {
            fs::write(root.join(format!("Demo - Song {i:04}.wav")), &audio)?;
        }
        let start = Instant::now();
        let (tracks, pending, skipped) = read(vec![root.clone()], temp.path());
        let cold = start.elapsed();
        assert_eq!((tracks.len(), pending, skipped), (5000, 5000, 0));
        drop(tracks);
        // Legal JSON whitespace distinguishes an untouched index from a rewrite
        // even on filesystems with coarse modification timestamps.
        let index = temp.path().join("index.json");
        let mut original = fs::read(&index)?;
        original.push(b'\n');
        fs::write(&index, &original)?;
        let start = Instant::now();
        let (tracks, pending, skipped) = read(vec![root], temp.path());
        println!(
            "5000 synthetic WAVs, cold {cold:?}, warm {:?}",
            start.elapsed()
        );
        assert_eq!((tracks.len(), pending, skipped), (5000, 0, 0));
        assert!(tracks[4999].search.contains("song 4999"));
        assert!(fs::read(index)? == original);
        Ok(())
    }

    #[test]
    fn removal_only_scans_update_the_index_and_empty_libraries_repair_it() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let home = temp.path();
        let index = home.join("index.json");
        let first = home.join("a.wav");
        let second = home.join("b.wav");
        let rescan = || read(vec![home.to_owned()], home);
        fs::write(&first, wav(160))?;
        assert_eq!(rescan().1, 1);
        fs::write(&second, wav(320))?;
        assert_eq!(rescan().1, 1);
        fs::remove_file(&first)?;
        let (tracks, pending, _) = rescan();
        assert_eq!((tracks.len(), pending), (1, 0));
        let entries = cache(&index).unwrap();
        assert_eq!(entries.len(), 1);
        assert!(entries.contains_key(&second));
        fs::remove_file(second)?;
        assert!(rescan().0.is_empty());
        assert!(cache(&index).unwrap().is_empty());
        fs::write(&index, b"{")?;
        assert_eq!(rescan().1, 0);
        assert!(cache(&index).unwrap().is_empty());
        Ok(())
    }

    #[test]
    fn superseded_scan_cannot_publish_a_late_index() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let home = temp.path();
        let data = wav(160);
        for i in 0..97 {
            fs::write(home.join(format!("{i}.wav")), &data)?;
        }
        let scanner = Scanner::default();
        let old = scanner.begin();
        let (tx, rx) = async_channel::bounded(1);
        std::thread::scope(|scope| {
            // Two batches of details cannot both fit behind Found in this channel.
            scope.spawn(|| scanner.scan(old, vec![home.to_owned()], home.to_owned(), tx));
            assert!(matches!(rx.recv_blocking(), Ok(Update::Found { .. })));
            let (next, updates) = async_channel::unbounded();
            scanner.scan(scanner.begin(), vec![], home.to_owned(), next);
            assert!(
                matches!(updates.recv_blocking(), Ok(Update::Found { tracks, .. }) if tracks.is_empty())
            );
            while let Ok(update) = rx.recv_blocking() {
                assert!(!matches!(update, Update::Finished { .. }));
            }
        });
        assert!(cache(&home.join("index.json")).unwrap().is_empty());
        Ok(())
    }

    #[test]
    fn nested_roots_share_tracks_formats_are_distinct_and_cache_is_invalidated() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().join("音乐");
        let sub = root.join("サンプル");
        fs::create_dir_all(&sub)?;
        let path = sub.join("艺术家 - Song.WaV");
        fs::write(&path, wav(16000))?;
        fs::write(root.join("test.txt"), "none")?;
        let roots = vec![root.clone(), sub.clone(), root.join("missing")];
        let (items, n, skipped) = read(roots.clone(), temp.path());
        assert_eq!((items.len(), n, skipped), (1, 1, 1));
        assert_eq!(items[0].tags.title, "Song");
        assert_eq!(items[0].tags.artist, "艺术家");
        assert_eq!(items[0].tags.millis, 1000);
        assert!(items[0].search.contains("song"));
        assert_eq!(read(roots.clone(), temp.path()).1, 0);
        // A changed timestamp alone must invalidate a same-size file.
        fs::File::options()
            .write(true)
            .open(&path)?
            .set_modified(UNIX_EPOCH + Duration::from_secs(1_000_000_000))?;
        assert_eq!(read(roots.clone(), temp.path()).1, 1);
        fs::write(&path, wav(8000))?;
        let (items, n, _) = read(roots.clone(), temp.path());
        assert_eq!(n, 1);
        assert_eq!(items[0].tags.millis, 500);
        fs::write(temp.path().join("index.json"), "{")?;
        fs::write(sub.join("艺术家 - Song.mp3"), b"broken")?;
        let (items, n, _) = read(roots, temp.path());
        assert_eq!((items.len(), n), (2, 2));
        assert_eq!(items.iter().filter(|t| t.tags.unreadable).count(), 1);
        assert_eq!(fs::read(path)?, wav(8000));
        Ok(())
    }

    #[test]
    #[ignore = "Read-only integration check with a caller-supplied music library"]
    fn real_library() -> Result<()> {
        let root = PathBuf::from(
            std::env::var_os("WAVELEAF_TEST_MUSIC").expect("set WAVELEAF_TEST_MUSIC"),
        );
        let home = tempfile::tempdir()?;
        let start = Instant::now();
        let (tracks, n, skipped) = read(vec![root.clone()], home.path());
        let known = tracks.iter().filter(|t| t.tags.millis > 0).count();
        println!(
            "{} partial tracks",
            tracks.iter().filter(|t| t.tags.partial).count()
        );
        let artists = tracks.iter().filter(|t| !t.tags.artist.is_empty()).count();
        let albums = tracks.iter().filter(|t| !t.tags.album.is_empty()).count();
        println!(
            "cold scan {:?}: {} files, {n} attempted, {skipped} skipped, {known} durations, {artists} artists, {albums} albums",
            start.elapsed(),
            tracks.len()
        );
        assert!(!tracks.is_empty());
        for item in tracks.iter().filter(|t| t.tags.millis == 0) {
            use rodio::Source;
            let mut decoder = rodio::Decoder::try_from(fs::File::open(&item.path)?);
            println!(
                "Unknown duration {} {} bytes. Header: {:?}, decoder: {:?}",
                item.format(),
                item.size,
                Probe::open(&item.path)?
                    .read()
                    .map(|t| t.properties().duration()),
                decoder
                    .as_mut()
                    .map(|d| (d.total_duration(), d.next().is_some()))
            );
        }
        let start = Instant::now();
        let (second, misses, _) = read(vec![root], home.path());
        assert_eq!(second.len(), tracks.len());
        println!("warm scan {:?}: {misses} misses", start.elapsed());
        assert_eq!(misses, tracks.len() - known);
        Ok(())
    }
}
