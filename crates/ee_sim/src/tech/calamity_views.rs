//! Plain calamity reads. The game resolves a target or caster before
//! borrowing the world, then handles any fallback after the borrow ends.

use crate::tech::calamity_update::EeCalamityCall;
use crate::tech::calamity_update::{EeCalamityOp, EeCalamityReply};

/// What a reply of the views holds for `op` from the facts read ([`Facts`]); None for an op the views do not answer.
pub fn reply(op: EeCalamityOp, f: &Facts) -> Option<EeCalamityReply> {
    use EeCalamityOp::*;
    let mut r = EeCalamityReply::default();
    match op {
        TargetExists => r.ok = f.target.is_some(),
        CasterExists => r.ok = f.caster.is_some(),
        CasterHitPoints => r.value = f.caster?.hit_points,
        CasterPower => r.value = f.caster?.complex?.power as i32,
        TileExists => r.ok = f.terrain.is_some(),
        TileTerrain | TerrainType => {
            r.ok = f.terrain.is_some();
            r.value = f.terrain.unwrap_or(0) as i32;
        }
        _ => return None,
    }
    Some(r)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Subject {
    Target,
    Caster,
    Tile,
}

/// Only unit queries require a handle from the game.
pub fn subject(op: EeCalamityOp) -> Option<Subject> {
    use EeCalamityOp::*;
    Some(match op {
        TargetExists => Subject::Target,
        CasterExists | CasterHitPoints | CasterPower => Subject::Caster,
        TileExists | TileTerrain | TerrainType => Subject::Tile,
        _ => return None,
    })
}

/// A unit's members the replies read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UnitFacts {
    pub hit_points: i32,
    pub complex: Option<ComplexFacts>,
}

/// A complex unit's (`mComplexUnit`'s).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ComplexFacts {
    pub power: i64,
}

/// What a call's reply reads: the target, the caster, the tile's terrain type (None: no such tile).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Facts {
    pub target: Option<UnitFacts>,
    pub caster: Option<UnitFacts>,
    pub terrain: Option<i64>,
}

/// Reads [`UnitFacts`] for typed [`crate::ids::UnitId`] from `world`'s `Units` arena.
pub fn read_unit_id_in(world: &crate::World, id: crate::ids::UnitId) -> Option<UnitFacts> {
    let units = world.units();
    let u = units.get(id)?;
    let complex =
        u.unit.mComplexUnit.and_then(|cid| units.get(cid)).map(|c| ComplexFacts { power: c.complex.mPower as i64 });
    Some(UnitFacts { hit_points: u.unit.mHitPoints, complex })
}

/// Reads [`UnitFacts`] for unit handle `h` from `world`'s `Units` arena.
pub fn read_unit_in(world: &crate::World, h: u64) -> Option<UnitFacts> {
    let id = crate::scenario::world_views::unit_id_in(world, h)?;
    read_unit_id_in(world, id)
}

/// Missing maps delegate to the host. A tile outside an existing map
/// produces a negative answer instead.
pub fn answer(world: &crate::World, handle: u64, call: &EeCalamityCall) -> Option<EeCalamityReply> {
    let mut facts = Facts { target: None, caster: None, terrain: None };
    match subject(call.op)? {
        Subject::Target => facts.target = read_unit_in(world, handle),
        Subject::Caster => facts.caster = read_unit_in(world, handle),
        Subject::Tile => {
            let map = crate::world::MapView::from_world(world)?;
            facts.terrain = map.tile(i64::from(call.index), i64::from(call.index2)).map(|t| t.terrain_type());
        }
    }
    reply(call.op, &facts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use EeCalamityOp::*;

    #[test]
    fn a_target_handle_belongs_to_one_session() {
        let mut world = crate::World::new();
        let (_, target) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let second = crate::World::new();
        let query = EeCalamityCall::new(TargetExists);
        assert!(answer(&world, target, &query).unwrap().ok);
        assert!(!answer(&second, target, &query).unwrap().ok);
        assert!(answer(&world, target, &EeCalamityCall::new(CasterExists)).unwrap().ok);
        assert!(answer(&world, target, &EeCalamityCall::new(TileExists)).is_none());
        assert!(answer(&world, target, &EeCalamityCall::new(Shake)).is_none());
    }

    #[test]
    fn the_caster_and_tile_replies() {
        let f = Facts {
            caster: Some(UnitFacts { hit_points: 40, complex: Some(ComplexFacts { power: 25 }) }),
            terrain: Some(10),
            ..Default::default()
        };
        assert_eq!(reply(CasterHitPoints, &f).unwrap().value, 40);
        assert_eq!(reply(CasterPower, &f).unwrap().value, 25);
        assert!(reply(CasterExists, &f).unwrap().ok);
        let tile = reply(TileTerrain, &f).unwrap();
        assert!(tile.ok && tile.value == 10);
        let off = reply(TerrainType, &Facts::default()).unwrap();
        assert!(!off.ok && off.value == 0);
        assert!(!reply(TileExists, &Facts::default()).unwrap().ok);
        assert_eq!(reply(Random, &f), None);
        assert_eq!(subject(Shake), None);
    }
}
