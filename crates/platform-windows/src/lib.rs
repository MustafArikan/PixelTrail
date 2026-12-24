//! Windows capture: a low-level mouse hook on its own message loop, and a timer for when it is silent.
#![cfg(windows)]

mod display;

use std::cell::RefCell;
use std::io;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use pixeltrail_core::{Event, Layout, Monitor, Sample};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
use windows_sys::Win32::Graphics::Gdi::{
    DISPLAY_DEVICEW, EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR,
    MONITORINFO, MONITORINFOEXW,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE, SetThreadDpiAwarenessContext,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, FindWindowW, GetCursorPos,
    GetMessageW, HHOOK, MSLLHOOKSTRUCT, PBT_APMSUSPEND, PostMessageW, PostQuitMessage,
    RegisterClassW, SetTimer, SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL, WM_CLOSE,
    WM_DESTROY, WM_DISPLAYCHANGE, WM_MOUSEMOVE, WM_POWERBROADCAST, WM_TIMER, WM_WTSSESSION_CHANGE,
    WNDCLASSW, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
};

pub use display::{Panel, panels};

const EDD_GET_DEVICE_INTERFACE_NAME: u32 = 1;

const CLASS_NAME: &str = "PixelTrailCapture\0";

const POLL_MS: u32 = 16;
/// While the hook works, the timer must not add positions that lag behind it.
const HOOK_SILENT: Duration = Duration::from_millis(100);

struct Capture {
    sink: Box<dyn FnMut(Event)>,
    started: Instant,
    locked: bool,
    last: Option<(f64, f64)>,
    hooked: Option<Instant>,
}

thread_local! {
    // Windows calls the hook and the window procedure on the thread that created them.
    static CAPTURE: RefCell<Option<Capture>> = const { RefCell::new(None) };
}

struct Hook(HHOOK);

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: the handle came from SetWindowsHookExW and is released once.
        unsafe { UnhookWindowsHookEx(self.0) };
    }
}

/// Captures until the process ends. `sink` must return quickly: Windows removes slow hooks.
pub fn run(sink: impl FnMut(Event) + 'static) -> io::Result<()> {
    // SAFETY: plain Win32 calls; pointers refer to locals that outlive each call.
    unsafe {
        // Must precede every window and hook, or coordinates arrive scaled.
        // Only this thread: the process setting fails when a compatibility option already chose one.
        if SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE).is_null() {
            return Err(io::Error::last_os_error());
        }
        CAPTURE.set(Some(Capture {
            sink: Box::new(sink),
            started: Instant::now(),
            locked: false,
            last: None,
            hooked: None,
        }));

        let instance = GetModuleHandleW(null());
        let class_name: Vec<u16> = CLASS_NAME.encode_utf16().collect();
        let mut class: WNDCLASSW = zeroed();
        class.lpfnWndProc = Some(window_proc);
        class.hInstance = instance;
        class.lpszClassName = class_name.as_ptr();
        if RegisterClassW(&class) == 0 {
            return Err(io::Error::last_os_error());
        }
        // Hidden but top-level: message-only windows do not receive WM_DISPLAYCHANGE.
        let window = CreateWindowExW(
            0,
            class_name.as_ptr(),
            class_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if window.is_null() || WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION) == 0
        {
            return Err(io::Error::last_os_error());
        }
        send_layout();

        let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), instance, 0);
        if hook.is_null() {
            return Err(io::Error::last_os_error());
        }
        let _hook = Hook(hook);
        // Windows may stop calling the hook without telling, so the cursor is also read directly.
        if SetTimer(window, 1, POLL_MS, None) == 0 {
            return Err(io::Error::last_os_error());
        }

        let mut message = zeroed();
        loop {
            match GetMessageW(&mut message, null_mut(), 0, 0) {
                0 => return Ok(()),
                -1 => return Err(io::Error::last_os_error()),
                _ => {
                    DispatchMessageW(&message);
                }
            }
        }
    }
}

/// The capture window exists exactly while a recording runs.
fn capture_window() -> HWND {
    let class_name: Vec<u16> = CLASS_NAME.encode_utf16().collect();
    // SAFETY: the class name is a live, NUL-terminated string.
    unsafe { FindWindowW(class_name.as_ptr(), null()) }
}

pub fn is_running() -> bool {
    !capture_window().is_null()
}

