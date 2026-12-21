//! Read local, embedded and enhanced LRC on demand, off the UI thread.
use gpui_kit::SharedString;
use lofty::{
    config::{ParseOptions, ParsingMode},
    file::TaggedFileExt,
    probe::Probe,
    tag::ItemKey,
};
use std::{fs, path::Path, sync::Arc};

const MAX_BYTES: u64 = 768 * 1024;
const MAX_LINES: usize = 4096;
// One block fills even the tallest lyrics viewport (380 px at 34 px per line).
pub(super) const BLOCK_LINES: usize = 12;

#[derive(Default)]
pub(super) struct Lyrics {
    pub timed: Vec<(u64, SharedString)>,
    pub plain: Arc<[SharedString]>,
    pub extra: Vec<Extra>,
}

fn primary(path: &Path) -> Lyrics {
    for ext in ["lrc", "LRC"] {
        let file = path.with_extension(ext);
        if fs::symlink_metadata(&file).is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES)
            && let Ok(text) = fs::read_to_string(file)
            && !text.trim().is_empty()
        {
            return parse(&text);
        }
    }
    let options = ParseOptions::new()
        .read_cover_art(false)
        .read_properties(false)
        .parsing_mode(ParsingMode::Relaxed);
    if let Some(file) = Probe::open(path)
        .ok()
        .and_then(|f| f.options(options).read().ok())
    {
        for tag in file.tags() {
            if let Some(text) = tag.get_string(ItemKey::Lyrics)
                && text.len() <= MAX_BYTES as usize
                && !text.is_empty()
            {
                return parse(text);
            }
        }
    }
    Lyrics::default()
}

fn timestamp(label: &str) -> Option<u64> {
    let (minutes, tail) = label.split_once(':')?;
    let (seconds, fraction) = tail.split_once(['.', ':']).unwrap_or((tail, ""));
    if !fraction.as_bytes().iter().all(u8::is_ascii_digit) {
        return None;
    }
    let minutes = minutes.parse::<u32>().ok()? as u64;
    let seconds = seconds.parse::<u8>().ok()? as u64;
    let mut ms = 0;
    for (digit, weight) in fraction.bytes().take(3).zip([100, 10, 1]) {
        ms += (digit - b'0') as u64 * weight;
    }
    (seconds < 60).then_some((minutes * 60 + seconds) * 1000 + ms)
}

fn parse(text: &str) -> Lyrics {
    let mut plain = Vec::new();
    let mut timed = Vec::new();
    let mut tags = Vec::new();
    let mut offset = 0i32;
    for line in text.trim_start_matches('\u{feff}').lines().take(MAX_LINES) {
        let mut rest = line.trim();
        tags.clear();
        while let Some((tag, tail)) = rest.strip_prefix('[').and_then(|s| s.split_once(']')) {
            if let Some(value) = tag.strip_prefix("offset:") {
                offset = value.trim().parse().unwrap_or(0);
            } else if tags.len() < MAX_LINES - timed.len()
                && let Some(time) = timestamp(tag)
            {
                tags.push(time);
            }
            rest = tail.trim_start();
        }
        if rest.is_empty() {
            continue;
        }
        let end = rest.char_indices().nth(256).map_or(rest.len(), |(n, _)| n);
        let label = &rest[..end];
        if tags.is_empty() {
            if timed.is_empty() {
                plain.push(label);
            }
        } else {
            let label = SharedString::from(label);
            timed.extend(tags.iter().map(|&time| (time, label.clone())));
        }
        if timed.len() == MAX_LINES {
            break;
        }
    }
    if timed.is_empty() {
        // Build only the display blocks. The borrowed lines don't outlive parsing.
        let blocks = plain
            .chunks(BLOCK_LINES)
            .map(|chunk| SharedString::from(chunk.join("\n")))
            .collect();
        return Lyrics {
            timed,
            plain: blocks,
            ..Default::default()
        };
    }
    for (time, _) in &mut timed {
        *time = time.saturating_add_signed(-i64::from(offset));
    }
    timed.sort_by_key(|(ms, _)| *ms);
    let mut result = Lyrics::default();
    for (ms, raw) in timed {
        let (label, marks) = enhanced(&raw, offset);
        if label.is_empty() {
            continue;
        }
        if let Some((prev, text)) = result.timed.last()
            && *prev == ms
        {
            let e = result.extra.last_mut().unwrap();
            if text != &label && e.translation.as_ref() != Some(&label) {
                if e.translation.is_none() {
                    e.translation = Some(label);
                } else if e.roman.is_none() {
                    e.roman = Some(label);
                }
            }
            continue;
        }
        result.timed.push((ms, label));
        result.extra.push(Extra {
            marks,
            ..Default::default()
        });
    }
    result
}

#[derive(Default)]
pub(super) struct Extra {
    pub translation: Option<SharedString>,
    pub roman: Option<SharedString>,
    // Absolute time and byte offset into the sanitized UTF-8 label.
    marks: Vec<(u64, usize)>,
}

