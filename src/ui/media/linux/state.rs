use std::{collections::HashMap, io::Write, time::Instant};
use zbus::zvariant::{ObjectPath, Value};

#[derive(Default)]
pub(super) struct State {
    pub id: u64,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub length: u64,
    pub playing: bool,
    pub position: u64,
    pub changed: Option<Instant>,
    pub volume: f64,
    pub artwork: Option<tempfile::NamedTempFile>,
}

pub(super) fn micros(ms: u64) -> i64 {
    ms.saturating_mul(1_000).min(i64::MAX as u64) as i64
}

impl State {
    pub fn status(&self) -> &'static str {
        if self.playing {
            "Playing"
        } else if self.changed.is_some() {
            "Paused"
        } else {
            "Stopped"
        }
    }
    pub fn position(&self) -> u64 {
        let elapsed = if self.playing {
            self.changed
                .map_or(0, |time| time.elapsed().as_millis() as u64)
        } else {
            0
        };
        self.position.saturating_add(elapsed).min(self.length)
    }
    pub fn path(&self) -> ObjectPath<'static> {
        ObjectPath::try_from(format!("/org/mpris/MediaPlayer2/track/{}", self.id))
            .expect("integer track ID")
    }
    pub fn metadata(&self) -> HashMap<String, Value<'static>> {
        let mut items = HashMap::from([
            ("mpris:trackid".into(), Value::from(self.path())),
            ("mpris:length".into(), Value::I64(micros(self.length))),
            ("xesam:title".into(), Value::from(self.title.clone())),
            (
                "xesam:artist".into(),
                Value::from(vec![self.artist.clone()]),
            ),
            ("xesam:album".into(), Value::from(self.album.clone())),
        ]);
        if let Some(file) = &self.artwork
            && let Ok(url) = url::Url::from_file_path(file.path())
        {
            items.insert("mpris:artUrl".into(), Value::from(url.to_string()));
        }
        items
    }
    pub fn cover(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        let mut image = tempfile::Builder::new()
            .prefix("waveleaf-")
            .suffix(".png")
            .tempfile()?;
        image.write_all(bytes)?;
        self.artwork = Some(image);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_is_bounded_and_tracks_do_not_share_an_id() {
        let mut state = State {
            length: 900,
            position: 850,
            changed: Some(Instant::now() - std::time::Duration::from_secs(2)),
            ..State::default()
        };
        assert_eq!(state.position(), 850);
        state.playing = true;
        assert_eq!(state.position(), 900);
        let path = state.path();
        state.id += 1;
        assert_ne!(state.path(), path);
        assert_eq!(micros(99), 99000);
        assert_eq!(micros(u64::MAX), i64::MAX);
    }
}
