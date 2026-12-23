//! Compact replay blocks: time and position differences as variable-length integers.

/// One recorded position on a monitor's pixel grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    /// UTC milliseconds.
    pub time_ms: i64,
    pub monitor: u16,
    pub x: u16,
    pub y: u16,
    /// The path from the previous point is unknown.
    pub start: bool,
}

/// Longest block the decoder accepts.
const MAX_POINTS: usize = 1 << 20;

/// `base_ms` must not be later than the first point. Points going back in time are clamped.
pub fn encode(base_ms: i64, points: &[Point]) -> Vec<u8> {
    let mut out = Vec::with_capacity(points.len() * 4);
    let mut time = base_ms;
    let mut previous: Option<Point> = None;
    for p in points {
        let elapsed = p.time_ms.saturating_sub(time).max(0);
        time += elapsed;
        let from = previous.filter(|q| !p.start && q.monitor == p.monitor);
        // Lowest bit: an absolute position follows instead of a difference.
        put(&mut out, (elapsed as u64) << 1 | u64::from(from.is_none()));
        match from {
            Some(q) => {
                put(&mut out, zigzag(i64::from(p.x) - i64::from(q.x)));
                put(&mut out, zigzag(i64::from(p.y) - i64::from(q.y)));
            }
            None => {
                for v in [p.monitor, p.x, p.y] {
                    put(&mut out, v.into());
                }
            }
        }
        previous = Some(*p);
    }
    out
}

/// `None` if the block is damaged.
pub fn decode(base_ms: i64, mut bytes: &[u8]) -> Option<Vec<Point>> {
    let mut points: Vec<Point> = Vec::new();
    let mut time_ms = base_ms;
    while !bytes.is_empty() {
        if points.len() == MAX_POINTS {
            return None;
        }
        let head = take(&mut bytes)?;
        time_ms = time_ms.checked_add((head >> 1) as i64)?;
        let start = head & 1 == 1;
        let (monitor, x, y) = if start {
            let mut next = || take(&mut bytes)?.try_into().ok();
            (next()?, next()?, next()?)
        } else {
            let q = *points.last()?;
            let mut next = |from: u16| {
                let moved = i64::from(from).checked_add(unzigzag(take(&mut bytes)?))?;
                moved.try_into().ok()
            };
            (q.monitor, next(q.x)?, next(q.y)?)
        };
        points.push(Point {
            time_ms,
            monitor,
            x,
            y,
            start,
        });
    }
    Some(points)
}

fn zigzag(v: i64) -> u64 {
    ((v << 1) ^ (v >> 63)) as u64
}

fn unzigzag(v: u64) -> i64 {
    (v >> 1) as i64 ^ -((v & 1) as i64)
}

fn put(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn take(bytes: &mut &[u8]) -> Option<u64> {
    let mut value = 0;
    for shift in (0..63).step_by(7) {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        value |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return Some(value);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path() -> Vec<Point> {
        let p = |time_ms, monitor, x, y, start| Point {
            time_ms,
            monitor,
            x,
            y,
            start,
        };
        vec![
            p(1_000, 0, 5, 9, true),
            p(1_008, 0, 0, 3839, false),
            p(1_008, 0, 65535, 0, false),
            // Another monitor always starts a new line.
            p(90_000, 1, 7, 7, true),
            p(90_001, 1, 7, 8, false),
        ]
    }

    #[test]
    fn round_trips() {
        assert_eq!(decode(900, &encode(900, &path())), Some(path()));
        assert_eq!(decode(0, &[]), Some(vec![]));
    }

    #[test]
    fn damaged_blocks_are_rejected() {
        let good = encode(1_000, &path());
        assert_eq!(decode(1_000, &good[..good.len() - 1]), None, "cut short");
        assert_eq!(decode(0, &[0xff; 32]), None, "endless number");
        assert_eq!(decode(0, &[0, 0, 0]), None, "difference without a start");
        // Every single-byte change must decode or fail, never panic.
        for i in 0..good.len() {
            for b in 0..=255 {
                let mut bad = good.clone();
                bad[i] = b;
                decode(i64::MAX - 5, &bad);
            }
        }
    }
}
