use pixeltrail_core::{Layer, Layout, Maps, Metric};
use pixeltrail_engine::capture::Panel;
use pixeltrail_engine::desk::{Place, arrange, laptop_raised};
use pixeltrail_engine::live::{RECORD, record};
use pixeltrail_engine::{Result, capture, map, open_existing};
use pixeltrail_storage::{Period, Storage};
use serde::Serialize;

/// Replay keeps at most one point per this many milliseconds, more than a screen can show.
const REPLAY_STEP_MS: i64 = 8;

#[derive(Serialize)]
pub struct Snapshot {
    tracking: bool,
    /// Code for what prevents capture, if anything.
    problem: Option<&'static str>,
    /// Changes when the maps did.
    revision: u64,
    today: Option<String>,
    days: Vec<String>,
    replay: bool,
    monitors: Vec<MonitorView>,
}

#[derive(Serialize)]
struct MonitorView {
    place: Place,
    width_px: u32,
    height_px: u32,
    observed: u64,
    active_ms: u64,
    distance_px: u64,
}

/// Today's numbers and small map, for the menu next to the clock.
#[derive(Serialize, Default)]
pub struct Today {
    tracking: bool,
    observed: u64,
    total: u64,
    active_ms: u64,
    distance_px: u64,
    width: u32,
    height: u32,
    /// See [`map::preview`].
    map: Vec<u8>,
}

impl Today {
    /// Explored share, if anything was.
    #[cfg(windows)]
    pub fn share(&self) -> Option<f64> {
        (self.observed > 0).then(|| self.observed as f64 / self.total as f64)
    }
}

/// Read side of the stored history, cached between refreshes.
#[derive(Default)]
pub struct History {
    storage: Option<Storage>,
    view: Option<View>,
    revision: u64,
}

/// One period of the most recent display layout. `period` is a day, or `None` for all days.
struct View {
    data_version: i64,
    layout_id: i64,
    layout: Layout,
    today: String,
    days: Vec<String>,
    period: Option<String>,
    /// Everything before today, which no longer changes. Only for all days.
    past: Option<Maps>,
    maps: Maps,
    panels: Vec<Panel>,
}

impl History {
    pub fn snapshot(&mut self, period: Option<String>) -> Result<Snapshot> {
        self.refresh(period)?;
        let monitors = self.view.as_ref().map_or_else(Vec::new, |v| {
            let monitors = v.layout.monitors().iter().enumerate();
            let total = |metric: Metric, i| v.maps.heat.total(metric, i) / metric.units();
            monitors
                .zip(arrange(&v.layout, &v.panels, laptop_raised()))
                .map(|((i, m), place)| MonitorView {
                    place,
                    width_px: m.width_px(),
                    height_px: m.height_px(),
                    observed: v.maps.coverage.count(Layer::Observed, i),
                    active_ms: total(Metric::Dwell, i),
                    distance_px: total(Metric::Distance, i),
                })
                .collect()
        });
        Ok(Snapshot {
            tracking: capture::is_running()?,
            problem: capture::problem()?,
            revision: self.revision,
            today: self.view.as_ref().map(|v| v.today.clone()),
            days: self.view.as_ref().map_or_else(Vec::new, |v| v.days.clone()),
            replay: match &self.storage {
                Some(s) => s.replay_enabled()?,
                None => false,
            },
            monitors,
        })
    }

    pub fn today(&mut self, width: u32) -> Result<Today> {
        if self.storage.is_none() {
            self.storage = open_existing()?;
        }
        let tracking = capture::is_running()?;
        let Some(storage) = &self.storage else {
            return Ok(Today {
                tracking,
                ..Today::default()
            });
        };
        let today = storage.today()?;
        let monitors = self.snapshot(Some(today))?.monitors;
        let Some(v) = self.view.as_ref() else {
            return Ok(Today {
                tracking,
                ..Today::default()
            });
        };
        let places: Vec<_> = monitors.iter().map(|m| m.place).collect();
        let (width, height, map) = map::preview(&places, &v.maps.coverage, width.min(1024));
        let sum = |f: fn(&MonitorView) -> u64| monitors.iter().map(f).sum();
        Ok(Today {
            tracking,
            observed: sum(|m| m.observed),
            total: sum(|m| u64::from(m.width_px) * u64::from(m.height_px)),
            active_ms: sum(|m| m.active_ms),
            distance_px: sum(|m| m.distance_px),
            width,
            height,
            map,
        })
    }

    /// See [`map::pyramid`].
    pub fn tracks(&self, monitor: usize) -> Option<Vec<u8>> {
        let v = self.view.as_ref()?;
        v.layout.monitors().get(monitor)?;
        Some(map::pyramid(&v.maps.coverage, monitor))
    }

    /// See [`map::heat`]; monitors follow each other.
    pub fn heat(&self, metric: Metric) -> Option<Vec<u8>> {
        let v = self.view.as_ref()?;
        Some(map::heat(&v.maps.heat, metric, v.layout.monitors().len()).concat())
    }

    /// The base time as a 64-bit float, then [`record`]s.
    pub fn trail(&self, day: &str) -> Result<Vec<u8>> {
        let (Some(storage), Some(v)) = (&self.storage, &self.view) else {
            return Ok(Vec::new());
        };
        let points = storage.trail(v.layout_id, day)?;
        let base = points.first().map_or(0, |p| p.time_ms);
        let mut out = Vec::with_capacity(8 + points.len() * RECORD);
        out.extend_from_slice(&(base as f64).to_le_bytes());
        let mut last = i64::MIN;
        for p in &points {
            if p.start || p.time_ms.saturating_sub(last) >= REPLAY_STEP_MS {
                last = p.time_ms;
                out.extend_from_slice(&record(base, p));
            }
        }
        Ok(out)
    }

    #[cfg(windows)]
    pub fn locate(&self, x: f64, y: f64) -> Option<pixeltrail_core::Pixel> {
        self.view.as_ref()?.layout.locate(x, y)
    }

    pub fn set_replay(&mut self, enabled: bool) -> Result<()> {
        let storage = self.storage.as_ref().ok_or("start tracking once first")?;
        Ok(storage.set_replay(enabled)?)
    }

    fn refresh(&mut self, period: Option<String>) -> Result<()> {
        if self.storage.is_none() {
            self.storage = open_existing()?;
        }
        let Some(storage) = &self.storage else {
            return Ok(());
        };
        let data_version = storage.data_version()?;
        let today = storage.today()?;
        let same = |v: &View| v.period == period && v.today == today;
        if let Some(v) = &self.view
            && same(v)
            && v.data_version == data_version
        {
            return Ok(());
        }
        let Some((layout_id, layout)) = storage.latest_layout()? else {
            self.view = None;
            return Ok(());
        };
        let old = self.view.take();
        let old = old.filter(|v| same(v) && v.layout_id == layout_id);
        let panels = match &old {
            Some(v) => v.panels.clone(),
            None => capture::panels().unwrap_or_default(),
        };
        let (past, maps) = match &period {
            Some(day) => (None, storage.load(layout_id, &layout, Period::Day(day))?),
            None => {
                let past = match old.and_then(|v| v.past) {
                    Some(past) => past,
                    None => storage.load(layout_id, &layout, Period::Before(&today))?,
                };
                let mut maps = past.clone();
                storage.merge(&mut maps, layout_id, Period::Day(&today))?;
                (Some(past), maps)
            }
        };
        self.view = Some(View {
            data_version,
            days: storage.days(layout_id)?,
            layout_id,
            layout,
            today,
            period,
            past,
            maps,
            panels,
        });
        self.revision += 1;
        Ok(())
    }
}
