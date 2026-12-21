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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Period {
    Week,
    Month,
    Year,
    #[default]
    All,
}
impl Period {
    fn start(self, now: chrono::NaiveDate) -> Option<i32> {
        let today = now.num_days_from_ce();
        match self {
            Self::Week => Some(today - 6),
            Self::Month => Some(today - 29),
            Self::Year => Some(today - now.ordinal0() as i32),
            Self::All => None,
        }
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct TrackTime {
    pub(crate) total: Totals,
    pub(crate) days: BTreeMap<i32, Totals>,
}
impl TrackTime {
    fn get(&self, range: Option<std::ops::RangeInclusive<i32>>) -> Totals {
        let Some(range) = range else {
            return self.total;
        };
        let mut sum = Totals::default();
        for (_, v) in self.days.range(range) {
            sum.add(*v)
        }
        sum
    }
}
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listening {
    pub(crate) tracks: BTreeMap<PathBuf, TrackTime>,
    pub(crate) hours: [u64; 24],
    pub(crate) daily: BTreeMap<i32, [u64; 24]>,
}

#[derive(Default)]
pub struct Snapshot<'a> {
    pub tracks: HashMap<&'a Path, Totals>,
    pub hours: [u64; 24],
    pub total: Totals,
}

impl Listening {
    pub fn plays(&self, path: &Path) -> u64 {
        self.tracks.get(path).map_or(0, |track| track.total.plays)
    }
    pub fn valid_paths(&self) -> bool {
        self.tracks.keys().all(|p| p.is_absolute())
    }
    pub fn snapshot(&self, period: Period) -> Snapshot<'_> {
        self.snapshot_at(period, Local::now().date_naive())
    }
    fn snapshot_at(&self, period: Period, today: chrono::NaiveDate) -> Snapshot<'_> {
        let mut data = Snapshot::default();
        let range = period
            .start(today)
            .map(|first| first..=today.num_days_from_ce());
        for (path, entry) in &self.tracks {
            let counts = entry.get(range.clone());
            if counts.millis > 0 || counts.plays > 0 {
                data.tracks.insert(path.as_path(), counts);
                data.total.add(counts);
            }
        }
        if let Some(range) = range {
            for (_, hours) in self.daily.range(range) {
                for (slot, value) in data.hours.iter_mut().zip(hours) {
                    *slot = slot.saturating_add(*value)
                }
            }
        } else {
            data.hours = self.hours;
        }
        data
    }

    // Lifetime totals are kept separately. Daily buckets need only cover
    // this calendar year and the 30-day window crossing New Year's Day.
    fn prune(&mut self, today: chrono::NaiveDate) {
        let first = today.num_days_from_ce() - 29.max(today.ordinal0() as i32);
        if self
            .daily
            .first_key_value()
            .is_some_and(|(&day, _)| day < first)
        {
            self.daily.retain(|day, _| *day >= first);
            for t in self.tracks.values_mut() {
                if t.days.first_key_value().is_some_and(|(&d, _)| d < first) {
                    t.days.retain(|day, _| *day >= first);
                }
            }
        }
    }

    pub fn add(&mut self, path: &Path, ms: u64, first: bool) {
        self.add_at(path, ms, first, Local::now());
    }
    pub(crate) fn add_at<T: TimeZone>(
        &mut self,
        path: &Path,
        ms: u64,
        first: bool,
        end: DateTime<T>,
    ) {
        if ms == 0 {
            return;
        }
        self.prune(end.date_naive());
        if !self.tracks.contains_key(path) {
            self.tracks.insert(path.to_owned(), TrackTime::default());
        }
        let track = self.tracks.get_mut(path).unwrap();
        track.total.add(Totals {
            plays: u64::from(first),
            millis: ms,
        });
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
            let daily = self.daily.entry(date).or_default();
            daily[hour] = daily[hour].saturating_add(span);
            // Walking back from the end of the audible interval assigns
            // one play to the day the interval started, even at midnight.
            track.days.entry(date).or_default().add(Totals {
                plays: u64::from(first && span == remaining),
                millis: span,
            });
            self.hours[hour] = self.hours[hour].saturating_add(span);
            cursor -= chrono::Duration::milliseconds(span as i64);
            remaining -= span;
        }
    }
    pub fn move_tracks(&mut self, paths: &HashMap<PathBuf, PathBuf>) {
        // Extract all old paths first. A batch can swap two filenames.
        let moved: Vec<_> = paths
            .iter()
            .filter_map(|(from, to)| self.tracks.remove(from).map(|v| (to, v)))
            .collect();
        for (new, log) in moved {
            let dest = self.tracks.entry(new.clone()).or_default();
            dest.total.add(log.total);
            for (day, counts) in log.days {
                dest.days.entry(day).or_default().add(counts)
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
            counts.tracks[file].total,
            Totals {
                millis: 1400,
                plays: 1
            }
        );
        assert_eq!(counts.hours[23], 600);
        assert_eq!(counts.hours[0], 800);
        let date = midnight.num_days_from_ce();
        assert_eq!(counts.daily[&date].iter().sum::<u64>(), 800);
        assert_eq!(counts.tracks[file].days[&(date - 1)].plays, 1);
        assert_eq!(counts.tracks[file].days[&date].plays, 0);
    }
    #[test]
    fn periods_follow_local_calendar_boundaries_and_moves() {
        let mut log = Listening::default();
        let now = Utc.with_ymd_and_hms(2027, 1, 4, 12, 0, 1).unwrap();
        let a = Path::new("a.flac");
        let b = Path::new("b.flac");
        for age in [370, 30, 29, 7, 6, 4, 3, 1, 0] {
            log.add_at(a, 1000, true, now - chrono::Duration::days(age));
        }
        log.add_at(b, 550, true, now);
        log.move_tracks(&HashMap::from([
            (a.to_owned(), b.to_owned()),
            (b.to_owned(), a.to_owned()),
        ]));
        let bytes = serde_json::to_vec(&log).unwrap();
        let log: Listening = serde_json::from_slice(&bytes).unwrap();
        for (p, plays) in [
            (Period::Week, 5),
            (Period::Month, 7),
            (Period::Year, 3),
            (Period::All, 9),
        ] {
            let r = log.snapshot_at(p, now.date_naive());
            assert_eq!(r.tracks[b].plays, plays);
            assert_eq!(r.total.plays, plays + 1);
            assert_eq!(r.total.millis, plays * 1000 + 550);
            assert_eq!(r.hours[12], r.total.millis);
            assert_eq!(r.hours.iter().sum::<u64>(), r.total.millis);
        }
        assert_eq!(log.daily.len(), 7);
    }
}
