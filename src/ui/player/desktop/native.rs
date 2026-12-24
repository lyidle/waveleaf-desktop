//! OS-specific behavior is confined to the lyric window. No changes to
//! input routing, opacity or the Z order of any other application.
use gpui_kit::Window;
#[cfg(not(target_os = "linux"))]
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

// The lyrics may straddle a screen edge. Leave room for the toolbar and
// a strip below it where the user can still grab the window.
pub(super) const TOOLBAR_WIDTH: f64 = 216.;
pub(super) const GRAB_HEIGHT: f64 = 64.;

pub(super) fn recover_axis(origin: f64, extent: f64, start: f64, span: f64, grip: f64) -> f64 {
    if extent <= 0. || span <= 0. {
        return origin;
    }
    let visible = grip.min(extent).min(span);
    origin.clamp(start - (extent - visible), start + (span - visible))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Flags {
    pub top: bool,
    pub locked: bool,
    pub hide_full: bool,
    pub show: bool,
}

#[cfg(windows)]
mod windows {
    use super::*;
    use async_channel::Sender;
    use std::cell::RefCell;
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO,
            MonitorFromRect, MonitorFromWindow,
        },
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            HiDpi::GetDpiForWindow,
            Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    };

    fn clamp_frame(rect: &mut RECT, work: RECT, scale: f64) {
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        if width <= 0 || height <= 0 {
            return;
        }
        rect.left = recover_axis(
            rect.left.into(),
            width.into(),
            work.left.into(),
            (work.right - work.left).into(),
            (TOOLBAR_WIDTH * scale).ceil(),
        ) as i32;
        rect.top = recover_axis(
            rect.top.into(),
            height.into(),
            work.top.into(),
            (work.bottom - work.top).into(),
            (GRAB_HEIGHT * scale).ceil(),
        ) as i32;
        rect.right = rect.left + width;
        rect.bottom = rect.top + height;
    }

    fn constrain(hwnd: HWND, rect: &mut RECT) {
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        // Pick by overlap for both movement messages. Crossing a monitor
        // seam with the pointer must not snap the entire frame to that side.
        // SAFETY: these are physical screen pixels on the window's UI thread.
        unsafe {
            let monitor = MonitorFromRect(rect, MONITOR_DEFAULTTONEAREST);
            if GetMonitorInfoW(monitor, &mut info) != 0 {
                let scale = f64::from(GetDpiForWindow(hwnd).max(96)) / 96.;
                clamp_frame(rect, info.rcWork, scale);
            }
        }
    }

    pub(in crate::ui::player::desktop) fn keep_hover(w: &Window, was_inside: bool) -> bool {
        let Ok(handle) = HasWindowHandle::window_handle(w) else {
            return false;
        };
        let RawWindowHandle::Win32(h) = handle.as_raw() else {
            return false;
        };
        let mut state = 0;
        // Windows sends a leave when crossing between the client buttons and
        // the draggable caption. Recheck the pointer only on a possible exit.
        // SAFETY: the subclass stores a per-window integer, never a borrowed pointer.
        let hwnd = h.hwnd.get() as HWND;
        unsafe {
            if GetWindowSubclass(hwnd, Some(popup_proc), 1, &mut state) != 0 && state != 0 {
                return true;
            }
            let mut cursor = POINT::default();
            was_inside && GetCursorPos(&mut cursor) != 0 && WindowFromPoint(cursor) == hwnd
        }
    }

    #[test]
    fn lyrics_can_cross_each_edge_without_losing_the_drag_area() {
        let work = RECT {
            left: -1600,
            top: -200,
            right: -40,
            bottom: 640,
        };
        for scale in [1., 1.25, 2.] {
            for (x, y) in [
                (-1800, -230),
                (-650, 610),
                (-2200, 490),
                (-1580, 100),
                (-5000, -5000),
                (5000, 5000),
            ] {
                let mut r = RECT {
                    left: x,
                    top: y,
                    right: x + 900,
                    bottom: y + 200,
                };
                clamp_frame(&mut r, work, scale);
                let dx = (216. * scale) as i32;
                let dy = (64. * scale) as i32;
                assert_eq!(r.left, x.clamp(work.left - 900 + dx, work.right - dx));
                assert_eq!(r.top, y.clamp(work.top - 200 + dy, work.bottom - dy));
                assert_eq!((r.right - r.left, r.bottom - r.top), (900, 200));
            }
        }
        // The icon-sized unlock window still fits in its entirety.
        let mut lock = RECT {
            left: -30,
            top: -210,
            right: 18,
            bottom: -168,
        };
        clamp_frame(&mut lock, work, 1.);
        assert_eq!((lock.left, lock.top), (-88, -200));
    }

    // GPUI's normal windows return MA_ACTIVATE even with WS_EX_NOACTIVATE.
    // Only the two lyric popups should leave the foreground app undisturbed.
    unsafe extern "system" fn popup_proc(
        hwnd: HWND,
        message: u32,
        wp: WPARAM,
        lp: LPARAM,
        id: usize,
        _: usize,
    ) -> LRESULT {
        // SAFETY: installed and removed on the owning thread, without borrowed data.
        unsafe {
            match message {
                WM_MOUSEACTIVATE => return MA_NOACTIVATE as _,
                WM_ERASEBKGND => return 1,
                WM_ENTERSIZEMOVE | WM_EXITSIZEMOVE => {
                    // DefWindowProc captures the pointer during a caption
                    // move. WM_NCMOUSELEAVE at that point is not a dismissal.
                    SetWindowSubclass(
                        hwnd,
                        Some(popup_proc),
                        id,
                        usize::from(message == WM_ENTERSIZEMOVE),
                    );
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                WM_MOVING if lp != 0 => {
                    // Windows supplies a writable screen-space RECT.
                    constrain(hwnd, &mut *(lp as *mut RECT));
                    return 1;
                }
                WM_WINDOWPOSCHANGING if lp != 0 => {
                    // Also cover restoration, DPI changes and resizing when the
                    // user increases the font or enables an extra line.
                    let pos = &mut *(lp as *mut WINDOWPOS);
                    let moving = pos.flags & SWP_NOMOVE == 0;
                    let sizing = pos.flags & SWP_NOSIZE == 0;
                    let mut current = RECT::default();
                    if (moving && sizing)
                        || ((moving || sizing) && GetWindowRect(hwnd, &mut current) != 0)
                    {
                        let (x, y) = if moving {
                            (pos.x, pos.y)
                        } else {
                            (current.left, current.top)
                        };
                        let (width, height) = if sizing {
                            (pos.cx, pos.cy)
                        } else {
                            (current.right - current.left, current.bottom - current.top)
                        };
                        let mut rect = RECT {
                            left: x,
                            top: y,
                            right: x.saturating_add(width),
                            bottom: y.saturating_add(height),
                        };
                        constrain(hwnd, &mut rect);
                        if (x, y) != (rect.left, rect.top) {
                            pos.flags &= !SWP_NOMOVE;
                            pos.x = rect.left;
                            pos.y = rect.top;
                        }
                    }
                }
                WM_SETTINGCHANGE | WM_DISPLAYCHANGE => {
                    let mut frame = RECT::default();
                    if GetWindowRect(hwnd, &mut frame) != 0 {
                        constrain(hwnd, &mut frame);
                        SetWindowPos(
                            hwnd,
                            std::ptr::null_mut(),
                            frame.left,
                            frame.top,
                            frame.right - frame.left,
                            frame.bottom - frame.top,
                            SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                }
                WM_NCDESTROY => {
                    RemoveWindowSubclass(hwnd, Some(popup_proc), id);
                }
                _ => {}
            }
            DefSubclassProc(hwnd, message, wp, lp)
        }
    }

    // GPUI defers the requested placement of a hidden window until
    // activation. Both lyric windows must be shown without activation.
    // The requested coordinates are points on the *source* display.
    pub(in crate::ui::player::desktop) fn place_hidden(
        w: &Window,
        bounds: gpui_kit::Bounds<gpui_kit::Pixels>,
        scale: f32,
    ) -> std::io::Result<()> {
        let RawWindowHandle::Win32(h) = HasWindowHandle::window_handle(w)
            .map_err(|_| std::io::Error::other("HWND"))?
            .as_raw()
        else {
            return Err(std::io::Error::other("HWND"));
        };
        let hwnd = h.hwnd.get() as HWND;
        let device = |v: gpui_kit::Pixels| (f32::from(v) * scale).round() as i32;
        // SAFETY: hwnd is a live popup belonging to the calling UI thread.
        // Never activate the popup or change a window outside this app.
        unsafe {
            // WindowKind::PopUp still starts with WS_CAPTION and a raised
            // edge. DWM draws their rounded white frame and shadow even when
            // DirectComposition clears every pixel of the client to alpha 0.
            // Strip those decorations *before* first show. Keep GPUI's
            // redirection choice and let GPUI draw the only rounded corners.
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            let style = (style & !(WS_CAPTION | WS_THICKFRAME | WS_SYSMENU)) | WS_POPUP;
            let ex = (ex & !(WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_DLGMODALFRAME))
                | WS_EX_TOOLWINDOW
                | WS_EX_NOACTIVATE;
            SetWindowLongW(hwnd, GWL_STYLE, style as i32);
            SetWindowLongW(hwnd, GWL_EXSTYLE, ex as i32);
            if GetWindowLongW(hwnd, GWL_STYLE) as u32 != style
                || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 != ex
                || SetWindowSubclass(hwnd, Some(popup_proc), 1, 0) == 0
                || SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    device(bounds.left()),
                    device(bounds.top()),
                    device(bounds.size.width),
                    device(bounds.size.height),
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                ) == 0
            {
                return Err(std::io::Error::last_os_error());
            }
        }
        Ok(())
    }

    pub(super) fn apply(w: &Window, next: Flags, previous: Option<Flags>) -> std::io::Result<()> {
        let RawWindowHandle::Win32(h) = HasWindowHandle::window_handle(w)
            .map_err(|_| std::io::Error::other("HWND"))?
            .as_raw()
        else {
            return Ok(());
        };
        let hwnd = h.hwnd.get() as HWND;
        // The window is a WS_EX_TOOLWINDOW owned by the GPUI thread. A
        // locked layered overlay passes hit tests through to other processes.
        unsafe {
            let old = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            let mut style = old | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            if next.locked {
                style |= WS_EX_TRANSPARENT | WS_EX_LAYERED;
            } else {
                style &= !(WS_EX_TRANSPARENT | WS_EX_LAYERED);
            }
            if old != style {
                SetWindowLongW(hwnd, GWL_EXSTYLE, style as i32);
                if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 != style {
                    return Err(std::io::Error::last_os_error());
                }
                if next.locked && SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA) == 0 {
                    SetWindowLongW(hwnd, GWL_EXSTYLE, old as i32);
                    return Err(std::io::Error::last_os_error());
                }
            }
            if previous.is_none_or(|p| p.top != next.top || p.locked != next.locked)
                && SetWindowPos(
                    hwnd,
                    if next.top {
                        HWND_TOPMOST
                    } else {
                        HWND_NOTOPMOST
                    },
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED,
                ) == 0
            {
                return Err(std::io::Error::last_os_error());
            }
            if previous.is_none_or(|p| p.show != next.show) {
                ShowWindowAsync(
                    hwnd,
                    if next.show {
                        SW_SHOWNOACTIVATE
                    } else {
                        SW_HIDE
                    },
                );
            }
        }
        Ok(())
    }

    // Preserve the dragged origin on a layout change. WM_WINDOWPOSCHANGING
    // keeps just the reachable strip in view, without taking focus.
    pub(super) fn fit(w: &Window, height: gpui_kit::Pixels) -> bool {
        let Ok(handle) = HasWindowHandle::window_handle(w) else {
            return false;
        };
        let RawWindowHandle::Win32(h) = handle.as_raw() else {
            return false;
        };
        let hwnd = h.hwnd.get() as HWND;
        let mut rect = RECT::default();
        let mut inner = RECT::default();
        // SAFETY: the window belongs to this thread. All coordinates use
        // this monitor's physical pixel units, including the old frame.
        unsafe {
            if GetWindowRect(hwnd, &mut rect) == 0 || GetClientRect(hwnd, &mut inner) == 0 {
                return false;
            }
            let height = (f32::from(height) * w.scale_factor()).round() as i32 + rect.bottom
                - rect.top
                - (inner.bottom - inner.top);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                rect.left,
                rect.top,
                rect.right - rect.left,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            ) != 0
        }
    }

    fn full(hwnd: HWND) -> bool {
        if hwnd.is_null() {
            return false;
        }
        // Only geometry is consulted, never window contents or titles.
        unsafe {
            if hwnd == GetDesktopWindow()
                || hwnd == GetShellWindow()
                || IsIconic(hwnd) != 0
                || IsWindowVisible(hwnd) == 0
            {
                return false;
            }
            let mut rect = RECT::default();
            let mut mon = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as _,
                ..Default::default()
            };
            if GetClientRect(hwnd, &mut rect) == 0
                || GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mon) == 0
            {
                return false;
            }
            let screen = mon.rcMonitor;
            rect.right - rect.left >= screen.right - screen.left
                && rect.bottom - rect.top >= screen.bottom - screen.top
        }
    }
    // Out-of-context notifications arrive on this thread's event loop.
    // Coalesce resize traffic and only deliver transitions.
    thread_local! {
        static CHANGE:RefCell<Option<(Sender<bool>,bool)>>=const{RefCell::new(None)};
    }
    unsafe extern "system" fn changed(
        _: HWINEVENTHOOK,
        event: u32,
        hwnd: HWND,
        object: i32,
        _: i32,
        _: u32,
        _: u32,
    ) {
        if event == EVENT_OBJECT_LOCATIONCHANGE && object != OBJID_WINDOW {
            return;
        }
        // SAFETY: the OS returns a transient HWND. None of these calls require
        // ownership, and a window disappearing simply results in false.
        let active = unsafe { GetForegroundWindow() };
        if event == EVENT_OBJECT_LOCATIONCHANGE && hwnd != active {
            return;
        }
        let state = full(active);
        CHANGE.with(|v| {
            if let Ok(mut slot) = v.try_borrow_mut()
                && let Some((tx, old)) = slot.as_mut()
                && *old != state
            {
                *old = state;
                let _ = tx.try_send(state);
            }
        });
    }
    pub(crate) struct Watch(Vec<HWINEVENTHOOK>, Sender<bool>);
    impl Watch {
        pub(crate) fn new(tx: Sender<bool>) -> Self {
            let mut hooks = Vec::new();
            // No in-process hook DLL. Watch only while a desktop lyric window exists.
            unsafe {
                let state = full(GetForegroundWindow());
                let _ = tx.try_send(state);
                CHANGE.with(|v| *v.borrow_mut() = Some((tx.clone(), state)));
                for event in [
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_MINIMIZEEND,
                    EVENT_OBJECT_LOCATIONCHANGE,
                ] {
                    let hook = SetWinEventHook(
                        event,
                        event,
                        std::ptr::null_mut(),
                        Some(changed),
                        0,
                        0,
                        WINEVENT_OUTOFCONTEXT,
                    );
                    if !hook.is_null() {
                        hooks.push(hook);
                    }
                }
            }
            Self(hooks, tx)
        }
    }
    impl Drop for Watch {
        fn drop(&mut self) {
            for hook in self.0.drain(..) {
                // SAFETY: released on the same GPUI thread that installed it.
                unsafe {
                    UnhookWinEvent(hook);
                }
            }
            CHANGE.with(|v| {
                let mut slot = v.borrow_mut();
                if slot
                    .as_ref()
                    .is_some_and(|(tx, _)| tx.same_channel(&self.1))
                {
                    *slot = None;
                }
            });
        }
    }
}
#[cfg(windows)]
pub(super) use windows::Watch;

