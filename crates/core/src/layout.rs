use std::fmt;

const MAX_MONITORS: usize = 16;
const MAX_SIDE_PX: f64 = 32_768.0;

/// One display in desktop coordinates. `scale` maps desktop units to the pixel grid:
/// fractional on GNOME/Wayland, always 1.0 on per-monitor-aware Windows.
#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub scale: f64,
}

impl Monitor {
    pub fn width_px(&self) -> u32 {
        (self.width * self.scale).round() as u32
    }

    pub fn height_px(&self) -> u32 {
        (self.height * self.scale).round() as u32
    }

    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    /// Pixel for a desktop point on or inside this monitor's edges.
    fn to_px(&self, x: f64, y: f64) -> (u32, u32) {
        let axis = |v: f64, size: u32| ((v * self.scale).floor().max(0.0) as u32).min(size - 1);
        (
            axis(x - self.x, self.width_px()),
            axis(y - self.y, self.height_px()),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pixel {
    pub monitor: usize,
    pub x: u32,
    pub y: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutError(&'static str);

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid display layout: {}", self.0)
    }
}

impl std::error::Error for LayoutError {}

/// Validated, immutable set of monitors.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout(Vec<Monitor>);

impl Layout {
    pub fn new(monitors: Vec<Monitor>) -> Result<Self, LayoutError> {
        if monitors.is_empty() || monitors.len() > MAX_MONITORS {
            return Err(LayoutError("monitor count"));
        }
        for m in &monitors {
            if m.name.len() > 512 {
                return Err(LayoutError("monitor name too long"));
            }
            let all = [m.x, m.y, m.width, m.height, m.scale];
            if !all.iter().all(|v| v.is_finite() && v.abs() <= 1e6) {
                return Err(LayoutError("number out of range"));
            }
            let side = 1.0..=MAX_SIDE_PX;
            if m.scale <= 0.0
                || !side.contains(&(m.width * m.scale))
                || !side.contains(&(m.height * m.scale))
            {
                return Err(LayoutError("monitor size"));
            }
        }
        Ok(Self(monitors))
    }

    pub fn monitors(&self) -> &[Monitor] {
        &self.0
    }

    /// Identical layouts share a key, so replugging a monitor resumes its map.
    pub fn key(&self) -> String {
        let mut key = String::new();
        for m in &self.0 {
            key += &format!(
                "{:?}@{},{},{}x{}*{};",
                m.name, m.x, m.y, m.width, m.height, m.scale
            );
        }
        key
    }

    /// `None` in the holes between monitors. Mirrored positions count once, on the first match.
    pub fn locate(&self, x: f64, y: f64) -> Option<Pixel> {
        let (monitor, m) = self.0.iter().enumerate().find(|(_, m)| m.contains(x, y))?;
        let (x, y) = m.to_px(x, y);
        Some(Pixel { monitor, x, y })
    }

    /// The part of a desktop segment visible on each monitor, as pixel endpoints.
    pub(crate) fn clip(
        &self,
        from: (f64, f64),
        to: (f64, f64),
    ) -> impl Iterator<Item = (usize, (u32, u32), (u32, u32))> {
        self.0.iter().enumerate().filter_map(move |(i, m)| {
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let (mut start, mut end) = (0.0_f64, 1.0_f64);
            // Liang-Barsky: narrow [start, end] against the four edges.
            for (p, q) in [
                (-dx, from.0 - m.x),
                (dx, m.x + m.width - from.0),
                (-dy, from.1 - m.y),
                (dy, m.y + m.height - from.1),
            ] {
                if p == 0.0 {
                    if q < 0.0 {
                        return None;
                    }
                } else if p < 0.0 {
                    start = start.max(q / p);
                } else {
                    end = end.min(q / p);
                }
            }
            // Touching a shared edge in a single point is not a visit.
            if start > end || (start == end && (dx, dy) != (0.0, 0.0)) {
                return None;
            }
            let at = |t: f64| m.to_px(from.0 + t * dx, from.1 + t * dy);
            Some((i, at(start), at(end)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(x: f64, y: f64, width: f64, height: f64, scale: f64) -> Monitor {
        Monitor {
            name: "m".into(),
            x,
            y,
            width,
            height,
            scale,
        }
    }

    #[test]
    fn edges_are_half_open_and_origin_may_be_negative() {
        let l = Layout::new(vec![
            monitor(0.0, 0.0, 100.0, 100.0, 1.0),
            monitor(-50.0, 0.0, 50.0, 50.0, 1.0),
        ])
        .unwrap();
        let px = |monitor, x, y| Some(Pixel { monitor, x, y });
        assert_eq!(l.locate(0.0, 0.0), px(0, 0, 0));
        assert_eq!(l.locate(-0.5, 0.0), px(1, 49, 0));
        assert_eq!(l.locate(-50.0, 49.9), px(1, 0, 49));
        assert_eq!(l.locate(100.0, 0.0), None);
        assert_eq!(l.locate(-10.0, 60.0), None, "hole below the small monitor");
    }

    #[test]
    fn fractional_scale_maps_to_the_full_pixel_grid() {
        // Values GNOME reports for a 4K display at 167%.
        let l = Layout::new(vec![monitor(
            0.0,
            0.0,
            2304.0,
            1296.0,
            1.666_666_626_930_236_8,
        )])
        .unwrap();
        let m = &l.monitors()[0];
        assert_eq!((m.width_px(), m.height_px()), (3840, 2160));
        let last = l.locate(2303.99, 1295.99).unwrap();
        assert_eq!((last.x, last.y), (3839, 2159));
    }

    #[test]
    fn rejects_values_that_would_break_the_map() {
        assert!(Layout::new(vec![]).is_err());
        assert!(Layout::new(vec![monitor(f64::NAN, 0.0, 1.0, 1.0, 1.0)]).is_err());
        assert!(Layout::new(vec![monitor(0.0, 0.0, 1e6, 1e6, 1.0)]).is_err());
        assert!(Layout::new(vec![monitor(0.0, 0.0, 10.0, 10.0, 0.0)]).is_err());
    }
}
