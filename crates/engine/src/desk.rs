//! Where the displays stand on the desk, for drawings of it.

use pixeltrail_core::{Layout, Monitor};
use serde::Serialize;

use crate::capture::Panel;

// All lengths are shares of the desk's width.
/// Between a screen and the desk.
const STAND: f64 = 0.085;
/// Between a laptop's screen and the desk below its keyboard.
const HINGE: f64 = 0.018;
/// Between the screens of neighbours, for their housings.
const GAP: f64 = 0.024;
/// Size of a desktop unit on a common 24 inch monitor, for displays that hide their size.
const TYPICAL_MM: f64 = 0.277;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Base {
    /// A monitor on its own foot.
    Stand,
    /// A laptop on the desk.
    Desk,
    /// A laptop whose stand lifts its screen to the height of the monitors.
    Riser,
}

/// Edges of a screen. x is 0 in the middle; y runs down and is 0 at the desk.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Place {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub base: Base,
}

/// Real width and height in millimetres, also for a turned display.
fn size(panel: Option<&Panel>, m: &Monitor) -> (f64, f64) {
    let width = match panel {
        // Projectors and some televisions report nonsense, mostly 0 or a bare aspect ratio.
        Some(p) if p.width_mm.min(p.height_mm) >= 100 => {
            let turned = (p.width_mm > p.height_mm) != (m.width > m.height);
            f64::from(if turned { p.height_mm } else { p.width_mm })
        }
        _ => m.width * TYPICAL_MM,
    };
    (width, width * m.height / m.width)
}

/// Displays above each other share a column; columns stand side by side.
fn columns(monitors: &[Monitor]) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..monitors.len()).collect();
    order.sort_by(|&a, &b| monitors[a].x.total_cmp(&monitors[b].x));
    let mut columns: Vec<Vec<usize>> = Vec::new();
    for i in order {
        let m = &monitors[i];
        let shares = |&j: &usize| {
            let o = &monitors[j];
            let shared = (m.x + m.width).min(o.x + o.width) - m.x.max(o.x);
            shared > m.width.min(o.width) / 2.0
        };
        match columns.iter_mut().find(|c| c.iter().any(shares)) {
            Some(column) => column.push(i),
            None => columns.push(vec![i]),
        }
    }
    for column in &mut columns {
        // From the desk upwards.
        column.sort_by(|&a, &b| monitors[b].y.total_cmp(&monitors[a].y));
    }
    columns
}

/// No system knows this, so a file named `laptop-on-stand` next to the history says it.
/// Deliberately not in the interface.
pub fn laptop_raised() -> bool {
    crate::data_dir().is_ok_and(|dir| dir.join("laptop-on-stand").exists())
}

/// One place per monitor of the layout.
pub fn arrange(layout: &Layout, panels: &[Panel], laptop_raised: bool) -> Vec<Place> {
    let monitors = layout.monitors();
    let panel = |m: &Monitor| {
        // Mirrored displays share one name; the first stands for all.
        let name = m.name.split(" + ").next();
        panels.iter().find(|p| Some(p.name.as_str()) == name)
    };
    let sizes: Vec<_> = monitors.iter().map(|m| size(panel(m), m)).collect();
    let base = |i: usize| match panel(&monitors[i]) {
        Some(p) if p.built_in && laptop_raised => Base::Riser,
        Some(p) if p.built_in => Base::Desk,
        _ => Base::Stand,
    };

    let columns = columns(monitors);
    let width = |c: &Vec<usize>| c.iter().map(|&i| sizes[i].0).fold(0.0, f64::max);
    let height = |c: &Vec<usize>| c.iter().map(|&i| sizes[i].1).sum::<f64>();
    let widths: f64 = columns.iter().map(width).sum();
    let tallest = columns.iter().map(height).fold(0.0, f64::max);
    let gaps = GAP * (columns.len() - 1) as f64;
    let scale = (1.0 - gaps) / widths.max(1.5 * tallest);

    let mut places = vec![None; monitors.len()];
    let mut left = -(widths * scale + gaps) / 2.0;
    for column in &columns {
        let across = width(column) * scale;
        let mut bottom = match base(column[0]) {
            Base::Desk => -HINGE,
            Base::Stand | Base::Riser => -STAND,
        };
        for &i in column {
            let (w, h) = (sizes[i].0 * scale, sizes[i].1 * scale);
            let x = left + (across - w) / 2.0;
            places[i] = Some(Place {
                left: x,
                top: bottom - h,
                right: x + w,
                bottom,
                base: base(i),
            });
            bottom -= h + GAP;
        }
        left += across + GAP;
    }
    places.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(name: &str, x: f64, y: f64, width: f64, height: f64) -> Monitor {
        Monitor {
            name: name.into(),
            x,
            y,
            width,
            height,
            scale: 1.0,
        }
    }

    fn panels() -> Vec<Panel> {
        let panel = |name: &str, width_mm, height_mm, built_in| Panel {
            name: name.into(),
            width_mm,
            height_mm,
            built_in,
        };
        vec![
            panel("big", 530, 300, false),
            panel("laptop", 340, 210, true),
        ]
    }

    #[test]
    fn sizes_are_real_and_a_raised_laptop_lines_up() {
        let layout = Layout::new(vec![
            monitor("big", 0.0, 0.0, 1920.0, 1080.0),
            monitor("laptop", 1920.0, 0.0, 1920.0, 1200.0),
        ])
        .unwrap();
        let [big, laptop] = arrange(&layout, &panels(), true)[..] else {
            panic!()
        };
        let ratio = (big.right - big.left) / (laptop.right - laptop.left);
        assert!((ratio - 530.0 / 340.0).abs() < 1e-9);
        assert_eq!(laptop.bottom, big.bottom);
        assert_eq!(laptop.base, Base::Riser);
        assert!(big.top < laptop.top && big.right < laptop.left);

        let flat = arrange(&layout, &panels(), false)[1];
        assert!(flat.bottom > big.bottom && flat.base == Base::Desk);
    }

    #[test]
    fn a_monitor_above_the_laptop_and_a_turned_one() {
        let layout = Layout::new(vec![
            monitor("big", 0.0, 0.0, 1080.0, 1920.0),
            monitor("laptop", 0.0, 1920.0, 1080.0, 675.0),
        ])
        .unwrap();
        let places = arrange(&layout, &panels(), false);
        assert!(places[0].bottom < places[1].top);
        let ratio = (places[0].right - places[0].left) / (places[1].right - places[1].left);
        assert!((ratio - 300.0 / 340.0).abs() < 1e-9);
    }
}