#[cfg(windows)]
pub(super) use windows::{keep_hover, place_hidden};

// AppKit's default window drag can leave almost all of a borderless window
// off screen. Keep the pointer's grab point while moving in screen points.
#[cfg(target_os = "macos")]
pub(super) fn drag(w: &Window, grab: gpui_kit::Point<gpui_kit::Pixels>) {
    use objc2::{class, msg_send, runtime::AnyObject};
    use objc2_foundation::{NSPoint, NSRect};
    let Ok(handle) = HasWindowHandle::window_handle(w) else {
        return;
    };
    let RawWindowHandle::AppKit(h) = handle.as_raw() else {
        return;
    };
    // SAFETY: called on AppKit's main thread while GPUI owns the view.
    // The screen array and its objects only live within this event.
    unsafe {
        let view = h.ns_view.as_ptr().cast::<AnyObject>();
        let window: *mut AnyObject = msg_send![view, window];
        if window.is_null() {
            return;
        }
        let mouse: NSPoint = msg_send![class!(NSEvent), mouseLocation];
        let screens: *mut AnyObject = msg_send![class!(NSScreen), screens];
        let n: usize = msg_send![screens, count];
        let mut screen: *mut AnyObject = msg_send![window, screen];
        for k in 0..n {
            let s: *mut AnyObject = msg_send![screens, objectAtIndex:k];
            let bounds: NSRect = msg_send![s, frame];
            if (bounds.origin.x..bounds.origin.x + bounds.size.width).contains(&mouse.x)
                && (bounds.origin.y..bounds.origin.y + bounds.size.height).contains(&mouse.y)
            {
                screen = s;
                break;
            }
        }
        if screen.is_null() {
            return;
        }
        let work: NSRect = msg_send![screen, visibleFrame];
        let mut frame: NSRect = msg_send![window, frame];
        frame.origin.x = mouse.x - f64::from(f32::from(grab.x));
        frame.origin.y = mouse.y + f64::from(f32::from(grab.y)) - frame.size.height;
        let frame = fit_mac(frame, work);
        let _: () = msg_send![window, setFrame:frame, display:true];
    }
}

