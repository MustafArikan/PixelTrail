use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use pixeltrail_core::{Coverage, Heat, Layer, Metric};

use crate::desk::{Base, Place};

/// Unvisited, estimated path, observed.
const PALETTE: [u8; 9] = [14, 17, 23, 38, 84, 124, 255, 209, 102];

pub fn write_png(path: &Path, coverage: &Coverage, monitor: usize) -> crate::Result<()> {
    let (w, h) = coverage.size(monitor);
    let mut pixels = Vec::with_capacity(w as usize * h as usize);
    for y in 0..h {
        for x in 0..w {
            pixels.push(if coverage.contains(Layer::Observed, monitor, x, y) {
                2
            } else {
                u8::from(coverage.contains(Layer::Estimated, monitor, x, y))
            });
        }
    }
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), w, h);
    encoder.set_color(png::ColorType::Indexed);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_palette(&PALETTE[..]);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&pixels)?;
    writer.finish()?;
    Ok(())
}

/// Map values handed to the interfaces.
const ESTIMATED: u8 = 128;
const OBSERVED: u8 = 255;
// Only in previews.
const UNTOUCHED: u8 = 1;
const HOUSING: u8 = 2;
const METAL: u8 = 3;
const TOUCHPAD: u8 = 4;
/// How far a laptop's keyboard reaches past the desk line, as a share of the desk's width.
const KEYBOARD: f64 = 0.055;

/// One byte per pixel, scaled so that a lone visited pixel never disappears.
pub fn scaled(coverage: &Coverage, monitor: usize, width: u32, height: u32) -> Vec<u8> {
    let (w, h) = coverage.size(monitor);
    let mut out = vec![0; width as usize * height as usize];
    if out.is_empty() {
        return out;
    }
    let target = |v: u32, from: u32, to: u32| u64::from(v) * u64::from(to) / u64::from(from);
    coverage.for_each(monitor, |layer, x, y| {
        // Padding bits never pass `mark`, but stored tiles are not trusted to be clean.
        if x < w && y < h {
            let i = target(y, h, height) * u64::from(width) + target(x, w, width);
            let value = match layer {
                Layer::Observed => OBSERVED,
                Layer::Estimated => ESTIMATED,
            };
            let cell = &mut out[i as usize];
            *cell = value.max(*cell);
        }
    });
    out
}

/// The map at full size followed by every smaller mipmap level, each keeping the strongest
/// value of the pixels it covers.
pub fn pyramid(coverage: &Coverage, monitor: usize) -> Vec<u8> {
    let (mut w, mut h) = coverage.size(monitor);
    let mut level = scaled(coverage, monitor, w, h);
    let mut out = level.clone();
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0; nw as usize * nh as usize];
        for y in 0..h {
            let from = &level[(y * w) as usize..][..w as usize];
            let to = &mut next[((y / 2).min(nh - 1) * nw) as usize..][..nw as usize];
            for (x, &value) in from.iter().enumerate() {
                if value > 0 {
                    let cell = &mut to[(x / 2).min(nw as usize - 1)];
                    *cell = value.max(*cell);
                }
            }
        }
        out.extend_from_slice(&next);
        (level, w, h) = (next, nw, nh);
    }
    out
}

/// Smoothed heat per 8x8 cell for every monitor, on one logarithmic scale of 0 to 255.
pub fn heat(heat: &Heat, metric: Metric, monitors: usize) -> Vec<Vec<u8>> {
    let grids: Vec<_> = (0..monitors)
        .map(|m| {
            let (columns, grid) = heat.grid(metric, m);
            smooth(&smooth(&grid, columns), columns)
        })
        .collect();
    let peak = grids.iter().flatten().fold(0.0_f32, |a, &b| a.max(b));
    // Rests last far longer than passing through; distances differ much less.
    let range: f32 = match metric {
        Metric::Dwell => 1000.0,
        Metric::Distance => 30.0,
    };
    let gain = range / peak.max(f32::MIN_POSITIVE);
    let shade = |v: &f32| ((v * gain).ln_1p() / range.ln_1p() * 255.0).round() as u8;
    grids
        .iter()
        .map(|grid| grid.iter().map(shade).collect())
        .collect()
}

