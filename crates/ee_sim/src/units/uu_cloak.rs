//! Unit visibility, attached cloak effects, space dock placement and planet assignment.

// the original's float literals and its clamp chain are kept as written
#![allow(clippy::unnecessary_cast, clippy::excessive_precision, clippy::approx_constant, clippy::manual_clamp)]

use crate::world::effects::EffectCreated;

const TERRAIN_SPACE: i64 = 12;
const ACTION_UNIT_ROTTING: i64 = 6002;
const MOVEMENT_AIR: i64 = 1;
const UNIT_TYPE_SPACE_DOCK: i64 = 0x2d8;
const UNIT_TYPE_SPACE_TURRET: i64 = 0x302;
const UNIT_TYPE_ORBITAL_SPACE_STATION: i64 = 0x31f;
/// the opacity range of a cloaked unit seen by an enemy (the original's dynamic initializer subtracts the two)
const CLOAKED_FULL_OPACITY: f32 = 1.0;
const CLOAKED_OPACITY: f32 = 0.6;
/// the wall pieces' yaws (`kWallRotations`)
const WALL_ROTATIONS: [f32; 4] = [0.0, 3.1415927, -1.5707964, 1.5707964];

#[derive(Default, Clone, Copy)]
pub struct Appearance {
    cloakable: bool,
    cloaked: bool,
    opacity: f32,
    rot: Option<f32>,
    enemy: bool,
}

pub struct DockTile {
    kind: i64,
    edge: bool,
    free_camera: bool,
}
pub trait DockTerrain {
    fn dock_tile(&mut self, x: i32, y: i32) -> Option<DockTile>;
    fn terrain(&mut self, x: i32, y: i32) -> Option<i64> {
        self.dock_tile(x, y).map(|t| t.kind)
    }
    fn land(&mut self, terrain: i64) -> bool;
    fn facing(&mut self, x: i32, y: i32) -> usize;
}

pub trait DockPlacement: DockTerrain {
    fn can_place(&mut self, free_camera: bool, player: u64, tile: [i32; 2], point: [f32; 3]) -> bool;
}

pub trait CkHost {
    type Target;
    fn create_cloak(&mut self, unit: u64) -> (Self::Target, EffectCreated);
    fn set_cloak(&mut self, target: Self::Target, handle: u32);
    fn release_cloak(&mut self, unit: u64) -> Option<Self::Target>;
}

/// `(long)` of a small float: a truncation
fn trunc(v: f32) -> i32 {
    v as i32
}

impl Appearance {
    /// Capture cloak and decay state while the complex unit and its owner are borrowed.
    pub fn read(w: &crate::World, u: crate::world::UnitView<'_>, translucent: bool) -> Self {
        let mut state = Appearance {
            cloakable: u.complex_fields().mIsCloakable,
            cloaked: u.complex_fields().mIsCloaked,
            opacity: u.complex_fields().mOpacity,
            ..Default::default()
        };
        if translucent && !(state.cloakable && state.cloaked) {
            return state;
        }
        if i64::from(u.command_type()) == ACTION_UNIT_ROTTING {
            let time = u.unit_fields().mUnitClass.and_then(|id| w.class(id)).map_or(0, |cls| cls.fields.mRottingTime);
            state.rot = Some(if time == 0 {
                0.0
            } else {
                u.unit_fields()
                    .mComplexUnit
                    .and_then(|id| w.units().get(id))
                    .map_or(0.0, |cx| cx.complex.mRottingAwayTime as f32 / time as f32)
            });
        } else if state.cloakable {
            if let Some(viewer) =
                crate::world::WorldView::from_world(w).and_then(|v| v.current_player()).map(|p| p.handle())
            {
                state.enemy = viewer != crate::units::rec::player_handle_in(w, u.rts_fields().mPlayer)
                    && crate::units::cu_records::Query::StanceToward(viewer).get(w, u.handle()) != 0
                    && !w
                        .player_id_of_addr(viewer as usize)
                        .and_then(|id| w.player(id))
                        .is_some_and(|p| p.rts.mObserverMode);
            }
        }

        state
    }

