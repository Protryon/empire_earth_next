//! Where a unit can go: its continent, the tiles in reach, the nearest town.

use super::*;

/// `IsPassableBy(other)`: whether a unit may pass this gate (closed and locked rules, the Trojan horse) or tile
/// blocker.
pub(in crate::units) fn is_passable_by(
    world: &crate::World,
    unit: &crate::world::Unit,
    class: Option<&crate::world::UnitClass>,
    other: Option<UnitHandle>,
) -> bool {
    let Some(class) = class else { return true };
    if unit.unit.hit_points <= 0 {
        return true;
    }
    if class.fields.category != EEUnitCategory::kUnitCategoryGate {
        return !class.fields.blocks_tile || unit.complex.is_foundation;
    }
    let mut carrier = unit;
    while let Some(previous) = carrier.complex.previous_part.and_then(|id| world.units().get(id)) {
        carrier = previous;
    }
    if carrier.complex.is_disabled && !carrier.complex.is_in_a_spell() {
        return false;
    }
    let handle = unit.key();
    if super::super::uu_cases::View(world).gate_side_part(handle) {
        return false;
    }
    let command = crate::world::UnitView::from_world_handle(world, handle)
        .map_or(EEUnitActionID::kActionInvalid, |u| u.command_type());
    if command != EEUnitActionID::kActionClosed {
        return true;
    }
    if other.is_none() {
        return false;
    }
    if Query::Hostile(other).get(world, handle) != 0 {
        return super::super::cu_records::unit_type_in(Query::Class(ClassField::UnitType).get(world, other))
            == Some(known::unit::X04_TROJAN_HORSE);
    }
    !unit.complex.is_locked
}

/// Air reachability can assign a planet and perform path queries. All other
/// domains can be decided while the tile, class and map are still borrowed.
#[derive(Debug, PartialEq)]
pub(crate) enum Continent {
    Different(bool),
    Flight((i64, i64)),
}

impl Continent {
    pub(super) fn read(world: &crate::World, unit: Option<UnitHandle>, tile: (i64, i64)) -> Self {
        let domains = Domains::from_bits(Query::Class(ClassField::Domains).get(world, unit) as u8);
        if domains.has(Domains::AIR) {
            return Self::Flight(tile);
        }
        if domains.has(Domains::SPACE)
            || super::super::cu_records::unit_type_in(Query::Class(ClassField::UnitType).get(world, unit))
                == Some(known::unit::B_SPACE_TURRET)
            || !super::super::rec::MapSource::Order.select(world).is_some_and(|map| map.terrain.is_space_map())
        {
            return Self::Different(false);
        }
        // The standalone terrain may be installed before its planet graph.
        // Until then no separate surface has been identified.
        let Some(manager) = super::super::rec::order_terrain(world) else {
            assert!(world.standalone_match(), "live continent manager");
            return Self::Different(false);
        };
        let current = manager.unit_region_id_in(world, unit, PathRegion::Surface);
        let point = crate::astar::continent_grid::TilePoint { x: tile.0 as i32, y: tile.1 as i32 };
        Self::Different(current != manager.region_id_in(world, point, PathRegion::Surface))
    }
    pub(crate) fn target(world: &crate::World, unit: Option<UnitHandle>, other: Option<UnitHandle>) -> Self {
        let tile = (Query::TileX.get(world, other), Query::TileY.get(world, other));
        match Self::read(world, unit, tile) {
            Self::Different(true) => Self::Different(different_planet(world, unit, other)),
            result => result,
        }
    }
}

pub(crate) fn different_planet(world: &crate::World, unit: Option<UnitHandle>, other: Option<UnitHandle>) -> bool {
    let kind = super::super::cu_records::unit_type_in(Query::Class(ClassField::UnitType).get(world, other));
    if !matches!(
        kind,
        Some(known::unit::B_SPACE_DOCK | known::unit::B_SPACE_TURRET | known::unit::W_ORBITAL_SPACE_STATION)
    ) {
        return true;
    }
    let planet = Query::Planet.get(world, other);
    // Flight has already failed reachability. Only an identified home
    // planet can override it for a dock, turret or orbital station.
    let Some(manager) = super::super::rec::order_terrain(world) else {
        assert!(world.standalone_match(), "live continent manager");
        return true;
    };
    i64::from(manager.unit_region_id_in(world, unit, PathRegion::Surface)) != planet
}

#[cfg(test)]
pub enum PlanetDestination {
    Tile([i64; 2]),
    Planet(i64),
}

