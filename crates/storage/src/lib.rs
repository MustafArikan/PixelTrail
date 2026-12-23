//! Encrypted local history: SQLCipher database, key kept in the OS credential store.

mod delete;
mod key;

use std::fmt;
use std::path::Path;

use pixeltrail_core::trail::{self, Point};
use pixeltrail_core::{HeatKey, Layer, Layout, Maps, Monitor, TileKey};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

pub use delete::Deletion;
pub use key::Key;

/// Replay recordings are removed after this many days.
pub const REPLAY_DAYS: u32 = 30;

const SCHEMA_VERSION: i64 = 2;
/// Entry `n` upgrades version `n` to `n + 1`. Published entries never change.
const MIGRATIONS: [&str; SCHEMA_VERSION as usize] = [SCHEMA_1, SCHEMA_2];
const SCHEMA_2: &str = "
CREATE TABLE heat_tiles (
    day TEXT NOT NULL,
    layout_id INTEGER NOT NULL REFERENCES layouts(id) ON DELETE CASCADE,
    monitor INTEGER NOT NULL,
    tx INTEGER NOT NULL, ty INTEGER NOT NULL,
    cells BLOB NOT NULL,
    PRIMARY KEY (layout_id, day, monitor, tx, ty)
) STRICT, WITHOUT ROWID;
CREATE TABLE trail_blocks (
    id INTEGER PRIMARY KEY,
    layout_id INTEGER NOT NULL REFERENCES layouts(id) ON DELETE CASCADE,
    start_ms INTEGER NOT NULL, -- UTC
    end_ms INTEGER NOT NULL,
    points BLOB NOT NULL
) STRICT;
CREATE INDEX trail_blocks_time ON trail_blocks (start_ms);
CREATE TABLE settings (key TEXT PRIMARY KEY, value INTEGER NOT NULL) STRICT, WITHOUT ROWID;
";
const SCHEMA_1: &str = "
CREATE TABLE sessions (
    id INTEGER PRIMARY KEY,
    started_utc INTEGER NOT NULL,
    ended_utc INTEGER          -- NULL: still running, or crashed
) STRICT;
CREATE TABLE layouts (
    id INTEGER PRIMARY KEY,
    key TEXT NOT NULL UNIQUE,
    last_used_utc INTEGER NOT NULL
) STRICT;
CREATE TABLE monitors (
    layout_id INTEGER NOT NULL REFERENCES layouts(id) ON DELETE CASCADE,
    idx INTEGER NOT NULL,
    name TEXT NOT NULL,
    x REAL NOT NULL, y REAL NOT NULL,
    width REAL NOT NULL, height REAL NOT NULL,
    scale REAL NOT NULL,
    PRIMARY KEY (layout_id, idx)
) STRICT;
CREATE TABLE coverage_tiles (
    day TEXT NOT NULL,         -- local calendar day, YYYY-MM-DD
    layout_id INTEGER NOT NULL REFERENCES layouts(id) ON DELETE CASCADE,
    monitor INTEGER NOT NULL,
    layer INTEGER NOT NULL,    -- 0 observed, 1 estimated
    tx INTEGER NOT NULL, ty INTEGER NOT NULL,
    bits BLOB NOT NULL,
    PRIMARY KEY (layout_id, day, monitor, layer, tx, ty)
) STRICT, WITHOUT ROWID;
CREATE TABLE gaps (
    id INTEGER PRIMARY KEY,
    session_id INTEGER NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    at_utc INTEGER NOT NULL,
    reason TEXT NOT NULL,
    lost INTEGER               -- NULL: unknown
) STRICT;
";