    /// `Fn23CEE2(unit, translucent, opacity)`: whether the unit is drawn translucent; writes its opacity to
    /// `opacity`: the rotting fade, or its cloak opacity (dimmed and clamped for an enemy viewer). A translucent unit
    /// that is not cloaked is left as it is.
    pub fn apply(self, translucent: bool, opacity: &mut f32, free_camera: impl FnOnce() -> bool) -> bool {
        let mut result = translucent;
        let state = self;
        if translucent && !(state.cloakable && state.cloaked) {
            return result;
        }
        if let Some(rot) = state.rot {
            *opacity = rot;
        } else if !state.cloakable || free_camera() {
            *opacity = 1.0;
        } else {
            let value = state.opacity;
            *opacity = value;
            if value < 1.0 {
                result = true;
            }
            if state.enemy {
                let range = CLOAKED_FULL_OPACITY - CLOAKED_OPACITY;
                let mut v = (value - CLOAKED_OPACITY) / range * CLOAKED_OPACITY;
                if v < 0.0 {
                    v = 0.0;
                } else if v > CLOAKED_OPACITY {
                    v = CLOAKED_OPACITY;
                }
                *opacity = v;
            }
        }
        result
    }
}

/// `EEGetSpaceDockYaw(x, y, size)`: a space dock's yaw from which of the 2 x 2 tiles at (x, y) are space (one or
/// two space tiles), else the dock facing's.
pub fn space_dock_yaw<H: DockTerrain + ?Sized>(h: &mut H, x: i32, y: i32) -> f32 {
    let left = trunc(x as f32 - 1.5) + 1;
    let bottom = trunc(y as f32 - 1.5) + 1;
    let right = trunc(x as f32 + 1.5);
    let top = trunc(y as f32 + 1.5);
    let mut count = 0u16;
    for tx in left..right {
        for ty in bottom..top {
            if let Some(t) = h.terrain(tx, ty) {
                if t != TERRAIN_SPACE {
                    count = count.wrapping_add(1);
                }
            }
        }
    }
    if count == 3 {
        let mut water = 0u32;
        let mut index = 0u32;
        for tx in left..right {
            for ty in bottom..top {
                let t = h.terrain(tx, ty);
                if t.is_none() || t == Some(TERRAIN_SPACE) {
                    water = index;
                }
                index += 1;
            }
        }
        match water as u16 {
            3 => -0.78539819,
            2 => -2.3561945,
            1 => 0.78539819,
            0 => 2.3561945,
            _ => 0.0,
        }
    } else if count == 2 {
        let mut kinds = [0i64; 4];
        let mut index = 0usize;
        for tx in left..right {
            for ty in bottom..top {
                kinds[(index as u16) as usize] = h.terrain(tx, ty).unwrap_or(TERRAIN_SPACE);
                index += 1;
            }
        }
        let piece = if kinds[1] != TERRAIN_SPACE && kinds[3] != TERRAIN_SPACE {
            1
        } else if kinds[0] != TERRAIN_SPACE && kinds[1] != TERRAIN_SPACE {
            2
        } else if kinds[2] != TERRAIN_SPACE && kinds[3] != TERRAIN_SPACE {
            3
        } else {
            0
        };
        WALL_ROTATIONS[piece]
    } else {
        WALL_ROTATIONS[h.facing(x, y)]
    }
}

/// `EECountTilesAround(x, y, any)`: the 3 x 3 tiles around (x, y) that are land (`any`) or space; 0 when the centre
/// is off the map.
pub fn count_tiles_around<H: DockTerrain + ?Sized>(h: &mut H, x: i32, y: i32, any: bool) -> u16 {
    if h.terrain(x, y).is_none() {
        return 0;
    }
    let mut count: i32 = 0;
    for tx in x - 1..=x + 1 {
        for ty in y - 1..=y + 1 {
            let Some(t) = h.terrain(tx, ty) else { continue };
            if any {
                if h.land(t) {
                    count += 1;
                }
            } else if t == TERRAIN_SPACE {
                count += 1;
            }
        }
    }
    count as u16
}

