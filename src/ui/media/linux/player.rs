use super::{
    Command, Sender,
    state::{State, micros},
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
};
use zbus::zvariant::{ObjectPath, Value};

pub(super) struct Root;
#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    #[zbus(property)]
    fn can_quit(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn can_raise(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn identity(&self) -> &str {
        "Waveleaf"
    }
    #[zbus(property)]
    fn desktop_entry(&self) -> &str {
        "waveleaf"
    }
    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<&str> {
        vec![]
    }
    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<&str> {
        vec![]
    }
    fn raise(&self) -> zbus::fdo::Result<()> {
        Err(zbus::fdo::Error::NotSupported("Raise".into()))
    }
    fn quit(&self) -> zbus::fdo::Result<()> {
        Err(zbus::fdo::Error::NotSupported("Quit".into()))
    }
}

pub(super) struct Player {
    pub state: Arc<Mutex<State>>,
    pub tx: Sender<Command>,
}
impl Player {
    fn read(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn dispatch(&self, command: Command) {
        let _ = self.tx.try_send(command);
    }
}
#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Player {
    fn next(&self) {
        self.dispatch(Command::Next);
    }
    fn previous(&self) {
        self.dispatch(Command::Previous);
    }
    fn play(&self) {
        self.dispatch(Command::Play);
    }
    fn play_pause(&self) {
        self.dispatch(Command::Toggle);
    }
    fn pause(&self) {
        self.dispatch(Command::Pause);
    }
    fn stop(&self) {
        self.dispatch(Command::Stop);
    }
    fn open_uri(&self, _uri: &str) -> zbus::fdo::Result<()> {
        Err(zbus::fdo::Error::NotSupported("OpenUri".into()))
    }
    fn seek(&self, offset: i64) {
        let s = self.read();
        let pos = micros(s.position()).saturating_add(offset).max(0);
        if pos > micros(s.length) {
            self.dispatch(Command::Next);
        } else {
            self.dispatch(Command::Seek(pos as u64 / 1000));
        }
    }
    fn set_position(&self, track_id: ObjectPath<'_>, position: i64) {
        let s = self.read();
        if track_id == s.path() && (0..=micros(s.length)).contains(&position) {
            self.dispatch(Command::Seek(position as u64 / 1000));
        }
    }
    #[zbus(signal)]
    async fn seeked(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        position: i64,
    ) -> zbus::Result<()>;
    #[zbus(property)]
    fn playback_status(&self) -> &str {
        self.read().status()
    }
    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, Value<'static>> {
        self.read().metadata()
    }
    #[zbus(property)]
    fn rate(&self) -> f64 {
        1.
    }
    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        1.
    }
    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        1.
    }
    #[zbus(property)]
    fn volume(&self) -> f64 {
        self.read().volume
    }
    #[zbus(property)]
    fn set_volume(&mut self, volume: f64) {
        if volume.is_finite() {
            self.dispatch(Command::Volume((volume.clamp(0., 1.) * 100.).round() as u8));
        }
    }
    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        micros(self.read().position())
    }
    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_play(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_pause(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_seek(&self) -> bool {
        self.read().length > 0
    }
    #[zbus(property)]
    fn can_control(&self) -> bool {
        true
    }
}
