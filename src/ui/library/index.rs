use super::{Config, Library, ScrollStrategy, Sort, Track, px, sorting};
use crate::domain::catalog::Rule;

// Non-empty 1K blocks of the build-time pinyin index, with zero for other scripts.
fn first_letter(ch: char) -> u8 {
    const PAGES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/index.pages"));
    const INITIALS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/index.initials"));
    let code = ch as usize;
    match PAGES[code / 1024] {
        0 => 0,
        page => INITIALS[(usize::from(page) - 1) * 1024 + code % 1024],
    }
}

const LABELS: &str = "0ABCDEFGHIJKLMNOPQRSTUVWXYZ#";
const MIN_ROWS: usize = 16;

// One label per section, independent of the window size and track count.
pub struct Section {
    pub label: &'static str,
    pub row: Option<usize>,
}

pub struct Sections {
    pub marks: Vec<Section>,
}

pub(super) fn initial(name: &str) -> usize {
    let other = LABELS.len() - 1;
    let Some(ch) = name.trim_start().chars().next() else {
        return other;
    };
    match ch {
        '0'..='9' | '０'..='９' => 0,
        'Ａ'..='Ｚ' => ch as usize - 'Ａ' as usize + 1,
        'ａ'..='ｚ' => ch as usize - 'ａ' as usize + 1,
        _ => {
            let letter = if ch.is_ascii() {
                ch as u8
            } else {
                first_letter(ch)
            };
            if letter.is_ascii_alphabetic() {
                usize::from(letter.to_ascii_uppercase() - b'A') + 1
            } else {
                other
            }
        }
    }
}

impl Sections {
    fn build(rows: impl Iterator<Item = usize>, desc: bool) -> Option<Self> {
        let mut first = [None; LABELS.len()];
        for (row, group) in rows.enumerate() {
            first[group].get_or_insert(row);
        }
        let count = first.iter().flatten().count();
        if count < 2 {
            return None;
        }
        // Sparse results get a shorter rail with no dead space.
        let mut marks = Vec::with_capacity(LABELS.len());
        for (index, row) in first.into_iter().enumerate() {
            if row.is_some() || count >= LABELS.len() / 2 {
                marks.push(Section {
                    label: &LABELS[index..index + 1],
                    row,
                });
            }
        }
        if desc {
            marks.reverse();
        }
        Some(Self { marks })
    }

    fn nearest(&self, slot: usize) -> Option<(usize, usize)> {
        if let Some(row) = self.marks.get(slot)?.row {
            return Some((slot, row));
        }
        self.marks
            .iter()
            .enumerate()
            .filter_map(|(idx, mark)| Some((idx, mark.row?)))
            .min_by_key(|(idx, _)| idx.abs_diff(slot))
    }

    fn at_row(&self, row: usize) -> Option<usize> {
        self.marks
            .iter()
            .rposition(|mark| mark.row.is_some_and(|start| start <= row))
    }
}

fn sections(
    tracks: &[Track],
    rows: &[usize],
    sort: Sort,
    desc: bool,
    indexed: bool,
) -> Option<Sections> {
    if !indexed
        || rows.len() < MIN_ROWS
        || !matches!(
            sort,
            Sort::Folder | Sort::Title | Sort::Album | Sort::Artist
        )
    {
        return None;
    }
    let mut index = Sections::build(
        rows.iter().map(|&id| {
            let tags = &tracks[id].tags;
            initial(match sort {
                Sort::Artist => &tags.artist,
                Sort::Album => &tags.album,
                _ => &tags.title,
            })
        }),
        desc,
    )?;
    // Non-alphabetic artist and album names share the trailing unknown bucket.
    if desc && matches!(sort, Sort::Album | Sort::Artist) && index.marks[0].label == "#" {
        index.marks.rotate_left(1);
    }
    Some(index)
}

impl Library {
    pub fn active_section(&self) -> Option<usize> {
        let sections = self.sections.as_ref()?;
        if self.dragging.is_some() || self.sort == Sort::Folder {
            return self.dragging;
        }
        let scroll = self.scroll.0.borrow();
        let size = scroll.last_item_size?;
        // GPUI rounds layout to device pixels. At fractional scales even a
        // subpixel difference per row accumulates over thousands of songs.
        let row_height = size.contents.height / self.visible.len() as f32;
        let offset = -scroll.base_handle.offset().y;
        let row = if offset + size.item.height >= size.contents.height - px(0.5) {
            self.visible.len() - 1
        } else {
            ((offset + px(0.5)) / row_height) as usize
        };
        sections.at_row(row)
    }

    pub(super) fn order(&mut self, c: &Config) {
        self.dragging = None;
        let key = self.key(c);
        sorting::sort_tracks(
            &self.tracks,
            &mut self.visible,
            Rule {
                sort: self.sort,
                descending: self.desc,
            },
            c,
            &key,
        );
        self.sections = sections(
            &self.tracks,
            &self.visible,
            self.sort,
            self.desc,
            !self.busy,
        );
    }