#[derive(Debug)]
pub enum Error {
    Sql(rusqlite::Error),
    Io(std::io::Error),
    KeyStore(keyring::v1::Error),
    /// The database exists but its key does not. Never resolved by resetting silently.
    KeyMissing,
    KeyInvalid,
    NotEncrypted,
    /// Wrong key, or the file is damaged. SQLCipher cannot tell them apart.
    CannotDecrypt,
    NewerSchema(i64),
    Corrupt(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sql(e) => write!(f, "database: {e}"),
            Self::Io(e) => write!(f, "file: {e}"),
            Self::KeyStore(e) => write!(f, "credential store: {e}"),
            Self::KeyMissing => write!(
                f,
                "the history exists but its key is not in the credential store; nothing was changed"
            ),
            Self::KeyInvalid => write!(f, "the stored key has the wrong format"),
            Self::NotEncrypted => write!(f, "SQLCipher is not active; refusing to store history"),
            Self::CannotDecrypt => write!(f, "wrong key or damaged database"),
            Self::NewerSchema(v) => {
                write!(f, "history was written by a newer version (schema {v})")
            }
            Self::Corrupt(what) => write!(f, "damaged history: {what}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        match e.sqlite_error_code() {
            Some(rusqlite::ErrorCode::NotADatabase) => Self::CannotDecrypt,
            _ => Self::Sql(e),
        }
    }
}

