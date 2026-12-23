use std::collections::{HashMap, HashSet};

use crate::Layout;

pub const TILE_SIZE: u32 = 256;
const WORDS: usize = (TILE_SIZE * TILE_SIZE / 64) as usize;
pub const TILE_BYTES: usize = WORDS * 8;

/// Observed positions come from the OS. Estimated ones are only the line between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Layer {
    Observed = 0,
    Estimated = 1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TileKey {
    pub layer: Layer,
    pub monitor: usize,
    pub tx: u32,
    pub ty: u32,
}

/// One bit per pixel, stored in 256x256 tiles that exist only once touched.
#[derive(Debug, Clone)]
pub struct Coverage {
    sizes: Vec<(u32, u32)>,
    tiles: HashMap<TileKey, Box<[u64; WORDS]>>,
    counts: Vec<[u64; 2]>,
    dirty: HashSet<TileKey>,
}

impl Coverage {
    pub fn new(layout: &Layout) -> Self {
        let sizes: Vec<_> = layout
            .monitors()
            .iter()
            .map(|m| (m.width_px(), m.height_px()))
            .collect();
        Self {
            counts: vec![[0; 2]; sizes.len()],
            sizes,
            tiles: HashMap::new(),
            dirty: HashSet::new(),
        }
    }

    pub fn size(&self, monitor: usize) -> (u32, u32) {
        self.sizes[monitor]
    }

    /// Returns whether the pixel was new. Pixels outside the monitor are ignored.
    pub fn mark(&mut self, layer: Layer, monitor: usize, x: u32, y: u32) -> bool {
        let (w, h) = self.sizes[monitor];
        if x >= w || y >= h {
            return false;
        }
        let (key, word, bit) = address(layer, monitor, x, y);
        let tile = self
            .tiles
            .entry(key)
            .or_insert_with(|| Box::new([0; WORDS]));
        if tile[word] & bit != 0 {
            return false;
        }
        tile[word] |= bit;
        self.counts[monitor][layer as usize] += 1;
        self.dirty.insert(key);
        true
    }

    pub fn contains(&self, layer: Layer, monitor: usize, x: u32, y: u32) -> bool {
        let (key, word, bit) = address(layer, monitor, x, y);
        self.tiles.get(&key).is_some_and(|t| t[word] & bit != 0)
    }

    pub fn count(&self, layer: Layer, monitor: usize) -> u64 {
        self.counts[monitor][layer as usize]
    }

    /// Explored share of one monitor, 0.0 to 1.0.
    pub fn ratio(&self, layer: Layer, monitor: usize) -> f64 {
        let (w, h) = self.sizes[monitor];
        self.count(layer, monitor) as f64 / (f64::from(w) * f64::from(h))
    }

    /// ORs a stored tile in without marking it dirty. False if it does not fit this layout.
    pub fn merge_tile(&mut self, key: TileKey, bytes: &[u8]) -> bool {
        let Some(&(w, h)) = self.sizes.get(key.monitor) else {
            return false;
        };
        if bytes.len() != TILE_BYTES
            || key.tx >= w.div_ceil(TILE_SIZE)
            || key.ty >= h.div_ceil(TILE_SIZE)
        {
            return false;
        }
        let tile = self
            .tiles
            .entry(key)
            .or_insert_with(|| Box::new([0; WORDS]));
        let mut added = 0;
        for (word, raw) in tile.iter_mut().zip(bytes.as_chunks::<8>().0) {
            let merged = *word | u64::from_le_bytes(*raw);
            added += u64::from((merged ^ *word).count_ones());
            *word = merged;
        }
        self.counts[key.monitor][key.layer as usize] += added;
        true
    }

    pub fn is_dirty(&self) -> bool {
        !self.dirty.is_empty()
    }

    /// Tiles changed since the last [`Self::clear_dirty`], in storage format.
    pub fn dirty_tiles(&self) -> impl Iterator<Item = (TileKey, Vec<u8>)> {
        self.dirty.iter().map(|key| {
            let bytes = self.tiles[key]
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .collect();
            (*key, bytes)
        })
    }

    pub fn clear_dirty(&mut self) {
        self.dirty.clear();
    }

    pub(crate) fn mark_line(&mut self, monitor: usize, from: (u32, u32), to: (u32, u32)) {
        line_pixels(from, to, |x, y| {
            self.mark(Layer::Estimated, monitor, x, y);
        });
    }