    pub fn jump_to_section(&mut self, slot: usize) -> bool {
        // Keep the original path order and playback queue until the user
        // actually asks for an alphabetical list.
        if self.sort == Sort::Folder && self.sections.is_some() {
            self.sort = Sort::Title;
            sorting::titles(&self.tracks, &mut self.visible, self.desc);
            self.sections = sections(
                &self.tracks,
                &self.visible,
                self.sort,
                self.desc,
                !self.busy,
            );
        }
        let Some((slot, row)) = self.sections.as_ref().and_then(|s| s.nearest(slot)) else {
            return false;
        };
        if self.dragging == Some(slot) {
            return false;
        }
        self.dragging = Some(slot);
        self.scroll.scroll_to_item_strict(row, ScrollStrategy::Top);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Config, LABELS, MIN_ROWS, Rule, Sections, Sort, Track, initial, sections, sorting,
    };
    fn order_rows(
        tracks: &[Track],
        rows: &mut [usize],
        sort: Sort,
        desc: bool,
        indexed: bool,
    ) -> Option<Sections> {
        sorting::sort_tracks(
            tracks,
            rows,
            Rule {
                sort,
                descending: desc,
            },
            &Config::default(),
            "All",
        );
        sections(tracks, rows, sort, desc, indexed)
    }
    use crate::storage::library::Tags;

    fn track(id: usize) -> Track {
        let start = LABELS.as_bytes()[id % LABELS.len()] as char;
        Track {
            path: format!("{id}.mp3").into(),
            size: 0,
            modified: 0,
            tags: Tags {
                title: format!("{start} {id}"),
                artist: if id.is_multiple_of(2) { "周" } else { "陈" }.into(),
                album: if id.is_multiple_of(3) { "蓝" } else { "" }.into(),
                millis: id as u64,
                ..Default::default()
            },
            search: String::new(),
        }
    }

    #[test]
    fn digits_latin_pinyin_and_symbols() {
        for (name, expected) in [
            ("  99", "0"),
            ("３", "0"),
            ("a", "A"),
            ("Z", "Z"),
            ("Ｗ", "W"),
            ("ｂ", "B"),
            ("爱", "A"),
            ("遥远的歌", "Y"),
            ("聽", "T"),
            ("周杰伦", "Z"),
            ("", "#"),
            ("   ", "#"),
            ("#1", "#"),
            ("🎵", "#"),
            ("かな", "#"),
        ] {
            let group = initial(name);
            assert_eq!(&LABELS[group..=group], expected, "{name}");
        }
    }

    #[test]
    fn short_single_and_missing_sections() {
        let tracks = (0..MIN_ROWS).map(track).collect::<Vec<_>>();
        let mut rows = (0..MIN_ROWS - 1).collect::<Vec<_>>();
        assert!(order_rows(&tracks, &mut rows, Sort::Title, false, true).is_none());
        assert!(Sections::build(std::iter::repeat_n(1, 5000), false).is_none());
        let filtered = Sections::build((0..28).filter(|&n| n != 1 && n != 27), false).unwrap();
        assert_eq!(filtered.nearest(0), Some((0, 0)));
        assert_eq!(filtered.nearest(1), Some((0, 0)));
        assert_eq!(filtered.nearest(27), Some((26, 25)));
        assert_eq!(filtered.nearest(28), None);
    }

    #[test]
    fn long_library_jumps_to_first_visible_row_in_either_direction() {
        let tracks = (0..5040).map(track).collect::<Vec<_>>();
        let mut rows = (0..tracks.len()).rev().collect::<Vec<_>>();
        let before = rows.clone();
        assert!(order_rows(&tracks, &mut rows, Sort::Folder, false, true).is_some());
        assert_eq!(rows, before);
        assert!(order_rows(&tracks, &mut rows, Sort::Folder, false, false).is_none());
        assert_eq!(rows, before);
        for desc in [false, true] {
            let index = order_rows(&tracks, &mut rows, Sort::Title, desc, true).unwrap();
            assert_eq!(index.marks.len(), 28);
            for (slot, mark) in index.marks.iter().enumerate() {
                let first = slot * 180;
                assert_eq!(mark.row, Some(first));
                assert_eq!(index.at_row(first), Some(slot));
                assert_eq!(index.at_row(first + 179), Some(slot));
                assert!(
                    rows[first..first + 180]
                        .iter()
                        .all(|&id| tracks[id].tags.title.starts_with(mark.label))
                );
            }
        }
    }

    #[test]
    fn filtered_rows_use_the_sorted_column_and_duration_has_no_letters() {
        let tracks = (0..90).map(track).collect::<Vec<_>>();
        let mut rows = (31..61).collect::<Vec<_>>();
        let index = order_rows(&tracks, &mut rows, Sort::Artist, false, true).unwrap();
        assert_eq!(index.marks.len(), 2);
        assert_eq!((index.marks[0].label, index.marks[0].row), ("C", Some(0)));
        assert_eq!((index.marks[1].label, index.marks[1].row), ("Z", Some(15)));
        let index = order_rows(&tracks, &mut rows, Sort::Album, true, true).unwrap();
        assert_eq!((index.marks[0].label, index.marks[0].row), ("L", Some(0)));
        assert_eq!((index.marks[1].label, index.marks[1].row), ("#", Some(10)));
        assert!(order_rows(&tracks, &mut rows, Sort::Duration, true, true).is_none());
        assert!(rows.into_iter().eq((31..61).rev()));
    }
}