/// `EEIsSpaceDockSiteOpen(x, y, player)`: whether a space dock fits at (x, y): its inner tiles placeable, its border
/// on the map with at least two land tiles, its inner land and space fitting a dock.
pub fn space_dock_site_open(h: &mut impl DockPlacement, x: i32, y: i32, player: u64) -> bool {
    let mut blocking = 0;
    let mut inner = 0u16;
    let left = trunc(x as f32 - 1.5);
    let bottom = trunc(y as f32 - 1.5);
    let right = trunc(x as f32 + 1.5);
    let top = trunc(y as f32 + 1.5);
    let point = [x as f32, y as f32, 0.0];
    for tx in left..=right {
        for ty in bottom..=top {
            let Some(tile) = h.dock_tile(tx, ty) else {
                return false;
            };
            if tx == left || ty == bottom || tx == right || ty == top {
                if tile.edge {
                    return false;
                }
                if h.land(tile.kind) {
                    blocking += 1;
                }
            } else {
                if h.land(tile.kind) {
                    inner = inner.wrapping_add(1);
                }
                if !h.can_place(tile.free_camera, player, [tx, ty], point) {
                    return false;
                }
            }
        }
    }
    dock_pattern(h, [left, bottom], [right, top], inner) && blocking >= 2
}

fn dock_pattern(h: &mut impl DockTerrain, [left, bottom]: [i32; 2], [right, top]: [i32; 2], inner: u16) -> bool {
    match inner {
        3 => {
            let mut inner_tiles = (left + 1..right).flat_map(|x| (bottom + 1..top).map(move |y| [x, y]));
            // With no space tile the original walk checks its final position.
            let [x, y] =
                inner_tiles.find(|&[x, y]| h.terrain(x, y) == Some(TERRAIN_SPACE)).unwrap_or([right - 1, top - 1]);
            count_tiles_around(h, x, y, false) >= 5
        }
        2 => true,
        1 => {
            let mut most = 0;
            for x in left + 1..right {
                for y in bottom + 1..top {
                    if h.terrain(x, y) == Some(TERRAIN_SPACE) {
                        most = most.max(count_tiles_around(h, x, y, true));
                    }
                }
            }
            most >= 5
        }
        _ => false,
    }
}

/// `EEAddCloakEffect(unit)`: the cloaking effect attached to the unit, its handle kept in the complex unit.
pub fn add_cloak_effect<H: CkHost + ?Sized>(h: &mut H, unit: u64) {
    let (target, created) = h.create_cloak(unit);
    if created.result == 0 {
        h.set_cloak(target, created.handle.0)
    }
}

pub fn remove_cloak_effect<H: CkHost + ?Sized>(h: &mut H, unit: u64) {
    if let Some(target) = h.release_cloak(unit) {
        h.set_cloak(target, 0);
    }
}

/// Fixed results do not emit a region capture. Only a land candidate
/// selected by the terrain scan reaches the continent manager.
#[derive(Debug, PartialEq)]
enum LandQuery {
    Fixed(u16),
    Region(i32, i32),
}

impl LandQuery {
    /// Search the origin, then the eight rays at increasing distances.
    fn search(space: bool, [x, y]: [i32; 2], mut tile: impl FnMut(i32, i32) -> Option<(i64, bool)>) -> Self {
        if !space {
            return Self::Fixed(1);
        }
        let mut land = |x, y| tile(x, y).is_some_and(|(kind, edge)| kind != TERRAIN_SPACE && !edge);
        if land(x, y) {
            return Self::Region(x, y);
        }
        for step in 1..=6 {
            for i in -1..=1 {
                for j in -1..=1 {
                    if i == 0 && j == 0 {
                        continue;
                    }
                    let (tx, ty) = (i * step + x, j * step + y);
                    if land(tx, ty) {
                        return Self::Region(tx, ty);
                    }
                }
            }
        }
        Self::Fixed(0)
    }
}

