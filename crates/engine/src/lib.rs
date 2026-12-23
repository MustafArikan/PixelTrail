//! Tracking engine shared by the `pixeltrail` command and the desktop app.

pub mod capture;
pub mod desk;
mod engine;
pub mod live;
pub mod map;

use std::error::Error;
use std::path::PathBuf;

use pixeltrail_storage::{Key, Storage};

pub use engine::{exclusively, track};

pub type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

/// `None` until something has been tracked.
pub fn open_existing() -> Result<Option<Storage>> {
    let path = data_dir()?.join("history.db");
    if !path.try_exists()? {
        return Ok(None);
    }
    Ok(Some(Storage::open(&path, &Key::load_or_create(&path)?)?))
}

pub fn data_dir() -> Result<PathBuf> {
    let absolute = |name| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    if cfg!(windows) {
        absolute("LOCALAPPDATA").map(|d| d.join("PixelTrail"))
    } else {
        absolute("XDG_DATA_HOME")
            .or_else(|| absolute("HOME").map(|h| h.join(".local/share")))
            .map(|d| d.join("pixeltrail"))
    }
    .ok_or_else(|| "cannot find the user data directory".into())
}
