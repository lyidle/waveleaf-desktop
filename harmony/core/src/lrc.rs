use super::{cell, timestamp::timestamp};

#[derive(Default)]
pub struct Lyrics {
    lines: Vec<(i64, String)>,
    timed: bool,
}

impl Lyrics {
    pub fn parse(raw: &str) -> Self {
        let mut indexed = Vec::new();
        let mut plain = Vec::new();
        let mut shift = 0i32;
        let mut remaining = 512 * 1024;
        for line in raw.trim_start_matches('\u{feff}').lines().take(12000) {
            let mut text = line.trim();
            let mut stamps = Vec::new();
            while let Some((tag, tail)) = text.strip_prefix('[').and_then(|v| v.split_once(']')) {
                if let Some(offset) = tag.strip_prefix("offset:") {
                    shift = offset.trim().parse().unwrap_or_default();
                } else if let Some(time) = timestamp(tag)
                    && stamps.len() < 32
                {
                    stamps.push(time as i64);
                }
                text = tail.trim_start();
            }
            if text.is_empty() {
                continue;
            }
            if stamps.is_empty() {
                plain.push((-1, text.to_owned()));
            }
            for ms in stamps {
                if remaining < text.len() || indexed.len() == 16000 {
                    break;
                }
                remaining -= text.len();
                indexed.push((ms, text));
            }
        }
        if indexed.is_empty() {
            return Self {
                lines: plain,
                timed: false,
            };
        }
        indexed.sort_by_key(|v| v.0);
        let mut lines: Vec<(i64, String)> = Vec::new();
        for (at, text) in indexed {
            let ms = (at - i64::from(shift)).max(0);
            if let Some((stamp, label)) = lines.last_mut()
                && *stamp == ms
            {
                if label != text {
                    label.push('\n');
                    label.push_str(text);
                }
            } else {
                lines.push((ms, text.into()));
            }
        }
        Self { lines, timed: true }
    }

    pub fn rows(&self) -> String {
        self.lines
            .iter()
            .map(|(ms, text)| format!("{ms}\t{}", cell(text)))
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn index(&self, position: i64) -> i64 {
        if !self.timed {
            return -1;
        }
        self.lines.partition_point(|(ms, _)| *ms <= position) as i64 - 1
    }
}

#[test]
fn timestamp_offset_groups_translations() {
    let l = Lyrics::parse("[00:03.1][00:01]sky\n[00:01]天空\n[offset:50]");
    assert_eq!(l.rows(), "950\tsky%0A天空\n3050\tsky");
    assert_eq!(l.index(949), -1);
    assert_eq!(l.index(950), 0);
    assert_eq!(l.index(4000), 1);
}