/// `IsOnOtherContinent(x, y)`: out of reach: unreachable for air, else on another planet of a space map.
#[cfg(test)]
pub fn is_on_other_continent<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    x: i64,
    y: i64,
    sim_world: &mut crate::World,
) -> bool {
    let s = &mut S { h, unit };
    if Domains::from_bits(s.h.read_record(s.unit, Query::Class(ClassField::Domains), sim_world) as u8).has(Domains::AIR)
    {
        return !s.h.can_get_to(s.unit, (x, y), sim_world);
    }
    s.h.is_space_map(s.unit, sim_world)
        && !Domains::from_bits(s.h.read_record(s.unit, Query::Class(ClassField::Domains), sim_world) as u8)
            .has(Domains::SPACE)
        && super::super::cu_records::unit_type_in(s.h.read_record(
            s.unit,
            Query::Class(ClassField::UnitType),
            sim_world,
        )) != Some(known::unit::B_SPACE_TURRET)
        && s.h.other_planet(s.unit, PlanetDestination::Tile([x, y]), sim_world)
}

/// `IsOnOtherContinentThan(other)`: whether another unit is on another continent (space docks and turrets by their
/// planet).
#[cfg(not(test))]
pub fn is_on_other_continent_than<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    ReachDestination::Unit(other).evaluate(h.world_owner(), unit, sim_world).1
}

#[cfg(test)]
pub fn is_on_other_continent_than<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    let x = h.read_peer(unit, other, Query::TileX, sim_world);
    let y = h.read_peer(unit, other, Query::TileY, sim_world);
    if !is_on_other_continent(h, unit, x, y, sim_world) {
        return false;
    }
    let s = &mut S { h, unit };
    let kind = s.h.read_peer(s.unit, other, Query::Class(ClassField::UnitType), sim_world);
    if matches!(
        super::super::cu_records::unit_type_in(kind),
        Some(known::unit::B_SPACE_DOCK | known::unit::B_SPACE_TURRET | known::unit::W_ORBITAL_SPACE_STATION)
    ) {
        let planet = s.h.read_peer(s.unit, other, Query::Planet, sim_world);
        return s.h.other_planet(s.unit, PlanetDestination::Planet(planet), sim_world);
    }
    true
}

/// Classify the reach test before any continent, attachment or ray query.
#[derive(Debug, PartialEq)]
pub(super) enum TileReach {
    Melee(bool),
    Ballistic([f32; 3]),
    Ranged { range: f32, distance_squared: f32 },
}

#[cfg(test)]
fn ballistic(mut read: impl FnMut(Query) -> i64) -> bool {
    let projectile = read(Query::ProjectileClass) as u64;
    projectile != 0
        && matches!(
            EEUnitCategory::from_id(read(Query::SelectedClass(
                crate::ids::UnitClassHandle::from_u64(projectile),
                ClassField::Category
            )) as u32),
            Some(EEUnitCategory::kUnitCategoryProjectile | EEUnitCategory::kUnitCategoryBomb)
        )
}

impl TileReach {
    pub(super) fn plan(self, continent: impl FnOnce() -> Continent) -> (Self, Continent) {
        let check = match self {
            Self::Melee(_) => Continent::Different(false),
            Self::Ranged { range, distance_squared } if distance_squared > range * range => Continent::Different(true),
            _ => continent(),
        };
        (self, check)
    }

