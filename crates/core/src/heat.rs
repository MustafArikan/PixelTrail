use std::collections::{HashMap, HashSet};

use crate::{Layout, TILE_SIZE};

/// Heat is kept per 8x8 pixel cell.
pub const CELL: u32 = 8;
const SIDE: u32 = TILE_SIZE / CELL;
const CELLS: usize = (SIDE * SIDE) as usize;
pub const HEAT_TILE_BYTES: usize = CELLS * 2 * 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    /// Time the cursor rested in a cell, in units of 0.1 ms.
    Dwell = 0,
    /// Path length through a cell, in units of 1/256 pixel.
    Distance = 1,
}

impl Metric {
    /// Stored units per millisecond or per pixel.
    pub const fn units(self) -> u64 {
        match self {
            Self::Dwell => 10,
            Self::Distance => 256,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HeatKey {
    pub monitor: usize,
    pub tx: u32,
    pub ty: u32,
}

type Tile = Box<[[u32; 2]; CELLS]>;

/// Dwell time and distance, independent of how often the mouse reports.
#[derive(Debug, Clone)]
pub struct Heat {
    sizes: Vec<(u32, u32)>,
    tiles: HashMap<HeatKey, Tile>,
    dirty: HashSet<HeatKey>,
}

impl Heat {
    pub fn new(layout: &Layout) -> Self {
        Self {
            sizes: layout
                .monitors()
                .iter()
                .map(|m| (m.width_px(), m.height_px()))
                .collect(),
            tiles: HashMap::new(),
            dirty: HashSet::new(),
        }
    }

    pub(crate) fn add(&mut self, metric: Metric, monitor: usize, x: u32, y: u32, amount: u32) {
        let (w, h) = self.sizes[monitor];
        if amount == 0 || x >= w || y >= h {
            return;
        }
        let key = HeatKey {
            monitor,
            tx: x / TILE_SIZE,
            ty: y / TILE_SIZE,
        };
        let cell = (y % TILE_SIZE / CELL) * SIDE + x % TILE_SIZE / CELL;
        let tile = self.tiles.entry(key).or_insert_with(empty);
        let value = &mut tile[cell as usize][metric as usize];
        *value = value.saturating_add(amount);
        self.dirty.insert(key);
    }

    pub fn total(&self, metric: Metric, monitor: usize) -> u64 {
        self.tiles
            .iter()
            .filter(|(k, _)| k.monitor == monitor)
            .flat_map(|(_, t)| t.iter())
            .map(|cell| u64::from(cell[metric as usize]))
            .sum()
    }

    /// All cells of one monitor, row by row, with the number of columns.
    pub fn grid(&self, metric: Metric, monitor: usize) -> (usize, Vec<f32>) {
        let (w, h) = self.sizes[monitor];
        let (columns, rows) = (w.div_ceil(CELL), h.div_ceil(CELL));
        let mut grid = vec![0.0; (columns * rows) as usize];
        for (key, tile) in self.tiles.iter().filter(|(k, _)| k.monitor == monitor) {
            for (i, cell) in tile.iter().enumerate() {
                let x = key.tx * SIDE + i as u32 % SIDE;
                let y = key.ty * SIDE + i as u32 / SIDE;
                if x < columns && y < rows {
                    grid[(y * columns + x) as usize] = cell[metric as usize] as f32;
                }
            }
        }
        (columns as usize, grid)
    }

    /// Adds a stored tile without marking it dirty. False if it does not fit this layout.
    pub fn merge_tile(&mut self, key: HeatKey, bytes: &[u8]) -> bool {
        let Some(&(w, h)) = self.sizes.get(key.monitor) else {
            return false;
        };
        if bytes.len() != HEAT_TILE_BYTES
            || key.tx >= w.div_ceil(TILE_SIZE)
            || key.ty >= h.div_ceil(TILE_SIZE)
        {
            return false;
        }
        let tile = self.tiles.entry(key).or_insert_with(empty);
        let values = bytes.as_chunks::<4>().0.iter();
        for (value, raw) in tile.as_flattened_mut().iter_mut().zip(values) {
            *value = value.saturating_add(u32::from_le_bytes(*raw));
        }
        true
    }

    pub fn is_dirty(&self) -> bool {
        !self.dirty.is_empty()
    }

    pub fn dirty_tiles(&self) -> impl Iterator<Item = (HeatKey, Vec<u8>)> {
        self.dirty.iter().map(|key| {
            let values = self.tiles[key].as_flattened().iter();
            (*key, values.flat_map(|v| v.to_le_bytes()).collect())
        })
    }

    pub fn clear_dirty(&mut self) {
        self.dirty.clear();
    }
}

fn empty() -> Tile {
    Box::new([[0; 2]; CELLS])
}
