//! Opt-in Windows smoke check. Requires two long WAV fixtures. No hardware
//! keystrokes or user sessions are controlled. Only the random test title is used.
use super::*;
use crate::storage::library::{Tags, Track};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use shell_api::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::ClientToScreen,
    UI::WindowsAndMessaging::*,
};

pub(super) fn check(w: &mut Window, music: PathBuf, cx: &mut Cx) {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(w).unwrap().as_raw() else {
        unreachable!()
    };
    let hwnd = handle.hwnd.get();
    let nonce = format!("Waveleaf QA {:016x}", fastrand::u64(..));
    let files: Vec<_> = walkdir::WalkDir::new(music)
        .into_iter()
        .flatten()
        .filter(|p| {
            p.file_type().is_file()
                && p.path().extension().is_some_and(|e| e == "wav")
                && p.metadata().is_ok_and(|m| m.len() > 10_000_000)
        })
        .take(2)
        .collect();
    assert_eq!(files.len(), 2);
    cx.spawn_in(w, async move |view, cx| {
        view.update(cx, |s, cx| {
            s.c.volume = 0;
            for (i, f) in files.iter().enumerate() {
                s.library.positions.insert(f.path().to_path_buf(), i);
                s.library.tracks.push(Track {
                    path: f.path().into(),
                    size: f.metadata().unwrap().len(),
                    modified: 0,
                    tags: Tags {
                        title: format!("{nonce} {i}"),
                        artist: "QA artist".into(),
                        album: "QA album".into(),
                        ..Default::default()
                    },
                    search: String::new(),
                });
            }
            s.library.filter(&s.c, true);
            s.play_in_view(0, cx);
        })
        .unwrap();
        cx.background_executor()
            .timer(Duration::from_millis(1500))
            .await;
        view.update(cx, |s, _| {
            assert!(s.transport.playing() && s.transport.position > 0)
        })
        .unwrap();
        for expanded in [false, true] {
            view.update(cx, |s, cx| {
                s.detail.open = expanded;
                cx.notify()
            })
            .unwrap();
            for _ in 0..2 {
                cx.update(|w, cx| w.draw(cx).clear(cx)).unwrap();
                cx.background_executor()
                    .timer(Duration::from_millis(300))
                    .await;
            }
            for (offset, expected) in [(85., HTMINBUTTON), (51., HTMAXBUTTON), (17., HTCLOSE)] {
                let mut point = cx
                    .update(|w, cx| {
                        w.draw(cx).clear(cx);
                        let p = point(w.viewport_size().width - px(offset), px(16.));
                        w.simulate_mouse_move(p, cx);
                        // Exercise a clock-only redraw while the cursor is on the caption.
                        let timeline = view
                            .upgrade()
                            .unwrap()
                            .read(cx)
                            .regions
                            .timeline
                            .entity_id();
                        cx.notify(timeline);
                        w.draw(cx).clear(cx);
                        let scale = |p: Pixels| (f32::from(p) * w.scale_factor()).round() as i32;
                        POINT {
                            x: scale(p.x),
                            y: scale(p.y),
                        }
                    })
                    .unwrap();
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let hwnd = hwnd as HWND;
                        let mut result = 0;
                        unsafe {
                            assert_eq!(IsWindowVisible(hwnd), 0);
                            assert_ne!(ClientToScreen(hwnd, &mut point), 0);
                            let location =
                                (point.x as u16 as isize) | ((point.y as u16 as isize) << 16);
                            assert_ne!(
                                SendMessageTimeoutW(
                                    hwnd,
                                    WM_NCHITTEST,
                                    0,
                                    location,
                                    SMTO_ABORTIFHUNG,
                                    3000,
                                    &mut result
                                ),
                                0
                            );
                        }
                        result as u32
                    })
                    .await;
                eprintln!("WM_NCHITTEST expanded={expanded}, x=-{offset}, result={result}");
                assert_eq!(result, expected);
            }
        }
        cx.background_executor()
            .spawn(async move { verify_media(&nonce) })
            .await
            .unwrap();
        cx.update(|_, cx| cx.quit()).unwrap();
    })
    .detach();
}

fn verify_media(nonce: &str) -> Result<()> {
    use shell_api::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    let result = verify_controls(nonce);
    unsafe { RoUninitialize() };
    result
}

fn verify_controls(nonce: &str) -> Result<()> {
    let manager = Manager::RequestAsync()?.join()?;
    let first = format!("{nonce} 0");
    let second = format!("{nonce} 1");
    let matches = |s: &Session, title: &str| -> bool {
        s.TryGetMediaPropertiesAsync()
            .and_then(|v| v.join())
            .and_then(|v| v.Title())
            .is_ok_and(|v| v == title)
    };
    let sessions = manager.GetSessions()?;
    let session = (0..sessions.Size()?)
        .filter_map(|i| sessions.GetAt(i).ok())
        .find(|s| {
            s.SourceAppUserModelId()
                .is_ok_and(|id| id.to_string().to_ascii_lowercase().contains("waveleaf"))
                && matches(s, &first)
        })
        .ok_or_else(|| anyhow::anyhow!("Test session was not published"))?;
    let data = session.TryGetMediaPropertiesAsync()?.join()?;
    assert_eq!(data.Artist()?.to_string(), "QA artist");
    assert_eq!(data.AlbumTitle()?.to_string(), "QA album");
    let len = data.Thumbnail()?.OpenReadAsync()?.join()?.Size()?;
    assert!(len > 128);
    eprintln!("SMTC title, artist, album and artwork OK ({len} bytes)");
    let wait = |title: &str, state: Status| -> Result<()> {
        for _ in 0..50 {
            if session.GetPlaybackInfo()?.PlaybackStatus()? == state && matches(&session, title) {
                eprintln!(
                    "Confirmed SMTC track {} state {state:?}",
                    if title == first { 0 } else { 1 }
                );
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        anyhow::bail!(
            "SMTC timed out waiting for {state:?}, current {:?}",
            session.GetPlaybackInfo()?.PlaybackStatus()?
        )
    };
    wait(&first, Status::Playing)?;
    ensure!(session.TryPauseAsync()?.join()?);
    wait(&first, Status::Paused)?;
    ensure!(
        session
            .TryChangePlaybackPositionAsync(100_000_000)?
            .join()?
    );
    for _ in 0..40 {
        if session
            .GetTimelineProperties()?
            .Position()?
            .Duration
            .abs_diff(100_000_000)
            < 2_000_000
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(
        session
            .GetTimelineProperties()?
            .Position()?
            .Duration
            .abs_diff(100_000_000)
            < 2_000_000
    );
    wait(&first, Status::Paused)?;
    ensure!(session.TryPlayAsync()?.join()?);
    wait(&first, Status::Playing)?;
    ensure!(session.TrySkipNextAsync()?.join()?);
    wait(&second, Status::Playing)?;
    ensure!(session.TrySkipPreviousAsync()?.join()?);
    wait(&first, Status::Playing)?;
    eprintln!("SMTC pause, seek, resume, next and previous OK");
    Ok(())
}
