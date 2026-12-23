//! Rebuild membership before applying the sparse order records. A single
//! occupant has no order record but still holds one reference per tile.
use super::{
    super::{restore_regions, NativeRoster, Pending, TileLists},
    NativeSetup,
};
use crate::ids::MapHandle;
use crate::units::{player_units, uck_dispatch, unit_queries::UnitQueries};

impl NativeSetup {
    pub(super) fn stage_placement(&mut self, roster: &NativeRoster) -> Result<(), &'static str> {
        if self.terrain.is_none() {
            return Ok(());
        }
        let (Pending::TileOrder(tiles), Pending::RegionOrder(regions)) = (&roster.tiles, &roster.regions) else {
            return Err("invalid native placement sections");
        };
        let world = &mut self.world;
        let map = world.map().ok_or("missing native placement map")?.key();
        for (state, _) in &self.pending.players {
            for (base, _) in &state.staged.units {
                let unit = world.units().get_by_saved(base.id).and_then(|unit| unit.key());
                let unit = unit.ok_or("missing native placement unit")?;
                let linked = player_units::update_tile_in(world, unit, MapHandle::opt_u64(map));
                let row = world.units().get_by_handle(unit).ok_or("stale native placement unit")?;
                if !row.rts.mIsValid || row.rts.mTile.is_none() {
                    continue;
                }
                let class = world.class(base.class).ok_or("unknown native placement class")?.as_handle();
                uck_dispatch::add_to_tiles(world, UnitQueries { unit: Some(unit), class: Some(class) });
                if linked {
                    uck_dispatch::game::stage_region(world, Some(class), unit.raw_u64());
                }
            }
        }
        // Live repair tolerates a truncated or out-of-range list. A private
        // candidate must also reproduce every omitted or reordered slot.
        if TileLists::restore(world, map, tiles) != 0 || TileLists::save(world, map) != *tiles {
            return Err("native tile membership mismatch");
        }
        let mismatches = restore_regions(world, regions);
        let table = world.map().and_then(|map| map.unit_regions_ref()).ok_or("missing native combat regions")?;
        let order = crate::combat::regions::regions_order_in(world, Some(table));
        let expected = std::iter::once(regions.len() as u32).chain(
            regions.iter().flat_map(|(index, ids)| [*index, ids.len() as u32].into_iter().chain(ids.iter().copied())),
        );
        if mismatches != 0 || !order.into_iter().eq(expected) {
            return Err("native region membership mismatch");
        }
        Ok(())
    }
}
