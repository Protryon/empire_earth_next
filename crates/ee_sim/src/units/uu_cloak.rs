//! Unit visibility, attached cloak effects, space dock placement and planet assignment.

// the original's float literals and its clamp chain are kept as written
#![allow(clippy::unnecessary_cast, clippy::excessive_precision, clippy::approx_constant, clippy::manual_clamp)]

use crate::world::effects::EffectCreated;

const TERRAIN_SPACE: i64 = 12;
#[cfg(not(test))]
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

pub trait CkHost {
    fn appearance(&mut self, unit: u64, translucent: bool) -> Appearance;
    fn free_camera(&mut self) -> bool;
    fn dock_tile(&mut self, x: i32, y: i32) -> Option<(i64, bool)>;
    fn terrain(&mut self, x: i32, y: i32) -> Option<i64> {
        self.dock_tile(x, y).map(|(kind, _)| kind)
    }
    fn land(&mut self, terrain: i64) -> bool;
    fn can_place(&mut self, player: u64, tile: [i32; 2], point: [f32; 3]) -> bool;
    fn facing(&mut self, x: i32, y: i32) -> usize;
    fn create_cloak(&mut self, unit: u64) -> EffectCreated;
    fn set_cloak(&mut self, unit: u64, handle: u32);
    fn cloak(&mut self, unit: u64) -> u32;
    fn destroy(&mut self, handle: u32);
    fn space_map(&mut self) -> bool;
    fn tile(&mut self, unit: u64) -> [i32; 2];
    fn continent(&mut self, x: i32, y: i32) -> u16;
}

/// `(long)` of a small float: a truncation
fn trunc(v: f32) -> i32 {
    v as i32
}

