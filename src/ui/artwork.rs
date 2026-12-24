//! Read embedded covers only for the visible rows and the current song.
//! Cap decoded pixels and keep a small, bounded GPU atlas working set.
use super::*;
use image::{Frame, ImageReader, Limits};
use lofty::{
    config::{ParseOptions, ParsingMode},
    file::TaggedFileExt,
    picture::PictureType,
    probe::Probe,
};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    io::Cursor,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, Weak},
};

type Picture = Arc<RenderImage>;
type Slot = (usize, bool);
// A few viewports of thumbnails and at most two large covers.
const CACHE: usize = 72;
// One bounded thumbnail cache serves both the virtual grid and song rows.
const THUMB_EDGE: u32 = 192;
const LARGE_CACHE: usize = 2;
const MAX_BYTES: u64 = 16 * 1024 * 1024;

// Only the row cache owns decoded covers. Serialize reads of the same file
// without holding the directory lookup lock during I/O or image decoding.
type SharedFile = Arc<Mutex<[Weak<RenderImage>; 2]>>;
#[derive(Default)]
struct CoverFiles(Mutex<VecDeque<(PathBuf, SharedFile)>>);

impl CoverFiles {
    fn get_or_load(
        &self,
        path: &Path,
        large: bool,
        load: impl FnOnce() -> Option<Picture>,
    ) -> Option<Picture> {
        let file = {
            let mut files = self.0.lock().unwrap_or_else(|e| e.into_inner());
            let entry = files
                .iter()
                .position(|(key, _)| key == path)
                .and_then(|i| files.remove(i))
                .unwrap_or_else(|| (path.to_owned(), SharedFile::default()));
            let file = entry.1.clone();
            files.push_back(entry);
            if files.len() > CACHE + LARGE_CACHE {
                files.pop_front();
            }
            file
        };
        let mut sizes = file.lock().unwrap_or_else(|e| e.into_inner());
        let slot = usize::from(large);
        if let Some(pic) = sizes[slot].upgrade() {
            return Some(pic);
        }
        let pic = if !large && let Some(cover) = sizes[1].upgrade() {
            thumbnail(&cover)?
        } else {
            load()?
        };
        sizes[slot] = Arc::downgrade(&pic);
        Some(pic)
    }
}