#[cfg(target_os = "macos")]
fn fit_mac(
    mut frame: objc2_foundation::NSRect,
    work: objc2_foundation::NSRect,
) -> objc2_foundation::NSRect {
    frame.origin.x = recover_axis(
        frame.origin.x,
        frame.size.width,
        work.origin.x,
        work.size.width,
        TOOLBAR_WIDTH,
    );
    frame.origin.y = recover_axis(
        frame.origin.y,
        frame.size.height,
        work.origin.y,
        work.size.height,
        GRAB_HEIGHT,
    );
    frame
}

pub(super) fn fit_height(w: &mut Window, height: gpui_kit::Pixels) {
    #[cfg(windows)]
    if windows::fit(w, height) {
        return;
    }
    #[cfg(target_os = "macos")]
    if let Ok(h) = HasWindowHandle::window_handle(w)
        && let RawWindowHandle::AppKit(h) = h.as_raw()
    {
        use objc2::{msg_send, runtime::AnyObject};
        use objc2_foundation::NSRect;
        // SAFETY: AppKit coordinates have their origin at the bottom left.
        // Keep the top edge stable when changing typography.
        unsafe {
            let view = h.ns_view.as_ptr().cast::<AnyObject>();
            let window: *mut AnyObject = msg_send![view, window];
            if !window.is_null() {
                let screen: *mut AnyObject = msg_send![window, screen];
                if !screen.is_null() {
                    let work: NSRect = msg_send![screen, visibleFrame];
                    let mut frame: NSRect = msg_send![window, frame];
                    frame.origin.y += frame.size.height - f64::from(f32::from(height));
                    frame.size.height = f64::from(f32::from(height));
                    let frame = fit_mac(frame, work);
                    let _: () = msg_send![window,setFrame:frame,display:true];
                    return;
                }
            }
        }
    }
    w.resize(gpui_kit::size(w.viewport_size().width, height));
}