fn dock_tile(map: &crate::world::Map, x: i32, y: i32) -> Option<(i64, bool)> {
    let kind = map.tile(i64::from(x as u32), i64::from(y as u32))?.terrain_type();
    (kind >= 0).then(|| (i64::from(kind), crate::terrain::ground::is_edge_tile(&map.rts, x, y)))
}

/// During map replacement publication still determines space mode while
/// the scan uses active tiles. A standalone match owns both inputs.
fn planet_query(world: &crate::World, origin: [i32; 2]) -> LandQuery {
    let space = crate::units::rec::MapSource::Order.select(world).is_some_and(|m| m.terrain.is_space_map());
    let map = world.map();
    LandQuery::search(space, origin, |x, y| dock_tile(map?, x, y))
}

/// Validate the surface lookup without emitting the constructor's region
/// capture. Deep space with no nearby land deliberately uses planet zero.
pub(crate) fn planet_available(world: &crate::World, origin: [i32; 2]) -> bool {
    use crate::astar::{cm_query, cm_unit::PATH_NON_SPACE, continent_grid::TilePoint, world_view::search_terrain};
    match planet_query(world, origin) {
        LandQuery::Fixed(_) => true,
        LandQuery::Region(x, y) => search_terrain(world)
            .is_some_and(|grid| cm_query::region_id_at_in(world, grid, TilePoint { x, y }, PATH_NON_SPACE) != 0),
    }
}

pub(crate) fn assign_planet(world: &mut crate::World, complex: crate::ids::UnitId) -> Option<u16> {
    let unit = world.units().get(complex)?;
    let origin = [unit.rts.mTileX, unit.rts.mTileY];
    let planet = match planet_query(world, origin) {
        LandQuery::Fixed(id) => id,
        LandQuery::Region(x, y) => {
            let manager = if crate::units::rec::standalone_orders(world) {
                crate::astar::world_view::search_terrain(world)?
            } else {
                crate::astar::world_view::RegisteredManager::in_world(world)
                    .record()
                    .expect("the continent manager's record is registered")
            };
            manager.region_id_in(
                world,
                crate::astar::continent_grid::TilePoint { x, y },
                crate::astar::cm_unit::PATH_NON_SPACE,
            )
        }
    };
    world.units_mut().get_mut(complex)?.complex.mPlanetID = planet;
    Some(planet)
}

