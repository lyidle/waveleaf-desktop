//! One native Now Playing session for the actual audio transport. Clock ticks
//! never cross the OS boundary. The system extrapolates from each state change.
use super::*;
use crate::storage::{diagnostics, library::Track};
use async_channel::Sender;
use std::{path::PathBuf, rc::Rc};

#[cfg(windows)]
#[path = "media/windows.rs"]
mod native;
#[cfg(target_os = "macos")]
#[path = "media/macos.rs"]
mod native;

#[cfg(target_os = "linux")]
#[path = "media/linux/mod.rs"]
mod native;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Command {
    Play,
    Pause,
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    Toggle,
    #[cfg(target_os = "linux")]
    Volume(u8),
    #[cfg(target_os = "linux")]
    Stop,
    Previous,
    Next,
    Seek(u64),
}

impl Command {
    fn apply(self, s: &mut Center, cx: &mut Cx) {
        if s.transport.idle() {
            return;
        }
        match self {
            Self::Play if !s.transport.playing() => s.toggle_play(cx),
            Self::Pause if s.transport.playing() => s.toggle_play(cx),
            #[cfg(target_os = "linux")]
            Self::Volume(volume) => s.change_volume(volume, cx),
            #[cfg(target_os = "linux")]
            Self::Stop => {
                if s.transport.playing() {
                    s.toggle_play(cx);
                }
                s.seek(0, cx);
            }
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            Self::Toggle => s.toggle_play(cx),
            Self::Previous | Self::Next => s.skip(self == Self::Previous, false, cx),
            Self::Seek(ms) => s.seek(ms, cx),
            _ => {}
        }
    }
}

#[derive(PartialEq, Eq, Clone, Copy)]
struct Playback {
    request: u64,
    playing: bool,
    duration: u64,
}

struct Active {
    session: Rc<native::Session>,
    track: Option<(PathBuf, u64, u64)>,
    playback: Option<Playback>,
    image: Option<Task<()>>,
}

impl Active {
    fn publish(&mut self, s: &Center, index: usize, track: &Track, cx: &App) -> Result<()> {
        let changed = self.track.as_ref().is_none_or(|(path, size, modified)| {
            &track.path != path || track.size != *size || track.modified != *modified
        });
        if changed {
            self.image = None;
            self.session.metadata(&track.tags)?;
            self.track = Some((track.path.clone(), track.size, track.modified));
            let prepare = s.art.media_image(index, track.path.clone());
            let session = Rc::downgrade(&self.session);
            let root = s.db.root.clone();
            // Replacing this task on track change cancels the old publication,
            // even if the reader is still finishing a slow file.
            self.image = Some(cx.spawn(async move |cx| {
                let image = cx
                    .background_executor()
                    .spawn(async move { prepare() })
                    .await;
                if let Some(session) = session.upgrade()
                    && session.cover(&image).is_err()
                {
                    diagnostics::record(&root, diagnostics::Event::MediaSessionFailed);
                }
            }));
        }
        #[cfg(target_os = "linux")]
        self.session.volume(s.volume())?;
        let state = Playback {
            request: s.transport.request,
            playing: s.transport.playing(),
            duration: s.duration(),
        };
        if changed || self.playback != Some(state) {
            self.session
                .playback(state.playing, state.duration, s.transport.position)?;
            self.playback = Some(state);
        }
        Ok(())
    }
}

pub(super) fn install(center: &Entity<Center>, w: &Window, cx: &mut App) {
    let Some(target) = native::Target::of(w) else {
        return;
    };
    let (send, receive) = async_channel::bounded::<Command>(32);
    let owner = center.downgrade();
    cx.spawn(async move |cx| {
        while let Ok(command) = receive.recv().await {
            if owner.update(cx, |s, cx| command.apply(s, cx)).is_err() {
                break;
            }
        }
    })
    .detach();
    let mut active: Option<Active> = None;
    let mut failed = None;
    cx.observe(center, move |view, cx| {
        let s = view.read(cx);
        let t = &s.transport;
        let Some((index, track)) = t.current.zip(s.now()).filter(|_| !t.idle()) else {
            active = None;
            failed = None;
            return;
        };
        if matches!(t.phase, Phase::Loading { .. }) || failed == Some(t.request) {
            return;
        }
        let result = (|| -> Result<()> {
            if active.is_none() {
                active = Some(Active {
                    session: Rc::new(target.connect(send.clone())?),
                    track: None,
                    playback: None,
                    image: None,
                });
            }
            if let Some(a) = &mut active {
                a.publish(s, index, track, cx)?
            }
            Ok(())
        })();
        if result.is_err() {
            // A missing system service must never interrupt local playback.
            active = None;
            failed = Some(t.request);
            diagnostics::record(&s.db.root, diagnostics::Event::MediaSessionFailed);
        }
    })
    .detach();
}
