use super::{Command, Sender};
use crate::storage::library::Tags;
use gpui_kit::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use shell_api::{
    Foundation::{TimeSpan, TypedEventHandler},
    Media::{
        MediaPlaybackStatus as Status, MediaPlaybackType, PlaybackPositionChangeRequestedEventArgs,
        SystemMediaTransportControls as Controls, SystemMediaTransportControlsButton as Button,
        SystemMediaTransportControlsButtonPressedEventArgs as Pressed,
        SystemMediaTransportControlsTimelineProperties as Timeline,
    },
    Storage::Streams::{IRandomAccessStream, RandomAccessStreamReference},
    Win32::{
        Foundation::HWND,
        System::WinRT::{
            BSOS_DEFAULT, CreateRandomAccessStreamOverStream, ISystemMediaTransportControlsInterop,
        },
        UI::Shell::SHCreateMemStream,
    },
    core::{Result, factory},
};

pub(super) struct Target(HWND);
pub(super) struct Session {
    controls: Controls,
    buttons: Option<i64>,
    seek: Option<i64>,
}
impl Target {
    pub(super) fn of(w: &Window) -> Option<Self> {
        let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(w).ok()?.as_raw()
        else {
            return None;
        };
        Some(Self(HWND(handle.hwnd.get() as _)))
    }

    pub(super) fn connect(&self, tx: Sender<Command>) -> Result<Session> {
        let factory = factory::<Controls, ISystemMediaTransportControlsInterop>()?;
        // GPUI owns the STA and this top-level HWND for the view's lifetime.
        let controls: Controls = unsafe { factory.GetForWindow(self.0)? };
        let mut s = Session {
            controls,
            buttons: None,
            seek: None,
        };
        let events = tx.clone();
        let callback = TypedEventHandler::<Controls, Pressed>::new(move |_, args| {
            let cmd = match args.ok()?.Button()? {
                Button::Play => Command::Play,
                Button::Pause => Command::Pause,
                Button::Next => Command::Next,
                Button::Previous => Command::Previous,
                _ => return Ok(()),
            };
            let _ = events.try_send(cmd);
            Ok(())
        });
        s.buttons = Some(s.controls.ButtonPressed(&callback)?);
        let callback = TypedEventHandler::<Controls, PlaybackPositionChangeRequestedEventArgs>::new(
            move |_, args| {
                let ticks = args.ok()?.RequestedPlaybackPosition()?.Duration;
                let _ = tx.try_send(Command::Seek(ticks.max(0) as u64 / 10_000));
                Ok(())
            },
        );
        s.seek = Some(s.controls.PlaybackPositionChangeRequested(&callback)?);
        s.controls.SetIsPlayEnabled(true)?;
        s.controls.SetIsPauseEnabled(true)?;
        s.controls.SetIsNextEnabled(true)?;
        s.controls.SetIsPreviousEnabled(true)?;
        s.controls.SetIsEnabled(true)?;
        Ok(s)
    }
}

fn time(ms: u64) -> TimeSpan {
    TimeSpan {
        Duration: ms.saturating_mul(10_000).min(i64::MAX as u64) as i64,
    }
}

impl Session {
    pub(super) fn metadata(&self, tags: &Tags) -> Result<()> {
        let display = self.controls.DisplayUpdater()?;
        display.ClearAll()?;
        display.SetType(MediaPlaybackType::Music)?;
        let music = display.MusicProperties()?;
        music.SetTitle(&tags.title.as_str().into())?;
        music.SetArtist(&tags.artist.as_str().into())?;
        music.SetAlbumTitle(&tags.album.as_str().into())?;
        music.SetAlbumArtist(&tags.album_artist.as_str().into())?;
        display.Update()
    }

    pub(super) fn cover(&self, bytes: &[u8]) -> Result<()> {
        // SHCreateMemStream copies the compressed artwork. The WinRT adapter
        // retains the stream, so no file, temporary URL or path leaves the app.
        let Some(source) = (unsafe { SHCreateMemStream(Some(bytes)) }) else {
            return Err(shell_api::Win32::Foundation::E_OUTOFMEMORY.into());
        };
        let stream: IRandomAccessStream =
            unsafe { CreateRandomAccessStreamOverStream(&source, BSOS_DEFAULT)? };
        let image = RandomAccessStreamReference::CreateFromStream(&stream)?;
        let display = self.controls.DisplayUpdater()?;
        display.SetThumbnail(&image)?;
        display.Update()
    }

    pub(super) fn playback(&self, playing: bool, duration: u64, position: u64) -> Result<()> {
        self.controls.SetPlaybackStatus(if playing {
            Status::Playing
        } else {
            Status::Paused
        })?;
        self.controls.SetPlaybackRate(1.)?;
        let timeline = Timeline::new()?;
        timeline.SetStartTime(time(0))?;
        timeline.SetMinSeekTime(time(0))?;
        timeline.SetEndTime(time(duration))?;
        timeline.SetMaxSeekTime(time(duration))?;
        timeline.SetPosition(time(position.min(duration)))?;
        self.controls.UpdateTimelineProperties(&timeline)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(token) = self.buttons.take() {
            let _ = self.controls.RemoveButtonPressed(token);
        }
        if let Some(token) = self.seek.take() {
            let _ = self.controls.RemovePlaybackPositionChangeRequested(token);
        }
        let _ = self.controls.SetPlaybackStatus(Status::Closed);
        let _ = self.controls.SetIsEnabled(false);
        if let Ok(display) = self.controls.DisplayUpdater() {
            let _ = display.ClearAll();
            let _ = display.Update();
        }
    }
}
