//! Semantic data colours, independent of navigation and focus colours.
use super::{Ink, blend};
use crate::domain::tones::{contrast, on_color};

pub(super) const SLOTS: usize = 6;
#[derive(Clone, Copy)]
pub(super) struct ChartColors {
    swatches: [u32; SLOTS],
    card: u32,
}

fn legible(color: u32, card: u32) -> u32 {
    if contrast(color, card) >= 3.1 {
        return color;
    }
    let target = on_color(card);
    let (mut lo, mut hi) = (0, 100);
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if contrast(blend(color, target, mid), card) >= 3.1 {
            hi = mid
        } else {
            lo = mid
        }
    }
    blend(color, target, hi)
}

impl ChartColors {
    pub(super) fn new(i: Ink, mono: bool) -> Self {
        let card = i.card;
        let swatches = if mono {
            let faint = legible(blend(i.accent, card, 58), card);
            let strong = blend(i.accent, on_color(card), 58);
            [12, 62, 99, 38, 80, 0].map(|n| legible(blend(faint, strong, n), card))
        } else {
            let base = if i.dark {
                [0x79a9ff, 0x4dd5b0, 0xffbb60, 0xb599ff, 0xff82a7, 0x8bd6ee]
            } else {
                [0x3179ee, 0x049676, 0xec8a14, 0x8854df, 0xe94371, 0x0a90b6]
            };
            base.map(|c| legible(blend(c, i.accent, 9), card))
        };
        Self { swatches, card }
    }
    pub(super) fn at(self, n: usize) -> u32 {
        self.swatches[n]
    }
    pub(super) fn hour(self, h: usize) -> u32 {
        // Move gradually from cool to warm, closing the cycle at midnight.
        let knots = [3, 0, 1, 2, 4, 3];
        let t = h * 5;
        let color = blend(
            self.at(knots[t / 24]),
            self.at(knots[t / 24 + 1]),
            (t % 24 * 100 / 24) as u32,
        );
        legible(color, self.card)
    }
}

// Allocate recognised formats first. Sorting by count cannot let an unusual
// format take the usual FLAC or MP3 colour. Reserve the last swatch for overflow.
pub(super) fn format_slots<'a>(
    labels: impl ExactSizeIterator<Item = &'a str>,
    overflow: bool,
) -> [usize; SLOTS] {
    let len = labels.len();
    let mut taken = [false; SLOTS];
    taken[SLOTS - 1] = overflow;
    let mut slots = [SLOTS; SLOTS];
    for (n, label) in labels.enumerate() {
        let k = match label {
            "MP3" => 0,
            "WAV" => 1,
            "FLAC" => 2,
            "AAC" | "M4A" => 3,
            "OGG" | "OPUS" => 4,
            _ => continue,
        };
        if !taken[k] {
            slots[n] = k;
            taken[k] = true;
        }
    }
    let free = taken
        .iter()
        .enumerate()
        .filter_map(|(n, &used)| (!used).then_some(n));
    for (slot, k) in slots[..len].iter_mut().filter(|v| **v == SLOTS).zip(free) {
        *slot = k;
    }
    slots
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::tones::{PRESETS, Surface};
    use std::collections::HashSet;

    #[test]
    fn series_and_bars_stay_visible_on_every_preset() {
        for p in PRESETS {
            for dark in [false, true] {
                let i = Ink::surface(
                    Surface::new(p.seed, Default::default(), Some(p), dark),
                    dark,
                );
                for mono in [false, true] {
                    let colors = ChartColors::new(i, mono);
                    assert_eq!(
                        colors.swatches.into_iter().collect::<HashSet<_>>().len(),
                        SLOTS
                    );
                    for c in colors
                        .swatches
                        .into_iter()
                        .chain((0..24).map(|h| colors.hour(h)))
                    {
                        assert!(contrast(c, i.card) >= 3.0);
                    }
                }
            }
        }
    }

    #[test]
    fn common_formats_keep_their_colour_when_counts_change() {
        let before = format_slots(["FLAC", "MP3"].into_iter(), false);
        let after = format_slots(["ALAC", "MP3", "AAC", "M4A", "FLAC"].into_iter(), true);
        assert_eq!((before[0], before[1]), (after[4], after[1]));
        assert_eq!(
            after[..5].iter().copied().collect::<HashSet<_>>(),
            (0..5).collect()
        );
    }
}
