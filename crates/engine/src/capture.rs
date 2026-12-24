//! Connects the platform's capture backend to the engine queue.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender, TrySendError};

use pixeltrail_core::Event;

#[cfg(target_os = "linux")]
mod gnome;
#[cfg(target_os = "linux")]
pub use gnome::{NOT_CONNECTED_HINT, is_running, panels, problem, start, stop};

#[cfg(windows)]
pub const NOT_CONNECTED_HINT: &str = "Windows has not reported a display yet.";

#[cfg(windows)]
pub fn is_running() -> crate::Result<bool> {
    Ok(pixeltrail_platform_windows::is_running())
}

#[cfg(windows)]
pub fn stop() -> crate::Result<()> {
    Ok(pixeltrail_platform_windows::stop()?)
}

#[cfg(windows)]
pub fn problem() -> crate::Result<Option<&'static str>> {
    Ok(None)
}

#[cfg(windows)]
pub fn start(events: SyncSender<Message>) -> crate::Result<Handle> {
    let sender = Sender::new(events);
    let lost = sender.lost.clone();
    std::thread::spawn(move || {
        let stop = sender.events.clone();
        if let Err(e) = pixeltrail_platform_windows::run(move |event| sender.send(event)) {
            eprintln!("Cannot capture the mouse: {e}");
        }
        let _ = stop.send(Message::Capture(Event::Stop));
    });
    Ok(Handle { lost })
}

/// A connected display as an object on a desk.
#[derive(Debug, Clone)]
pub struct Panel {
    /// As in [`pixeltrail_core::Monitor`].
    pub name: String,
    pub width_mm: i32,
    pub height_mm: i32,
    /// The screen of a laptop.
    pub built_in: bool,
}

#[cfg(windows)]
pub fn panels() -> crate::Result<Vec<Panel>> {
    let panels = pixeltrail_platform_windows::panels().into_iter();
    Ok(panels
        .map(|p| Panel {
            name: p.name,
            width_mm: p.width_mm,
            height_mm: p.height_mm,
            built_in: p.built_in,
        })
        .collect())
}

/// What reaches the engine thread.
pub enum Message {
    Capture(Event),
    /// Asks for today's numbers and a map `width` pixels wide.
    Status {
        width: u32,
        reply: mpsc::Sender<Status>,
    },
}

#[derive(Debug, Default)]
pub struct Status {
    pub observed: u64,
    pub total: u64,
    pub distance_px: u64,
    pub active_ms: u64,
    pub width: u32,
    pub height: u32,
    pub map: Vec<u8>,
}

pub struct Handle {
    lost: Arc<AtomicU64>,
    /// Dropping the connection releases the bus name, which stops the extension.
    #[cfg(target_os = "linux")]
    _connection: zbus::Connection,
}

impl Handle {
    pub fn take_lost(&self) -> u64 {
        self.lost.swap(0, Ordering::Relaxed)
    }
}

struct Sender {
    events: SyncSender<Message>,
    lost: Arc<AtomicU64>,
}

impl Sender {
    fn new(events: SyncSender<Message>) -> Self {
        Self {
            events,
            lost: Arc::default(),
        }
    }

    /// Movement never waits for the engine; rare control events may.
    fn send(&self, event: Event) {
        if matches!(event, Event::Motion(_)) {
            if let Err(TrySendError::Full(_)) = self.events.try_send(Message::Capture(event)) {
                self.lost.fetch_add(1, Ordering::Relaxed);
            }
        } else {
            let _ = self.events.send(Message::Capture(event));
        }
    }
}
