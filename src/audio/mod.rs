//! The output stream lives on one worker. Decoding, device negotiation and
//! seeks never block a window event. An epoch invalidates work on rapid skips.
pub(crate) mod length;
mod output;
pub(crate) mod tone;
use crate::domain::equalizer::Equalizer;
pub use output::Devices;
use output::Output;
#[cfg(windows)]
mod meter;
use async_channel::{Receiver, Sender};
use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink, Source};
use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

type SourceFile = Decoder<BufReader<File>>;

/// Only open and decode failures describe the source file. Keep output
/// routing and seeking errors out of the library's unavailable count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadFailure {
    Open,
    Decode,
    Seek,
    Output(&'static str),
}

impl LoadFailure {
    pub fn message(self) -> &'static str {
        match self {
            Self::Open => "无法打开歌曲，请检查文件位置和权限",
            Self::Decode => "无法解码这首歌，请检查文件格式或完整性",
            Self::Seek => "这首歌无法跳转到指定位置",
            Self::Output(message) => message,
        }
    }
    pub fn is_file(self) -> bool {
        matches!(self, Self::Open | Self::Decode)
    }
}

pub enum State {
    Devices(Devices),
    Route {
        name: String,
        unique: bool,
        muted: Option<bool>,
        rate: u32,
        channels: u16,
        format: rodio::cpal::SampleFormat,
    },
    Selected(Result<String, &'static str>),
    Interrupted {
        position: u64,
        message: &'static str,
    },
    Ready {
        duration: u64,
        paused: bool,
    },
    Position(u64),
    SeekFailed {
        position: u64,
        paused: bool,
    },
    Paused {
        on: bool,
        position: u64,
    },
    Ended,
    Error(LoadFailure),
}
pub struct Event {
    pub id: u64,
    pub state: State,
}
enum Command {
    Load {
        id: u64,
        path: PathBuf,
        offset: u64,
        paused: bool,
        volume: u8,
    },
    Devices,
    Select(String),
    Equalize(Arc<Equalizer>, bool),
    EndCompare,
    Pause(bool),
    Volume(u8),
    Stop,
}
// Closing the flyout (including focus loss or Esc) always ends a held
// comparison, even when the window never receives the mouse-up event.
pub(crate) struct Comparison(mpsc::Sender<Command>);
impl Drop for Comparison {
    fn drop(&mut self) {
        let _ = self.0.send(Command::EndCompare);
    }
}
pub struct Audio {
    tx: mpsc::Sender<Command>,
    latest: Arc<AtomicU64>,
}
impl Audio {
    pub fn new(preference: String) -> (Self, Receiver<Event>) {
        let (tx, rx) = mpsc::channel();
        let (events, messages) = async_channel::unbounded();
        let latest = Arc::new(AtomicU64::new(0));
        let current = latest.clone();
        std::thread::spawn(move || run(rx, events, current, preference));
        (Self { tx, latest }, messages)
    }
    pub fn original(&self, eq: Arc<Equalizer>) -> Comparison {
        self.equalize(eq, true);
        Comparison(self.tx.clone())
    }
    pub fn equalize(&self, eq: Arc<Equalizer>, compare: bool) {
        let _ = self.tx.send(Command::Equalize(eq, compare));
    }
    pub fn load(&self, path: PathBuf, offset: u64, paused: bool, volume: u8) -> u64 {
        let id = self.latest.fetch_add(1, Ordering::Relaxed) + 1;
        let _ = self.tx.send(Command::Load {
            id,
            path,
            offset,
            paused,
            volume,
        });
        id
    }
    pub fn devices(&self) {
        let _ = self.tx.send(Command::Devices);
    }
    pub fn select(&self, name: String) {
        let _ = self.tx.send(Command::Select(name));
    }
    pub fn pause(&self, on: bool) {
        let _ = self.tx.send(Command::Pause(on));
    }
    pub fn volume(&self, percent: u8) {
        let _ = self.tx.send(Command::Volume(percent));
    }
    pub fn stop(&self) -> u64 {
        let id = self.latest.fetch_add(1, Ordering::Relaxed) + 1;
        let _ = self.tx.send(Command::Stop);
        id
    }
}

fn source(path: &Path, offset: u64) -> Result<SourceFile, LoadFailure> {
    let file = File::open(path).map_err(|_| LoadFailure::Open)?;
    let mut source = Decoder::try_from(file).map_err(|_| LoadFailure::Decode)?;
    let target = Duration::from_millis(offset);
    if offset > 0 && source.try_seek(target).is_err() {
        // Some truncated FLACs still have valid audio, but an unusable seek
        // table. A forward-only reader scans frame headers without this index.
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("flac"))
        {
            return Err(LoadFailure::Seek);
        }
        let file = File::open(path).map_err(|_| LoadFailure::Open)?;
        source = Decoder::builder()
            .with_data(BufReader::new(file))
            .with_seekable(false)
            .build()
            .map_err(|_| LoadFailure::Decode)?;
        source.try_seek(target).map_err(|_| LoadFailure::Seek)?;
    }
    Ok(source)
}
fn gain(volume: u8) -> f32 {
    #[cfg(all(feature = "qa", debug_assertions))]
    if std::env::args_os().any(|arg| arg == "--snapshots") {
        return 0.;
    }
    // More control over the quiet end of a desktop volume slider.
    (volume.min(100) as f32 / 100.).powi(2)
}
struct Active {
    id: u64,
    base: u64,
    path: PathBuf,
    player: Sink,
}
impl Active {
    fn position(&self) -> u64 {
        self.base
            .saturating_add(self.player.get_pos().as_millis() as u64)
    }
    fn interrupt(&self, message: &'static str) -> State {
        self.player.pause();
        State::Interrupted {
            position: self.position(),
            message,
        }
    }

