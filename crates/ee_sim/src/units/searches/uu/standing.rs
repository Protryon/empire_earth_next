//! Which units stand on a tile, and whether another may.

use super::*;

// ---- the standing of units on a site ----

/// `EEGetTileUnitStanding` (0x243978): how a placement of `unit_type` for `player` sees a unit on its tile: 0 not at
/// all, 1 a unit that can make way, 2 a blocker.
pub fn tile_unit_standing<H: UuHost + ?Sized>(
    h: &mut H,
    obj: Option<UnitHandle>,
    player: Option<PlayerHandle>,
    unit_type: ClassId,
    ignore_owner: bool,
    sim_world: &crate::World,
) -> i32 {
    let check = StandingCheck { player, unit_type, ignore_owner };
    h.read_placement(|reader| check.standing_in(reader, obj), sim_world)
}

/// The same player and placement policy apply to every occupant of the tile.
pub(in crate::units) struct StandingCheck {
    pub player: Option<PlayerHandle>,
    pub unit_type: ClassId,
    pub ignore_owner: bool,
}

impl StandingCheck {
    fn standing_in(&self, reader: &mut dyn PlacementReader, obj: Option<UnitHandle>) -> i32 {
        let (record, overlap) = reader.placed(obj, Some(Overlap::Class(self.unit_type)));
        standing_of(reader, UuView(record), overlap, self.player, self.ignore_owner)
    }
}

pub(in crate::units) fn standing_of(
    h: &mut dyn PlacementReader,
    unit: UuView,
    overlap: bool,
    player: Option<PlayerHandle>,
    ignore_owner: bool,
) -> i32 {
    let owner = unit.0.player;
    let cls = unit.class();
    let t = cls.unit_type();
    if cls.is_decoration() || t == known::unit::WAYPOINT || t == known::unit::PATHPOINT {
        return 0;
    }
    if unit.hit_points() == 0 && cls.category() != EEUnitCategory::kUnitCategoryResource {
        return 0;
    }
    let complex = unit.0.complex.is_some();
    if cls.can_fly() && complex && unit.0.location[2] > h.height(unit.0.tile) {
        return 0;
    }
    if unit.land_building() && complex && unit.0.foundation && player.is_some() && h.human(player) && owner != player {
        return 0;
    }
    if overlap {
        return 0;
    }
    if player.is_none() {
        return 2;
    }
    let owner_id = unit.0.player_id;
    if (ignore_owner || (owner != player && h.hostile(player, owner_id))) && complex && unit.physics_action() == 0 {
        return 1;
    }
    if (ignore_owner || owner == player || !h.hostile(player, owner_id)) && complex && unit.0.stats_max_velocity > 0.0 {
        return 1;
    }
    if cls.family() == ee_data::known::family::ANIMAL && complex && unit.0.stats_attack == 0.0 {
        return 1;
    }
    2
}

/// `EEGetBlockingUnits` (0x23e530; `standing` 2) and `EEGetMovableTileUnits` (0x23e598; 1): the tile's units of that
/// standing (`out` cleared); whether there are any. A tile off the map holds none.
#[allow(clippy::too_many_arguments)]
pub fn tile_units_standing<H: UuHost + ?Sized>(
    h: &mut H,
    player: Option<PlayerHandle>,
    unit_type: ClassId,
    tile: Option<TileHandle>,
    ignore_owner: bool,
    standing: i32,
    out: &mut Vec<UnitHandle>,
    sim_world: &crate::World,
) -> bool {
    let check = StandingCheck { player, unit_type, ignore_owner };
    h.read_placement(
        |reader| {
            let occupants = tile.map_or_else(Vec::new, |tile| reader.tile_occupants(tile));
            collect_standing(reader, &check, &occupants, standing, out)
        },
        sim_world,
    )
}

/// Preserve the list's order and skip the units that are gone while checking one tile.
pub(in crate::units) fn collect_standing(
    h: &mut dyn PlacementReader,
    check: &StandingCheck,
    occupants: &[Option<UnitHandle>],
    standing: i32,
    out: &mut Vec<UnitHandle>,
) -> bool {
    out.clear();
    for &u in occupants.iter().flatten() {
        if check.standing_in(h, Some(u)) == standing {
            out.push(u);
        }
    }
    !out.is_empty()
}

/// Terrain and ordered occupants from the same tile, `None` for a unit that is gone.
#[derive(Default)]
pub(in crate::units) struct TileOccupancy {
    pub terrain: TerrainType,
    pub units: Vec<Option<UnitHandle>>,
}

/// `EEIsTileUnblocked` (0x24f86d): not space, and no unit but trees blocks the class there.
pub(in crate::units) fn is_tile_unblocked(
    h: &mut dyn PlacementReader,
    player: Option<PlayerHandle>,
    unit_type: ClassId,
    tile: TileOccupancy,
) -> bool {
    if tile.terrain == TerrainType::SPACE {
        return false;
    }
    let check = StandingCheck { player, unit_type, ignore_owner: true };
    let mut count = 0;
    for u in tile.units.into_iter().flatten() {
        if !h.record(Some(u)).class().is_tree() && check.standing_in(h, Some(u)) == 2 {
            count += 1;
        }
    }
    count == 0
}

// ---- standing and placing ----

/// `EECanStandOn` (0x241658): whether the complex unit may stand on the tile: an air unit that does not fly over
/// may anywhere; else the tile on the map, off its edge, of a terrain its class moves on; then a flyer or a space
/// unit may; a sea unit needs the tile's water side; and no unit on the tile may block it.
pub fn can_stand_on<H: UuHost + ?Sized>(
    h: &mut H,
    at: Tile,
    obj: Option<UnitHandle>,
    sim_world: &crate::World,
) -> bool {
    h.read_placement(|reader| can_stand_at(reader, at, obj), sim_world)
}

pub(in crate::units) fn can_stand_at(reader: &mut dyn PlacementReader, at: Tile, obj: Option<UnitHandle>) -> bool {
    let unit = reader.record(obj);
    let map = reader.map_handle();
    let tile = reader.tile_handle(map, at);
    stand_on_tile(reader, at, obj, unit, tile)
}

pub(in crate::units) fn stand_on_tile(
    h: &mut dyn PlacementReader,
    at: Tile,
    obj: Option<UnitHandle>,
    unit: UuView,
    t: Option<TileHandle>,
) -> bool {
    let cls = unit.class();
    if cls.domains().has(Domains::AIR) && unit.0.flies_over == 0 {
        return true;
    }
    let actor = super::super::unit_queries::UnitQueries { unit: obj, class: unit.0.class_obj };
    if !t.is_some_and(|t| h.terrain_allows(at, t, actor)) {
        return false;
    }
    if unit.0.flies_over != 0 || cls.domains().has(Domains::SPACE) {
        return true;
    }
    if cls.domains().has(Domains::SEA) {
        let flag = h.water_flag(at);
        if flag != 0 {
            let ok = if flag < 0 { unit.water_state() == 0 } else { unit.water_state() != 3 };
            if !ok {
                return false;
            }
        }
    }
    let map = h.map_handle();
    for u in h.occupants(map, at) {
        if !h.passable(u, obj) {
            return false;
        }
    }
    true
}
