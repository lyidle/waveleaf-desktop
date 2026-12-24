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
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{
        ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    },
    UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::*},
};

fn popup_handle(w: &Window) -> HWND {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(w).unwrap().as_raw() else {
        unreachable!()
    };
    handle.hwnd.get() as HWND
}

pub(in crate::ui) fn check_popup(w: &Window, top: bool, locked: bool) {
    let hwnd = popup_handle(w);
    let mut frame = RECT::default();
    let mut client = RECT::default();
    // SAFETY: these are the hidden QA windows owned by this thread.
    unsafe {
        assert_eq!(IsWindowVisible(hwnd), 0);
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        assert_ne!(style & WS_POPUP, 0);
        assert_eq!(style & (WS_CAPTION | WS_THICKFRAME), 0);
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        assert_eq!(
            ex & (WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_DLGMODALFRAME),
            0
        );
        assert_eq!(ex & WS_EX_TOPMOST != 0, top);
        assert_ne!(ex & WS_EX_NOACTIVATE, 0);
        assert_eq!(ex & WS_EX_TRANSPARENT != 0, locked);
        assert_eq!(ex & WS_EX_LAYERED != 0, locked);
        assert_ne!(GetWindowRect(hwnd, &mut frame), 0);
        assert_ne!(GetClientRect(hwnd, &mut client), 0);
        assert_eq!(frame.right - frame.left, client.right - client.left);
        assert_eq!(frame.bottom - frame.top, client.bottom - client.top);
    }
}

// Exercise the actual hidden window, including GPUI's physical-to-logical
// conversion. The two corner buttons must still be reachable after a move.
fn check_edges(popup: AnyWindowHandle, hwnd: HWND, work: RECT, cx: &mut AsyncWindowContext) {
    // SAFETY: only our own hidden lyric window moves. Do not activate or
    // change the Z order, and restore its starting position before returning.
    unsafe {
        assert_eq!(IsWindowVisible(hwnd), 0);
        let mut original = RECT::default();
        assert_ne!(GetWindowRect(hwnd, &mut original), 0);
        let width = original.right - original.left;
        let height = original.bottom - original.top;
        let move_to = |x, y| {
            assert_ne!(
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER
                ),
                0
            );
        };
        // Keep a majority on this monitor even on a multi-display desktop.
        let overlap = width * 46 / 100;
        for x in [work.left - overlap, work.right - width + overlap] {
            move_to(x, work.top - height / 5);
            let mut actual = RECT::default();
            assert_ne!(GetWindowRect(hwnd, &mut actual), 0);
            assert!(
                actual.top < work.top && (actual.left < work.left || actual.right > work.right)
            );
            popup
                .update(cx, |_, w, cx| {
                    w.bounds_changed(cx);
                    w.draw(cx).clear(cx);
                    let physical = |v: Pixels| (f32::from(v) * w.scale_factor()).round() as i32;
                    for id in ["lock-lyrics", "dismiss-lyrics"] {
                        let b = cx.global::<Positions>().0[id];
                        assert!(
                            actual.left + physical(b.left()) >= work.left
                                && actual.left + physical(b.right()) <= work.right
                                && actual.top + physical(b.top()) >= work.top
                                && actual.top + physical(b.bottom()) <= work.bottom,
                            "offscreen {id} at {b:?}, frame {:?}",
                            w.bounds()
                        );
                    }
                })
                .unwrap();
        }
        move_to(original.left, original.top);
        assert_eq!(IsWindowVisible(hwnd), 0);
    }
}

