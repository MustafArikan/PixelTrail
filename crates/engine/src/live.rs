//! Passes each position to open windows as it happens. The database is only written once a
//! second, which is too slow to feel live.

use pixeltrail_core::trail::Point;

/// Milliseconds since a base time, monitor, start flag, x, y; little endian.
pub const RECORD: usize = 12;

pub fn record(base_ms: i64, p: &Point) -> [u8; RECORD] {
    let mut out = [0; RECORD];
    let time = u32::try_from(p.time_ms - base_ms).unwrap_or(0);
    out[..4].copy_from_slice(&time.to_le_bytes());
    for (i, v) in [p.monitor, p.start.into(), p.x, p.y]
        .into_iter()
        .enumerate()
    {
        out[4 + i * 2..][..2].copy_from_slice(&v.to_le_bytes());
    }
    out
}

#[cfg(unix)]
pub use socket::{Server, connect};

/// Windows lets every program read the cursor, so the window looks for itself.
#[cfg(not(unix))]
pub struct Server;

#[cfg(not(unix))]
impl Server {
    pub fn start() -> std::io::Result<Self> {
        Ok(Self)
    }

    pub fn send(&self, _: &Point) {}
}

#[cfg(unix)]
mod socket {
    use std::io::{Error, ErrorKind, Result, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex, PoisonError};

    use super::{Point, record};

    /// Inside XDG_RUNTIME_DIR, which only this user can enter.
    fn path() -> Result<PathBuf> {
        std::env::var_os("XDG_RUNTIME_DIR")
            .map(|dir| PathBuf::from(dir).join("pixeltrail-live.sock"))
            .ok_or_else(|| Error::new(ErrorKind::NotFound, "XDG_RUNTIME_DIR is not set"))
    }

    pub fn connect() -> Result<UnixStream> {
        UnixStream::connect(path()?)
    }

    pub struct Server {
        clients: Arc<Mutex<Vec<UnixStream>>>,
    }

    impl Server {
        /// Call only while holding the engine lock: a leftover socket is replaced.
        pub fn start() -> Result<Self> {
            let path = path()?;
            match std::fs::remove_file(&path) {
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
                _ => {}
            }
            let listener = UnixListener::bind(path)?;
            let clients: Arc<Mutex<Vec<UnixStream>>> = Arc::default();
            let accepted = clients.clone();
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    if stream.set_nonblocking(true).is_ok() {
                        let mut clients = accepted.lock().unwrap_or_else(PoisonError::into_inner);
                        clients.push(stream);
                    }
                }
            });
            Ok(Self { clients })
        }

        /// Never waits. A window that stopped reading is disconnected and may reconnect.
        pub fn send(&self, point: &Point) {
            let mut clients = self.clients.lock().unwrap_or_else(PoisonError::into_inner);
            let bytes = record(point.time_ms, point);
            clients.retain_mut(|c| matches!(c.write(&bytes), Ok(n) if n == bytes.len()));
        }
    }
}