    /// Calls `f` for every marked pixel of one monitor, skipping empty areas.
    pub fn for_each(&self, monitor: usize, mut f: impl FnMut(Layer, u32, u32)) {
        for (key, tile) in self.tiles.iter().filter(|(k, _)| k.monitor == monitor) {
            for (i, word) in tile.iter().enumerate() {
                let mut bits = *word;
                while bits != 0 {
                    let bit = i as u32 * 64 + bits.trailing_zeros();
                    f(
                        key.layer,
                        key.tx * TILE_SIZE + bit % TILE_SIZE,
                        key.ty * TILE_SIZE + bit / TILE_SIZE,
                    );
                    bits &= bits - 1;
                }
            }
        }
    }
}

/// Visits every pixel the line between two pixel centres touches, each once. When the line
/// passes exactly through a corner, both neighbouring pixels count.
pub(crate) fn line_pixels(from: (u32, u32), to: (u32, u32), mut visit: impl FnMut(u32, u32)) {
    let (mut x, mut y) = (i64::from(from.0), i64::from(from.1));
    let (dx, dy) = (i64::from(to.0) - x, i64::from(to.1) - y);
    let (nx, ny) = (dx.abs(), dy.abs());
    let (mut ix, mut iy) = (0, 0);
    let mut visit = |x: i64, y: i64| visit(x as u32, y as u32);
    visit(x, y);
    while ix < nx || iy < ny {
        // Which edge comes first: the next vertical or the next horizontal one?
        let side = (1 + 2 * ix) * ny - (1 + 2 * iy) * nx;
        if side == 0 {
            visit(x + dx.signum(), y);
            visit(x, y + dy.signum());
        }
        if side <= 0 {
            x += dx.signum();
            ix += 1;
        }
        if side >= 0 {
            y += dy.signum();
            iy += 1;
        }
        visit(x, y);
    }
}

fn address(layer: Layer, monitor: usize, x: u32, y: u32) -> (TileKey, usize, u64) {
    let key = TileKey {
        layer,
        monitor,
        tx: x / TILE_SIZE,
        ty: y / TILE_SIZE,
    };
    let bit = (y % TILE_SIZE) * TILE_SIZE + x % TILE_SIZE;
    (key, (bit / 64) as usize, 1 << (bit % 64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Monitor;

    fn coverage(width: f64, height: f64) -> Coverage {
        let m = Monitor {
            name: "m".into(),
            x: 0.0,
            y: 0.0,
            width,
            height,
            scale: 1.0,
        };
        Coverage::new(&Layout::new(vec![m]).unwrap())
    }

    #[test]
    fn counts_each_pixel_once_and_ignores_padding() {
        let mut c = coverage(300.0, 10.0);
        assert!(c.mark(Layer::Observed, 0, 299, 9));
        assert!(!c.mark(Layer::Observed, 0, 299, 9));
        assert!(!c.mark(Layer::Observed, 0, 300, 0));
        assert_eq!(c.count(Layer::Observed, 0), 1);
        assert_eq!(c.count(Layer::Estimated, 0), 0);
        assert_eq!(c.ratio(Layer::Observed, 0), 1.0 / 3000.0);
    }

    #[test]
    fn lines_have_known_pixel_counts() {
        for (to, expected) in [
            ((0, 0), 1),
            ((9, 0), 10),
            ((0, 9), 10),
            ((3, 3), 10),
            ((2, 1), 4),
        ] {
            let mut c = coverage(20.0, 20.0);
            c.mark_line(0, (0, 0), to);
            assert_eq!(c.count(Layer::Estimated, 0), expected, "to {to:?}");
            let mut back = coverage(20.0, 20.0);
            back.mark_line(0, to, (0, 0));
            assert_eq!(c.tiles, back.tiles, "direction must not matter: {to:?}");
        }
    }

    #[test]
    fn stored_tiles_round_trip() {
        let mut a = coverage(600.0, 600.0);
        a.mark_line(0, (0, 0), (599, 400));
        let mut b = coverage(600.0, 600.0);
        for _ in 0..2 {
            for (key, bytes) in a.dirty_tiles() {
                assert!(b.merge_tile(key, &bytes));
            }
        }
        assert_eq!(a.tiles, b.tiles);
        assert_eq!(a.counts, b.counts, "merging twice must not count twice");
        assert!(!b.is_dirty());

        let (key, bytes) = a.dirty_tiles().next().unwrap();
        assert!(!b.merge_tile(key, &bytes[1..]));
        assert!(!b.merge_tile(TileKey { tx: 3, ..key }, &bytes));
        assert!(!b.merge_tile(TileKey { monitor: 1, ..key }, &bytes));
    }
}