/// 3x3 average with weights 1-2-1; cells outside count as empty.
fn smooth(grid: &[f32], columns: usize) -> Vec<f32> {
    let at = |x: Option<usize>, y: Option<usize>| match (x, y) {
        (Some(x), Some(y)) if x < columns => grid.get(y * columns + x).copied().unwrap_or(0.0),
        _ => 0.0,
    };
    (0..grid.len())
        .map(|i| {
            let (x, y) = (i % columns, i / columns);
            let row = |y| at(x.checked_sub(1), y) + 2.0 * at(Some(x), y) + at(Some(x + 1), y);
            (row(y.checked_sub(1)) + 2.0 * row(Some(y)) + row(Some(y + 1))) / 16.0
        })
        .collect()
}

/// Small picture of the displays on the desk: 0 nothing, then as named above.
pub fn preview(places: &[Place], coverage: &Coverage, width: u32) -> (u32, u32, Vec<u8>) {
    if width == 0 {
        return (0, 0, Vec::new());
    }
    let full = f64::from(width);
    let bezel = (full / 170.0).round().max(1.0);
    // A keyboard reaches towards the viewer, past the foot of a monitor, and widens on the way.
    let laptops = places.iter().filter(|p| p.base != Base::Stand);
    let widest = laptops.map(|p| p.right - p.left).fold(0.0, f64::max);
    let laptop = widest > 0.0;
    let scale = (full - 2.0 * bezel) / (1.0 + 0.16 * widest);
    let top = places.iter().map(|p| p.top).fold(0.0, f64::min);
    let front = if laptop {
        (KEYBOARD * scale).round()
    } else {
        0.0
    };
    let height = (-top * scale + bezel + front).ceil().max(1.0) as u32;
    let mut out = vec![0; width as usize * height as usize];

    let desk = f64::from(height) - front;
    let pixel = |v: f64, limit: u32| (v.round().max(0.0) as u32).min(limit);
    let mut fill = |x0: f64, y0: f64, x1: f64, y1: f64, value: u8| {
        for y in pixel(y0, height)..pixel(y1, height) {
            let row = (y * width) as usize;
            let (x0, x1) = (pixel(x0, width) as usize, pixel(x1, width) as usize);
            out[row + x0..row + x1.max(x0)].fill(value);
        }
    };
    let edges = |p: &Place| {
        let x = |v: f64| (full / 2.0 + v * scale).round();
        let y = |v: f64| (desk + v * scale).round();
        (x(p.left), y(p.top), x(p.right), y(p.bottom))
    };
    // Behind all screens.
    for p in places {
        let (x0, _, x1, y1) = edges(p);
        let (middle, w) = ((x0 + x1) / 2.0, x1 - x0);
        if p.base == Base::Stand {
            fill(middle - w * 0.03, y1, middle + w * 0.03, desk, METAL);
            fill(
                middle - w * 0.17,
                desk - bezel,
                middle + w * 0.17,
                desk,
                METAL,
            );
        }
    }
    for p in places {
        let (x0, y0, x1, y1) = edges(p);
        fill(x0 - bezel, y0 - bezel, x1 + bezel, y1 + bezel, HOUSING);
        // Round corners.
        for x in [x0 - bezel, x1 + bezel - 1.0] {
            for y in [y0 - bezel, y1 + bezel - 1.0] {
                fill(x, y, x + 1.0, y + 1.0, 0);
            }
        }
        if p.base != Base::Stand {
            // Wider towards the viewer, with four rows of keys above the touchpad.
            let (back, end) = (y1 + bezel, desk + front);
            let deep = end - back;
            for row in 0..deep as u32 {
                let y = back + f64::from(row);
                let near = f64::from(row) / deep;
                let half = (x1 - x0) / 2.0 * (1.02 + 0.14 * near);
                let middle = (x0 + x1) / 2.0;
                fill(middle - half, y, middle + half, y + 1.0, METAL);
                let line = (near - 0.10) / 0.13;
                if (0.0..4.0).contains(&line) && line.fract() < 0.7 {
                    let key = half * 1.8 / 12.0;
                    for k in 0..12 {
                        let x = middle - half * 0.9 + f64::from(k) * key;
                        fill(x, y, x + (key - 1.0).max(key * 0.8), y + 1.0, HOUSING);
                    }
                }
                if (0.72..0.92).contains(&near) {
                    fill(
                        middle - half * 0.3,
                        y,
                        middle + half * 0.3,
                        y + 1.0,
                        TOUCHPAD,
                    );
                }
            }
        }
    }
    for (i, p) in places.iter().enumerate() {
        let (x0, y0, x1, y1) = edges(p);
        let (x0, x1) = (pixel(x0, width), pixel(x1, width));
        let (y0, y1) = (pixel(y0, height), pixel(y1, height));
        let screen = scaled(coverage, i, x1 - x0, y1 - y0);
        for (row, y) in screen.chunks_exact((x1 - x0).max(1) as usize).zip(y0..) {
            let start = (y * width + x0) as usize;
            for (cell, &value) in out[start..].iter_mut().zip(row) {
                *cell = value.max(UNTOUCHED);
            }
        }
    }
    (width, height, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::arrange;
    use pixeltrail_core::{Layout, Maps, Monitor, Sample, Tracker};

    fn monitor(x: f64, width: f64, height: f64) -> Monitor {
        Monitor {
            name: "m".into(),
            x,
            y: 0.0,
            width,
            height,
            scale: 1.0,
        }
    }

    #[test]
    fn every_level_keeps_a_lone_pixel() {
        let layout = Layout::new(vec![monitor(0.0, 101.0, 37.0)]).unwrap();
        let mut c = Coverage::new(&layout);
        c.mark(Layer::Observed, 0, 100, 36);
        c.mark(Layer::Estimated, 0, 0, 0);
        let all = pyramid(&c, 0);
        let (mut w, mut h, mut rest) = (101, 37, &all[..]);
        loop {
            let (level, tail) = rest.split_at(w * h);
            assert_eq!(level[w * h - 1], OBSERVED, "{w}x{h}");
            if (w, h) == (1, 1) {
                assert!(tail.is_empty());
                break;
            }
            assert_eq!(level[0], ESTIMATED.max(level[0]), "{w}x{h}");
            (w, h, rest) = ((w / 2).max(1), (h / 2).max(1), tail);
        }
    }

    #[test]
    fn preview_draws_a_monitor_and_a_laptop() {
        let layout = Layout::new(vec![
            monitor(0.0, 1920.0, 1080.0),
            monitor(1920.0, 1920.0, 1080.0),
        ])
        .unwrap();
        let mut c = Coverage::new(&layout);
        c.mark(Layer::Observed, 1, 0, 0);
        let mut places = arrange(&layout, &[], false);
        places[1].base = Base::Riser;
        let (w, h, map) = preview(&places, &c, 340);
        assert_eq!(map.len(), (w * h) as usize);
        let at =
            |x: f64, y: f64| map[((y * f64::from(h)) as u32 * w + (x * 340.0) as u32) as usize];
        assert_eq!(at(0.25, 0.4), UNTOUCHED);
        assert_eq!(at(0.01, 0.99), 0);
        // Below the monitor there is only the air in front of it; below the laptop its front edge.
        assert_eq!(at(0.25, 0.99), 0);
        assert_eq!(at(0.75, 0.99), METAL);
        // Not cut off at the side.
        assert_eq!(at(0.999, 0.99), 0);
        assert_eq!(map.iter().filter(|&&v| v == OBSERVED).count(), 1);
        assert!(map.contains(&HOUSING));
        assert!(preview(&places, &c, 0).2.is_empty());
        preview(&places, &c, 1);
    }

    #[test]
    fn heat_peaks_where_the_cursor_rested() {
        let layout = Layout::new(vec![monitor(0.0, 80.0, 80.0)]).unwrap();
        let mut t = Tracker::new(layout.clone(), Maps::new(&layout));
        for (time_us, x) in [(0, 4.0), (900_000, 76.0), (901_000, 75.0)] {
            t.motion(Sample { time_us, x, y: 4.0 });
        }
        let map = &heat(&t.maps.heat, Metric::Dwell, 1)[0];
        assert_eq!(map.len(), 100);
        assert_eq!(map[0], 255);
        assert_eq!(map[99], 0);
    }
}