    pub(super) fn read(source: &super::super::unit_queries::Target<'_>, [x, y]: [i64; 2]) -> Self {
        let world = source.world;
        let unit = source.unit();
        let class = unit.and_then(|u| world.class(u.unit.unit_class?));
        if let (Some(actor), Some(melee)) = (unit, class.filter(|c| c.fields.is_melee)) {
            return Self::Melee(next_to_tile(world, actor.rts.tile_or_far(), melee.fields.tile_size, [x, y]));
        }
        let (x, y) = (x as i32, y as i32);
        let projectile = class.and_then(|c| world.class(c.links.projectile_class?));
        if projectile.is_some_and(|c| {
            matches!(c.fields.category, EEUnitCategory::kUnitCategoryProjectile | EEUnitCategory::kUnitCategoryBomb)
        }) {
            let point = world
                .map()
                .and_then(|m| m.tile(i64::from(x as u32), i64::from(y as u32)))
                .map_or([0.; 3], |tile| [x as f32, y as f32, tile.height()]);
            return Self::Ballistic(point);
        }
        let range = source.stats().map_or(0., |stats| stats.range);
        let from = super::super::unit_geom::physical_xy(unit);
        Self::Ranged { range, distance_squared: super::super::u12a_small::distance_squared_to_tile(from, x, y) }
    }
    #[cfg(test)]
    pub(super) fn recorded(
        h: &mut (impl CuHost + ?Sized),
        unit: Option<UnitHandle>,
        [x, y]: [i64; 2],
        sim_world: &mut crate::World,
    ) -> Self {
        use super::super::cu_records::Trace;
        if h.read_record(unit, Query::Class(ClassField::IsMelee), sim_world) != 0 {
            return Self::Melee(is_next_to_tile(h, unit, x, y, sim_world));
        }
        if ballistic(|q| h.read_record(unit, q, sim_world)) {
            let mut to = [0.; 4];
            h.record(Trace::TileDestination, None, 0, x, y, &mut to, sim_world);
            return Self::Ballistic([to[0], to[1], to[2]]);
        }
        let range = h.read_record(unit, FloatField::Range, sim_world);
        let distance_squared =
            f32::from_bits(h.record(Trace::DistanceSquaredToTile, unit, 0, x, y, &mut [0.; 4], sim_world) as u32);
        Self::Ranged { range, distance_squared }
    }
}

#[cfg(not(test))]
enum ReachDestination {
    Unit(Option<UnitHandle>),
    Tile([i64; 2]),
}

#[cfg(not(test))]
impl ReachDestination {
    /// Classify under a read and promote only flight to a write. Continent
    /// queries can assign a planet, so compare the destination afterward.
    fn evaluate(
        self,
        _owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> (Option<TileReach>, bool) {
        use std::ops::ControlFlow::{Break, Continue};
        sim_world.prepare_update(|world| {
            let (reach, continent) = match self {
                Self::Unit(other) => (None, Continent::target(world, unit, other)),
                Self::Tile(tile) => {
                    let actor = super::super::unit_queries::UnitQueries { unit, class: None }.resolve(world);
                    let (reach, continent) =
                        TileReach::read(&actor, tile).plan(|| Continent::read(world, unit, tile.into()));
                    (Some(reach), continent)
                }
            };
            match continent {
                Continent::Different(result) => Break((reach, result)),
                Continent::Flight((x, y)) => Continue(move |world: &mut crate::World| {
                    let reachable = crate::astar::cm_unit::can_get_to_in(world, unit, (x as i32, y as i32));
                    let different = !reachable
                        && match self {
                            Self::Unit(other) => different_planet(world, unit, other),
                            Self::Tile(_) => true,
                        };
                    (reach, different)
                }),
            }
        })
    }
}

/// Keep the source position live until the attachment callback has finished.
pub fn can_reach_tile<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    x: i64,
    y: i64,
    sim_world: &mut crate::World,
) -> bool {
    #[cfg(not(test))]
    let (reach, different) = {
        let (reach, different) = ReachDestination::Tile([x, y]).evaluate(h.world_owner(), unit, sim_world);
        (reach.expect("tile reach was sampled"), different)
    };
    #[cfg(test)]
    let (reach, different) = {
        let (reach, continent) = TileReach::recorded(h, unit, [x, y], sim_world)
            .plan(|| Continent::Different(is_on_other_continent(h, unit, x, y, sim_world)));
        let different = match continent {
            Continent::Different(result) => result,
            Continent::Flight(tile) => !h.can_get_to(unit, tile, sim_world),
        };
        (reach, different)
    };
    if different {
        return false;
    }
    match reach {
        TileReach::Melee(adjacent) => adjacent,
        TileReach::Ranged { .. } => true,
        TileReach::Ballistic(to) => {
            h.approach_attach(unit, sim_world);
            h.ballistic_pitch(unit, to, sim_world)
                && (h.read_record(unit, Query::FiresOverWalls, sim_world) != 0
                    || !h.line_blocked(unit, x, y, sim_world))
        }
    }
}