/// `Fn23CEE2(unit, translucent, opacity)`: whether the unit is drawn translucent; writes its opacity to
/// `opacity`: the rotting fade, or its cloak opacity (dimmed and clamped for an enemy viewer). A translucent unit
/// that is not cloaked is left as it is.
pub fn translucent<H: CkHost + ?Sized>(h: &mut H, unit: u64, translucent: bool, opacity: &mut f32) -> bool {
    let mut result = translucent;
    let state = h.appearance(unit, translucent);
    if translucent && !(state.cloakable && state.cloaked) {
        return result;
    }
    if let Some(rot) = state.rot {
        *opacity = rot;
    } else if !state.cloakable || h.free_camera() {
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

/// `EEGetSpaceDockYaw(x, y, size)`: a space dock's yaw from which of the 2 x 2 tiles at (x, y) are space (one or
/// two space tiles), else the dock facing's.
pub fn space_dock_yaw<H: CkHost + ?Sized>(h: &mut H, x: i32, y: i32) -> f32 {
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
pub fn count_tiles_around<H: CkHost + ?Sized>(h: &mut H, x: i32, y: i32, any: bool) -> u16 {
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
pub fn space_dock_site_open<H: CkHost + ?Sized>(h: &mut H, x: i32, y: i32, player: u64) -> bool {
    let mut ok = true;
    let mut blocking: i32 = 0;
    let mut inner = 0u16;
    let left = trunc(x as f32 - 1.5);
    let bottom = trunc(y as f32 - 1.5);
    let right = trunc(x as f32 + 1.5);
    let top = trunc(y as f32 + 1.5);
    let point = [x as f32, y as f32, 0.0];
    let mut tx = left;
    while tx <= right && ok {
        let mut ty = bottom;
        while ty <= top && ok {
            let t = h.dock_tile(tx, ty);
            if tx == left || ty == bottom || tx == right || ty == top {
                match t {
                    Some((kind, false)) => {
                        if h.land(kind) {
                            blocking += 1;
                        }
                    }
                    _ => ok = false,
                }
            } else {
                let placeable = match t {
                    Some((t, _)) => {
                        let p = h.can_place(player, [tx, ty], point);
                        if h.land(t) {
                            inner = inner.wrapping_add(1);
                        }
                        p
                    }
                    None => false,
                };
                if !placeable {
                    ok = false;
                }
            }
            ty += 1;
        }
        tx += 1;
    }
    if ok {
        if inner == 3 {
            let mut found = false;
            let mut fx = left + 1;
            let mut fy = bottom + 1;
            while fx < right && !found {
                fy = bottom + 1;
                while fy < top && !found {
                    if h.terrain(fx, fy) == Some(TERRAIN_SPACE) {
                        found = true;
                    }
                    fy += 1;
                }
                fx += 1;
            }
            if count_tiles_around(h, fx - 1, fy - 1, false) < 5 {
                ok = false;
            }
        } else if inner == 2 {
            // two blocking tiles inside: accepted as is
        } else if inner == 1 {
            let mut most = 0u16;
            for cx in left + 1..right {
                for cy in bottom + 1..top {
                    if h.terrain(cx, cy) != Some(TERRAIN_SPACE) {
                        continue;
                    }
                    let n = count_tiles_around(h, cx, cy, true);
                    if n > most {
                        most = n;
                    }
                }
            }
            if most < 5 {
                ok = false;
            }
        } else {
            ok = false;
        }
    }
    if blocking < 2 {
        ok = false;
    }
    ok
}

/// `EEAddCloakEffect(unit)`: the cloaking effect attached to the unit, its handle kept in the complex unit.
pub fn add_cloak_effect<H: CkHost + ?Sized>(h: &mut H, unit: u64) {
    let created = h.create_cloak(unit);
    if created.result == 0 {
        h.set_cloak(unit, created.handle.0)
    }
}

pub fn remove_cloak_effect<H: CkHost + ?Sized>(h: &mut H, unit: u64) {
    let handle = h.cloak(unit);
    if handle as i32 > 0 {
        h.destroy(handle);
        h.set_cloak(unit, 0);
    }
}

fn land_at<H: CkHost + ?Sized>(h: &mut H, x: i32, y: i32) -> bool {
    match h.dock_tile(x, y) {
        Some((t, edge)) => t != TERRAIN_SPACE && !edge,
        None => false,
    }
}

/// `EEGetLandContinentOf(unit)`: the planet under the unit or nearest it within 6 tiles; 1 on a non-space map, 0
/// when none.
pub fn land_continent_of<H: CkHost + ?Sized>(h: &mut H, unit: u64) -> u16 {
    if !h.space_map() {
        return 1;
    }
    let [ux, uy] = h.tile(unit);
    let (mut x, mut y) = (ux, uy);
    let mut found = land_at(h, x, y);
    let mut step = 1;
    while step <= 6 && !found {
        let mut i = -1;
        while i <= 1 && !found {
            let mut j = -1;
            while j <= 1 && !found {
                if !(i == 0 && j == 0) {
                    x = i * step + ux;
                    y = j * step + uy;
                    if land_at(h, x, y) {
                        found = true;
                    }
                }
                j += 1;
            }
            i += 1;
        }
        step += 1;
    }
    if found {
        h.continent(x, y)
    } else {
        0
    }
}

/// Both the list member and its complex unit may be replaced while the
/// terrain query runs. Resume on the live link of the original member only.
#[derive(Clone, Copy)]
struct PlanetTarget {
    member: crate::ids::UnitId,
    complex: crate::ids::UnitId,
    member_handle: u64,
    complex_handle: u64,
}

impl PlanetTarget {
    fn resolve(world: &crate::World, member: crate::ids::UnitId, u: &crate::world::Unit) -> Option<Self> {
        let complex = u.unit.mComplexUnit?;
        let cx = world.units().get(complex)?;
        let class = &world.class(cx.unit.mUnitClass?)?.fields;
        let updates = i64::from(class.mDomains) & MOVEMENT_AIR != 0
            || matches!(
                i64::from(class.mUnitType),
                UNIT_TYPE_SPACE_DOCK | UNIT_TYPE_SPACE_TURRET | UNIT_TYPE_ORBITAL_SPACE_STATION
            );
        updates.then_some(Self { member, complex, member_handle: u.as_handle(), complex_handle: cx.as_handle() })
    }
}

impl super::step::UnitStep<'_> {
    /// Apply the prior result and walk over ineligible units in the same
    /// borrow. Each terrain query runs outside it and can change the chain.
    fn next_planet_target(self, result: Option<(PlanetTarget, u16)>) -> Option<PlanetTarget> {
        if let Some((target, planet)) = result {
            if let Some(unit) = self.world.units_mut().get_mut(target.complex) {
                unit.complex.mPlanetID = planet;
            }
            if self.key != Some(target.member) {
                return None;
            }
        }
        let units = self.world.units();
        let next = |u: &crate::world::Unit| units.id_of_handle(super::us_fill::tile_link(units, u)?.next as u64);
        let mut member = self.key?;
        if result.is_some() {
            member = next(units.get(member)?)?;
        }
        loop {
            let u = units.get(member)?;
            if let Some(target) = PlanetTarget::resolve(self.world, member, u) {
                return Some(target);
            }
            member = next(u)?;
        }
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::{host_fwd, rec};
    pub struct Game;

    impl CkHost for Game {
        fn appearance(&mut self, unit: u64, translucent: bool) -> Appearance {
            crate::world::game_hooks::with_world(|w| {
                let Some(u) = rec::unit_in(w, unit) else { return Appearance::default() };
                let mut state = Appearance {
                    cloakable: u.complex.mIsCloakable,
                    cloaked: u.complex.mIsCloaked,
                    opacity: u.complex.mOpacity,
                    ..Default::default()
                };
                if translucent && !(state.cloakable && state.cloaked) {
                    return state;
                }
                if crate::world::UnitView::from_world_handle(w, unit)
                    .is_some_and(|view| i64::from(view.command_type()) == ACTION_UNIT_ROTTING)
                {
                    let time = u.unit.mUnitClass.and_then(|id| w.class(id)).map_or(0, |cls| cls.fields.mRottingTime);
                    state.rot = Some(if time == 0 {
                        0.0
                    } else {
                        u.unit
                            .mComplexUnit
                            .and_then(|id| w.units().get(id))
                            .map_or(0.0, |cx| cx.complex.mRottingAwayTime as f32 / time as f32)
                    });
                } else if state.cloakable {
                    if let Some(viewer) =
                        crate::world::WorldView::from_world(w).and_then(|v| v.current_player()).map(|p| p.handle())
                    {
                        state.enemy = viewer != rec::player_handle_in(w, u.rts.mPlayer)
                            && crate::units::cu_records::Query::StanceToward(viewer).get(w, unit) != 0
                            && !w
                                .player_id_of_addr(viewer as usize)
                                .and_then(|id| w.player(id))
                                .is_some_and(|p| p.rts.mObserverMode);
                    }
                }
                state
            })
        }
        fn free_camera(&mut self) -> bool {
            host_fwd::free_camera()
        }
        fn dock_tile(&mut self, x: i32, y: i32) -> Option<(i64, bool)> {
            rec::MapSource::Active(0)
                .read(|m| {
                    let kind = m.tile(i64::from(x as u32), i64::from(y as u32))?.terrain_type();
                    (kind >= 0).then(|| (i64::from(kind), crate::terrain::ground::is_edge_tile(&m.rts, x, y)))
                })
                .flatten()
        }
        fn land(&mut self, terrain: i64) -> bool {
            crate::astar::continent_grid::is_land(terrain as i32)
        }
        fn can_place(&mut self, player: u64, tile: [i32; 2], point: [f32; 3]) -> bool {
            crate::units::uu_adapt::can_place_at(
                self.free_camera(),
                (player, crate::unit_ids::EEUnitTypeID::kUnitTypeSpaceDock as i32),
                point,
                tile,
                false,
                0,
            )
        }
        fn facing(&mut self, x: i32, y: i32) -> usize {
            crate::units::ucn_noted::dock_facing(x, y) as usize
        }
        fn create_cloak(&mut self, unit: u64) -> EffectCreated {
            let effect =
                host_fwd::graphic_effect(crate::game_ids::EEGraphicEffectID::kGraphicEffectMarketTicketTape as u32);
            host_fwd::create_unit_effect(unit, effect, false)
        }
        fn set_cloak(&mut self, unit: u64, handle: u32) {
            rec::with_unit_mut(unit, |u| u.complex.mCloaked = handle);
        }
        fn cloak(&mut self, unit: u64) -> u32 {
            rec::with_unit(unit, |u| u.complex.mCloaked).unwrap_or(0)
        }
        fn destroy(&mut self, handle: u32) {
            host_fwd::destroy_effect(handle);
        }
        fn space_map(&mut self) -> bool {
            host_fwd::is_space_map()
        }
        fn tile(&mut self, unit: u64) -> [i32; 2] {
            rec::with_unit(unit, |u| [u.rts.mTileX, u.rts.mTileY]).unwrap_or_default()
        }
        fn continent(&mut self, x: i32, y: i32) -> u16 {
            host_fwd::cm().region_id(x, y, crate::astar::cm_unit::PATH_NON_SPACE) as u16
        }
    }

    pub fn translucent_of(unit: u64, is_translucent: bool, opacity: &mut f32) -> bool {
        translucent(&mut Game, unit, is_translucent, opacity)
    }

    /// Update the planet of every air unit, space dock, space turret and orbital station.
    pub fn update_land_continents() {
        let mut unit = crate::world::game_hooks::world_units_first();
        let mut result = None;
        while unit != 0 {
            let Some(target) = crate::units::step::UnitStep::live(unit, |step| step.next_planet_target(result)) else {
                break;
            };
            let planet = land_continent_of(&mut Game, target.complex_handle);
            result = Some((target, planet));
            unit = target.member_handle;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::effects::EffectHandle;
    use std::collections::BTreeMap;
    #[test]
    fn planet_scan_skips_other_units_resumes_at_live_successor_and_ignores_retired_targets() {
        use crate::ids::{ClassId, TileNodeHandle};
        use crate::units::step::UnitStep;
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
        let (walk, start) = make(false);
        let (first, a) = make(true);
        let (second, b) = make(true);
        world.units_mut().get_mut(walk).unwrap().tile_node.as_mut().unwrap().next = a as usize;
        let job = UnitStep::new(&mut world, start, false).next_planet_target(None).unwrap();
        assert_eq!((job.member_handle, job.complex_handle), (a, a));
        world.units_mut().get_mut(first).unwrap().tile_node.as_mut().unwrap().next = b as usize;
        let job = UnitStep::new(&mut world, a, false).next_planet_target(Some((job, 4))).unwrap();
        assert_eq!(world.units().get(first).unwrap().complex.mPlanetID, 4);
        assert_eq!(job.member_handle, b);
        world.units_mut().remove(second);
        let (new, replacement) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        world.units_mut().get_mut(new).unwrap().complex.mPlanetID = 7;
        assert!(UnitStep::new(&mut world, replacement, false).next_planet_target(Some((job, 6))).is_none());
        assert_eq!(world.units().get(new).unwrap().complex.mPlanetID, 7);
    }

    #[derive(Default)]
    struct Mock {
        tiles: BTreeMap<(i64, i64), i64>,
        appearance: Appearance,
        facing: usize,
        placed: Vec<(u64, [i32; 2], [f32; 3])>,
        cloak: u32,
        created: EffectCreated,
        destroyed: Vec<u32>,
        space: bool,
        asked: Option<[i32; 2]>,
    }
    impl CkHost for Mock {
        fn appearance(&mut self, _: u64, _: bool) -> Appearance {
            self.appearance
        }
        fn free_camera(&mut self) -> bool {
            false
        }
        fn dock_tile(&mut self, x: i32, y: i32) -> Option<(i64, bool)> {
            self.tiles.get(&(x.into(), y.into())).map(|&kind| (kind, false))
        }
        fn land(&mut self, t: i64) -> bool {
            t == 1
        }
        fn can_place(&mut self, player: u64, tile: [i32; 2], point: [f32; 3]) -> bool {
            self.placed.push((player, tile, point));
            true
        }
        fn facing(&mut self, _: i32, _: i32) -> usize {
            self.facing
        }
        fn create_cloak(&mut self, _: u64) -> EffectCreated {
            self.created
        }
        fn set_cloak(&mut self, _: u64, handle: u32) {
            self.cloak = handle
        }
        fn cloak(&mut self, _: u64) -> u32 {
            self.cloak
        }
        fn destroy(&mut self, handle: u32) {
            self.destroyed.push(handle)
        }
        fn space_map(&mut self) -> bool {
            self.space
        }
        fn tile(&mut self, _: u64) -> [i32; 2] {
            [5, 5]
        }
        fn continent(&mut self, x: i32, y: i32) -> u16 {
            self.asked = Some([x, y]);
            4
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
        assert_eq!(h.placed.len(), 4);
        assert_eq!(h.placed[0], (9, [4, 4], [5., 5., 0.]));
    }

    #[test]
    fn an_enemy_sees_a_cloaked_unit_dimmed() {
        let mut h = Mock {
            appearance: Appearance { cloakable: true, cloaked: true, opacity: 0.8, rot: None, enemy: true },
            ..Default::default()
        };
        let mut opacity = 0.0f32;
        assert!(translucent(&mut h, 1, true, &mut opacity));
        let range = CLOAKED_FULL_OPACITY - CLOAKED_OPACITY;
        assert_eq!(opacity, ((0.8f32 - 0.6) / range * 0.6).clamp(0.0, 0.6));
    }

    #[test]
    fn a_translucent_uncloaked_unit_is_left_alone() {
        let mut h = Mock::default();
        let mut opacity = 0.75f32;
        assert!(translucent(&mut h, 1, true, &mut opacity));
        assert_eq!(opacity, 0.75f32);
    }

    #[test]
    fn the_land_continent_is_searched_in_rings() {
        let mut h = grid(|x, y| if (x, y) == (7, 5) { 1 } else { TERRAIN_SPACE });
        h.space = true;
        assert_eq!(land_continent_of(&mut h, 1), 4);
        assert_eq!(h.asked, Some([7, 5]));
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
    fn the_cloak_effect_is_kept_and_removed() {
        let mut h = Mock { created: EffectCreated { result: 0, handle: EffectHandle(5) }, ..Default::default() };
        add_cloak_effect(&mut h, 1);
        assert_eq!(h.cloak, 5);
        h.created = EffectCreated { result: 10, handle: EffectHandle::NONE };
        add_cloak_effect(&mut h, 1);
        assert_eq!(h.cloak, 5);
        remove_cloak_effect(&mut h, 1);
        remove_cloak_effect(&mut h, 1);
        assert_eq!(h.destroyed, [5]);
        assert_eq!(h.cloak, 0);
    }
}
