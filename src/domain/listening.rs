//! Time comes from advancing playback, never from a running UI timer.
//! A seek resets the baseline and cannot add the skipped interval.
use chrono::{DateTime, Datelike, Local, TimeZone, Timelike};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
};

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Totals {
    pub plays: u64,
    pub millis: u64,
}
impl Totals {
    pub fn add(&mut self, other: Self) {
        self.plays = self.plays.saturating_add(other.plays);
        self.millis = self.millis.saturating_add(other.millis);
    }
    pub fn metric(&self, by_time: bool) -> u64 {
        if by_time { self.millis } else { self.plays }
    }
}
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listening {
    pub tracks: BTreeMap<PathBuf, Totals>,
    pub hours: [u64; 24],
    date: i32,
    today: [u64; 24],
}
impl Listening {
    pub fn today(&self) -> [u64; 24] {
        self.for_day(Local::now().num_days_from_ce())
    }
    fn for_day(&self, date: i32) -> [u64; 24] {
        if self.date == date {
            self.today
        } else {
            [0; 24]
        }
    }
    pub fn add(&mut self, path: &Path, ms: u64, first: bool) {
        self.add_at(path, ms, first, Local::now());
    }
    fn add_at<T: TimeZone>(&mut self, path: &Path, ms: u64, first: bool, end: DateTime<T>) {
        if ms == 0 {
            return;
        }
        let count = Totals {
            plays: u64::from(first),
            millis: ms,
        };
        if let Some(old) = self.tracks.get_mut(path) {
            old.add(count)
        } else {
            self.tracks.insert(path.to_owned(), count);
        }
        let mut remaining = ms;
        let mut cursor = end;
        while remaining > 0 {
            let last = cursor.clone() - chrono::Duration::milliseconds(1);
            let hour = last.hour() as usize;
            let span = remaining.min(
                u64::from(last.minute() * 60 + last.second()) * 1000
                    + u64::from(last.timestamp_subsec_millis())
                    + 1,
            );
            let date = last.num_days_from_ce();
            if self.date < date {
                self.date = date;
                self.today = [0; 24];
            }
            if date == self.date {
                self.today[hour] = self.today[hour].saturating_add(span);
            }
            self.hours[hour] = self.hours[hour].saturating_add(span);
            cursor -= chrono::Duration::milliseconds(span as i64);
            remaining -= span;
        }
    }
    pub fn move_tracks(&mut self, paths: &HashMap<PathBuf, PathBuf>) {
        for (old, new) in paths {
            if let Some(time) = self.tracks.remove(old) {
                self.tracks.entry(new.clone()).or_default().add(time);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    #[test]
    fn advancing_time_crosses_hour_and_midnight_without_extra_play() {
        let mut counts = Listening::default();
        let midnight = Utc.with_ymd_and_hms(2026, 12, 20, 0, 0, 0).unwrap();
        let file = Path::new("music.flac");
        counts.add_at(
            file,
            1200,
            true,
            midnight + chrono::Duration::milliseconds(600),
        );
        counts.add_at(
            file,
            200,
            false,
            midnight + chrono::Duration::milliseconds(800),
        );
        counts.add_at(file, 0, true, midnight);
        assert_eq!(
            counts.tracks[file],
            Totals {
                millis: 1400,
                plays: 1
            }
        );
        assert_eq!(counts.hours[23], 600);
        assert_eq!(counts.hours[0], 800);
        assert_eq!(
            counts
                .for_day(midnight.num_days_from_ce())
                .iter()
                .sum::<u64>(),
            800
        );
        assert_eq!(counts.for_day(midnight.num_days_from_ce() + 1), [0; 24]);
    }
}
