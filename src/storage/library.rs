//! Discover paths first. The UI can play an item as soon as its path is known.
//! Expensive tag reads are batched and never run on GPUI's foreground thread.
use super::{database, tag_index};
use crate::domain::config::IndexMode;
use async_channel::Sender;
use lofty::{
    config::{ParseOptions, ParsingMode},
    file::{AudioFile, FileType, TaggedFile, TaggedFileExt},
    iff::wav::{WavFile, WavFormat},
    mp4::{Mp4Codec, Mp4File},
    prelude::{Accessor, ItemKey},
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

/// Classify the actual audio stream. A container such as M4A can contain
/// compressed or lossless audio. The bit depth alone cannot distinguish them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Encoding {
    #[default]
    Unknown,
    Pcm,
    Float,
    Flac,
    Alac,
    Aac,
    Mp3,
    Vorbis,
    Opus,
}
impl Encoding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pcm => "PCM",
            Self::Float => "IEEE Float",
            Self::Flac => "FLAC",
            Self::Alac => "ALAC",
            Self::Aac => "AAC",
            Self::Mp3 => "MP3",
            Self::Vorbis => "Vorbis",
            Self::Opus => "Opus",
            Self::Unknown => "—",
        }
    }
    fn lossless(self) -> bool {
        matches!(self, Self::Pcm | Self::Float | Self::Flac | Self::Alac)
    }
}