pub fn stop() -> io::Result<()> {
    let window = capture_window();
    if window.is_null() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "PixelTrail is not tracking",
        ));
    }
    // SAFETY: a stale handle only makes the call fail.
    if unsafe { PostMessageW(window, WM_CLOSE, 0, 0) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Whether Windows itself speaks Turkish to this user.
pub fn turkish() -> bool {
    const LANG_TURKISH: u16 = 0x1f;
    // SAFETY: no arguments; the low ten bits are the language.
    unsafe { GetUserDefaultUILanguage() & 0x3ff == LANG_TURKISH }
}

/// The cursor in desktop coordinates, for a window that shows it live.
pub fn cursor() -> Option<(f64, f64)> {
    let mut point = POINT { x: 0, y: 0 };
    // SAFETY: writes to a local that outlives the call.
    let ok = unsafe { GetCursorPos(&mut point) } != 0;
    ok.then(|| (point.x.into(), point.y.into()))
}

fn with_capture(f: impl FnOnce(&mut Capture)) {
    CAPTURE.with(|c| {
        // Windows may re-enter while a call is in progress; skipping beats panicking there.
        if let Ok(mut c) = c.try_borrow_mut()
            && let Some(c) = c.as_mut()
        {
            f(c);
        }
    });
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && wparam == WM_MOUSEMOVE as usize {
        // SAFETY: for WH_MOUSE_LL with code >= 0, lparam points to this struct.
        let point = unsafe { (*(lparam as *const MSLLHOOKSTRUCT)).pt };
        with_capture(|c| {
            c.hooked = Some(Instant::now());
            c.motion((point.x.into(), point.y.into()));
        });
    }
    // SAFETY: forwards exactly what Windows passed in; input is never blocked.
    unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match (message, wparam as u32) {
        (WM_DISPLAYCHANGE, _) => send_layout(),
        (WM_TIMER, _) => with_capture(|c| {
            if c.hooked.is_none_or(|at| at.elapsed() > HOOK_SILENT)
                && let Some(position) = cursor()
                && c.last != Some(position)
            {
                c.motion(position);
            }
        }),
        // SAFETY: ends the message loop of this thread.
        (WM_DESTROY, _) => unsafe { PostQuitMessage(0) },
        (WM_POWERBROADCAST, PBT_APMSUSPEND) => with_capture(|c| c.gap("suspend")),
        (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK) => with_capture(|c| {
            c.locked = true;
            c.gap("locked");
        }),
        (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK) => with_capture(|c| c.locked = false),
        _ => {}
    }
    // SAFETY: default handling with the original arguments.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

impl Capture {
    fn motion(&mut self, (x, y): (f64, f64)) {
        if self.locked {
            return;
        }
        self.last = Some((x, y));
        (self.sink)(Event::Motion(Sample {
            time_us: self.started.elapsed().as_micros() as u64,
            x,
            y,
        }));
    }

    fn gap(&mut self, reason: &str) {
        (self.sink)(Event::Gap {
            reason: reason.into(),
            lost: None,
        });
    }
}

fn send_layout() {
    let monitors = monitors();
    with_capture(|c| match Layout::new(monitors) {
        Ok(layout) => (c.sink)(Event::Layout(layout)),
        Err(_) => c.gap("layout-unavailable"),
    });
}

fn monitors() -> Vec<Monitor> {
    let mut monitors: Vec<Monitor> = Vec::new();
    // SAFETY: the callback only runs during this call, while `monitors` is alive.
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(add_monitor),
            &raw mut monitors as LPARAM,
        );
    }
    monitors
}

unsafe extern "system" fn add_monitor(handle: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
    // SAFETY: `data` is the Vec passed by send_layout; the structs are sized as Win32 requires.
    unsafe {
        let monitors = &mut *(data as *mut Vec<Monitor>);
        let mut info: MONITORINFOEXW = zeroed();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(handle, (&raw mut info).cast::<MONITORINFO>()) != 0 {
            let mut device: DISPLAY_DEVICEW = zeroed();
            device.cb = size_of::<DISPLAY_DEVICEW>() as u32;
            let found = EnumDisplayDevicesW(
                info.szDevice.as_ptr(),
                0,
                &mut device,
                EDD_GET_DEVICE_INTERFACE_NAME,
            );
            // DISPLAY1-style names move between monitors; the device path does not.
            let name = if found != 0 {
                wide(&device.DeviceID)
            } else {
                wide(&info.szDevice)
            };
            let r = info.monitorInfo.rcMonitor;
            monitors.push(Monitor {
                name,
                x: r.left.into(),
                y: r.top.into(),
                width: (r.right - r.left).into(),
                height: (r.bottom - r.top).into(),
                scale: 1.0,
            });
        }
    }
    1
}

fn wide(text: &[u16]) -> String {
    let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use windows_sys::Win32::UI::WindowsAndMessaging::SetCursorPos;

    #[test]
    fn a_moved_cursor_is_reported() {
        let (events, received) = mpsc::channel();
        std::thread::spawn(move || run(move |event| drop(events.send(event))));
        let wait = Duration::from_secs(5);
        assert!(matches!(received.recv_timeout(wait), Ok(Event::Layout(_))));
        for target in [(40, 50), (90, 70)] {
            // SAFETY: no pointers.
            assert_ne!(unsafe { SetCursorPos(target.0, target.1) }, 0);
            let there = |e: &Event| matches!(e, Event::Motion(s) if (s.x, s.y) == (target.0.into(), target.1.into()));
            while !there(&received.recv_timeout(wait).unwrap()) {}
        }
    }
}