    fn failed_seek(&mut self, id: u64, output_alive: bool, message: &'static str) -> State {
        self.id = id;
        if !output_alive {
            // The old decoder still knows the position, but a dropped mixer
            // cannot advance it. Resume must renegotiate an actual stream.
            return self.interrupt(message);
        }
        State::SeekFailed {
            position: self.position(),
            paused: self.player.is_paused(),
        }
    }

    fn reroute(
        &mut self,
        output: &Output,
        tone: &mut tone::Controller,
    ) -> Result<(), &'static str> {
        let position = self.position();
        let decoder = source(&self.path, position).map_err(LoadFailure::message)?;
        let player = Sink::connect_new(output.sink.mixer());
        player.set_volume(self.player.volume());
        if self.player.is_paused() {
            player.pause();
        }
        self.player.stop();
        player.append(tone.attach(decoder, output.key()));
        self.player = player;
        self.base = position;
        Ok(())
    }
}
impl Drop for Active {
    fn drop(&mut self) {
        self.player.stop();
    }
}
fn run(
    rx: mpsc::Receiver<Command>,
    events: Sender<Event>,
    latest: Arc<AtomicU64>,
    mut preference: String,
) {
    use mpsc::RecvTimeoutError::*;
    // WASAPI diagnostics and CPAL share the worker apartment. Never initialize
    // or change the GPUI thread's apartment for audio playback.
    #[cfg(windows)]
    let apartment = meter::Apartment::enter();
    let mut routes = output::Routes::default();
    let mut tone = tone::Controller::default();
    let mut device: Option<Output> = None;
    let mut active: Option<Active> = None;
    let mut tick = Instant::now();
    let mut idle_since = None;
    let notify = |id, state| {
        let _ = events.try_send(Event { id, state });
    };
    let playing = |a: &Active| !a.player.is_paused();
    loop {
        let command = if active.as_ref().is_some_and(playing) {
            // A slider can send data more often than every 200 ms. Use an
            // absolute deadline so those messages cannot starve end-of-track.
            idle_since = None;
            let remaining = tick.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                Err(Timeout)
            } else {
                rx.recv_timeout(remaining)
            }
        } else if device.is_some() {
            // Reuse the stream for quick pauses. Do not mix silence indefinitely.
            let deadline =
                *idle_since.get_or_insert_with(|| Instant::now() + Duration::from_secs(1));
            if Instant::now() >= deadline {
                device = None;
                idle_since = None;
                continue;
            }
            rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        } else {
            idle_since = None;
            rx.recv().map_err(|_| Disconnected)
        };
        if events.is_closed() || matches!(command, Err(Disconnected)) {
            break;
        }
        #[cfg(windows)]
        if apartment.is_err() {
            match command {
                Ok(Command::Load { id, .. }) => {
                    notify(id, State::Error(LoadFailure::Output(output::NO_DEVICE)))
                }
                Ok(Command::Select(_)) => notify(0, State::Selected(Err(output::NO_DEVICE))),
                Ok(Command::Devices) => notify(0, State::Devices(Devices::default())),
                _ => {}
            }
            continue;
        }
        if let Ok(Command::Select(name)) = command {
            // Open and seek first. A missing device or failed seek leaves the
            // original output, playback position and saved preference intact.
            let result = routes.choose(&name).and_then(|next| {
                if let Some(a) = &mut active {
                    a.reroute(&next, &mut tone)?;
                    notify(a.id, next.route());
                }
                routes.remember(&name, &next);
                device = active.as_ref().map(|_| next);
                preference.clone_from(&name);
                Ok(name)
            });
            notify(0, State::Selected(result));
            continue;
        }
        if let Ok(Command::Load { id, .. }) = &command
            && latest.load(Ordering::Relaxed) != *id
        {
            continue;
        }
        let refresh = matches!(command, Ok(Command::Pause(false) | Command::Load { .. }));
        if matches!(command, Err(Timeout)) {
            if !active.as_ref().is_some_and(playing) {
                device = None;
                continue;
            }
            tick = Instant::now() + Duration::from_millis(200);
        }
        if refresh || matches!(command, Err(Timeout)) {
            let reopen = if let Some(current) = &mut device {
                let muted = current.muted;
                let changed = current.refresh(preference.is_empty(), refresh);
                if !changed
                    && current.muted != muted
                    && let Some(a) = &active
                {
                    notify(a.id, current.route());
                }
                changed
            } else {
                matches!(command, Ok(Command::Pause(false))) && active.is_some()
            };
            if reopen {
                if matches!(command, Ok(Command::Load { .. })) {
                    // A new load negotiates its own output.
                    device = None;
                } else if let Some(a) = &mut active {
                    let result = routes.resume(&preference).and_then(|next| {
                        a.reroute(&next, &mut tone)?;
                        notify(a.id, next.route());
                        device = Some(next);
                        Ok(())
                    });
                    if let Err(message) = result {
                        if device.as_ref().is_none_or(Output::disconnected) {
                            device = None;
                            notify(a.id, a.interrupt(message));
                            continue;
                        }
                        // The previous stream can still play while a newly
                        // selected system default is unavailable.
                        notify(0, State::Selected(Err(message)));
                    }
                }
            }
        }
        match command {
            Ok(Command::EndCompare) => tone.end_compare(),
            Ok(Command::Equalize(settings, compare)) => tone.change(settings, compare),
            Ok(Command::Devices) => notify(0, State::Devices(routes.devices(&preference))),
            Ok(Command::Select(_)) => unreachable!(),
            Err(Disconnected) => break,
            Err(Timeout) => {
                let Some(a) = &active else {
                    device = None;
                    continue;
                };
                if a.player.empty() {
                    // The final sampler tick may never arrive for a clip shorter
                    // than 200 ms or for a file with inaccurate duration metadata.
                    notify(a.id, State::Position(a.position()));
                    notify(a.id, State::Ended);
                    active = None;
                } else {
                    notify(a.id, State::Position(a.position()));
                }
            }
            Ok(Command::Stop) => {
                active = None;
                device = None;
            }
            Ok(Command::Volume(n)) => {
                if let Some(a) = &active {
                    a.player.set_volume(gain(n));
                }
            }
            Ok(Command::Pause(on)) => {
                if let Some(a) = &active {
                    if on {
                        a.player.pause();
                    } else {
                        a.player.play();
                    }
                    notify(
                        a.id,
                        State::Paused {
                            on,
                            position: a.position(),
                        },
                    );
                }
            }
            Ok(Command::Load {
                id,
                path,
                offset,
                paused,
                volume,
            }) => {
                if latest.load(Ordering::Relaxed) != id {
                    continue;
                }
                // Keep the original stream alive until a new seek succeeds.
                if offset == 0 || active.as_ref().is_some_and(|a| a.path != path) {
                    active = None;
                }
                let load = || -> Result<(), LoadFailure> {
                    let decoder = source(&path, offset)?;
                    let duration = decoder
                        .total_duration()
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0);
                    if device.is_none() {
                        device = Some(routes.resume(&preference).map_err(LoadFailure::Output)?);
                    }
                    if latest.load(Ordering::Relaxed) != id {
                        return Ok(());
                    }
                    drop(active.take());
                    let output = device.as_ref().unwrap();
                    let player = Sink::connect_new(output.sink.mixer());
                    player.set_volume(gain(volume));
                    if paused {
                        player.pause();
                    }
                    player.append(tone.attach(decoder, output.key()));
                    active = Some(Active {
                        id,
                        base: offset,
                        path,
                        player,
                    });
                    tick = Instant::now() + Duration::from_millis(200);
                    notify(id, output.route());
                    notify(id, State::Ready { duration, paused });
                    Ok(())
                };
                if let Err(msg) = load() {
                    if let Some(a) = active.as_mut() {
                        let alive = device.as_ref().is_some_and(|d| !d.disconnected());
                        if !alive {
                            device = None;
                        }
                        notify(id, a.failed_seek(id, alive, msg.message()));
                    } else {
                        notify(id, State::Error(msg));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