impl From<rusqlite::types::FromSqlError> for Error {
    fn from(_: rusqlite::types::FromSqlError) -> Self {
        Self::Corrupt("unexpected data type")
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<keyring::v1::Error> for Error {
    fn from(e: keyring::v1::Error) -> Self {
        Self::KeyStore(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Storage {
    db: Connection,
}

#[derive(Debug, Clone, Copy)]
pub enum Period<'a> {
    All,
    /// Local calendar day, YYYY-MM-DD.
    Day(&'a str),
    Before(&'a str),
}

#[derive(Debug)]
pub struct Gaps {
    pub count: u64,
    pub known_lost: u64,
}

impl Storage {
    pub fn open(path: &Path, key: &Key) -> Result<Self> {
        let mut db = Connection::open(path)?;
        db.pragma_update(None, "key", key.pragma_value().as_str())?;
        let cipher: Option<String> = db
            .query_row("PRAGMA cipher_version", [], |r| r.get(0))
            .optional()?;
        if cipher.is_none_or(|v| v.is_empty()) {
            return Err(Error::NotEncrypted);
        }
        // First real read: fails here if the key is wrong.
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.pragma_update(None, "temp_store", "MEMORY")?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "FULL")?;
        db.pragma_update(None, "foreign_keys", "ON")?;
        if version > SCHEMA_VERSION {
            return Err(Error::NewerSchema(version));
        }
        if version < SCHEMA_VERSION {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            // Read again under the write lock: the recorder and the window may start together.
            let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            for step in MIGRATIONS.iter().skip(version as usize) {
                tx.execute_batch(step)?;
            }
            tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            tx.commit()?;
        }
        Ok(Self { db })
    }

    /// Local calendar day used to file coverage.
    pub fn today(&self) -> Result<String> {
        Ok(self
            .db
            .query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?)
    }

    pub fn start_session(&self) -> Result<i64> {
        self.db.execute(
            "INSERT INTO sessions (started_utc) VALUES (unixepoch())",
            [],
        )?;
        Ok(self.db.last_insert_rowid())
    }

    pub fn end_session(&self, session: i64) -> Result<()> {
        self.db.execute(
            "UPDATE sessions SET ended_utc = unixepoch() WHERE id = ?1",
            [session],
        )?;
        Ok(())
    }

    pub fn add_gap(&self, session: i64, reason: &str, lost: Option<u64>) -> Result<()> {
        self.db.execute(
            "INSERT INTO gaps (session_id, at_utc, reason, lost) VALUES (?1, unixepoch(), ?2, ?3)",
            params![session, reason, lost.map(|n| n as i64)],
        )?;
        Ok(())
    }

    pub fn gaps(&self) -> Result<Gaps> {
        Ok(self.db.query_row(
            "SELECT count(*), coalesce(sum(lost), 0) FROM gaps",
            [],
            |r| {
                Ok(Gaps {
                    count: r.get::<_, i64>(0)? as u64,
                    known_lost: r.get::<_, i64>(1)? as u64,
                })
            },
        )?)
    }

    pub fn use_layout(&mut self, layout: &Layout) -> Result<i64> {
        let tx = self.db.transaction()?;
        let known: Option<i64> = tx
            .query_row(
                "UPDATE layouts SET last_used_utc = unixepoch() WHERE key = ?1 RETURNING id",
                [layout.key()],
                |r| r.get(0),
            )
            .optional()?;
        let id = match known {
            Some(id) => id,
            None => {
                tx.execute(
                    "INSERT INTO layouts (key, last_used_utc) VALUES (?1, unixepoch())",
                    [layout.key()],
                )?;
                let id = tx.last_insert_rowid();
                for (i, m) in layout.monitors().iter().enumerate() {
                    tx.execute(
                        "INSERT INTO monitors VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                        params![id, i as i64, m.name, m.x, m.y, m.width, m.height, m.scale],
                    )?;
                }
                id
            }
        };
        tx.commit()?;
        Ok(id)
    }

    pub fn latest_layout(&self) -> Result<Option<(i64, Layout)>> {
        let id: Option<i64> = self
            .db
            .query_row(
                "SELECT id FROM layouts ORDER BY last_used_utc DESC, id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        let Some(id) = id else { return Ok(None) };
        let monitors = self
            .db
            .prepare(
                "SELECT name, x, y, width, height, scale FROM monitors
                 WHERE layout_id = ?1 ORDER BY idx",
            )?
            .query_map([id], |r| {
                Ok(Monitor {
                    name: r.get(0)?,
                    x: r.get(1)?,
                    y: r.get(2)?,
                    width: r.get(3)?,
                    height: r.get(4)?,
                    scale: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let layout = Layout::new(monitors).map_err(|_| Error::Corrupt("display layout"))?;
        Ok(Some((id, layout)))
    }

    pub fn load(&self, layout_id: i64, layout: &Layout, period: Period) -> Result<Maps> {
        let mut maps = Maps::new(layout);
        self.merge(&mut maps, layout_id, period)?;
        Ok(maps)
    }

    /// Adds stored tiles to maps already in memory.
    pub fn merge(&self, maps: &mut Maps, layout_id: i64, period: Period) -> Result<()> {
        // Dates in this format sort as text.
        let (first, last) = match period {
            Period::All => ("", "~"),
            Period::Day(day) => (day, day),
            Period::Before(day) => ("", day),
        };
        let exclude = matches!(period, Period::Before(_));
        let range = params![layout_id, first, last, exclude];

        let mut stmt = self.db.prepare_cached(
            "SELECT monitor, layer, tx, ty, bits FROM coverage_tiles
             WHERE layout_id = ?1 AND day BETWEEN ?2 AND ?3 AND NOT (?4 AND day = ?3)",
        )?;
        let mut rows = stmt.query(range)?;
        while let Some(r) = rows.next()? {
            let key = TileKey {
                monitor: r.get::<_, u32>(0)? as usize,
                layer: match r.get(1)? {
                    0 => Layer::Observed,
                    1 => Layer::Estimated,
                    _ => return Err(Error::Corrupt("map layer")),
                },
                tx: r.get(2)?,
                ty: r.get(3)?,
            };
            if !maps.coverage.merge_tile(key, r.get_ref(4)?.as_blob()?) {
                return Err(Error::Corrupt("map tile"));
            }
        }

        let mut stmt = self.db.prepare_cached(
            "SELECT monitor, tx, ty, cells FROM heat_tiles
             WHERE layout_id = ?1 AND day BETWEEN ?2 AND ?3 AND NOT (?4 AND day = ?3)",
        )?;
        let mut rows = stmt.query(range)?;
        while let Some(r) = rows.next()? {
            let key = HeatKey {
                monitor: r.get::<_, u32>(0)? as usize,
                tx: r.get(1)?,
                ty: r.get(2)?,
            };
            if !maps.heat.merge_tile(key, r.get_ref(3)?.as_blob()?) {
                return Err(Error::Corrupt("heatmap tile"));
            }
        }
        Ok(())
    }

    /// Recorded days of a layout, newest first.
    pub fn days(&self, layout_id: i64) -> Result<Vec<String>> {
        let mut stmt = self.db.prepare_cached(
            "SELECT DISTINCT day FROM coverage_tiles WHERE layout_id = ?1 ORDER BY day DESC",
        )?;
        let days = stmt.query_map([layout_id], |r| r.get(0))?;
        Ok(days.collect::<rusqlite::Result<_>>()?)
    }

    /// Replay is off until the user turns it on.
    pub fn replay_enabled(&self) -> Result<bool> {
        let mut stmt = self
            .db
            .prepare_cached("SELECT value FROM settings WHERE key = 'replay'")?;
        Ok(stmt
            .query_row([], |r| r.get(0))
            .optional()?
            .unwrap_or(false))
    }

    pub fn set_replay(&self, enabled: bool) -> Result<()> {
        self.db.execute(
            "INSERT INTO settings VALUES ('replay', ?1)
             ON CONFLICT DO UPDATE SET value = excluded.value",
            [enabled],
        )?;
        Ok(())
    }

    /// Recorded movement of one local day, in order.
    pub fn trail(&self, layout_id: i64, day: &str) -> Result<Vec<Point>> {
        let mut stmt = self.db.prepare(
            "SELECT start_ms, points FROM trail_blocks
             WHERE layout_id = ?1 AND start_ms >= unixepoch(?2, 'utc') * 1000
               AND start_ms < unixepoch(?2, '+1 day', 'utc') * 1000
             ORDER BY start_ms, id",
        )?;
        let mut rows = stmt.query(params![layout_id, day])?;
        let mut points = Vec::new();
        while let Some(r) = rows.next()? {
            let block = trail::decode(r.get(0)?, r.get_ref(1)?.as_blob()?);
            points.extend(block.ok_or(Error::Corrupt("replay block"))?);
        }
        Ok(points)
    }

    /// Changes whenever another connection has committed.
    pub fn data_version(&self) -> Result<i64> {
        Ok(self.db.query_row("PRAGMA data_version", [], |r| r.get(0))?)
    }

    /// Writes changes in one transaction. They stay dirty if it fails.
    pub fn save(
        &mut self,
        layout_id: i64,
        day: &str,
        maps: &mut Maps,
        points: &[Point],
    ) -> Result<()> {
        let tx = self.db.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO coverage_tiles (day, layout_id, monitor, layer, tx, ty, bits)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT DO UPDATE SET bits = excluded.bits",
            )?;
            for (k, bits) in maps.coverage.dirty_tiles() {
                stmt.execute(params![
                    day,
                    layout_id,
                    k.monitor as i64,
                    k.layer as i64,
                    k.tx,
                    k.ty,
                    bits
                ])?;
            }
            let mut stmt = tx.prepare_cached(
                "INSERT INTO heat_tiles (day, layout_id, monitor, tx, ty, cells)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT DO UPDATE SET cells = excluded.cells",
            )?;
            for (k, cells) in maps.heat.dirty_tiles() {
                stmt.execute(params![day, layout_id, k.monitor as i64, k.tx, k.ty, cells])?;
            }
            if let (Some(first), Some(last)) = (points.first(), points.last()) {
                tx.prepare_cached(
                    "INSERT INTO trail_blocks (layout_id, start_ms, end_ms, points)
                     VALUES (?1, ?2, ?3, ?4)",
                )?
                .execute(params![
                    layout_id,
                    first.time_ms,
                    last.time_ms.max(first.time_ms),
                    trail::encode(first.time_ms, points)
                ])?;
            }
        }
        tx.commit()?;
        maps.coverage.clear_dirty();
        maps.heat.clear_dirty();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixeltrail_core::{Metric, Sample, Tracker};

    pub(crate) fn layout() -> Layout {
        Layout::new(vec![Monitor {
            name: "secret-monitor-name".into(),
            x: 0.0,
            y: 0.0,
            width: 600.0,
            height: 300.0,
            scale: 1.0,
        }])
        .unwrap()
    }

    /// Two days of movement; pixel (2, 7) is visited on both.
    pub(crate) fn record(s: &mut Storage) -> i64 {
        let layout = layout();
        let id = s.use_layout(&layout).unwrap();
        for (day, xs) in [("2026-12-23", [1, 2]), ("2026-12-24", [2, 599])] {
            let noon_ms: i64 =
                s.db.query_row(
                    "SELECT unixepoch(?1, '+12 hours', 'utc') * 1000",
                    [day],
                    |r| r.get(0),
                )
                .unwrap();
            let mut t = Tracker::new(layout.clone(), Maps::new(&layout));
            let mut points = Vec::new();
            for (i, x) in xs.into_iter().enumerate() {
                t.motion(Sample {
                    time_us: i as u64 * 2_000_000,
                    x: f64::from(x),
                    y: 7.0,
                });
                points.push(Point {
                    time_ms: noon_ms + i as i64 * 2_000,
                    monitor: 0,
                    x,
                    y: 7,
                    start: true,
                });
            }
            s.save(id, day, &mut t.maps, &points).unwrap();
            assert!(!t.maps.is_dirty());
        }
        id
    }

    pub(crate) fn pixels(s: &Storage, id: i64, period: Period) -> u64 {
        let maps = s.load(id, &layout(), period).unwrap();
        maps.coverage.count(Layer::Observed, 0)
    }

    pub(crate) fn rest_ms(s: &Storage, id: i64, period: Period) -> u64 {
        let maps = s.load(id, &layout(), period).unwrap();
        maps.heat.total(Metric::Dwell, 0) / Metric::Dwell.units()
    }

    #[test]
    fn days_survive_reopening_and_combine() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("h.db");
        let key = Key::generate().unwrap();
        let id = record(&mut Storage::open(&path, &key).unwrap());

        let mut s = Storage::open(&path, &key).unwrap();
        assert_eq!(s.use_layout(&layout()).unwrap(), id);
        assert_eq!(s.latest_layout().unwrap(), Some((id, layout())));
        assert_eq!(s.days(id).unwrap(), ["2026-12-24", "2026-12-23"]);
        assert_eq!(pixels(&s, id, Period::Day("2026-12-23")), 2);
        assert_eq!(pixels(&s, id, Period::Before("2026-12-24")), 2);
        assert_eq!(pixels(&s, id, Period::All), 3, "shared pixel counts once");
        assert_eq!(rest_ms(&s, id, Period::All), 4_000, "time adds up");
        let trail = s.trail(id, "2026-12-24").unwrap();
        assert_eq!(trail.iter().map(|p| p.x).collect::<Vec<_>>(), [2, 599]);
    }

    #[test]
    fn upgrades_history_from_the_first_version() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("h.db");
        let key = Key::generate().unwrap();
        let db = Connection::open(&path).unwrap();
        db.pragma_update(None, "key", key.pragma_value().as_str())
            .unwrap();
        db.execute_batch(SCHEMA_1).unwrap();
        db.execute_batch(
            "PRAGMA user_version = 1;
             INSERT INTO layouts VALUES (7, 'k', 1);
             INSERT INTO monitors VALUES (7, 0, 'm', 0, 0, 600, 300, 1);",
        )
        .unwrap();
        let mut bits = vec![0; pixeltrail_core::TILE_BYTES];
        bits[0] = 1;
        db.execute(
            "INSERT INTO coverage_tiles VALUES ('2026-12-23', 7, 0, 0, 0, 0, ?1)",
            [bits],
        )
        .unwrap();
        drop(db);
        let s = Storage::open(&path, &key).unwrap();
        assert_eq!(pixels(&s, 7, Period::All), 1);
        assert!(!s.replay_enabled().unwrap());
    }

    #[test]
    fn wrong_key_and_plain_sqlite_cannot_read_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("h.db");
        let mut s = Storage::open(&path, &Key::generate().unwrap()).unwrap();
        s.use_layout(&layout()).unwrap();

        // The WAL is still present here, so it is checked as well.
        for entry in std::fs::read_dir(dir.path()).unwrap() {
            let bytes = std::fs::read(entry.unwrap().path()).unwrap();
            for plain in [&b"SQLite format 3"[..], b"secret-monitor-name"] {
                assert!(!bytes.windows(plain.len()).any(|w| w == plain));
            }
        }
        drop(s);

        let before = std::fs::read(&path).unwrap();
        let other = Key::generate().unwrap();
        assert!(matches!(
            Storage::open(&path, &other),
            Err(Error::CannotDecrypt)
        ));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        let plain = Connection::open(&path).unwrap();
        assert!(
            plain
                .query_row("SELECT count(*) FROM sqlite_master", [], |r| r
                    .get::<_, i64>(0))
                .is_err()
        );
    }

    #[test]
    fn refuses_newer_schema() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("h.db");
        let key = Key::generate().unwrap();
        let s = Storage::open(&path, &key).unwrap();
        s.db.pragma_update(None, "user_version", 99).unwrap();
        drop(s);
        assert!(matches!(
            Storage::open(&path, &key),
            Err(Error::NewerSchema(99))
        ));
    }
}