impl Lyrics {
    pub(super) fn at(&self, position: u64) -> usize {
        self.timed.partition_point(|(t, _)| *t <= position)
    }
    pub(super) fn highlight(&self, index: usize, position: u64, duration: u64) -> usize {
        let Some((start, label)) = self.timed.get(index) else {
            return 0;
        };
        if position < *start {
            return 0;
        }
        let end = self.timed.get(index + 1).map(|t| t.0).unwrap_or_else(|| {
            if duration > *start {
                duration.min(*start + 10000)
            } else {
                *start + 5000
            }
        });
        let mut left = (*start, 0);
        let mut right = (end, label.len());
        if let Some(extra) = self.extra.get(index) {
            let n = extra.marks.partition_point(|(ms, _)| *ms <= position);
            if n > 0 {
                left = extra.marks[n - 1];
            }
            if let Some(&next) = extra.marks.get(n) {
                right = next;
            }
        }
        if right.0 <= left.0 || position >= right.0 {
            return right.1;
        }
        let chunk = &label[left.1..right.1];
        let fraction = (position - left.0) as f64 / (right.0 - left.0) as f64;
        let count = ((fraction * chunk.chars().count() as f64).floor() as usize).saturating_add(1);
        left.1
            + chunk
                .char_indices()
                .nth(count)
                .map_or(chunk.len(), |(k, _)| k)
    }
}

fn enhanced(raw: &SharedString, offset: i32) -> (SharedString, Vec<(u64, usize)>) {
    if !raw.contains('<') {
        return (raw.clone(), Vec::new());
    }
    let mut body = String::new();
    let mut rest = raw.as_str();
    let mut marks = Vec::new();
    while let Some((prefix, tail)) = rest.split_once('<') {
        body.push_str(prefix);
        if let Some((tag, after)) = tail.split_once('>')
            && let Some(ms) = timestamp(tag)
        {
            let ms = ms.saturating_add_signed(-i64::from(offset));
            if marks.last().is_none_or(|&(old, _)| old <= ms) {
                marks.push((ms, body.len()));
            }
            rest = after;
        } else {
            body.push('<');
            rest = tail;
        }
    }
    body.push_str(rest);
    (body.into(), marks)
}

pub(super) fn read(path: &Path) -> Lyrics {
    let mut lines = primary(path);
    if lines.timed.is_empty() {
        return lines;
    }
    // Explicit companion files take precedence over same-time companion lines.
    for (ext, roman) in [("trans.lrc", false), ("roma.lrc", true)] {
        let other = path.with_extension(ext);
        if fs::symlink_metadata(&other).is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES)
            && let Ok(text) = fs::read_to_string(other)
        {
            for (time, label) in parse(&text).timed {
                if let Ok(idx) = lines.timed.binary_search_by_key(&time, |(t, _)| *t) {
                    let extra = &mut lines.extra[idx];
                    if roman {
                        extra.roman = Some(label);
                    } else {
                        extra.translation = Some(label);
                    }
                }
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_timestamps_offset_and_translation() {
        let l = parse("\u{feff}[ti:test]\n[00:04.5][00:01.04]一\n[00:04.500]two\n[offset:40]");
        assert_eq!(l.timed, [(1000, "一".into()), (4460, "一".into())]);
        assert_eq!(l.extra[1].translation.as_deref(), Some("two"));
        assert!(l.plain.is_empty());
        assert_eq!(timestamp("00:61.3"), None);
        assert_eq!(timestamp("invalid"), None);
        assert_eq!(timestamp("00:03.005"), Some(3005));
    }
    #[test]
    fn plain_blocks_keep_line_breaks_and_bound_long_lyrics() {
        let short = parse("\u{feff} A \r\n\n B ");
        assert_eq!(short.plain.len(), 1);
        assert_eq!(short.plain[0].as_str(), "A\nB");
        let source = (0..=MAX_LINES)
            .map(|i| format!("第{i}行"))
            .collect::<Vec<_>>();
        assert_eq!(parse(&source[..BLOCK_LINES].join("\n")).plain.len(), 1);
        let long = parse(&source.join("\n"));
        assert!(long.timed.is_empty());
        assert_eq!(long.plain.len(), MAX_LINES.div_ceil(BLOCK_LINES));
        assert!(long.plain.iter().all(|s| s.lines().count() <= BLOCK_LINES));
        assert!(
            long.plain
                .iter()
                .flat_map(|s| s.lines())
                .eq(source[..MAX_LINES].iter().map(String::as_str))
        );
    }
    #[test]
    fn mixed_lyrics_keep_only_timed_lines_and_truncate_on_character_boundaries() {
        let label = "海".repeat(257);
        let mixed = parse(&format!("intro\n[00:02]{label}\n[00:02]{label}\noutro"));
        assert!(mixed.plain.is_empty());
        assert_eq!(mixed.timed.len(), 1);
        assert_eq!(mixed.timed[0].1.as_str(), "海".repeat(256));
    }
    #[test]
    fn progressive_position_accepts_multibyte_and_repeated_lyrics() {
        let lyrics = parse(
            "[00:00]<00:00>青<00:01>山<00:03>\n[00:00]blue hills\n[00:00]qing shan\n[00:03]海",
        );
        assert_eq!(lyrics.timed[0].1.as_str(), "青山");
        assert_eq!(lyrics.highlight(0, 500, 4000), 3);
        assert_eq!(lyrics.highlight(0, 1050, 4000), 6);
        assert_eq!(lyrics.extra[0].roman.as_deref(), Some("qing shan"));
    }
    #[test]
    fn prefers_sidecar_without_touching_track() -> std::io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let track = tmp.path().join("Test.wav");
        fs::write(track.with_extension("lrc"), "[00:02]Demo")?;
        fs::write(track.with_extension("trans.lrc"), "[00:02]Text")?;
        fs::write(track.with_extension("roma.lrc"), "[00:02]Roman")?;
        let lyrics = read(&track);
        assert_eq!(lyrics.timed, [(2000, "Demo".into())]);
        assert_eq!(lyrics.extra[0].translation.as_deref(), Some("Text"));
        assert_eq!(lyrics.extra[0].roman.as_deref(), Some("Roman"));
        assert!(!track.exists());
        Ok(())
    }
}