pub(super) fn apply(w: &Window, next: Flags, previous: Option<Flags>) -> std::io::Result<()> {
    #[cfg(windows)]
    return windows::apply(w, next, previous);
    #[cfg(target_os = "linux")]
    linux::apply(w, next, previous).map_err(std::io::Error::other)?;
    #[cfg(target_os = "macos")]
    {
        use objc2::{msg_send, runtime::AnyObject};
        if let Ok(h) = HasWindowHandle::window_handle(w)
            && let RawWindowHandle::AppKit(h) = h.as_raw()
        {
            // AppKit operations are made only from the window's event thread.
            unsafe {
                let view = h.ns_view.as_ptr().cast::<AnyObject>();
                let window: *mut AnyObject = msg_send![view, window];
                if window.is_null() {
                    return Err(std::io::Error::other("NSWindow"));
                }
                let _: () = msg_send![window,setLevel:if next.top{3isize}else{0isize}];
                let _: () = msg_send![window,setIgnoresMouseEvents:next.locked];
                let _: () = msg_send![window,setHasShadow:false];
                // Native full-screen spaces exclude ordinary windows. Opt in
                // to fullScreenAuxiliary only if the listener wants lyrics there.
                let behavior: usize = if next.hide_full {
                    1 | (1 << 9)
                } else {
                    1 | (1 << 8)
                };
                let _: () = msg_send![window,setCollectionBehavior:behavior];
                if previous.is_none_or(|f| f.show != next.show) {
                    if next.show {
                        let _: () = msg_send![window, orderFrontRegardless];
                    } else {
                        let _: () = msg_send![window,orderOut:std::ptr::null::<AnyObject>()];
                    }
                }
            }
        }
    }
    #[cfg(not(windows))]
    Ok(())
}

#[cfg(target_os = "linux")]
mod linux;
