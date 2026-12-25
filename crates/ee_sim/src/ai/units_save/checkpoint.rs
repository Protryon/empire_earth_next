//! A saved Lua unit block before its map and routes are installed.
//! EENU is sufficient for an unsampled seat. EADG adds the last danger
//! scan and, in version 2, the wall planner's current request.
use crate::astar::pm;

pub(crate) const MAGIC: &[u8] = b"EADG\x01";
pub(crate) const WITH_WALL: &[u8] = b"EADG\x02";

#[derive(Default)]
pub(crate) struct Checkpoint<'a> {
    pub units: &'a [u8],
    pub size: (i32, i32),
    pub threat: &'a [u8],
    pub lost: &'a [u8],
    pub influence: &'a [u8],
    pub next: i32,
    pub route: Option<pm::RequestRecord>,
}

pub(crate) fn words(layer: &[u8]) -> impl Iterator<Item = i32> + '_ {
    layer.as_chunks::<4>().0.iter().copied().map(i32::from_le_bytes)
}

impl<'a> Checkpoint<'a> {
    /// Check lengths and values without allocating a grid from a file's
    /// dimensions. The owner validates the EENU block and, once available,
    /// the actual map size and live path requests.
    pub(crate) fn read(bytes: &'a [u8]) -> Option<Self> {
        let (payload, next, route) = if let Some(mut payload) = bytes.strip_prefix(WITH_WALL) {
            let (next, route) = pm::land::read_native(&mut payload, |file| {
                Ok((file.i32()?, file.bool()?.then(|| pm::RequestRecord::read(file)).transpose()?))
            })
            .ok()?;
            if next <= 0 || route.as_ref().is_some_and(|r| r.r.id < 0) {
                return None;
            }
            (payload, next, route)
        } else if let Some(payload) = bytes.strip_prefix(MAGIC) {
            (payload, 0, None)
        } else {
            return (!bytes.is_empty()).then_some(Self { units: bytes, ..Default::default() });
        };
        let (width, payload) = payload.split_first_chunk()?;
        let (height, payload) = payload.split_first_chunk()?;
        let (w, h) = (i32::from_le_bytes(*width), i32::from_le_bytes(*height));
        // A wall request can precede the first scan.
        if (w <= 0 || h <= 0) && !(next > 0 && (w, h) == (0, 0)) {
            return None;
        }
        let length = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        let (threat, payload) = payload.split_at_checked(length)?;
        let (lost, payload) = payload.split_at_checked(length)?;
        let (influence, units) = payload.split_at_checked(length)?;
        if units.is_empty()
            || !words(threat).all(|v| (0..=30000).contains(&v))
            || !words(lost).all(|v| (0..=30000).contains(&v))
            || !words(influence).all(|v| (-1_000_000_000..=1_000_000_000).contains(&v))
        {
            return None;
        }
        Some(Self { units, size: (w, h), threat, lost, influence, next, route })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_and_planner_prefixes_leave_the_complete_units_block() {
        let mut data = MAGIC.to_vec();
        for word in [1_i32, 1, 30000, 0, -1_000_000_000] {
            data.extend(word.to_le_bytes());
        }
        for length in MAGIC.len()..=data.len() {
            assert!(Checkpoint::read(&data[..length]).is_none());
        }
        data.extend(b"EENU");
        let saved = Checkpoint::read(&data).unwrap();
        assert_eq!(saved.units, b"EENU");
        assert_eq!(saved.size, (1, 1));
        assert_eq!(words(saved.threat).next(), Some(30000));
        assert_eq!(words(saved.lost).next(), Some(0));
        assert_eq!(words(saved.influence).next(), Some(-1_000_000_000));
        for (offset, word) in [(5, 0_i32), (9, -1), (5, i32::MAX), (13, 30001), (17, -1), (21, 1_000_000_001)] {
            let mut bad = data.clone();
            bad[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
            assert!(Checkpoint::read(&bad).is_none());
        }
        let mut early = WITH_WALL.to_vec();
        early.extend(5_i32.to_le_bytes());
        early.extend([0; 9]);
        early.extend(b"EENU");
        let pending = Checkpoint::read(&early).unwrap();
        assert_eq!(pending.size, (0, 0));
        assert_eq!(pending.next, 5);
        assert!(pending.route.is_none());
        assert_eq!(pending.units, b"EENU");
        early[5] = 0;
        assert!(Checkpoint::read(&early).is_none());
    }
}