pub(super) struct Artwork {
    dusk: std::cell::OnceCell<Picture>,
    backdrop: Option<(Weak<RenderImage>, Picture)>,
    files: Arc<CoverFiles>,
    stamp: u64,
    next_request: u64,
    items: HashMap<Slot, (u64, Option<Picture>)>,
    pending: HashMap<Slot, (u64, Task<()>)>,
    retired: Vec<Picture>,
}
impl Artwork {
    pub fn new() -> Self {
        Self {
            dusk: Default::default(),
            backdrop: None,
            files: Default::default(),
            stamp: 0,
            next_request: 0,
            items: HashMap::new(),
            pending: HashMap::new(),
            retired: vec![],
        }
    }
    // Encode the existing BGRA thumbnail for the OS. If the player is hidden
    // and no view requested the image, reuse the background cover reader.
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    pub(super) fn media_image(
        &self,
        index: usize,
        path: std::path::PathBuf,
    ) -> impl FnOnce() -> Vec<u8> + Send + use<> {
        let cached = self
            .items
            .get(&(index, false))
            .or_else(|| self.items.get(&(index, true)))
            .map(|(_, image)| image.clone());
        let files = self.files.clone();
        move || {
            cached
                .unwrap_or_else(|| read(&path, false, &files))
                .and_then(|picture| {
                    let small = thumbnail(&picture)?;
                    let size = small.size(0);
                    let mut pixels = small.as_bytes(0)?.to_vec();
                    for pixel in pixels.as_chunks_mut::<4>().0 {
                        pixel.swap(0, 2);
                    }
                    let mut png = Cursor::new(Vec::new());
                    image::write_buffer_with_format(
                        &mut png,
                        &pixels,
                        size.width.0 as u32,
                        size.height.0 as u32,
                        image::ExtendedColorType::Rgba8,
                        image::ImageFormat::Png,
                    )
                    .ok()?;
                    Some(png.into_inner())
                })
                .unwrap_or_else(|| include_bytes!(concat!(env!("OUT_DIR"), "/dusk.jpg")).to_vec())
        }
    }
    pub fn fallback(&self) -> Picture {
        self.dusk
            .get_or_init(|| {
                decode(include_bytes!(concat!(env!("OUT_DIR"), "/dusk.jpg")), 768)
                    .expect("built-in illustration")
            })
            .clone()
    }
    pub fn bytes(&self) -> u64 {
        let mut seen = HashSet::new();
        self.items
            .values()
            .filter_map(|(_, p)| p.as_ref())
            .chain(self.backdrop.iter().map(|(_, p)| p))
            .filter(|p| seen.insert(Arc::as_ptr(p)))
            .filter_map(|p| p.as_bytes(0))
            .map(|bytes| bytes.len() as u64)
            .sum()
    }
    pub fn invalidate(&mut self) {
        self.pending.clear();
        self.files = Default::default();
        if let Some((_, pic)) = self.backdrop.take() {
            self.retired.push(pic);
        }
        self.retired
            .extend(self.items.drain().filter_map(|(_, (_, pic))| pic));
    }
    // Sample a small fixed grid. Blur only when the expanded cover changes,
    // never a full window or an animation frame.
    pub fn backdrop(&mut self, cover: &Picture) -> Picture {
        if let Some((source, pic)) = &self.backdrop
            && source.ptr_eq(&Arc::downgrade(cover))
        {
            return pic.clone();
        }
        let size = cover.size(0);
        let width = size.width.0 as usize;
        let height = size.height.0 as usize;
        let data = cover.as_bytes(0).expect("decoded cover");
        let grid = image::RgbaImage::from_fn(32, 32, |x, y| {
            let px = ((x as usize * 2 + 1) * width / 64).min(width - 1);
            let py = ((y as usize * 2 + 1) * height / 64).min(height - 1);
            let n = (py * width + px) * 4;
            image::Rgba([data[n], data[n + 1], data[n + 2], 255])
        });
        let picture = Arc::new(RenderImage::new([Frame::new(image::imageops::blur(
            &grid, 4.5,
        ))]));
        if let Some((_, retired)) = self
            .backdrop
            .replace((Arc::downgrade(cover), picture.clone()))
        {
            self.retired.push(retired);
        }
        picture
    }
    pub fn release(&mut self, w: &mut Window) {
        if self.retired.is_empty() {
            return;
        }
        // Album covers can occupy several row slots but share one GPU image.
        let mut live: HashSet<_> = self
            .items
            .values()
            .filter_map(|(_, pic)| pic.as_ref().map(Arc::as_ptr))
            .collect();
        for pic in self.retired.drain(..) {
            if live.insert(Arc::as_ptr(&pic)) {
                let _ = w.drop_image(pic);
            }
        }
    }
    fn cached(&mut self, key: Slot) -> Option<Option<Picture>> {
        let (used, pic) = self.items.get_mut(&key)?;
        self.stamp += 1;
        *used = self.stamp;
        Some(pic.clone())
    }
    pub(super) fn cached_thumbnail(&mut self, index: usize) -> Option<Picture> {
        self.cached((index, false)).flatten()
    }
    fn can_request(&self, (index, large): Slot) -> bool {
        !self.pending.contains_key(&(index, large))
            && !self.pending.contains_key(&(index, !large))
            && (large || self.pending.len() < 5)
    }
    fn complete(&mut self, key: Slot, request: u64, pic: Option<Picture>) -> bool {
        if self.pending.get(&key).is_none_or(|(id, _)| *id != request) {
            return false;
        }
        self.pending.remove(&key);
        let count = self.items.keys().filter(|k| k.1 == key.1).count();
        if count >= if key.1 { LARGE_CACHE } else { CACHE }
            && let Some(oldest) = self
                .items
                .iter()
                .filter(|(k, _)| k.1 == key.1)
                .min_by_key(|(_, v)| v.0)
                .map(|(k, _)| *k)
            && let Some((_, Some(pic))) = self.items.remove(&oldest)
        {
            self.retired.push(pic);
        }
        self.stamp += 1;
        self.items.insert(key, (self.stamp, pic));
        true
    }
}

fn decode(bytes: &[u8], side: u32) -> Option<Picture> {
    if bytes.len() > MAX_BYTES as usize {
        return None;
    }
    let mut input = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(6400);
    limits.max_image_height = Some(6400);
    limits.max_alloc = Some(96 * 1024 * 1024);
    input.limits(limits);
    let image = input.decode().ok()?;
    let image = if image.width().max(image.height()) > side {
        image.thumbnail(side, side)
    } else {
        image
    };
    let mut pixels = image.into_rgba8();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([Frame::new(pixels)])))
}

