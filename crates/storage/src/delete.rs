//! Removing history: on request, and replay recordings by age.

use crate::{REPLAY_DAYS, Result, Storage};

#[derive(Debug, Clone, Copy)]
pub enum Deletion<'a> {
    /// Recorded movement only; maps stay.
    Replay,
    /// Everything recorded on one local day, YYYY-MM-DD.
    Day(&'a str),
    Everything,
}

const DAY: [&str; 5] = [
    "DELETE FROM coverage_tiles WHERE day = ?1",
    "DELETE FROM heat_tiles WHERE day = ?1",
    "DELETE FROM trail_blocks WHERE start_ms >= unixepoch(?1, 'utc') * 1000
     AND start_ms < unixepoch(?1, '+1 day', 'utc') * 1000",
    "DELETE FROM gaps WHERE date(at_utc, 'unixepoch', 'localtime') = ?1",
    "DELETE FROM sessions WHERE date(started_utc, 'unixepoch', 'localtime') = ?1
     AND id NOT IN (SELECT session_id FROM gaps)",
];

impl Storage {
    /// The recorder must not be running: it would write today's map back.
    pub fn delete(&mut self, what: Deletion) -> Result<()> {
        let tx = self.db.transaction()?;
        match what {
            Deletion::Replay => {
                tx.execute("DELETE FROM trail_blocks", [])?;
            }
            Deletion::Day(day) => {
                for sql in DAY {
                    tx.execute(sql, [day])?;
                }
            }
            // Maps, heat, replay and gaps go with their parents. Settings are choices, not history.
            Deletion::Everything => {
                tx.execute_batch("DELETE FROM layouts; DELETE FROM sessions;")?;
            }
        }
        tx.commit()?;
        // Rewrites the file without the removed pages.
        self.db
            .execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);")?;
        Ok(())
    }

    pub fn remove_expired_replay(&self) -> Result<()> {
        self.db.execute(
            "DELETE FROM trail_blocks WHERE end_ms < (unixepoch() - ?1 * 86400) * 1000",
            [REPLAY_DAYS],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{layout, pixels, record, rest_ms};
    use crate::{Key, Period};
    use pixeltrail_core::Maps;
    use pixeltrail_core::trail::Point;

    fn storage() -> (tempfile::TempDir, Storage) {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::open(&dir.path().join("h.db"), &Key::generate().unwrap()).unwrap();
        (dir, storage)
    }

    fn count(s: &Storage, table: &str) -> i64 {
        let sql = format!("SELECT count(*) FROM {table}");
        s.db.query_row(&sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn deleting_a_day_keeps_shared_pixels_of_other_days() {
        let (_dir, mut s) = storage();
        let id = record(&mut s);

        s.delete(Deletion::Day("2026-12-23")).unwrap();
        assert_eq!(pixels(&s, id, Period::All), 2);
        assert_eq!(rest_ms(&s, id, Period::All), 2_000);
        assert!(s.trail(id, "2026-12-23").unwrap().is_empty());
        assert_eq!(s.trail(id, "2026-12-24").unwrap().len(), 2);

        s.delete(Deletion::Replay).unwrap();
        assert!(s.trail(id, "2026-12-24").unwrap().is_empty());
        assert_eq!(pixels(&s, id, Period::All), 2);
    }

    #[test]
    fn deleting_everything_leaves_only_settings() {
        let (_dir, mut s) = storage();
        record(&mut s);
        let session = s.start_session().unwrap();
        s.add_gap(session, "locked", None).unwrap();
        s.set_replay(true).unwrap();

        s.delete(Deletion::Everything).unwrap();
        for table in [
            "layouts",
            "monitors",
            "coverage_tiles",
            "heat_tiles",
            "trail_blocks",
            "sessions",
            "gaps",
        ] {
            assert_eq!(count(&s, table), 0, "{table}");
        }
        assert!(s.replay_enabled().unwrap());
    }

    #[test]
    fn only_old_replay_expires() {
        let (_dir, mut s) = storage();
        let id = s.use_layout(&layout()).unwrap();
        let now: i64 =
            s.db.query_row("SELECT unixepoch() * 1000", [], |r| r.get(0))
                .unwrap();
        for age_days in [31, 29] {
            let point = Point {
                time_ms: now - age_days * 86_400_000,
                monitor: 0,
                x: 0,
                y: 0,
                start: true,
            };
            s.save(id, "2026-01-01", &mut Maps::new(&layout()), &[point])
                .unwrap();
        }
        s.remove_expired_replay().unwrap();
        assert_eq!(count(&s, "trail_blocks"), 1);
    }
}
