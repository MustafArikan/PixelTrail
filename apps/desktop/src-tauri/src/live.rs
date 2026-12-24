//! Forwards cursor positions to the window while a recorder runs.

use std::thread::{self, sleep};
use std::time::Duration;

use tauri::ipc::{Channel, InvokeResponseBody};

const RETRY: Duration = Duration::from_millis(500);

/// Counts the windows that asked. Only the newest is served: the others were closed.
#[cfg(windows)]
static WATCHERS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[cfg(unix)]
pub fn watch(_: tauri::AppHandle, channel: Channel<InvokeResponseBody>) {
    use pixeltrail_engine::live::{RECORD, connect};
    use std::io::Read;

    /// Collects what arrives within half a frame into one message.
    const GATHER: Duration = Duration::from_millis(8);

    thread::spawn(move || {
        loop {
            let Ok(mut stream) = connect() else {
                sleep(RETRY);
                continue;
            };
            let mut buffer = [0; 4096 * RECORD];
            let mut filled = 0;
            while let Ok(read @ 1..) = stream.read(&mut buffer[filled..]) {
                filled += read;
                let whole = filled - filled % RECORD;
                let points = InvokeResponseBody::Raw(buffer[..whole].to_vec());
                if whole > 0 && channel.send(points).is_err() {
                    return;
                }
                buffer.copy_within(whole..filled, 0);
                filled -= whole;
                sleep(GATHER);
            }
            sleep(RETRY);
        }
    });
}

#[cfg(windows)]
pub fn watch(app: tauri::AppHandle, channel: Channel<InvokeResponseBody>) {
    use crate::history::History;
    use pixeltrail_core::trail::Point;
    use pixeltrail_engine::live::record;
    use std::sync::Mutex;
    use std::sync::atomic::Ordering::Relaxed;
    use tauri::Manager;

    const FRAME: Duration = Duration::from_millis(16);

    let this = WATCHERS.fetch_add(1, Relaxed) + 1;
    thread::spawn(move || {
        let mut last = None;
        while WATCHERS.load(Relaxed) == this {
            if !matches!(pixeltrail_engine::capture::is_running(), Ok(true)) {
                last = None;
                sleep(RETRY);
                continue;
            }
            sleep(FRAME);
            let Some((x, y)) = pixeltrail_platform_windows::cursor() else {
                continue;
            };
            let history = app.state::<Mutex<History>>();
            let Some(pixel) = history.lock().ok().and_then(|h| h.locate(x, y)) else {
                last = None;
                continue;
            };
            if last == Some(pixel) {
                continue;
            }
            let point = Point {
                time_ms: 0,
                monitor: pixel.monitor as u16,
                x: pixel.x as u16,
                y: pixel.y as u16,
                start: last.is_none(),
            };
            last = Some(pixel);
            let bytes = InvokeResponseBody::Raw(record(0, &point).to_vec());
            if channel.send(bytes).is_err() {
                return;
            }
        }
    });
}