fn thumbnail(cover: &Picture) -> Option<Picture> {
    let size = cover.size(0);
    let (width, height) = (size.width.0 as u32, size.height.0 as u32);
    let side = width.max(height);
    if side <= THUMB_EDGE {
        return Some(cover.clone());
    }
    // The source is already BGRA. Resampling keeps the channel order intact.
    let pixels =
        image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(width, height, cover.as_bytes(0)?)?;
    let scale = |n: u32| ((n * THUMB_EDGE + side / 2) / side).max(1);
    let small = image::imageops::thumbnail(&pixels, scale(width), scale(height));
    Some(Arc::new(RenderImage::new([Frame::new(small)])))
}

fn read(path: &Path, large: bool, files: &CoverFiles) -> Option<Picture> {
    let side = if large { 768 } else { THUMB_EDGE };
    let opts = ParseOptions::new()
        .parsing_mode(ParsingMode::Relaxed)
        .read_properties(false)
        .read_cover_art(true);
    if let Some(file) = Probe::open(path)
        .ok()
        .and_then(|p| p.options(opts).read().ok())
    {
        let images = || file.tags().iter().flat_map(|tag| tag.pictures());
        if let Some(pic) = images()
            .find(|p| p.pic_type() == PictureType::CoverFront)
            .or_else(|| images().next())
            && let Some(decoded) = decode(pic.data(), side)
        {
            return Some(decoded);
        }
    }
    let folder = path.parent()?;
    for name in ["cover.jpg", "folder.jpg", "cover.png", "front.jpg"] {
        let file = folder.join(name);
        if std::fs::symlink_metadata(&file).is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES)
            && let Some(decoded) =
                files.get_or_load(&file, large, || decode(&std::fs::read(&file).ok()?, side))
        {
            return Some(decoded);
        }
    }
    None
}
impl Center {
    pub(super) fn artwork(&mut self, index: usize, large: bool, cx: &mut Cx) -> Option<Picture> {
        let key = (index, large);
        if let Some(pic) = self.art.cached(key) {
            return pic;
        }
        if !large && let Some(pic) = self.art.cached((index, true)) {
            return pic;
        }
        if self.art.can_request(key) {
            if large {
                self.art.pending.retain(|k, _| !k.1);
            }
            self.art.next_request += 1;
            let request = self.art.next_request;
            let files = self.art.files.clone();
            let path = self.library.tracks[index].path.clone();
            let task = cx.spawn(async move |view, cx| {
                let pic = cx
                    .background_executor()
                    .spawn(async move { read(&path, large, &files) })
                    .await;
                let _ = view.update(cx, |s, cx| {
                    if s.art.complete(key, request, pic) {
                        cx.notify();
                    }
                });
            });
            self.art.pending.insert(key, (request, task));
        }
        None
    }
    pub(super) fn thumb(&mut self, index: usize, cx: &mut Cx) -> Div {
        self.cover_tile(index, 40., false, cx)
    }
    pub(super) fn cover_tile(&mut self, index: usize, edge: f32, artist: bool, cx: &mut Cx) -> Div {
        let radius = if artist {
            edge / 2.
        } else {
            (edge * 0.09).clamp(7., 14.)
        };
        let tile = row()
            .size(px(edge))
            .rounded(px(radius))
            .justify_center()
            .overflow_hidden()
            .flex_shrink_0();
        if let Some(image) = self.artwork(index, false, cx) {
            tile.child(
                img(image)
                    .size_full()
                    .rounded(px(radius))
                    .object_fit(ObjectFit::Cover),
            )
        } else {
            let t = &self.library.tracks[index];
            let name = if t.tags.album.is_empty() {
                &t.tags.title
            } else {
                &t.tags.album
            };
            let hue = name
                .bytes()
                .fold(0usize, |v, b| v.wrapping_mul(31).wrapping_add(b as usize));
            let color = [
                0x7566c1, 0x4883aa, 0xc88973, 0x3a9988, 0xb57793, 0x7774be, 0x5785b1,
            ][hue % 7];
            tile.bg(linear_gradient(
                145.,
                linear_color_stop(rgb(blend(color, 0xffffff, 38)), 0.),
                linear_color_stop(rgb(color), 1.),
            ))
            .child(glyph(
                if artist { "user-round" } else { "disc-3" },
                (edge * 0.39).max(22.),
                0xffffff,
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Artwork, CACHE, CoverFiles, LARGE_CACHE, decode, read};
    use anyhow::Result;
    use gpui_kit::Task;
    use std::{
        fs,
        path::Path,
        sync::{
            Arc, Barrier,
            atomic::{AtomicUsize, Ordering},
        },
    };

    #[test]
    fn parallel_album_requests_share_one_decode_without_owning_the_result() {
        let files = CoverFiles::default();
        let attempts = AtomicUsize::new(0);
        let gate = Barrier::new(5);
        let pictures = std::thread::scope(|scope| {
            let requests: Vec<_> = (0..5)
                .map(|_| {
                    scope.spawn(|| {
                        gate.wait();
                        files
                            .get_or_load(Path::new("album/cover.jpg"), false, || {
                                attempts.fetch_add(1, Ordering::Relaxed);
                                Some(Artwork::new().fallback())
                            })
                            .unwrap()
                    })
                })
                .collect();
            requests
                .into_iter()
                .map(|r| r.join().unwrap())
                .collect::<Vec<_>>()
        });
        assert_eq!(attempts.load(Ordering::Relaxed), 1);
        assert!(pictures.iter().all(|pic| Arc::ptr_eq(pic, &pictures[0])));
        let weak = Arc::downgrade(&pictures[0]);
        drop(pictures);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn directory_cover_is_shared_and_rescan_picks_up_replacement_and_removal() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let first = tmp.path().join("one.wav");
        let next = tmp.path().join("two.wav");
        let cover = tmp.path().join("cover.jpg");
        fs::write(&first, crate::audio::tests::wav(160))?;
        fs::write(&next, crate::audio::tests::wav(160))?;
        image::RgbImage::from_pixel(320, 160, image::Rgb([210, 30, 60])).save(&cover)?;
        let mut art = Artwork::new();
        let big = read(&first, true, &art.files).unwrap();
        assert!(Arc::ptr_eq(&big, &read(&next, true, &art.files).unwrap()));
        let thumb = art
            .files
            .get_or_load(&cover, false, || panic!("large cover is cached"))
            .unwrap();
        assert_eq!((thumb.size(0).width.0, thumb.size(0).height.0), (192, 96));
        assert_eq!(
            &thumb.as_bytes(0).unwrap()[..4],
            &big.as_bytes(0).unwrap()[..4]
        );
        assert!(Arc::ptr_eq(
            &thumb,
            &read(&next, false, &art.files).unwrap()
        ));
        art.backdrop(&big);
        image::RgbImage::from_pixel(20, 20, image::Rgb([10, 20, 90])).save(&cover)?;
        art.invalidate();
        assert!(art.backdrop.is_none());
        let replacement = read(&first, false, &art.files).unwrap();
        assert_eq!(replacement.size(0).width.0, 20);
        fs::remove_file(&cover)?;
        art.invalidate();
        assert!(read(&next, false, &art.files).is_none());
        Ok(())
    }

    #[test]
    fn fallback_never_starts_a_second_size_and_stale_results_cannot_replace_new_requests() {
        let mut art = Artwork::new();
        let large = (0, true);
        art.pending.insert(large, (1, Task::ready(())));
        assert!(!art.can_request((0, false)));
        assert!(art.cached_thumbnail(0).is_none());
        assert_eq!(art.pending.len(), 1);
        art.invalidate();
        art.pending.insert(large, (2, Task::ready(())));
        assert!(!art.complete(large, 1, None));
        assert!(!art.items.contains_key(&large));
        assert!(art.complete(large, 2, Some(art.fallback())));
        assert!(!art.complete(large, 1, None));
        assert!(art.cached(large).flatten().is_some());
        for (large, max) in [(false, CACHE), (true, LARGE_CACHE)] {
            for i in 1..=max + 2 {
                let key = (i, large);
                art.pending.insert(key, (3, Task::ready(())));
                assert!(!art.can_request((i, !large)));
                assert!(art.complete(key, 3, Some(art.fallback())));
            }
            assert_eq!(art.items.keys().filter(|k| k.1 == large).count(), max);
        }
        assert!(art.cached_thumbnail(CACHE + 2).is_some());
        assert!(art.pending.is_empty());
    }

    #[test]
    fn malformed_art_is_optional_and_cover_files_are_read_only() -> Result<()> {
        assert!(decode(&[0; 32], 96).is_none());
        let tmp = tempfile::tempdir()?;
        let file = tmp.path().join("track.wav");
        std::fs::write(&file, crate::audio::tests::wav(128))?;
        let files = CoverFiles::default();
        assert!(read(&file, false, &files).is_none());
        let cover = tmp.path().join("cover.png");
        let png = include_bytes!("../../assets/dusk.png");
        std::fs::write(&cover, png)?;
        assert!(read(&file, false, &files).is_some());
        assert_eq!(std::fs::read(&cover)?, png);
        Ok(())
    }
}