/// `FindAreaTile(land, range)`: the unit's (or its container's) tile, or for a large unit not on a continent of the
/// wanted kind the first tile around it on one. (x, y).
#[cfg(test)]
pub fn find_area_tile<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    land: bool,
    range: i64,
    sim_world: &mut crate::World,
) -> (i64, i64) {
    let s = &mut S { h, unit };
    let mut u = s.h.read_record(s.unit, LinkedUnit::Container, sim_world);
    if u.is_none() {
        u = unit;
    }
    let continent = s.h.continent_at(s.unit, u, sim_world);
    let size = s.h.read_peer(s.unit, u, Query::Class(ClassField::TileSize), sim_world);
    let mut result =
        (s.h.read_peer(s.unit, u, Query::TileX, sim_world), s.h.read_peer(s.unit, u, Query::TileY, sim_world));
    let flag = u8::from(land);
    if size > 1 && (continent == 0 || s.h.continent_category(s.unit, continent, sim_world) != flag) {
        let end_x = s.h.read_record(s.unit, Query::TileX, sim_world) + size + range;
        let end_y = s.h.read_record(s.unit, Query::TileY, sim_world) + size + range;
        let mut x = s.h.read_record(s.unit, Query::TileX, sim_world) - range;
        while x < end_x {
            let mut y = s.h.read_record(s.unit, Query::TileY, sim_world) - range;
            while y < end_y {
                // `(unsigned long)x < gMapWidth`
                if (x as u32 as u64) >= s.h.map_size(s.unit, 0, sim_world) as u64
                    || (y as u32 as u64) >= s.h.map_size(s.unit, 1, sim_world) as u64
                {
                    y += 1;
                    continue;
                }
                let id = s.h.continent_id(x, y, sim_world);
                let other = if id != 0 { s.h.continent_by_id(s.unit, id, sim_world) } else { 0 };
                if other == 0 || s.h.continent_category(s.unit, other, sim_world) != flag {
                    y += 1;
                    continue;
                }
                result = (x, y);
                x = end_x;
                break;
            }
            x += 1;
        }
    }
    result
}

/// `FindNearestTown()`: the player's town containing the unit's tile, else the town whose outline is nearest.
pub fn find_nearest_town<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<TownHandle> {
    find_nearest_town_with_capture(h, unit, crate::astar::area_ops::GeometryCapture::TopLevel, sim_world)
}

pub(in crate::units) fn find_nearest_town_with_capture<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    capture: crate::astar::area_ops::GeometryCapture,
    sim_world: &mut crate::World,
) -> Option<TownHandle> {
    h.read_record(unit, NearestTown(capture), sim_world)
}

#[derive(Clone, Copy)]
pub(in crate::units) struct NearestTown(pub(in crate::units) crate::astar::area_ops::GeometryCapture);

fn closest_town(
    point: crate::astar::continent_grid::TilePoint,
    towns: impl IntoIterator<Item = Option<TownHandle>>,
    mut outline: impl FnMut(Option<TownHandle>) -> Option<crate::astar::continent_grid::TilePoint>,
) -> Option<TownHandle> {
    let mut result = None;
    let mut best = i32::MAX;
    for town in towns {
        let Some(closest) = outline(town) else {
            return town;
        };
        let distance = crate::astar::hull::distance_squared(point, closest);
        if distance < best {
            result = town;
            best = distance;
        }
    }
    result
}

impl super::super::cu_records::RecordQuery for NearestTown {
    type Value = Option<TownHandle>;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Option<TownHandle> {
        let unit = world.units().get_by_handle(unit)?;
        let id = unit.rts.player?;
        let owner = world.player(id).or_else(|| world.player_by_handle(world.player_key(id)));
        let lists = owner?.lists.as_deref()?;
        let [x, y] = unit.rts.tile_or_far();
        let point = crate::astar::continent_grid::TilePoint::new(x, y);
        closest_town(point, lists.towns.iter().copied(), |town| {
            crate::astar::area_ops::town_outline(world, town, point, self.0)
        })
    }
    #[cfg(test)]
    fn recorded(
        self,
        peer: Option<u64>,
        mut read: impl FnMut(super::super::cu_records::Trace, u64, i64) -> i64,
    ) -> Option<TownHandle> {
        use crate::astar::continent_grid::TilePoint;
        let point = TilePoint::new(
            Query::TileX.recorded(peer, &mut read) as i32,
            Query::TileY.recorded(peer, &mut read) as i32,
        );
        let count = Query::TownCount.recorded(peer, &mut read);
        let towns =
            (0..count).map(|i| TownHandle::from_u64(Query::TownAt(i as u32 as usize).recorded(peer, &mut read) as u64));
        closest_town(point, towns, |town| {
            crate::astar::world_view::read_world(|w| crate::astar::area_ops::town_outline(w, town, point, self.0))
        })
    }
}
