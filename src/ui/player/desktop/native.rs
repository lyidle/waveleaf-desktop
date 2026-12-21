//! OS-specific behavior is confined to the lyric window. No changes to
//! input routing, opacity or the Z order of any other application.
use gpui_kit::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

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
        Foundation::{HWND, RECT},
        Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        },
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            WindowsAndMessaging::*,
        },
    };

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
        let mut rect = RECT::default();
        let mut inner = RECT::default();
        // SAFETY: hwnd is a live popup belonging to the calling UI thread.
        // Never activate the popup or change a window outside this app.
        unsafe {
            if GetWindowRect(hwnd, &mut rect) == 0
                || GetClientRect(hwnd, &mut inner) == 0
                || SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    device(bounds.left()),
                    device(bounds.top()),
                    device(bounds.size.width) + rect.right - rect.left - inner.right,
                    device(bounds.size.height) + rect.bottom - rect.top - inner.bottom,
                    SWP_NOZORDER | SWP_NOACTIVATE,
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

    // Keep the bottom edge of the lyric window in the work area when
    // increasing the font size or enabling a second line. Never take focus.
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
        let mut mon = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        // SAFETY: the window belongs to this thread. All coordinates use
        // this monitor's physical pixel units, including the old frame.
        unsafe {
            if GetWindowRect(hwnd, &mut rect) == 0
                || GetClientRect(hwnd, &mut inner) == 0
                || GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mon) == 0
            {
                return false;
            }
            let height = (f32::from(height) * w.scale_factor()).round() as i32 + rect.bottom
                - rect.top
                - (inner.bottom - inner.top);
            let top = rect.top.min(mon.rcWork.bottom - height).max(mon.rcWork.top);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                rect.left,
                top,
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
pub(super) use windows::place_hidden;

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
        // Resize the borderless window while keeping its lower edge on screen.
        unsafe {
            let view = h.ns_view.as_ptr().cast::<AnyObject>();
            let window: *mut AnyObject = msg_send![view, window];
            if !window.is_null() {
                let screen: *mut AnyObject = msg_send![window, screen];
                if !screen.is_null() {
                    let work: NSRect = msg_send![screen, visibleFrame];
                    let mut frame: NSRect = msg_send![window, frame];
                    frame.origin.y = (frame.origin.y + frame.size.height
                        - f64::from(f32::from(height)))
                    .max(work.origin.y);
                    frame.size.height = f64::from(f32::from(height));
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
