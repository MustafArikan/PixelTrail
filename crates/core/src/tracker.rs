use crate::coverage::line_pixels;
use crate::{Coverage, Heat, Layer, Layout, Metric, Pixel};

/// Longer jumps between two samples are treated as warps: no line is drawn.
/// shortcut: guessed threshold, calibrate with real recordings before 1.0.
const MAX_SEGMENT: f64 = 600.0;
/// Time after which a resting cursor no longer counts as being used.
const MAX_REST_US: u64 = 60_000_000;
/// A line is not drawn after a longer pause: the machine may have been asleep.
const MAX_INTERVAL_US: u64 = 1_000_000;
/// One stored dwell unit.
const DWELL_UNIT_US: u64 = 1_000 / Metric::Dwell.units();

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// Monotonic, from the capture backend. Only differences are meaningful.
    pub time_us: u64,
    /// Hotspot in desktop coordinates.
    pub x: f64,
    pub y: f64,
}

/// Everything accumulated for one display layout over some period.
#[derive(Debug, Clone)]
pub struct Maps {
    pub coverage: Coverage,
    pub heat: Heat,
}

impl Maps {
    pub fn new(layout: &Layout) -> Self {
        Self {
            coverage: Coverage::new(layout),
            heat: Heat::new(layout),
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.coverage.is_dirty() || self.heat.is_dirty()
    }
}

/// Where a sample landed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub pixel: Pixel,
    /// Not connected to the previous sample.
    pub start: bool,
}

/// Turns samples into maps, never connecting across a gap.
#[derive(Debug)]
pub struct Tracker {
    layout: Layout,
    pub maps: Maps,
    previous: Option<(Sample, Pixel)>,
    /// Rest time too short to store yet.
    rest_us: u64,
}

impl Tracker {
    pub fn new(layout: Layout, maps: Maps) -> Self {
        Self {
            layout,
            maps,
            previous: None,
            rest_us: 0,
        }
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn gap(&mut self) {
        self.previous = None;
    }

    /// `None` when the sample is outside every monitor.
    pub fn motion(&mut self, sample: Sample) -> Option<Step> {
        let Some(pixel) = self.layout.locate(sample.x, sample.y) else {
            self.previous = None;
            return None;
        };
        let Maps { coverage, heat } = &mut self.maps;
        coverage.mark(Layer::Observed, pixel.monitor, pixel.x, pixel.y);

        // A clock that went back tells nothing about the time in between.
        let previous = self.previous.replace((sample, pixel));
        let previous =
            previous.and_then(|(p, px)| Some((p, px, sample.time_us.checked_sub(p.time_us)?)));

        if let Some((_, px, elapsed)) = previous {
            self.rest_us += elapsed.min(MAX_REST_US);
            let units = self.rest_us / DWELL_UNIT_US;
            self.rest_us %= DWELL_UNIT_US;
            heat.add(Metric::Dwell, px.monitor, px.x, px.y, units as u32);
        }

        let from = previous
            .filter(|(p, _, elapsed)| {
                *elapsed <= MAX_INTERVAL_US && (sample.x - p.x).hypot(sample.y - p.y) <= MAX_SEGMENT
            })
            .map(|(p, ..)| (p.x, p.y));
        let start = from.is_none();
        let to = (sample.x, sample.y);
        for (monitor, a, b) in self.layout.clip(from.unwrap_or(to), to) {
            coverage.mark_line(monitor, a, b);
            // Spread the length over the pixels it touches.
            let length = f64::from(a.0.abs_diff(b.0)).hypot(f64::from(a.1.abs_diff(b.1)));
            let mut pixels = 0_u32;
            line_pixels(a, b, |_, _| pixels += 1);
            let share = length * Metric::Distance.units() as f64 / f64::from(pixels);
            line_pixels(a, b, |x, y| {
                heat.add(Metric::Distance, monitor, x, y, share.round() as u32);
            });
        }
        Some(Step { pixel, start })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Monitor;

    fn tracker() -> Tracker {
        let monitor = |x, width| Monitor {
            name: format!("{x}"),
            x,
            y: 0.0,
            width,
            height: 100.0,
            scale: 1.0,
        };
        // 100 px hole between the monitors.
        let layout = Layout::new(vec![monitor(0.0, 100.0), monitor(200.0, 100.0)]).unwrap();
        let maps = Maps::new(&layout);
        Tracker::new(layout, maps)
    }

    fn at(time_us: u64, x: f64) -> Sample {
        Sample { time_us, x, y: 5.0 }
    }

    fn counts(t: &Tracker) -> [u64; 4] {
        let c = |layer, m| t.maps.coverage.count(layer, m);
        [
            c(Layer::Observed, 0),
            c(Layer::Estimated, 0),
            c(Layer::Observed, 1),
            c(Layer::Estimated, 1),
        ]
    }

    #[test]
    fn line_fills_only_the_estimated_layer() {
        let mut t = tracker();
        t.motion(at(0, 10.0));
        t.motion(at(1, 19.0));
        assert_eq!(counts(&t), [2, 10, 0, 0]);
    }

    #[test]
    fn hole_between_monitors_is_never_marked() {
        let mut t = tracker();
        t.motion(at(0, 90.0));
        t.motion(at(1, 209.0));
        assert_eq!(counts(&t), [1, 10, 1, 10]);
    }

    #[test]
    fn breaks_segments_when_the_path_is_unknown() {
        type Break = fn(&mut Tracker) -> Sample;
        let cases: [(&str, Break); 4] = [
            ("gap", |t| {
                t.gap();
                at(1, 90.0)
            }),
            ("long interval", |_| at(MAX_INTERVAL_US + 1, 90.0)),
            ("clock went back", |t| {
                t.previous.as_mut().unwrap().0.time_us = 5;
                at(1, 90.0)
            }),
            ("left the desktop", |t| {
                t.motion(at(1, 150.0));
                at(2, 90.0)
            }),
        ];
        for (name, next) in cases {
            let mut t = tracker();
            t.motion(at(0, 10.0));
            let sample = next(&mut t);
            assert!(t.motion(sample).unwrap().start, "{name}");
            assert_eq!(counts(&t), [2, 2, 0, 0], "{name}");
        }
    }

    #[test]
    fn heat_does_not_depend_on_the_report_rate() {
        for rate in [125, 1_000, 8_000] {
            let mut t = tracker();
            for i in 0..=rate {
                t.motion(at(i * 1_000_000 / rate, 90.0 * i as f64 / rate as f64));
            }
            let total = |m: Metric| t.maps.heat.total(m, 0) as f64 / m.units() as f64;
            let (ms, px) = (total(Metric::Dwell), total(Metric::Distance));
            assert!((ms - 1_000.0).abs() < 1.0, "{rate} Hz: {ms} ms");
            assert!((px - 90.0).abs() < 1.0, "{rate} Hz: {px} px");
        }
    }

    #[test]
    fn a_long_rest_counts_only_up_to_the_limit() {
        let mut t = tracker();
        t.motion(at(0, 10.0));
        t.motion(at(10 * MAX_REST_US, 11.0));
        assert_eq!(t.maps.heat.total(Metric::Dwell, 0) / 10, 60_000);
        t.gap();
        t.motion(at(10 * MAX_REST_US + 5_000_000, 12.0));
        assert_eq!(t.maps.heat.total(Metric::Dwell, 0) / 10, 60_000);
    }
}
