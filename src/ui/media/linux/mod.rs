//! One MPRIS endpoint per live player. Only transport changes cross D-Bus.
mod player;
mod state;

use super::{Command, Result, Sender, Window};
use crate::storage::library::Tags;
use player::{Player, Root};
use state::State;
use std::{
    cell::Cell,
    sync::{Arc, Mutex, mpsc},
};
use zbus::{blocking::connection::Builder, zvariant::Value};

pub(super) struct Target;
pub(super) struct Session {
    send: mpsc::Sender<Update>,
    volume: Cell<Option<u8>>,
}
enum Update {
    Metadata(String, String, String, u64),
    Cover(Vec<u8>),
    Playback(bool, u64, u64),
    Volume(u8),
}

impl Target {
    pub(super) fn of(_: &Window) -> Option<Self> {
        std::env::var_os("DBUS_SESSION_BUS_ADDRESS")
            .or_else(|| std::env::var_os("XDG_RUNTIME_DIR"))
            .map(|_| Self)
    }

    pub(super) fn connect(&self, tx: Sender<Command>) -> Result<Session> {
        let (send, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("waveleaf-mpris".into())
            .spawn(move || {
                if let Err(e) = serve(tx, rx) {
                    eprintln!("MPRIS: {e}");
                }
            })?;
        Ok(Session {
            send,
            volume: Cell::new(None),
        })
    }
}

impl Session {
    pub(super) fn metadata(&self, tags: &Tags) -> Result<()> {
        self.send.send(Update::Metadata(
            tags.title.clone(),
            tags.artist.clone(),
            tags.album.clone(),
            tags.millis,
        ))?;
        Ok(())
    }
    pub(super) fn playback(&self, playing: bool, duration: u64, position: u64) -> Result<()> {
        self.send
            .send(Update::Playback(playing, duration, position))?;
        Ok(())
    }
    pub(super) fn volume(&self, value: u8) -> Result<()> {
        if self.volume.replace(Some(value)) != Some(value) {
            self.send.send(Update::Volume(value))?;
        }
        Ok(())
    }
    pub(super) fn cover(&self, bytes: &[u8]) -> Result<()> {
        if !bytes.is_empty() {
            self.send.send(Update::Cover(bytes.to_vec()))?;
        }
        Ok(())
    }
}

const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

fn serve(tx: Sender<Command>, rx: mpsc::Receiver<Update>) -> Result<()> {
    let state = Arc::new(Mutex::new(State::default()));
    let player = Player {
        state: state.clone(),
        tx,
    };
    let bus = Builder::session()?
        .name(format!(
            "org.mpris.MediaPlayer2.waveleaf.instance{}",
            std::process::id()
        ))?
        .serve_at(PATH, Root)?
        .serve_at(PATH, player)?
        .build()?;
    for update in rx {
        let mut changed = std::collections::HashMap::<&str, Value<'static>>::new();
        let mut seeked = None;
        {
            let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
            match update {
                Update::Metadata(title, artist, album, length) => {
                    *s = State {
                        id: s.id.wrapping_add(1),
                        title,
                        artist,
                        album,
                        length,
                        volume: s.volume,
                        ..State::default()
                    };
                    changed.insert("Metadata", Value::from(s.metadata()));
                }
                Update::Cover(bytes) => {
                    s.cover(&bytes)?;
                    changed.insert("Metadata", Value::from(s.metadata()));
                }
                Update::Playback(playing, length, pos) => {
                    if s.position().abs_diff(pos) > 500 {
                        seeked = Some(state::micros(pos));
                    }
                    s.playing = playing;
                    s.position = pos;
                    s.changed = Some(std::time::Instant::now());
                    if s.length != length {
                        s.length = length;
                        changed.insert("Metadata", Value::from(s.metadata()));
                    }
                    changed.insert("PlaybackStatus", Value::from(s.status()));
                }
                Update::Volume(vol) => {
                    s.volume = f64::from(vol) / 100.;
                    changed.insert("Volume", Value::F64(s.volume));
                }
            }
        }
        bus.emit_signal(
            None::<&str>,
            PATH,
            "org.freedesktop.DBus.Properties",
            "PropertiesChanged",
            &(PLAYER, changed, Vec::<&str>::new()),
        )?;
        if let Some(at) = seeked {
            bus.emit_signal(None::<&str>, PATH, PLAYER, "Seeked", &(at,))?;
        }
    }
    Ok(())
}
