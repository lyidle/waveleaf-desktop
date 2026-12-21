//! Serialize playback saves and synchronous settings changes for one locked profile.
use super::{Config, Message};
use anyhow::{Result, ensure};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    thread::{self, JoinHandle},
    time::Duration,
};

// Only these fields change without a synchronous Store::save. Avoid cloning the
// entire favorites set and palette collection on each track or volume change.
struct Playback {
    eq: Arc<crate::domain::equalizer::Equalizer>,
    listening: std::sync::Arc<crate::domain::listening::Listening>,
    recent: Vec<PathBuf>,
    volume: u8,
    play_mode: crate::domain::queue::PlayMode,
}

#[derive(Default)]
struct Slot {
    pending: Option<Playback>,
    error: Option<anyhow::Error>,
}

enum Command {
    Playback,
    Sync(Option<Box<Config>>, mpsc::Sender<Result<()>>),
    Stop,
}

pub(super) struct Writer {
    slot: Arc<Mutex<Slot>>,
    tx: mpsc::Sender<Command>,
    worker: Option<JoinHandle<()>>,
}

impl Writer {
    pub fn start(
        mut current: Config,
        failures: async_channel::Sender<()>,
        mut write: impl FnMut(&Config, bool) -> Result<()> + Send + 'static,
    ) -> Result<Self> {
        let slot = Arc::new(Mutex::new(Slot::default()));
        let queue = slot.clone();
        let (tx, rx) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("waveleaf-settings".into())
            .spawn(move || {
                let mut dirty = false;
                while let Ok(mut command) = rx.recv() {
                    if matches!(command, Command::Playback) {
                        // One wake per occupied slot. A commit, flush or shutdown
                        // ends this fixed coalescing window immediately.
                        if let Ok(urgent) = rx.recv_timeout(Duration::from_millis(80)) {
                            command = urgent;
                        }
                        let update = queue.lock().unwrap().pending.take().unwrap();
                        current.recent = update.recent;
                        current.listening = update.listening;
                        current.volume = update.volume;
                        current.eq = update.eq;
                        current.play_mode = update.play_mode;
                        dirty = true;
                    }
                    match command {
                        Command::Playback => {
                            let result = write(&current, false);
                            dirty = result.is_err();
                            if let Err(error) = result {
                                let mut state = queue.lock().unwrap();
                                if state.pending.is_none() {
                                    state.error = Some(error);
                                    drop(state);
                                    let _ = failures.try_send(());
                                }
                            }
                        }
                        Command::Sync(next, reply) => {
                            // A full commit supersedes pending playback. A failed
                            // commit must never become the base for future saves.
                            let result = if dirty || next.is_some() {
                                write(next.as_deref().unwrap_or(&current), next.is_some())
                            } else {
                                Ok(())
                            };
                            if result.is_ok() {
                                if let Some(next) = next {
                                    current = *next;
                                }
                                dirty = false;
                            }
                            queue.lock().unwrap().error = None;
                            let _ = reply.send(result);
                        }
                        Command::Stop => {
                            if dirty {
                                let _ = write(&current, false);
                            }
                            break;
                        }
                    }
                }
            })?;
        Ok(Self {
            slot,
            tx,
            worker: Some(worker),
        })
    }

    pub fn enqueue(&self, cfg: &Config) -> Result<()> {
        let update = Playback {
            listening: cfg.listening.clone(),
            recent: cfg.recent.clone(),
            volume: cfg.volume,
            eq: cfg.eq.clone(),
            play_mode: cfg.play_mode,
        };
        let mut slot = self.slot.lock().unwrap();
        if slot.pending.is_none() {
            ensure!(
                self.tx.send(Command::Playback).is_ok(),
                Message::new("操作未完成，请重试")
            );
        }
        slot.pending = Some(update);
        slot.error = None;
        Ok(())
    }

    pub fn sync(&self, next: Option<&Config>) -> Result<()> {
        let (reply, response) = mpsc::channel();
        let command = Command::Sync(next.map(|cfg| Box::new(cfg.clone())), reply);
        ensure!(
            self.tx.send(command).is_ok(),
            Message::new("操作未完成，请重试")
        );
        response
            .recv()
            .map_err(|_| Message::new("操作未完成，请重试"))?
    }

    pub fn take_error(&self) -> Option<anyhow::Error> {
        self.slot.lock().unwrap().error.take()
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Stop);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Store;

    #[test]
    fn blocked_write_keeps_only_the_latest_pending_playback() -> Result<()> {
        let (record, writes) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (failures, errors) = async_channel::bounded(1);
        let mut cfg = Config::default();
        let writer = Writer::start(cfg.clone(), failures, move |c, _| {
            record.send(c.volume)?;
            if c.volume == 0 {
                gate.recv_timeout(Duration::from_secs(5))?;
            }
            Ok(())
        })?;
        cfg.volume = 0;
        writer.enqueue(&cfg)?;
        assert_eq!(writes.recv_timeout(Duration::from_secs(5))?, 0);
        // The worker is inside write() until this producer releases it.
        for volume in 1..=100 {
            cfg.volume = volume;
            writer.enqueue(&cfg)?;
        }
        release.send(())?;
        writer.sync(None)?;
        drop(writer);
        assert_eq!(writes.try_iter().collect::<Vec<_>>(), [100]);
        assert!(errors.is_empty());
        Ok(())
    }

    #[test]
    fn commits_and_shutdown_preserve_the_latest_successful_settings() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let (mut db, mut cfg) = Store::open(tmp.path().to_owned())?;
        let (failures, errors) = async_channel::bounded(1);
        cfg.volume = 14;
        db.save_playback(&cfg, &failures)?;
        cfg.volume = 35;
        cfg.output = "Demo".into();
        cfg.favorites.insert(db.root.join("example.mp3"));
        db.save(&cfg)?;
        let committed = Store::read_settings(&db.root)?.unwrap();
        assert_eq!(committed.volume, 35);
        assert_eq!(committed.output, "Demo");
        cfg.volume = 52;
        db.save_playback(&cfg, &failures)?;
        let mut invalid = cfg.clone();
        invalid.output = "Rejected".into();
        invalid.mode = 9;
        assert!(db.save(&invalid).is_err());
        db.flush()?;
        let previous = Store::read_settings(&db.root)?.unwrap();
        assert_eq!(previous.output, "Demo");
        assert_eq!(previous.volume, 52);
        cfg.volume = 73;
        cfg.play_mode = crate::domain::queue::PlayMode::Shuffle;
        cfg.remember(&db.root.join("example.mp3"));
        db.save_playback(&cfg, &failures)?;
        drop(db);
        let (_db, restored) = Store::open(tmp.path().to_owned())?;
        assert_eq!(restored.output, "Demo");
        assert_eq!(restored.favorites, cfg.favorites);
        assert_eq!(restored.recent, cfg.recent);
        assert_eq!(restored.volume, 73);
        assert_eq!(restored.play_mode, cfg.play_mode);
        assert!(errors.is_empty());
        Ok(())
    }
}
