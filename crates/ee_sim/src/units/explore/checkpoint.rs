//! Portable search state shared by the group's plan and each explorer.
//! Store columns in ascending order so SparseArray::insert never loses
//! column zero when rebuilding after a positive column.
use super::{point, Explore, PointList};
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer, Result};
use std::sync::Arc;

// A sparse set expands the full horizontal span on insert. Bound that
// allocation independently of the number of rejected destinations.
fn valid(x: i32, y: i32) -> bool {
    u16::try_from(x).is_ok() && y != i32::MAX
}

impl Explore {
    /// Native saves have two one-byte booleans followed by a 32-bit radius.
    /// The radius is bounded by the map diagonal, so its high bit is available
    /// without shifting later fields. Leave old searches unchanged.
    pub(super) fn unpack_radius(&mut self) {
        self.fishing = self.radius & (1 << 31) != 0;
        self.radius &= !(1 << 31);
    }

    /// Native streams keep the sparse traversal order and store two
    /// separate flags before the radius. Rebuild in the live load order.
    pub(in crate::units) fn read_native(
        file: &mut crate::units::save_prim::NativeFields<'_>,
    ) -> std::result::Result<Self, &'static str> {
        let mut search = Self::default();
        for _ in 0..file.number()? {
            let x = file.number()? as i32;
            let y = file.number()? as i32;
            if !valid(x, y) {
                return Err("invalid explored tile");
            }
            Arc::make_mut(&mut search.bad).insert(point(x, y));
        }
        search.x = file.number()? as i32;
        search.y = file.number()? as i32;
        search.no_unexplored = file.flag()?;
        search.no_nonvisible = file.flag()?;
        search.radius = file.number()?;
        search.unpack_radius();
        Ok(search)
    }

    pub(in crate::units) fn write_checkpoint(&self, file: &mut MemoryBuffer) -> Result<()> {
        let mut points = Vec::new();
        self.bad.points(PointList::All(1), &mut points);
        points.sort_unstable_by_key(|p| (p.x, p.y));
        file.write_u32(points.len().try_into().map_err(|_| Error::Failed)?)?;
        for p in points {
            if !valid(p.x, p.y) {
                return Err(Error::Failed);
            }
            file.write_i32(p.x)?;
            file.write_i32(p.y)?;
        }
        file.write_i32(self.x)?;
        file.write_i32(self.y)?;
        file.write_u32(self.radius)?;
        file.write_u8(u8::from(self.no_unexplored) | u8::from(self.no_nonvisible) << 1 | u8::from(self.fishing) << 2)
    }

    pub(in crate::units) fn read_checkpoint(file: &mut MemoryBuffer) -> Result<Self> {
        let mut search = Explore::default();
        let mut previous = None;
        for _ in 0..file.read_u32()? {
            let x = file.read_i32()?;
            let y = file.read_i32()?;
            if !valid(x, y) || previous.is_some_and(|p| p >= (x, y)) {
                return Err(Error::Failed);
            }
            Arc::make_mut(&mut search.bad).insert(point(x, y));
            previous = Some((x, y));
        }
        search.x = file.read_i32()?;
        search.y = file.read_i32()?;
        search.radius = file.read_u32()?;
        let flags = file.read_u8()?;
        if flags > 7 {
            return Err(Error::Failed);
        }
        search.no_unexplored = flags & 1 != 0;
        search.no_nonvisible = flags & 2 != 0;
        search.fishing = flags & 4 != 0;
        Ok(search)
    }
}

#[test]
fn searching_for_fish_survives_a_checkpoint() {
    let search = Explore { radius: 5, ..Explore::for_fish() };
    let mut file = MemoryBuffer::new(64, true, 1);
    search.write_checkpoint(&mut file).unwrap();
    file.rewind();
    assert_eq!(Explore::read_checkpoint(&mut file).unwrap(), search);
}

#[test]
fn rejected_tiles_and_wrapping_search_radius_survive_checkpoint() {
    let mut search = Explore { x: 4, y: 7, no_nonvisible: true, radius: u32::MAX, ..Default::default() };
    for (x, y) in [(0, 0), (9, 12), (9, 10), (9, 11), (3, 1)] {
        Arc::make_mut(&mut search.bad).insert(point(x, y));
    }
    let mut file = MemoryBuffer::new(256, true, 1);
    search.write_checkpoint(&mut file).unwrap();
    file.rewind();
    assert_eq!(Explore::read_checkpoint(&mut file).unwrap(), search);

    for last in [(0, 0), (i32::MAX, 0), (1, i32::MAX)] {
        let mut file = MemoryBuffer::new(256, true, 1);
        for i in [2, 0, 0, last.0, last.1, 4, 7, 0] {
            file.write_i32(i).unwrap();
        }
        file.write_u8(0).unwrap();
        file.rewind();
        assert!(Explore::read_checkpoint(&mut file).is_err());
    }
}
