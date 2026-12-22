//! State carried between unit lifetimes by the complex-unit allocator.
//! Occupied slots take their contact position from the live unit when it
//! retires. Only free slots need a position here, in exact stack order.
use super::{ContactLocChunk, ContactLocPool, Ge3DPoint, SavedUnitId, Units};
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer, Result};
use std::collections::BTreeMap;

// Production uses 500 slots per chunk and up to 40 chunks. Bound pool
// creation even if a short input requests a huge first or future chunk.
const MAX_CAPACITY: u32 = 1 << 20;
const NONE: u32 = u32::MAX;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PoolCheckpoint {
    heap: bool,
    size: u32,
    limit: u32,
    current: Option<u32>,
    free: Vec<Vec<(u32, [u32; 3])>>,
    // A pooled allocation can have no reusable slot after pool exhaustion.
    owners: BTreeMap<SavedUnitId, Option<u32>>,
}

impl Default for PoolCheckpoint {
    fn default() -> Self {
        let pool = ContactLocPool::default();
        Self {
            heap: false,
            size: pool.chunk_size,
            limit: pool.max_chunks,
            current: None,
            free: vec![],
            owners: BTreeMap::new(),
        }
    }
}

impl PoolCheckpoint {
    pub(crate) fn capture(units: &Units) -> std::result::Result<Self, &'static str> {
        let pool = &units.contact_loc_pool;
        let mut saved = Self {
            heap: units.heap_complex_units,
            size: pool.chunk_size,
            limit: pool.max_chunks,
            current: pool.current.map(|n| n as u32),
            free: vec![],
            owners: BTreeMap::new(),
        };
        if !saved.dimensions(pool.chunk_count) {
            return Err("unsupported unit pool size");
        }
        for i in 0..pool.chunk_count as usize {
            let chunk = pool.chunk(i);
            saved.free.push(
                chunk
                    .free
                    .iter()
                    .map(|&slot| {
                        let p = chunk.contact_locs[slot as usize];
                        (slot, [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()])
                    })
                    .collect(),
            );
        }
        for (_, entry) in units.entries().filter(|(_, e)| e.pooled) {
            let slot = entry.pool_slot.map(|(chunk, index)| chunk as u32 * saved.size + index as u32);
            let id = SavedUnitId::new(entry.unit.rts.mUnitID);
            if !entry.unit.is_complex_alloc() || saved.owners.insert(id, slot).is_some() {
                return Err("invalid pooled unit identity");
            }
        }
        Ok(saved)
    }

    fn dimensions(&self, chunks: u32) -> bool {
        self.size != 0
            && self.limit != 0
            && chunks <= self.limit
            && self.size.checked_mul(self.limit).is_some_and(|n| n <= MAX_CAPACITY)
    }

    pub(crate) fn validate(&self, complex: impl Fn(SavedUnitId) -> bool) -> std::result::Result<(), &'static str> {
        if self.current.is_some_and(|i| self.free.get(i as usize).is_none_or(Vec::is_empty)) {
            return Err("invalid current pool chunk");
        }
        let size = self.size as usize;
        let mut accounted = vec![false; size * self.free.len()];
        for (chunk, free) in self.free.iter().enumerate() {
            for &(slot, _) in free {
                if slot >= self.size || std::mem::replace(&mut accounted[chunk * size + slot as usize], true) {
                    return Err("invalid free pool slot");
                }
            }
        }
        for (&id, &slot) in &self.owners {
            if !complex(id) {
                return Err("missing complex pool owner");
            }
            if let Some(index) = slot {
                let owned = accounted.get_mut(index as usize).ok_or("missing occupied pool slot")?;
                if std::mem::replace(owned, true) {
                    return Err("duplicate occupied pool slot");
                }
            } else if self.free.len() != self.limit as usize {
                return Err("unexpected unpooled overflow");
            }
        }
        if accounted.contains(&false) {
            return Err("unaccounted unit pool slot");
        }
        Ok(())
    }

    pub(crate) fn write(&self, f: &mut MemoryBuffer) -> Result<()> {
        f.write_u8(self.heap.into())?;
        f.write_u32(self.size)?;
        f.write_u32(self.limit)?;
        f.write_u32(self.free.len() as u32)?;
        f.write_u32(self.current.unwrap_or(NONE))?;
        for chunk in &self.free {
            f.write_u32(chunk.len() as u32)?;
            for &(slot, position) in chunk {
                f.write_u32(slot)?;
                for v in position {
                    f.write_u32(v)?;
                }
            }
        }
        f.write_u32(self.owners.len().try_into().map_err(|_| Error::Failed)?)?;
        for (id, slot) in &self.owners {
            f.write_u32(id.raw())?;
            f.write_u32(slot.unwrap_or(NONE))?;
        }
        Ok(())
    }

    pub(crate) fn read(f: &mut MemoryBuffer, rows: usize) -> Result<Self> {
        let mut saved = Self {
            heap: match f.read_u8()? {
                0 => false,
                1 => true,
                _ => return Err(Error::Failed),
            },
            size: f.read_u32()?,
            limit: f.read_u32()?,
            ..Self::default()
        };
        let chunks = f.read_u32()?;
        if !saved.dimensions(chunks) {
            return Err(Error::Failed);
        }
        let current = f.read_u32()?;
        saved.current = (current != NONE).then_some(current);
        for _ in 0..chunks {
            let count = f.read_u32()?;
            if count > saved.size {
                return Err(Error::Failed);
            }
            let mut free = Vec::new();
            for _ in 0..count {
                free.push((f.read_u32()?, [f.read_u32()?, f.read_u32()?, f.read_u32()?]));
            }
            saved.free.push(free);
        }
        let count = f.read_u32()? as usize;
        if count > rows {
            return Err(Error::Failed);
        }
        for _ in 0..count {
            let id = SavedUnitId::new(f.read_u32()?);
            if saved.owners.last_key_value().is_some_and(|(&prev, _)| prev >= id) {
                return Err(Error::Failed);
            }
            let slot = f.read_u32()?;
            saved.owners.insert(id, (slot != NONE).then_some(slot));
        }
        if saved == Self::default() {
            return Err(Error::Failed);
        }
        Ok(saved)
    }

    // Rows were allocated without consuming pool slots. Bind each live
    // owner by saved ID, independently of the destination arena order.
    pub(crate) fn restore(&self, units: &mut Units) {
        let mut pool = ContactLocPool { chunk_size: self.size, max_chunks: self.limit, ..Default::default() };
        for (i, free) in self.free.iter().enumerate() {
            let added = pool.add_chunk();
            assert!(added, "validated pool dimensions");
            let chunk: &mut ContactLocChunk = pool.chunk_mut(i);
            chunk.free.clear();
            for &(slot, [x, y, z]) in free {
                chunk.free.push(slot);
                chunk.contact_locs[slot as usize] =
                    Ge3DPoint { x: f32::from_bits(x), y: f32::from_bits(y), z: f32::from_bits(z) };
            }
        }
        pool.current = self.current.map(|n| n as usize);
        units.contact_loc_pool = pool;
        units.heap_complex_units = self.heap;
        for entry in units.arena.values_mut() {
            let slot = self.owners.get(&SavedUnitId::new(entry.unit.rts.mUnitID));
            entry.pooled = slot.is_some();
            entry.pool_slot = slot.copied().flatten().map(|n| ((n / self.size) as usize, (n % self.size) as usize));
        }
    }
}