fn metadata(path: &Path, opts: ParseOptions) -> Option<(TaggedFile, Encoding)> {
    let probe = Probe::open(path).ok()?;
    // Read the stream type before converting to TaggedFile. The common
    // properties keep sample rates but discard the MP4 and RIFF subtypes.
    let encoding = match probe.file_type() {
        Some(FileType::Mp4) => {
            let file = Mp4File::read_from(&mut probe.into_inner(), opts).ok()?;
            let encoding = match file.properties().codec() {
                Some(Mp4Codec::AAC) => Encoding::Aac,
                Some(Mp4Codec::ALAC) => Encoding::Alac,
                Some(Mp4Codec::FLAC) => Encoding::Flac,
                Some(Mp4Codec::MP3) => Encoding::Mp3,
                _ => Encoding::Unknown,
            };
            return Some((file.into(), encoding));
        }
        Some(FileType::Wav) => {
            let file = WavFile::read_from(&mut probe.into_inner(), opts).ok()?;
            let encoding = match file.properties().format() {
                WavFormat::PCM => Encoding::Pcm,
                WavFormat::IEEE_FLOAT => Encoding::Float,
                _ => Encoding::Unknown,
            };
            return Some((file.into(), encoding));
        }
        Some(FileType::Flac) => Encoding::Flac,
        Some(FileType::Mpeg) => Encoding::Mp3,
        Some(FileType::Vorbis) => Encoding::Vorbis,
        Some(FileType::Opus) => Encoding::Opus,
        _ => Encoding::Unknown,
    };
    Some((probe.options(opts).read().ok()?, encoding))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Tags {
    /// First discovery time in Unix milliseconds, retained across metadata refreshes.
    pub added: u64,
    pub album_artist: String,
    pub year: u16,
    pub disc: u32,
    pub number: u32,
    pub channels: u8,
    pub encoding: Encoding,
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
    pub fn search_text(&self) -> String {
        format!(
            "{}\n{}\n{}\n{}\n{}",
            self.tags.title,
            self.tags.artist,
            self.tags.album,
            self.tags.album_artist,
            self.path.file_stem().unwrap_or_default().to_string_lossy()
        )
        .to_lowercase()
    }
    pub fn refresh_search(&mut self) {
        self.search = self.search_text();
    }
    pub fn apply(&mut self, tags: Tags) {
        self.tags = tags;
        if !self.search.is_empty() {
            self.refresh_search();
        }
    }
    pub fn lossless(&self) -> bool {
        !self.tags.unreadable && self.tags.encoding.lossless()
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
        let (file, encoding) = metadata(&self.path, opts)?;
        let info = file.properties();
        let mut tags = self.tags.clone();
        tags.encoding = encoding;
        tags.millis = info.duration().as_millis() as u64;
        tags.rate = info.sample_rate().unwrap_or(0);
        tags.channels = info.channels().unwrap_or(0);
        if let Some(available) =
            crate::audio::length::available_ms(&self.path, self.size, tags.rate)
            // One packet of rounding or encoder padding is not missing music.
            && available.saturating_add(100) < tags.millis
        {
            tags.millis = available;
            // A failed packet walk does not prove decoding will fail.
            tags.partial = available > 0;
        }
        tags.bits = info.bit_depth().unwrap_or(0);
        tags.kbps = info.audio_bitrate().unwrap_or(0);
        if let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) {
            if let Some(title) = tag.title().filter(|v| !v.trim().is_empty()) {
                tags.title = clean(&title);
            }
            let artists = credits(tag.get_strings(ItemKey::TrackArtist));
            if !artists.is_empty() {
                tags.artist = artists;
            }
            tags.year = tag.date().map_or(0, |date| date.year);
            tags.disc = tag.disk().unwrap_or_default();
            tags.number = tag.track().unwrap_or_default();
            tags.album_artist = credits(tag.get_strings(ItemKey::AlbumArtist));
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
// Repeated Vorbis fields and null-separated ID3 values are both used for
// collaborations. Bound the complete display value just like a single tag.
fn credits<'a>(fields: impl Iterator<Item = &'a str>) -> String {
    let mut out = String::new();
    let mut remaining = 512;
    let mut seen = HashSet::new();
    for field in fields.flat_map(|v| v.split('\0')) {
        let name = clean(field);
        if name.is_empty() || !seen.insert(name.to_lowercase()) {
            continue;
        }
        if !out.is_empty() {
            out.push('、');
            remaining -= 1;
        }
        out.extend(name.chars().take(remaining));
        remaining = 512 - out.chars().count();
        if remaining < 2 {
            break;
        }
    }
    out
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

pub(super) type Cache = HashMap<PathBuf, (u64, u64, Tags)>;

fn cache(path: &Path) -> Option<Cache> {
    tag_index::read(path).ok().flatten()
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

    #[cfg(test)]
    pub fn scan(&self, id: u64, roots: Vec<PathBuf>, home: PathBuf, send: Sender<Update>) {
        self.run(id, roots, home, send, IndexMode::Auto, false)
    }
    pub fn run(
        &self,
        id: u64,
        roots: Vec<PathBuf>,
        home: PathBuf,
        send: Sender<Update>,
        mode: IndexMode,
        force: bool,
    ) {
        let cancelled = || send.is_closed() || !self.current(id);
        let index = home.join(database::NAME);
        let cached = {
            let _guard = self.index.lock().unwrap_or_else(|e| e.into_inner());
            if cancelled() {
                return;
            }
            cache(&index)
        };
        let missing = cached.is_none() || force;
        let mut cache = cached.unwrap_or_default();
        let past = tag_index::dates(&index).unwrap_or_default();
        let mut tracks = Vec::with_capacity(cache.len());
        let overlapping = roots.len() > 1;
        let mut seen = HashSet::new();
        let mut skipped = 0;
        let mut pending = 0;
        let now = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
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
                        if !force
                            && stamp == modified
                            && modified != 0
                            && len == size
                            && tags.millis > 0
                            && !tags.unreadable =>
                    {
                        (path, tags)
                    }
                    old => {
                        pending += 1;
                        let mut tags = fallback(path);
                        tags.added = old
                            .map(|(_, (_, _, t))| t.added)
                            .or_else(|| past.get(path).copied())
                            .filter(|&t| t != 0)
                            .unwrap_or(now);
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
                if mode == IndexMode::Auto {
                    track.refresh_search();
                }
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
            tag_index::publish(&index, tracks, force, cancelled).is_ok()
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
            if tags.millis == 0 {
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
                    tags.rate = decoder.sample_rate();
                    tags.channels = decoder.channels().try_into().unwrap_or(0);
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

    // RFC 9639 §§8–9, mono PCM with constant zero subframes. Keep a
    // valid duration and seek point in the header even if the last frames
    // are absent. These fixtures need no external codecs or local music.
    fn silent_flac(frames: u8) -> Vec<u8> {
        let mut data = b"fLaC\0\0\0\x22".to_vec();
        data.extend([0x10, 0, 0x10, 0, 0, 0, 11, 0, 0, 11]);
        let info = (44100u64 << 44) | (15 << 36) | (64 * 4096);
        data.extend(info.to_be_bytes());
        data.extend([0; 16]);
        data.extend([0x83, 0, 0, 18]);
        data.extend((48u64 * 4096).to_be_bytes());
        data.extend((48u64 * 11).to_be_bytes());
        data.extend([0x10, 0]);
        for index in 0..frames {
            let mut frame = vec![0xff, 0xf8, 0xc9, 0x08, index];
            let mut header = 0u8;
            for &v in &frame {
                header ^= v;
                for _ in 0..8 {
                    header = (header << 1) ^ if header & 0x80 != 0 { 7 } else { 0 };
                }
            }
            frame.extend([header, 0, 0, 0]);
            let mut footer = 0u16;
            for &v in &frame {
                footer ^= u16::from(v) << 8;
                for _ in 0..8 {
                    footer = (footer << 1) ^ if footer & 0x8000 != 0 { 0x8005 } else { 0 };
                }
            }
            frame.extend(footer.to_be_bytes());
            data.extend(frame);
        }
        data
    }

    #[test]
    fn all_credits_are_searchable_after_scanning_and_reopening() -> Result<()> {
        let home = tempfile::tempdir_in(env!("OUT_DIR"))?;
        let folder = home.path().join("songs");
        fs::create_dir(&folder)?;
        let mut data = silent_flac(64);
        let fields = [
            "TITLE=0",
            "TRACKNUMBER=12",
            "DISCNUMBER=2",
            "DATE=2024-03-08",
            "ARTIST=River",
            "ARTIST=云泊",
            "ARTIST=RIVER",
            "ALBUMARTIST=Echo",
            "ALBUMARTIST=南屿",
        ];
        let mut comments = vec![0u8; 4]; // empty vendor
        comments.extend((fields.len() as u32).to_le_bytes());
        for field in fields {
            comments.extend((field.len() as u32).to_le_bytes());
            comments.extend(field.as_bytes());
        }
        let header = (0x0400_0000 | comments.len() as u32).to_be_bytes();
        data.splice(42..42, header.into_iter().chain(comments));
        fs::write(folder.join("sample.flac"), data)?;
        for pending in [1, 0] {
            let (tracks, count, skipped) = read(vec![folder.clone()], home.path());
            assert_eq!((tracks.len(), count, skipped), (1, pending, 0));
            let track = &tracks[0];
            assert_eq!(track.tags.title, "0");
            assert_eq!(
                (track.tags.disc, track.tags.number, track.tags.year),
                (2, 12, 2024)
            );
            assert_eq!(track.tags.artist, "River、云泊");
            assert_eq!(track.tags.album_artist, "Echo、南屿");
            assert!(track.search.contains("云泊") && track.search.contains("南屿"));
        }
        assert_eq!(credits(["  A\0 B \0a", "B", ""].into_iter()), "A、B");
        assert_eq!(
            credits(["0", &"云".repeat(600)].into_iter())
                .chars()
                .count(),
            512
        );
        Ok(())
    }

    #[test]
    fn lossless_share_depends_on_the_stream_in_the_container() {
        let mut track = Track {
            path: "release.m4a".into(),
            size: 100,
            modified: 0,
            tags: Tags {
                bits: 16,
                encoding: Encoding::Aac,
                ..Default::default()
            },
            search: String::new(),
        };
        assert!(!track.lossless());
        track.tags.encoding = Encoding::Alac;
        assert!(track.lossless());
        track.tags.unreadable = true;
        assert!(!track.lossless());
    }

    #[test]
    fn five_playable_partial_files_are_not_decode_failures() -> Result<()> {
        let home = tempfile::tempdir_in(env!("OUT_DIR"))?;
        let folder = home.path().join("partial");
        fs::create_dir(&folder)?;
        fs::write(folder.join("full.flac"), silent_flac(64))?;
        for n in 24..29 {
            let path = folder.join(format!("cut-{n}.flac"));
            fs::write(&path, silent_flac(n))?;
            let source = rodio::Decoder::try_from(fs::File::open(path)?)?;
            assert!(source.take(4096).eq(std::iter::repeat_n(0., 4096)));
        }
        fs::write(folder.join("invalid.flac"), b"invalid")?;
        for pending in [7, 1] {
            let (tracks, count, skipped) = read(vec![folder.clone()], home.path());
            assert_eq!((tracks.len(), count, skipped), (7, pending, 0));
            assert_eq!(tracks.iter().filter(|t| t.tags.unreadable).count(), 1);
            assert_eq!(tracks.iter().filter(|t| t.tags.partial).count(), 5);
            for t in tracks {
                if t.tags.partial {
                    assert!(!t.tags.unreadable);
                    assert!((1800..2700).contains(&t.tags.millis), "{}", t.tags.millis);
                }
                if t.tags.unreadable {
                    assert_eq!(t.path, folder.join("invalid.flac"));
                }
            }
        }
        Ok(())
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
        let index = temp.path().join(database::NAME);
        let original = fs::read(&index)?;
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
        let index = home.join(database::NAME);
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
        fs::remove_file(&index)?;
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
        assert!(cache(&home.join(database::NAME)).unwrap().is_empty());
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
        database::write(&temp.path().join(database::NAME), false, |tx| {
            tx.execute("DELETE FROM metadata", [])?;
            Ok(())
        })?;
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
