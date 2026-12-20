//! Open only the current song's local lyrics when the listener expands the player.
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
}

pub(super) fn read(path: &Path) -> Lyrics {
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
        };
    }
    for (time, _) in &mut timed {
        *time = time.saturating_add_signed(-i64::from(offset));
    }
    timed.sort_by_key(|(ms, _)| *ms);
    // Keep translations with their original and share repeated timestamp labels.
    timed.dedup_by(|(t, line), (prev, text)| {
        if t != prev {
            return false;
        }
        if text.len() < 1024 && text != line {
            *text = format!("{text}  /  {line}").into();
        }
        true
    });
    Lyrics {
        timed,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_timestamps_offset_and_translation() {
        let l = parse("\u{feff}[ti:test]\n[00:04.5][00:01.04]一\n[00:04.500]two\n[offset:40]");
        assert_eq!(l.timed, [(1000, "一".into()), (4460, "一  /  two".into())]);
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
    fn prefers_sidecar_without_touching_track() -> std::io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let track = tmp.path().join("Test.wav");
        fs::write(track.with_extension("lrc"), "[00:02]Demo")?;
        assert_eq!(read(&track).timed, [(2000, "Demo".into())]);
        assert!(!track.exists());
        Ok(())
    }
}
