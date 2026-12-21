use super::{Command, Sender};
use crate::storage::library::Tags;
use anyhow::{Context, Result};
use block2::RcBlock;
use gpui_kit::Window;
use objc2::{
    class, msg_send,
    rc::{Allocated, Retained},
    runtime::{AnyObject, Bool},
};
use objc2_foundation::{NSData, NSSize, NSString};

#[link(name = "MediaPlayer", kind = "framework")]
unsafe extern "C" {
    static MPMediaItemPropertyTitle: *const NSString;
    static MPMediaItemPropertyArtist: *const NSString;
    static MPMediaItemPropertyAlbumTitle: *const NSString;
    static MPMediaItemPropertyArtwork: *const NSString;
    static MPMediaItemPropertyPlaybackDuration: *const NSString;
    static MPNowPlayingInfoPropertyElapsedPlaybackTime: *const NSString;
    static MPNowPlayingInfoPropertyPlaybackRate: *const NSString;
}

type Object = Retained<AnyObject>;
pub(super) struct Target;
pub(super) struct Session {
    center: Object,
    info: Object,
    handlers: Vec<(Object, Object)>,
}

impl Target {
    pub(super) fn of(_: &Window) -> Option<Self> {
        objc2::MainThreadMarker::new().map(|_| Self)
    }
    pub(super) fn connect(&self, tx: Sender<Command>) -> Result<Session> {
        // SAFETY: GPUI installs this on the main thread. The command center
        // copies the blocks and the session retains each removal token. The
        // asynchronous handlers only enqueue values, never touch a GPUI view.
        unsafe {
            let remote: Object = msg_send![class!(MPRemoteCommandCenter), sharedCommandCenter];
            let mut s = Session {
                center: msg_send![class!(MPNowPlayingInfoCenter), defaultCenter],
                info: msg_send![class!(NSMutableDictionary), new],
                handlers: Vec::new(),
            };
            let commands: [(Object, Command); 6] = [
                (msg_send![&*remote, playCommand], Command::Play),
                (msg_send![&*remote, pauseCommand], Command::Pause),
                (msg_send![&*remote, togglePlayPauseCommand], Command::Toggle),
                (msg_send![&*remote, nextTrackCommand], Command::Next),
                (msg_send![&*remote, previousTrackCommand], Command::Previous),
                (
                    msg_send![&*remote, changePlaybackPositionCommand],
                    Command::Seek(0),
                ),
            ];
            for (command, action) in commands {
                let tx = tx.clone();
                let handler = RcBlock::new(move |event: *mut AnyObject| -> isize {
                    let action = if matches!(action, Command::Seek(_)) {
                        let seconds: f64 = msg_send![event, positionTime];
                        if !seconds.is_finite() || seconds < 0. {
                            return 200;
                        }
                        Command::Seek((seconds * 1000.).round() as u64)
                    } else {
                        action
                    };
                    if tx.try_send(action).is_ok() { 0 } else { 200 }
                });
                let token: Option<Object> = msg_send![&*command,addTargetWithHandler:&*handler];
                let token = token.context("MediaPlayer command registration failed")?;
                let _: () = msg_send![&*command,setEnabled:Bool::YES];
                s.handlers.push((command, token));
            }
            Ok(s)
        }
    }
}

impl Session {
    pub(super) fn metadata(&self, tags: &Tags) -> Result<()> {
        // The playback update below publishes this dictionary in one step.
        unsafe {
            let _: () = msg_send![&*self.info, removeAllObjects];
            for (key, value) in [
                (MPMediaItemPropertyTitle, &tags.title),
                (MPMediaItemPropertyArtist, &tags.artist),
                (MPMediaItemPropertyAlbumTitle, &tags.album),
            ] {
                let text = NSString::from_str(value);
                let _: () = msg_send![&*self.info,setObject:&*text,forKey:key];
            }
        }
        Ok(())
    }
    pub(super) fn playback(&self, playing: bool, duration: u64, position: u64) -> Result<()> {
        // On macOS the playbackState on the center must accompany the rate.
        unsafe {
            for (key, value) in [
                (MPMediaItemPropertyPlaybackDuration, duration as f64 / 1000.),
                (
                    MPNowPlayingInfoPropertyElapsedPlaybackTime,
                    position as f64 / 1000.,
                ),
                (
                    MPNowPlayingInfoPropertyPlaybackRate,
                    if playing { 1. } else { 0. },
                ),
            ] {
                let number: Object = msg_send![class!(NSNumber),numberWithDouble:value];
                let _: () = msg_send![&*self.info,setObject:&*number,forKey:key];
            }
            let _: () = msg_send![&*self.center,setNowPlayingInfo:&*self.info];
            let state: usize = if playing { 1 } else { 2 };
            let _: () = msg_send![&*self.center,setPlaybackState:state];
        }
        Ok(())
    }
    pub(super) fn cover(&self, bytes: &[u8]) -> Result<()> {
        let bytes = bytes.to_owned();
        // MediaPlayer may request artwork off the main thread. Capture only
        // immutable bytes and return an autoreleased NSImage for that request.
        unsafe {
            let image = RcBlock::new(move |_: NSSize| -> *mut AnyObject {
                let data = NSData::with_bytes(&bytes);
                let alloc: Allocated<AnyObject> = msg_send![class!(NSImage), alloc];
                let image: Option<Object> = msg_send![alloc,initWithData:&*data];
                image.map_or(std::ptr::null_mut(), Retained::autorelease_ptr)
            });
            let alloc: Allocated<AnyObject> = msg_send![class!(MPMediaItemArtwork), alloc];
            let artwork: Option<Object> =
                msg_send![alloc,initWithBoundsSize:NSSize::new(192.,192.),requestHandler:&*image];
            let artwork = artwork.context("MediaPlayer artwork unavailable")?;
            let _: () =
                msg_send![&*self.info,setObject:&*artwork,forKey:MPMediaItemPropertyArtwork];
            let _: () = msg_send![&*self.center,setNowPlayingInfo:&*self.info];
        }
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            for (command, token) in self.handlers.drain(..) {
                let _: () = msg_send![&*command,removeTarget:&*token];
                let _: () = msg_send![&*command,setEnabled:Bool::NO];
            }
            let _: () = msg_send![&*self.center,setPlaybackState:3usize];
            let _: () = msg_send![&*self.center,setNowPlayingInfo:std::ptr::null::<AnyObject>()];
        }
    }
}
