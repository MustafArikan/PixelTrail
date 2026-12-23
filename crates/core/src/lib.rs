//! OS-independent model: display layout, pixel coverage and gap handling.

mod coverage;
mod heat;
mod layout;
mod tracker;
pub mod trail;

pub use coverage::{Coverage, Layer, TILE_BYTES, TILE_SIZE, TileKey};
pub use heat::{CELL, HEAT_TILE_BYTES, Heat, HeatKey, Metric};
pub use layout::{Layout, LayoutError, Monitor, Pixel};
pub use tracker::{Maps, Sample, Step, Tracker};

/// What a capture backend reports. Backends keep these in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Layout(Layout),
    Motion(Sample),
    /// Movement between the previous and next sample is unknown.
    /// `lost` is `None` when the number of lost samples cannot be known.
    Gap {
        reason: String,
        lost: Option<u64>,
    },
    Stop,
}
