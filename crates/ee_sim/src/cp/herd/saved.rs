//! A herd in a saved game.

use super::*;
use crate::save_versions::{SaveFeature, SaveVersion};

/// A complete herd record with handles converted to their wire IDs.
/// The archive writer may run after the roster has changed.
pub struct SavedHerd {
    pub(super) fields: EeHerdFields,
    pub(super) tiles: Vec<EeHerdPoint>,
}

impl SavedHerd {
    pub(crate) fn read(world: &crate::World, handle: Option<HerdHandle>) -> Self {
        let mut fields = world.areas().herd_fields(handle).cloned().unwrap_or_default();
        let unit = |id: SavedUnitId| {
            let u = crate::units::ffi::resolve_unit_in(world, id.raw())?;
            SavedUnitId::from_record(u.rts.unit_id as i32)
        };
        fields.animal = world.data().animal_fields(fields.animal).unwrap_or_default().animal_id as u32 as u64;
        let player = world.player_by_handle(fields.player.live());
        fields.player = crate::units::obj_fields::ImageLink::Saved(player.map_or(0, |p| p.raw_id()));
        fields.leader = fields.leader.and_then(unit);
        fields.target = fields.target.and_then(unit);
        for id in &mut fields.lists.units {
            *id = id.and_then(unit);
        }
        let mut points = Vec::new();
        if let Some(area) = crate::astar::objects::area_ref_in(world.areas(), world.towns(), handle) {
            area.tiles.set.points(ee_base::sparse::set::PointList::All(1), &mut points);
        }
        Self { fields, tiles: points.into_iter().map(|p| EeHerdPoint::new(p.x, p.y)).collect() }
    }

    pub(crate) fn write(&self, version: SaveVersion, file: &mut SaveFile) -> i32 {
        self.write_record(version, file).err().unwrap_or(0)
    }

    fn write_record(&self, version: SaveVersion, file: &mut SaveFile) -> Result<(), i32> {
        fn check(status: i32) -> Result<(), i32> {
            if status == 0 {
                Ok(())
            } else {
                Err(status)
            }
        }
        let f = &self.fields;
        for id in [
            f.animal as u32,
            f.player.saved(),
            SavedUnitId::to_record(f.leader) as u32,
            SavedUnitId::to_record(f.target) as u32,
        ] {
            check(file.write_ulong(id))?;
        }
        let b = f.bounds2;
        for bound in [b.left, b.top, b.right, b.bottom] {
            check(file.write_long(bound))?;
        }
        check(file.write_ushort(f.id))?;
        check(file.write_float(f.fb8))?;
        check(file.write_bool(f.breeds))?;
        for word in [f.animal_id, f.graze_area_id, f.state, f.birth_timer, f.le4, f.next_update_time, f.ld8] {
            check(file.write_ulong(word))?;
        }
        check(file.write_long(f.radius_squared))?;
        check(file.write_long(f.max_units))?;
        check(file.write_ushort(f.continent))?;
        check(file.write_ulong(f.follow_time))?;
        check(write_point(file, f.center))?;
        check(write_point(file, f.p94))?;
        check(file.write_ulong(f.lists.units.len() as u32))?;
        for &id in &f.lists.units {
            // The native writer uses zero for a missing roster member.
            // In the leader and target fields absence is all ones.
            check(file.write_ulong(id.map_or(0, SavedUnitId::raw)))?;
        }
        for word in [f.hunt_time, f.chase_time, f.lc8] {
            check(file.write_ulong(word))?;
        }
        if version.has(SaveFeature::LiveState) {
            check(file.write_ulong(self.tiles.len() as u32))?;
            for &tile in &self.tiles {
                check(write_point(file, tile))?;
            }
        }
        Ok(())
    }
}

/// `U2DPoint<long>::Load`.
pub(super) fn read_point(file: &mut SaveFile, p: &mut EeHerdPoint) -> i32 {
    let (mut r, x) = file.read_long(p.x);
    p.x = x;
    if r == 0 {
        let (r2, y) = file.read_long(p.y);
        r = r2;
        p.y = y;
    }
    r
}

/// `U2DPoint<long>::Save`.
fn write_point(file: &mut SaveFile, p: EeHerdPoint) -> i32 {
    let mut r = file.write_long(p.x);
    if r == 0 {
        r = file.write_long(p.y);
    }
    r
}
