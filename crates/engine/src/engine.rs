use std::fs::{DirBuilder, File, TryLockError};
use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use pixeltrail_core::trail::Point;
use pixeltrail_core::{Event, Layer, Layout, Metric, Sample, Tracker};
use pixeltrail_storage::{Key, Period, Storage};

use crate::capture::{self, Message, Panel, Status};
use crate::{Result, data_dir, desk, live, map, open_existing};

const QUEUE: usize = 65_536;
const FLUSH_EVERY: Duration = Duration::from_secs(1);
const HINT_AFTER: Duration = Duration::from_secs(5);
/// Replay points kept while the disk refuses writes; about ten minutes at 1000 Hz.
const MAX_UNSAVED: usize = 600_000;

/// Only one process may change the history at a time.
fn lock(dir: &Path) -> Result<Option<File>> {
    let file = File::create(dir.join("engine.lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e.into()),
    }
}

/// Changes stored history while no recorder runs. Waits for one that is just stopping.
pub fn exclusively(
    change: impl FnOnce(&mut Storage) -> pixeltrail_storage::Result<()>,
) -> Result<()> {
    let Some(mut storage) = open_existing()? else {
        return Ok(());
    };
    let dir = data_dir()?;
    for _ in 0..100 {
        if let Some(_lock) = lock(&dir)? {
            return Ok(change(&mut storage)?);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("tracking did not stop; nothing was changed".into())
}

/// Records until Ctrl+C, [`capture::stop`] or the end of the session.
pub fn track() -> Result<()> {
    let dir = data_dir()?;
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(&dir)?;

    // Two writers would overwrite each other's tiles. Held until this function returns.
    let _lock = lock(&dir)?.ok_or("PixelTrail is already tracking")?;

    let path = dir.join("history.db");
    let storage = Storage::open(&path, &Key::load_or_create(&path)?)?;

    let (events, queue) = sync_channel(QUEUE);
    let stop = events.clone();
    ctrlc::set_handler(move || {
        let _ = stop.send(Message::Capture(Event::Stop));
    })?;
    let capture = capture::start(events)?;
    println!("Tracking. Press Ctrl+C to stop.");

    let mut engine = Engine::new(storage)?;
    engine.run(&queue, &capture)?;
    println!("Stopped. History saved.");
    Ok(())
}

struct Active {
    layout_id: i64,
    day: String,
    tracker: Tracker,
}

struct Engine {
    storage: Storage,
    session: i64,
    active: Option<Active>,
    panels: Vec<Panel>,
    live: Option<live::Server>,
    replay: bool,
    /// Movement not yet written, only while replay is on.
    points: Vec<Point>,
    /// Wall clock minus the capture clock, renewed after every flush.
    clock: Option<i64>,
    storage_failing: bool,
}

impl Engine {
    fn new(storage: Storage) -> Result<Self> {
        let session = storage.start_session()?;
        storage.remove_expired_replay()?;
        let live = live::Server::start()
            .inspect_err(|e| eprintln!("The map will update with a delay: {e}"))
            .ok();
        Ok(Self {
            replay: storage.replay_enabled()?,
            storage,
            session,
            active: None,
            panels: Vec::new(),
            live,
            points: Vec::new(),
            clock: None,
            storage_failing: false,
        })
    }

    fn run(&mut self, queue: &Receiver<Message>, capture: &capture::Handle) -> Result<()> {
        let mut last_tick = Instant::now();
        let mut hint = Some(HINT_AFTER);
        loop {
            // Sleep without a timer when there is nothing to write.
            let timeout = if self.is_dirty() {
                Some(FLUSH_EVERY.saturating_sub(last_tick.elapsed()))
            } else {
                hint
            };
            const STOP: Message = Message::Capture(Event::Stop);
            let message = match timeout {
                Some(t) => match queue.recv_timeout(t) {
                    Ok(message) => Some(message),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => Some(STOP),
                },
                None => Some(queue.recv().unwrap_or(STOP)),
            };

            // Before the event, so movement after midnight is filed under the new day.
            if last_tick.elapsed() >= FLUSH_EVERY {
                last_tick = Instant::now();
                self.tick();
            }
            let lost = capture.take_lost();
            if lost > 0 {
                self.gap("queue-full", Some(lost));
            }

            match message {
                Some(Message::Capture(Event::Stop)) => break,
                Some(Message::Capture(Event::Layout(layout))) => {
                    hint = None;
                    self.use_layout(layout)?;
                }
                Some(Message::Capture(Event::Motion(sample))) => self.motion(sample),
                Some(Message::Capture(Event::Gap { reason, lost })) => self.gap(&reason, lost),
                Some(Message::Status { width, reply }) => {
                    let _ = reply.send(self.status(width));
                }
                None if hint.take_if(|_| self.active.is_none()).is_some() => {
                    eprintln!("{}", capture::NOT_CONNECTED_HINT);
                }
                None => {}
            }
        }
        self.flush()?;
        self.storage.end_session(self.session)?;
        Ok(())
    }

    fn use_layout(&mut self, layout: Layout) -> Result<()> {
        // The old map must be safe before it is replaced.
        self.flush()?;
        let layout_id = self.storage.use_layout(&layout)?;
        let day = self.storage.today()?;
        let maps = self.storage.load(layout_id, &layout, Period::Day(&day))?;
        self.panels = capture::panels().unwrap_or_default();
        self.active = Some(Active {
            layout_id,
            day,
            tracker: Tracker::new(layout, maps),
        });
        Ok(())
    }

    fn motion(&mut self, sample: Sample) {
        let Some(a) = &mut self.active else { return };
        let Some(step) = a.tracker.motion(sample) else {
            return;
        };
        let captured_ms = (sample.time_us / 1_000) as i64;
        let clock = *self.clock.get_or_insert_with(|| now_ms() - captured_ms);
        // Sizes are limited to 32768 pixels and 16 monitors by `Layout`.
        let point = Point {
            time_ms: clock + captured_ms,
            monitor: step.pixel.monitor as u16,
            x: step.pixel.x as u16,
            y: step.pixel.y as u16,
            start: step.start,
        };
        if let Some(live) = &self.live {
            live.send(&point);
        }
        if self.replay && self.points.len() < MAX_UNSAVED {
            self.points.push(point);
        }
    }

    /// Today's numbers and a small map for the panel menu.
    fn status(&self, width: u32) -> Status {
        let Some(a) = &self.active else {
            return Status::default();
        };
        let maps = &a.tracker.maps;
        let layout = a.tracker.layout();
        let monitors = layout.monitors();
        let sum = |f: &dyn Fn(usize) -> u64| (0..monitors.len()).map(f).sum::<u64>();
        let places = desk::arrange(layout, &self.panels, desk::laptop_raised());
        let (width, height, map) = map::preview(&places, &maps.coverage, width.min(1024));
        Status {
            observed: sum(&|m| maps.coverage.count(Layer::Observed, m)),
            total: monitors
                .iter()
                .map(|m| u64::from(m.width_px()) * u64::from(m.height_px()))
                .sum(),
            distance_px: sum(&|m| maps.heat.total(Metric::Distance, m)) / Metric::Distance.units(),
            active_ms: sum(&|m| maps.heat.total(Metric::Dwell, m)) / Metric::Dwell.units(),
            width,
            height,
            map,
        }
    }

    fn is_dirty(&self) -> bool {
        let maps_changed = self
            .active
            .as_ref()
            .is_some_and(|a| a.tracker.maps.is_dirty());
        maps_changed || !self.points.is_empty()
    }

    fn flush(&mut self) -> pixeltrail_storage::Result<()> {
        if self.is_dirty()
            && let Some(a) = &mut self.active
        {
            self.storage
                .save(a.layout_id, &a.day, &mut a.tracker.maps, &self.points)?;
            self.points.clear();
            self.clock = None;
        }
        Ok(())
    }

    /// Saves, notices changed settings and rolls over to a new day. A failed write is retried
    /// on the next tick: unsaved maps stay in memory, whose size is bounded by the displays.
    fn tick(&mut self) {
        let result = self.flush().and_then(|()| self.refresh());
        match result {
            Ok(()) if self.storage_failing => eprintln!("Saving works again."),
            Err(ref e) if !self.storage_failing => eprintln!("Cannot save, will retry: {e}"),
            _ => {}
        }
        self.storage_failing = result.is_err();
    }

    fn refresh(&mut self) -> pixeltrail_storage::Result<()> {
        self.replay = self.storage.replay_enabled()?;
        let Some(a) = &mut self.active else {
            return Ok(());
        };
        let today = self.storage.today()?;
        if today != a.day {
            a.tracker.maps =
                self.storage
                    .load(a.layout_id, a.tracker.layout(), Period::Day(&today))?;
            a.day = today;
            self.storage.remove_expired_replay()?;
        }
        Ok(())
    }

    fn gap(&mut self, reason: &str, lost: Option<u64>) {
        if let Some(a) = &mut self.active {
            a.tracker.gap();
        }
        if let Err(e) = self.storage.add_gap(self.session, reason, lost) {
            eprintln!("Cannot record a gap ({reason}): {e}");
        }
    }
}

fn now_ms() -> i64 {
    let since_epoch = SystemTime::now().duration_since(UNIX_EPOCH);
    since_epoch.map_or(0, |d| d.as_millis() as i64)
}