pub(super) fn check_drag(popup: AnyWindowHandle, initial: bool, cx: &mut AsyncWindowContext) {
    if initial {
        popup
            .update(cx, |_, w, cx| {
                w.bounds_changed(cx);
                w.draw(cx).clear(cx);
                capture_popup(w, "desktop-idle", false);
            })
            .unwrap();
    }
    for (button, expected, blank) in [
        (None, HTCAPTION, false),
        (Some("lyric-play"), HTCLIENT, false),
        (None, HTCAPTION, true),
    ] {
        let (hwnd, mut point) = popup
            .update(cx, |_, w, cx| {
                w.bounds_changed(cx);
                w.draw(cx).clear(cx);
                let p = button.map_or_else(
                    || {
                        if blank {
                            point(px(26.), px(18.))
                        } else {
                            point(
                                w.viewport_size().width / 2.,
                                w.viewport_size().height * 0.48,
                            )
                        }
                    },
                    |id| cx.global::<Positions>().0[id].center(),
                );
                w.simulate_mouse_move(p, cx);
                w.draw(cx).clear(cx);
                if button.is_none() {
                    // This is the same GPUI event delivered before Windows
                    // decides whether to let DefWindowProc start the move.
                    let down = w.dispatch_event(
                        PlatformInput::MouseDown(MouseDownEvent {
                            position: p,
                            button: MouseButton::Left,
                            click_count: 1,
                            ..Default::default()
                        }),
                        cx,
                    );
                    assert!(down.propagate && !down.default_prevented);
                    w.dispatch_event(
                        PlatformInput::MouseUp(MouseUpEvent {
                            position: p,
                            button: MouseButton::Left,
                            click_count: 1,
                            ..Default::default()
                        }),
                        cx,
                    );
                }
                let to_device = |n: Pixels| (f32::from(n) * w.scale_factor()).round() as i32;
                (
                    popup_handle(w),
                    POINT {
                        x: to_device(p.x),
                        y: to_device(p.y),
                    },
                )
            })
            .unwrap();
        // Query the actual Win32 hit test outside the GPUI borrow. No OS
        // cursor movement, drag loop or input to any foreground window.
        unsafe {
            assert_eq!(IsWindowVisible(hwnd), 0);
            assert_ne!(ClientToScreen(hwnd, &mut point), 0);
            let pos = (point.y << 16) | (point.x & 0xffff);
            let hit = SendMessageW(hwnd, WM_NCHITTEST, 0, pos as isize);
            assert_eq!(hit, expected as isize, "lyric hit test {button:?}");
            assert_eq!(
                SendMessageW(hwnd, WM_MOUSEACTIVATE, 0, 0),
                MA_NOACTIVATE as isize
            );
            if initial && !blank && button.is_none() {
                // Check the live Windows hover flag, in addition to the
                // synthetic path used to capture the hidden overlay.
                SendMessageW(hwnd, WM_NCMOUSEMOVE, HTCAPTION as usize, pos as isize);
                assert!(popup.update(cx, |_, w, _| w.is_window_hovered()).unwrap());
                SendMessageW(hwnd, WM_ENTERSIZEMOVE, 0, 0);
                SendMessageW(hwnd, WM_NCMOUSELEAVE, 0, 0);
                assert!(!popup.update(cx, |_, w, _| w.is_window_hovered()).unwrap());
                popup
                    .update(cx, |_, w, cx| {
                        w.dispatch_event(PlatformInput::MouseExited(MouseExitEvent::default()), cx);
                        w.draw(cx).clear(cx);
                        capture_popup(w, "desktop-drag", true);
                    })
                    .unwrap();
                // Only pass proposed frames to our hidden window. Never
                // reposition the desktop pointer, activate or move other apps.
                let scale = f64::from(GetDpiForWindow(hwnd).max(96)) / 96.;
                let mut info = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as _,
                    ..Default::default()
                };
                assert_ne!(
                    GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info),
                    0
                );
                let work = info.rcWork;
                let width = (560. * scale) as i32;
                let height = (150. * scale) as i32;
                for x in [work.left - 60, work.right - width + 60] {
                    for y in [work.top - 30, work.bottom - height + 30] {
                        let mut r = RECT {
                            left: x,
                            top: y,
                            right: x + width,
                            bottom: y + height,
                        };
                        assert_eq!(
                            SendMessageW(hwnd, WM_MOVING, 0, std::ptr::addr_of_mut!(r) as isize),
                            1
                        );
                        assert_eq!(
                            (r.left, r.top, r.right, r.bottom),
                            (x, y, x + width, y + height)
                        );
                        let mut pos = WINDOWPOS {
                            hwnd,
                            x,
                            y,
                            cx: width,
                            cy: height,
                            flags: SWP_NOZORDER | SWP_NOACTIVATE,
                            ..Default::default()
                        };
                        SendMessageW(
                            hwnd,
                            WM_WINDOWPOSCHANGING,
                            0,
                            std::ptr::addr_of_mut!(pos) as isize,
                        );
                        assert_eq!((pos.x, pos.y, pos.cx, pos.cy), (x, y, width, height));
                    }
                }
                check_edges(popup, hwnd, work, cx);
                SendMessageW(hwnd, WM_EXITSIZEMOVE, 0, 0);
            }
        }
    }
    popup
        .update(cx, |_, w, cx| {
            w.dispatch_event(PlatformInput::MouseExited(MouseExitEvent::default()), cx);
            w.draw(cx).clear(cx);
            if initial {
                capture_popup(w, "desktop-leave", false);
            }
        })
        .unwrap();
}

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