/// Assign in tile-list order, keeping the recorded continent query between
/// the terrain scan and the write to the member's complex unit.
pub fn update_land_continents(world: &mut crate::World) {
    let mut member = world.units().chain_first;
    while let Some(u) = member.and_then(|id| world.units().get(id)) {
        let units = world.units();
        member = super::us_fill::tile_link(units, u).and_then(|link| units.id_of_handle(link.next as u64));
        let Some(complex) = u.unit.mComplexUnit else { continue };
        let Some(class) = units.get(complex).and_then(|cx| cx.unit.mUnitClass).and_then(|id| world.class(id)) else {
            continue;
        };
        if i64::from(class.fields.mDomains) & MOVEMENT_AIR != 0
            || matches!(
                i64::from(class.fields.mUnitType),
                UNIT_TYPE_SPACE_DOCK | UNIT_TYPE_SPACE_TURRET | UNIT_TYPE_ORBITAL_SPACE_STATION
            )
        {
            assign_planet(world, complex);
        }
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;

    pub struct Game;

    impl DockTerrain for &crate::World {
        fn dock_tile(&mut self, x: i32, y: i32) -> Option<DockTile> {
            let (kind, edge) = dock_tile(self.map()?, x, y)?;
            Some(DockTile { kind, edge, free_camera: self.shared.camera.free() })
        }
        fn land(&mut self, terrain: i64) -> bool {
            crate::astar::continent_grid::is_land(terrain as i32)
        }
        fn facing(&mut self, x: i32, y: i32) -> usize {
            crate::units::ucn_noted::dock_facing_in(self, x, y) as usize
        }
    }

    impl DockPlacement for &crate::World {
        fn can_place(&mut self, free_camera: bool, player: u64, tile: [i32; 2], point: [f32; 3]) -> bool {
            crate::units::uu_adapt::can_place_at(
                self,
                free_camera,
                (player, crate::unit_ids::EEUnitTypeID::kUnitTypeSpaceDock as i32),
                point,
                tile,
                false,
                0,
            )
        }
    }

    pub struct Cloak<'a>(pub &'a dyn crate::world::game_hooks::GameWorld);

    impl CkHost for Cloak<'_> {
        type Target = crate::units::uu_cases::Attachment;
        fn create_cloak(&mut self, unit: u64) -> (Self::Target, EffectCreated) {
            crate::units::step::UnitStep::for_owner(self.0, unit, |step| {
                Self::Target::reserve(step, crate::game_ids::EEGraphicEffectID::kGraphicEffectMarketTicketTape)
            })
        }
        fn set_cloak(&mut self, target: Self::Target, handle: u32) {
            target.commit(
                &mut crate::units::eu_more::Game::for_owner(self.0),
                crate::units::uc_body::UnitEdit::Cloaked(handle),
            );
        }
        fn release_cloak(&mut self, unit: u64) -> Option<Self::Target> {
            crate::units::step::UnitStep::for_owner(self.0, unit, |step| {
                let handle = step.world.units().get(step.key?)?.complex.mCloaked;
                if handle as i32 <= 0 {
                    return None;
                }
                step.world.destroy_effect(crate::world::effects::EffectHandle(handle));
                Some(Self::Target::capture(step.world, unit))
            })
        }
    }

    pub(crate) fn set_land_planet(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> Option<u16> {
        if unit == 0 {
            return None;
        }
        crate::units::step::UnitStep::for_owner(owner, unit, |step| assign_planet(step.world, step.key?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::effects::EffectHandle;
    use std::collections::BTreeMap;
    #[test]
    fn standalone_planet_assignment_uses_the_first_nearby_surface_region() {
        use crate::astar::{
            cm::{EeAStarCmRecord, EeAStarCmTable as Table},
            pm,
        };
        let mut world = crate::World::new();
        world.shared.clock.set_standalone_rate(2, 1.);
        let mut map = Box::new(crate::world::Map::new(1.));
        map.rts.mSize = 8;
        map.terrain.create_flat_mesh(4, 4);
        map.reserve_tiles(2);
        map.reset_grid(64);
        for (x, y, kind) in [(3, 4, TERRAIN_SPACE), (2, 3, 0)] {
            let (idx, _) = map.take_next_tile(0.).unwrap();
            map.set_grid_slot(x, y, Some(idx));
            map.tile_mut(x as i64, y as i64).unwrap().set_terrain_type(kind as i32);
        }
        map.terrain.set_is_space(3, 4, true);
        world.install_map(map);
        let (id, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let unit = world.units_mut().get_mut(id).unwrap();
        unit.rts.mTileX = 3;
        unit.rts.mTileY = 4;
        assert!(!planet_available(&world, [3, 4]));
        assert_eq!(assign_planet(&mut world, id), None);
        let (key, area) = world.areas_mut().alloc(Table::PathAreas);
        let rec = &mut world.areas_mut().path_area_mut(key).unwrap().rec;
        rec.id = 1;
        rec.surface_region = 17;
        rec.land_mass = 4;
        let (_, sub) = world.areas_mut().alloc(Table::PathSubSectors);
        let rec = &mut world.areas_mut().sub_mut(sub).unwrap().rec;
        rec.path_area_id = 1;
        rec.is_stale = false;
        let mut grid = EeAStarCmRecord::new();
        grid.width = 8;
        grid.height = 8;
        let mut ids = vec![0; 64];
        ids[2 * 8 + 3] = 1;
        grid.sub_sector_ids = Some(ids.into());
        grid.tables_mut().tables[Table::PathSubSectors as usize] = vec![0, sub];
        grid.tables_mut().tables[Table::PathAreas as usize] = vec![0, area];
        pm::install_standalone(&mut world, grid);
        assert!(planet_available(&world, [3, 4]));
        assert_eq!(assign_planet(&mut world, id), Some(17));
        assert_eq!(world.units().get(id).unwrap().complex.mPlanetID, 17);
        world.areas_mut().sub_mut(sub).unwrap().rec.is_stale = true;
        assert!(!planet_available(&world, [3, 4]));
        world.map_mut().unwrap().tile_mut(2, 3).unwrap().set_terrain_type(TERRAIN_SPACE as i32);
        assert!(planet_available(&world, [3, 4]));
        assert_eq!(assign_planet(&mut world, id), Some(0));
    }

    #[test]
    fn planet_scan_skips_ineligible_members_and_follows_the_tile_list() {
        use crate::ids::{ClassId, TileNodeHandle};
        use crate::world::{unit::RtsUnitLink, Unit, UnitClass};
        let mut world = crate::World::new();
        let class = ClassId::new(1);
        let mut air = UnitClass::new();
        air.fields.mDomains = MOVEMENT_AIR as u8;
        world.unit_classes_mut().insert(class, air);
        let mut make = |air: bool| {
            let (id, handle) = world.units_mut().insert(Box::new(Unit::new(true)), true);
            let u = world.units_mut().get_mut(id).unwrap();
            u.rts.mTileNode = TileNodeHandle::from_u64(id.to_raw());
            u.tile_node = Some(RtsUnitLink { prev: 0, next: 0 });
            u.unit.mComplexUnit = Some(id);
            u.unit.mUnitClass = air.then_some(class);
            (id, handle)
        };
        let (walk, _) = make(false);
        let (first, a) = make(true);
        let (second, b) = make(true);
        world.units_mut().get_mut(first).unwrap().complex.mPlanetID = 4;
        world.units_mut().get_mut(walk).unwrap().complex.mPlanetID = 8;
        update_land_continents(&mut world);
        assert_eq!(world.units().get(first).unwrap().complex.mPlanetID, 4);
        world.units_mut().chain_first = Some(walk);
        world.units_mut().get_mut(walk).unwrap().tile_node.as_mut().unwrap().next = a as usize;
        world.units_mut().get_mut(first).unwrap().tile_node.as_mut().unwrap().next = b as usize;
        update_land_continents(&mut world);
        assert_eq!(world.units().get(walk).unwrap().complex.mPlanetID, 8);
        assert_eq!(world.units().get(first).unwrap().complex.mPlanetID, 1);
        assert_eq!(world.units().get(second).unwrap().complex.mPlanetID, 1);
    }

    #[test]
    fn a_single_assignment_rejects_a_reused_slot() {
        let mut world = crate::World::new();
        let (old, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        assert_eq!(assign_planet(&mut world, old), Some(1));
        assert_eq!(world.units().get(old).unwrap().complex.mPlanetID, 1);
        world.units_mut().remove(old);
        let (new, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        world.units_mut().get_mut(new).unwrap().complex.mPlanetID = 9;
        assert_eq!(assign_planet(&mut world, old), None);
        assert_eq!(world.units().get(new).unwrap().complex.mPlanetID, 9);
    }

    #[derive(Default)]
    struct Mock {
        erase_next: bool,
        tiles: BTreeMap<(i64, i64), i64>,
        facing: usize,
        placed: Vec<(u64, [i32; 2], [f32; 3])>,
        cloak: u32,
        created: EffectCreated,
        destroyed: Vec<(u64, u32)>,
    }
    impl DockTerrain for Mock {
        fn dock_tile(&mut self, x: i32, y: i32) -> Option<DockTile> {
            self.tiles.get(&(x.into(), y.into())).map(|&kind| DockTile { kind, edge: false, free_camera: false })
        }
        fn land(&mut self, t: i64) -> bool {
            t == 1
        }
        fn facing(&mut self, _: i32, _: i32) -> usize {
            self.facing
        }
    }
    impl DockPlacement for Mock {
        fn can_place(&mut self, free_camera: bool, player: u64, tile: [i32; 2], point: [f32; 3]) -> bool {
            assert!(!free_camera);
            self.placed.push((player, tile, point));
            if self.erase_next {
                self.tiles.remove(&(4, 5));
            }
            true
        }
    }

    impl CkHost for Mock {
        type Target = u64;
        fn create_cloak(&mut self, unit: u64) -> (u64, EffectCreated) {
            (unit, self.created)
        }
        fn set_cloak(&mut self, _: u64, handle: u32) {
            self.cloak = handle
        }
        fn release_cloak(&mut self, unit: u64) -> Option<Self::Target> {
            if self.cloak as i32 <= 0 {
                return None;
            }
            self.destroyed.push((unit, self.cloak));
            Some(unit)
        }
    }
    fn grid(f: impl Fn(i64, i64) -> i64) -> Mock {
        let mut m = Mock::default();
        for x in 0..20 {
            for y in 0..20 {
                m.tiles.insert((x, y), f(x, y));
            }
        }
        m
    }

    #[test]
    fn a_dock_with_one_space_tile_faces_it() {
        // the 2 x 2 at (5, 5) is tiles 4..5 x 4..5; (5, 5) is space (index 3)
        let mut h = grid(|x, y| if (x, y) == (5, 5) { TERRAIN_SPACE } else { 1 });
        assert_eq!(space_dock_yaw(&mut h, 5, 5), -0.78539819);
    }

    #[test]
    fn a_dock_with_two_space_tiles_takes_a_wall_rotation() {
        // tiles (4, 4) (4, 5) land, (5, 4) (5, 5) space: kinds [land, land, space, space] -> piece 2
        let mut h = grid(|x, _| if x == 5 { TERRAIN_SPACE } else { 1 });
        assert_eq!(space_dock_yaw(&mut h, 5, 5), WALL_ROTATIONS[2]);
    }

    #[test]
    fn a_dock_on_land_asks_the_facing() {
        let mut h = grid(|_, _| 1);
        h.facing = 3;
        assert_eq!(space_dock_yaw(&mut h, 5, 5), WALL_ROTATIONS[3]);
    }

    #[test]
    fn tiles_around_count_land_or_space() {
        let mut h = grid(|x, _| if x < 5 { 1 } else { TERRAIN_SPACE });
        assert_eq!(count_tiles_around(&mut h, 5, 5, true), 3);
        assert_eq!(count_tiles_around(&mut h, 5, 5, false), 6);
        assert_eq!(count_tiles_around(&mut h, 50, 5, true), 0);
    }

    #[test]
    fn dock_scan_rechecks_the_next_tile_after_each_placement() {
        let mut h = grid(|x, _| if x == 5 { TERRAIN_SPACE } else { 1 });
        h.erase_next = true;
        assert!(!space_dock_site_open(&mut h, 5, 5, 9));
        assert_eq!(h.placed, [(9, [4, 4], [5., 5., 0.])]);
    }

    #[test]
    fn a_site_needs_land_on_its_border() {
        // all space: no blocking border tile
        let mut h = grid(|_, _| TERRAIN_SPACE);
        assert!(!space_dock_site_open(&mut h, 5, 5, 9));
        // inner (4..5, 4..5) one land tile, the border land, the rest space
        let mut h = grid(|x, y| {
            let border =
                (3..=6).contains(&x) && (3..=6).contains(&y) && !((4..=5).contains(&x) && (4..=5).contains(&y));
            if border || (x, y) == (4, 4) {
                1
            } else {
                TERRAIN_SPACE
            }
        });
        // a space inner tile's 3 x 3 has at least five land tiles
        assert!(space_dock_site_open(&mut h, 5, 5, 9));
        assert_eq!(h.placed.iter().map(|(_, tile, _)| *tile).collect::<Vec<_>>(), [[4, 4], [4, 5], [5, 4], [5, 5]]);
        assert_eq!(h.placed[0], (9, [4, 4], [5., 5., 0.]));
    }

    #[test]
    fn an_enemy_sees_a_cloaked_unit_dimmed() {
        let state = Appearance { cloakable: true, cloaked: true, opacity: 0.8, rot: None, enemy: true };
        let mut opacity = 0.0f32;
        assert!(state.apply(true, &mut opacity, || false));
        let range = CLOAKED_FULL_OPACITY - CLOAKED_OPACITY;
        assert_eq!(opacity, ((0.8f32 - 0.6) / range * 0.6).clamp(0.0, 0.6));
    }

    #[test]
    fn borrowed_appearance_preserves_the_early_out_for_an_uncloaked_unit() {
        let mut w = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (id, _) = w.units_mut().insert(unit, true);
        let mut opacity = 0.35;
        let appearance = Appearance::read(&w, crate::world::UnitView::from_world_id(&w, id).unwrap(), true);
        assert!(appearance.apply(true, &mut opacity, || panic!("camera must not be polled")));
        assert_eq!(opacity, 0.35);
    }

    #[test]
    fn a_translucent_uncloaked_unit_is_left_alone() {
        let state = Appearance::default();
        let mut opacity = 0.75f32;
        assert!(state.apply(true, &mut opacity, || false));
        assert_eq!(opacity, 0.75f32);
    }

    #[test]
    fn the_land_continent_is_searched_in_rings() {
        let mut h = grid(|x, y| if (x, y) == (7, 5) { 1 } else { TERRAIN_SPACE });
        assert_eq!(
            LandQuery::search(true, [5, 5], |x, y| h.dock_tile(x, y).map(|t| (t.kind, t.edge))),
            LandQuery::Region(7, 5)
        );
        let mut count = 0;
        let none = LandQuery::search(true, [5, 5], |_, _| {
            count += 1;
            Some((1, true))
        });
        assert_eq!(none, LandQuery::Fixed(0));
        assert_eq!(count, 49);
        assert_eq!(LandQuery::search(false, [5, 5], |_, _| panic!("ordinary map")), LandQuery::Fixed(1));
        let first = LandQuery::search(true, [5, 5], |x, y| (x != 5 || y != 5).then_some((1, false)));
        assert_eq!(first, LandQuery::Region(4, 4));
    }
    #[test]
    fn cloak_replacement_uses_the_result_even_when_the_handle_disagrees() {
        let mut h =
            Mock { cloak: 5, created: EffectCreated { result: 10, handle: EffectHandle(8) }, ..Default::default() };
        add_cloak_effect(&mut h, 1);
        assert_eq!(h.cloak, 5);
        h.created = EffectCreated { result: 0, handle: EffectHandle::NONE };
        add_cloak_effect(&mut h, 1);
        assert_eq!(h.cloak, 0);
        remove_cloak_effect(&mut h, 1);
        assert!(h.destroyed.is_empty());
    }
    #[test]
    fn cloak_removal_keeps_the_owner_and_ignores_negative_handles() {
        let mut h = Mock { cloak: u32::MAX, ..Default::default() };
        remove_cloak_effect(&mut h, 35);
        assert_eq!(h.cloak, u32::MAX);
        h.cloak = 8;
        remove_cloak_effect(&mut h, 42);
        assert_eq!(h.destroyed, [(42, 8)]);
        assert_eq!(h.cloak, 0);
    }
    #[test]
    fn the_cloak_effect_is_kept_and_removed() {
        let mut h = Mock { created: EffectCreated { result: 0, handle: EffectHandle(5) }, ..Default::default() };
        add_cloak_effect(&mut h, 1);
        assert_eq!(h.cloak, 5);
        h.created = EffectCreated { result: 10, handle: EffectHandle::NONE };
        add_cloak_effect(&mut h, 1);
        assert_eq!(h.cloak, 5);
        remove_cloak_effect(&mut h, 1);
        remove_cloak_effect(&mut h, 1);
        assert_eq!(h.destroyed, [(1, 5)]);
        assert_eq!(h.cloak, 0);
    }
}
