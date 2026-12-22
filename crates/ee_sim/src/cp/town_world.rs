//! Town geometry, unit classification, and patrol membership use the caller's
//! World. A route update that creates or destroys units leaves this borrow first.

// `c_long`/`c_ulong` are 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

/// What `IsTownUnit`'s first test reads of a unit and its class.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct TownUnit {
    pub has_tile: bool,
    pub family: u32,
    pub land_building: bool,
    pub category: u32,
    pub max_velocity: f32,
    pub wall: bool,
}

/// `IsTownUnit`'s first test: a placed, non-ambient, immobile land building (or category 0x13), no wall unless the
/// owner is human (`human` asked only for a wall, as the original's `||`).
pub(crate) fn town_unit_kind(u: &TownUnit, human: impl FnOnce() -> bool) -> bool {
    u.has_tile
        && u.family != 0x23
        && (u.land_building || u.category == 0x13)
        && u.max_velocity == 0.0
        && (!u.wall || human())
}

/// Search the hull and its tiles in order. A path point can be a part of
/// a complex unit. Only the first matching owner's patrol receives a reference.
fn patrol_in(w: &crate::World, town: u64, player: Option<PlayerHandle>) -> Option<crate::ids::PatrolGroupId> {
    let map = w.map()?;
    let area = &w.towns().get(town)?.area.area;
    for point in area.hull_points() {
        let Some(tile) = map.tile(point.x as i64, point.y as i64) else { continue };
        for &handle in tile.units() {
            let Some(u) = crate::world::UnitView::from_world_handle(w, handle) else { continue };
            if u.class_in(w).is_some_and(|c| c.unit_type() as i32 == ee_data::known::unit::PATHPOINT)
                && u.player_in(w).map(|p| p.key()) == player
            {
                if let Some(group) = u.complex_unit_in(w).and_then(|c| c.patrol_group_id()) {
                    return Some(group);
                }
            }
        }
    }
    None
}

/// Resolve the footprint against the same manager as the land check.
/// The complex overload starts at the carrier and searches around the passenger.
fn area_tile<'w>(
    world: &'w crate::World,
    unit: crate::world::UnitView<'_>,
) -> (&'w crate::astar::cm::EeAStarCmRecord, (i32, i32)) {
    let cm = search_terrain(world).expect("town units require installed continent terrain");
    let (x, y) = crate::units::eu_body::area_tile_in(world, cm, unit.handle(), true, 1, unit.is_complex());
    (cm, (x as i32, y as i32))
}

pub(super) fn unit_in(w: &crate::World, handle: u64) -> Option<super::town::EeTownUnit> {
    let u = crate::world::UnitView::from_world_handle(w, handle)?;
    let class = u.class_in(w);
    let technology = class.map_or(0, |c| c.technology() as i32);
    let kind = u
        .player_in(w)
        .and_then(|p| p.player().objects.mTechnologies)
        .and_then(|tree| w.tech().tree_get(tree, technology))
        .and_then(|node| w.tech().node_data(node))
        .map_or(-1, |d| d.fields.mKind as i64);
    // Keep the hull lookup even for a unit whose class has gone away.
    let (_, (area_x, area_y)) = area_tile(w, u);
    let class = class?;
    Some(super::town::EeTownUnit {
        influence: class.unit_class().fields.mInfluence as i32,
        wonder: kind == 4,
        wall: class.wall(),
        unit_type: class.unit_type() as i32,
        area_x,
        area_y,
        player: u.player_in(w).map(|p| p.key()),
    })
}

/// The footprint search may record hull queries, so skip it for rejected units.
fn is_town_unit(w: &crate::World, u: crate::world::UnitView<'_>) -> bool {
    let Some(c) = u.class_in(w) else { return false };
    let facts = TownUnit {
        has_tile: u.tile_in(w).is_some(),
        family: c.family() as u32,
        land_building: c.land_building(),
        category: c.category() as u32,
        max_velocity: c.unit_class().fields.mMaxVelocity,
        wall: c.wall(),
    };
    let installed = matches!(crate::ai::MatchRoster::current(w), Some(crate::ai::MatchRoster::Installed(_)));
    if !town_unit_kind(&facts, || {
        u.player_in(w).is_some_and(|p| {
            if installed {
                p.player().is_human()
            } else {
                !p.player().objects.mHumanPlayer.is_null()
            }
        })
    }) {
        return false;
    }
    // An installed seat can receive buildings before its continents are ready.
    if installed && search_terrain(w).is_none() {
        return false;
    }
    let (r, (x, y)) = area_tile(w, u);
    if !((x as u32) < r.width && (y as u32) < r.height) {
        return false;
    }
    let id = r.continent_id_at_in(w, crate::astar::continent_grid::TilePoint { x, y });
    if id == 0 {
        return false;
    }
    w.areas().continent(r.continent_of_id(id)).is_some_and(|o| o.rec.category == 1)
}

#[cfg(not(test))]
pub(crate) fn town_tile(world: &crate::World, unit: u64) -> Option<(i32, i32)> {
    // FindAreaTile runs again after the eligibility check, including its hull captures.
    crate::cp::read_unit_in(world, unit, |w, u| is_town_unit(w, u).then(|| area_tile(w, u).1)).flatten()
}

use super::town::{EeTownFields, EeTownUnit, Point, TownHost};
use crate::astar::{continent_grid::TilePoint, hull::EeHullPoint, objects, world_view::search_terrain};
use crate::ids::{PatrolGroupId, PlayerHandle};
use crate::units::patrol_group::{RetainRoute, TownPatrol};
use crate::units::player::PlayerMutation;

/// Moving or retiring path points can invoke unit creation and death callbacks.
/// These operations run before the town counters become visible to the game.
#[derive(Debug, PartialEq)]
pub(super) enum PatrolAction {
    Set { group: PatrolGroupId, player: Option<PlayerHandle>, points: Vec<(i64, i64)> },
    Release(PatrolGroupId),
}

/// Route creation can reenter. Only the group assignment remains for
/// the next roster borrow after the path points have been delivered.
pub struct PatrolPoints {
    group: PatrolGroupId,
    player: Option<PlayerHandle>,
    points: Vec<(i64, i64)>,
}

impl PatrolPoints {
    pub(crate) fn plan(world: &mut crate::World, town: u64) -> Option<(crate::ids::AreaId, Self)> {
        use crate::astar::objects::PlayerArea;
        let (id, fields) = EeTownFields::lookup(world, crate::ids::TownHandle::from_u64(town))?;
        if fields.mPatrolGroup.is_some() {
            return None;
        }
        let mut fields = *fields;
        // RefreshPatrolGroup only consults the hull and patrol membership.
        let mut phase = TownPhase { world, town, transition: (false, false), patrol: None };
        super::town::Town::new(&mut phase, &mut fields).refresh_patrol_group();
        let PatrolAction::Set { group, player, points } = phase.patrol? else {
            unreachable!("refresh cannot release a patrol")
        };
        Some((id, Self { group, player, points }))
    }

    pub(crate) fn group(&self) -> PatrolGroupId {
        self.group
    }

    #[cfg(not(test))]
    pub fn apply(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        crate::units::patrol_group::game_set_points(
            owner,
            self.group.to_raw(),
            &self.points,
            PlayerHandle::opt_u64(self.player),
            sim_world,
        );
    }
}

/// Restart only recomputes geometry flags. Unlike a patrol refresh it cannot
/// create or retire units, so the player roster can retain the same world.
pub(crate) fn update_near_water_in(world: &mut crate::World, town: u64) {
    let Some(mut fields) = world.towns().get(town).map(|t| t.town) else { return };
    let mut phase = TownPhase { world, town, transition: (false, false), patrol: None };
    super::town::Town::new(&mut phase, &mut fields).update_near_water();
    if let Some(town) = world.towns_mut().get_mut(town) {
        town.town.mNearWater = fields.mNearWater;
        town.town.mNearMapEdge = fields.mNearMapEdge;
    }
}

pub(super) struct TownPhase<'w> {
    pub world: &'w mut crate::World,
    pub transition: (bool, bool),
    pub town: u64,
    pub patrol: Option<PatrolAction>,
}

impl TownPhase<'_> {
    fn area(&self) -> Option<&objects::EeAStarAreaObj> {
        objects::area_ref_in(self.world.areas(), self.world.towns(), self.town)
    }
}

impl TownHost for TownPhase<'_> {
    fn unit(&self, unit: u64) -> EeTownUnit {
        unit_in(self.world, unit).unwrap_or_default()
    }
    fn is_town_unit(&self, unit: u64) -> bool {
        crate::cp::read_unit_in(self.world, unit, is_town_unit).unwrap_or(false)
    }
    fn has_tiles(&self) -> bool {
        self.area().is_some_and(|a| a.tiles.set.size() != 0)
    }
    fn hull_contains(&self, (x, y): Point) -> bool {
        crate::astar::area_ops::hull_contains_in(self.world, self.town, EeHullPoint::new(x, y))
    }
    fn hull_points(&self) -> Vec<Point> {
        self.area().map(|a| a.area.hull_points().iter().map(|p| (p.x, p.y)).collect()).unwrap_or_default()
    }
    fn insert_tile(&mut self, (x, y): Point) {
        objects::with_area_in(self.world, self.town, |_, tiles| tiles.set.insert(TilePoint { x, y }));
    }
    fn contains_tile(&self, (x, y): Point) -> bool {
        self.area().is_some_and(|a| a.tiles.set.contains(TilePoint { x, y }))
    }
    fn remove_tile(&mut self, (x, y): Point) {
        objects::with_area_in(self.world, self.town, |_, tiles| tiles.set.remove(TilePoint { x, y }));
    }
    fn tiles(&self, other: Option<u64>) -> Vec<Point> {
        let target = other.filter(|&h| h != 0).unwrap_or(self.town);
        let mut points = Vec::new();
        if let Some(area) = objects::area_ref_in(self.world.areas(), self.world.towns(), target) {
            area.tiles.set.points(ee_base::sparse::set::PointList::All(1), &mut points);
        }
        points.into_iter().map(|p| (p.x, p.y)).collect()
    }
    fn create(&mut self, points: &[Point]) {
        let points: Vec<_> = points.iter().map(|&(x, y)| TilePoint { x, y }).collect();
        crate::astar::cm_host::area_create_in(self.world, self.town, &points);
    }
    fn set_hull(&mut self, points: &[Point]) {
        let points: Vec<_> = points.iter().map(|&(x, y)| EeHullPoint::new(x, y)).collect();
        objects::set_hull_in(self.world, self.town, &points);
    }
    fn clear_hull(&mut self) {
        objects::with_area_in(self.world, self.town, |rec, _| rec.clear_hull());
    }
    fn closest_hull(&self, (x, y): Point) -> Point {
        let q = crate::astar::area_ops::closest_in(self.world, self.town, EeHullPoint::new(x, y)).unwrap_or_default();
        (q.x, q.y)
    }
    fn continent_at(&self, (x, y): Point) -> u16 {
        search_terrain(self.world).map_or(0, |r| r.continent_id_at_in(self.world, TilePoint { x, y }))
    }
    fn connected(&self, id: u16) -> Vec<u16> {
        search_terrain(self.world).map(|r| crate::astar::cm_queries::adjacent_ids(r, id, true)).unwrap_or_default()
    }
    fn category(&self, id: u16) -> i64 {
        let Some(c) = search_terrain(self.world)
            .and_then(|r| r.table_at(crate::astar::cm::EeAStarCmTable::Continents, id as usize))
        else {
            return -1;
        };
        self.world.areas().continent(c).map_or(0, |o| i64::from(o.rec.category))
    }
    fn closest_points(&mut self, id: u16) -> Option<(Point, Point)> {
        let c = search_terrain(self.world)?.table_at(crate::astar::cm::EeAStarCmTable::Continents, id as usize)?;
        let mut measurements = crate::astar::area_continent::Measurements::default();
        let (found, (a, b)) = measurements.closest_points(self.world, c, self.town);
        measurements.commit();
        found.then_some(((a.x, a.y), (b.x, b.y)))
    }
    fn find_patrol(&mut self, f: &mut EeTownFields) {
        if f.mPatrolGroup.is_none() {
            let player = PlayerHandle::from_raw(f.mPlayer.raw());
            let town = self.town;
            f.mPatrolGroup = RetainRoute(|world: &crate::World| patrol_in(world, town, player)).apply_in(self.world);
        }
    }
    fn new_patrol(&mut self, f: &mut EeTownFields) {
        f.mPatrolGroup = Some(TownPatrol(f.mPlayer.raw() as u64).apply_in(self.world));
    }
    fn set_patrol(&mut self, f: &EeTownFields, points: &[Point]) {
        self.patrol = Some(PatrolAction::Set {
            group: f.mPatrolGroup.expect("town patrol"),
            player: PlayerHandle::from_raw(f.mPlayer.raw()),
            points: points.iter().map(|&(x, y)| (i64::from(x), i64::from(y))).collect(),
        });
    }
    fn drop_patrol(&mut self, f: &mut EeTownFields) {
        self.patrol = f.mPatrolGroup.take().map(PatrolAction::Release);
    }
    fn flags(&self) -> (bool, bool) {
        self.transition
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_patrol_scan_publishes_only_the_previous_surviving_generation() {
        use crate::units::player_lists::PlayerList;
        use crate::units::player_rest::{PatrolScan, TownRefresh};
        let mut world = crate::World::new();
        let mut player = Box::new(crate::world::Player::new());
        player.lists = Some(Box::default());
        let towns = [(); 2].map(|_| {
            let owner_handle = world.name_player(&mut player);
            let town = world.towns_mut().alloc_town(owner_handle).1;
            let hull = &mut world.towns_mut().get_mut(town).unwrap().area.area.hull;
            hull.push(EeHullPoint::new(4, 1));
            hull.push(EeHullPoint::new(6, 3));
            town
        });
        player.lists.as_mut().unwrap()[PlayerList::Towns].extend(towns.map(crate::ids::TownHandle::raw_u64));
        let player = world.register_unplaced_player(player);
        let mut scan = PatrolScan::default();
        let route = scan.advance(&mut world, player, TownRefresh::Assigned).unwrap();
        assert_eq!(route.player, PlayerHandle::from_u64(player));
        assert_eq!(route.points, [(4, 1), (6, 3)]);
        let live = &mut world.towns_mut().get_mut(towns[1]).unwrap().town;
        assert!(live.mPatrolGroup.is_none());
        live.mValue = 42;
        let second = scan.advance(&mut world, player, TownRefresh::Assigned).unwrap();
        let live = &world.towns().get(towns[1]).unwrap().town;
        assert_eq!(live.mPatrolGroup, Some(route.group));
        assert_eq!(live.mValue, 42);
        assert_ne!(second.group, route.group);
        drop(world.towns_mut().remove_town(towns[0]));
        let replacement = world.towns_mut().alloc_town(player).1;
        assert!(scan.advance(&mut world, player, TownRefresh::Assigned).is_none());
        assert!(world.towns().get(replacement).unwrap().town.mPatrolGroup.is_none());
    }

    #[test]
    fn town_route_releases_the_world_before_point_callbacks_and_preserves_nested_edits() {
        use super::super::town::Town;
        use crate::astar::objects::AreaEdit;
        use crate::world::game_hooks::{GameWorld, TestOwner};
        use std::ops::ControlFlow::{Break, Continue};

        let owner: &dyn GameWorld = &TestOwner::default();
        let player = owner.update(|world| {
            let mut player = Box::new(crate::world::Player::new());
            player.lists = Some(Box::default());
            world.register_unplaced_player(player)
        });
        let town = owner.update(|sim_world| {
            AreaEdit::<EeTownFields>::run_phase(
                owner,
                |_| AreaEdit::Create(crate::ids::PlayerHandle::from_u64(player)),
                |world, town, f, _| {
                    let mut phase = TownPhase {
                        world,
                        transition: (false, false),
                        town: crate::ids::TownHandle::opt_u64(town),
                        patrol: None,
                    };
                    Town::new(&mut phase, f).reset();
                    assert!(phase.patrol.is_none());
                    Break(town)
                },
                |_, (): (), _sim_world| panic!("no patrol to release"),
                sim_world,
            )
        });
        let group = owner.update(|sim_world| {
            AreaEdit::<EeTownFields>::run_phase(
                owner,
                |_| AreaEdit::Update(town),
                |world, town, f, runtime| {
                    let hull = &mut world.towns_mut().get_mut(town).unwrap().area.area.hull;
                    hull.push(EeHullPoint::new(2, 3));
                    hull.push(EeHullPoint::new(7, 5));
                    let mut phase = TownPhase {
                        world,
                        transition: runtime.transition,
                        town: crate::ids::TownHandle::opt_u64(town),
                        patrol: None,
                    };
                    Town::new(&mut phase, f).refresh_patrol_group();
                    Continue(phase.patrol.unwrap())
                },
                |f, action, _sim_world| {
                    let group = f.mPatrolGroup.unwrap();
                    assert_eq!(
                        action,
                        PatrolAction::Set {
                            group,
                            player: PlayerHandle::from_u64(player),
                            points: vec![(2, 3), (7, 5)]
                        }
                    );
                    {
                        let world = &mut *_sim_world;
                        assert!(world.patrol_groups().get(group).unwrap().is_town_patrol());
                        let live = &mut world.towns_mut().get_mut(town).unwrap().town;
                        assert!(live.mPatrolGroup.is_none());
                        live.mValue = 42;
                    }
                    group
                },
                sim_world,
            )
        });
        owner.inspect(|world| {
            let f = &world.towns().get(town).unwrap().town;
            assert_eq!(f.mPatrolGroup, Some(group));
            assert_eq!(f.mValue, 42);
            assert_eq!(f.mReach, 0x100);
        });
    }

    #[test]
    fn missing_and_off_map_units_do_not_require_a_continent_manager() {
        let mut world = crate::World::new();
        let class = crate::ids::ClassId::new(1);
        let mut building = crate::world::UnitClass::new();
        building.fields.mCategory = 0x13;
        world.unit_classes_mut().insert(class, building);
        let mut unit = Box::new(crate::world::Unit::new(false));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        unit.unit.mUnitClass = Some(class);
        let (id, handle) = world.units_mut().insert(unit, false);
        assert!(!crate::cp::read_unit_in(&world, handle, is_town_unit).unwrap_or(false));
        world.units_mut().remove(id);
        assert!(!crate::cp::read_unit_in(&world, handle, is_town_unit).unwrap_or(false));
        assert!(unit_in(&world, handle).is_none());
    }

    #[test]
    fn patrol_uses_the_first_matching_path_point_in_the_town_world() {
        use crate::ids::{ClassId, PatrolGroupId, PlayerId};
        use crate::world::{Map, Player, Unit, UnitClass};

        let mut w = crate::World::new();
        let owner = PlayerId::new(1).unwrap();
        w.set_player(owner, Box::new(Player::new()));
        let player = w.player_handle(owner);
        let town = w.towns_mut().alloc_town(player).1;
        let hull = &mut w.towns_mut().get_mut(town).unwrap().area.area.hull;
        hull.push(crate::astar::hull::EeHullPoint::new(-1, 0));
        hull.push(crate::astar::hull::EeHullPoint::new(0, 0));
        let class_id = ClassId::new(1);
        let mut class = UnitClass::new();
        class.fields.mUnitType = 0xdf;
        w.unit_classes_mut().insert(class_id, class);
        let mut map = Box::new(Map::new(1.0));
        map.rts.mSize = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        map.set_grid_slot(0, 0, Some(0));
        let tile = map.tile_mut(0, 0).unwrap();
        for i in [2, 1] {
            let mut root = Box::new(Unit::new(true));
            root.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            root.complex.mPatrolGroup = Some(PatrolGroupId::from_parts(i, 1));
            let (id, _) = w.units_mut().insert(root, false);
            let mut part = Box::new(Unit::new(false));
            part.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
            part.rts.mPlayer = Some(owner);
            part.unit.mUnitClass = Some(class_id);
            part.unit.mComplexUnit = Some(id);
            tile.add_unit_raw(w.units_mut().insert(part, false).1);
        }
        tile.add_unit_raw(0);
        w.install_map(map);
        assert_eq!(
            patrol_in(&w, town.raw_u64(), PlayerHandle::from_u64(player)),
            Some(PatrolGroupId::from_parts(1, 1))
        );
        assert_eq!(patrol_in(&w, town.raw_u64(), None), None);
        assert_eq!(patrol_in(&w, 0, PlayerHandle::from_u64(player)), None);
    }

    #[test]
    fn installed_towns_count_walls_of_human_controllers_without_a_game_link() {
        use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable};
        use crate::ids::{ClassId, PlayerId, TilePos};
        use crate::units::player_kind::EeUnitsPlayerKindTag;
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Map, Player, Unit, UnitClass, WorldView};
        let mut w = crate::World::new();
        let owner = PlayerId::new(1).unwrap();
        let mut player = Box::new(Player::new());
        player.kind.mKind = EeUnitsPlayerKindTag::Human;
        player.rts.mPlayerID = 1;
        w.set_player(owner, player);
        let mut map = Box::new(Map::new(1.));
        map.rts.mSize = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        map.set_grid_slot(0, 0, Some(0));
        w.install_map(map);
        let class = ClassId::new(1);
        let mut wall = UnitClass::new();
        wall.fields.mIsWall = true;
        wall.fields.mIsLandBuildingClass = true;
        wall.fields.mTileSize = 1;
        w.unit_classes_mut().insert(class, wall);
        let mut unit = Box::new(Unit::new(false));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        unit.rts.mTile = Some(TilePos::new(0, 0));
        unit.rts.mTileX = 0;
        unit.rts.mTileY = 0;
        unit.rts.mPlayer = Some(owner);
        unit.unit.mUnitClass = Some(class);
        let (_, handle) = w.units_mut().insert(unit, false);
        let counts = |world: &crate::World| crate::cp::read_unit_in(world, handle, is_town_unit).unwrap();
        w.set_standalone_rate(2, 1.);
        assert!(!counts(&w));
        let mut cm = EeAStarCmRecord::new();
        cm.width = 1;
        cm.height = 1;
        cm.continent_ids = Some(Box::new([1]));
        cm.tables_mut().tables[EeAStarCmTable::Continents as usize] = vec![None, crate::ids::AreaHandle::from_raw(11)];
        let mut land = Box::<objects::EeAStarContinentObj>::default();
        land.rec.id = 1;
        land.rec.category = 1;
        w.areas_mut().insert_continent_for_test(crate::ids::AreaHandle::fixture(11), land);
        crate::astar::pm::install_standalone(&mut w, cm);
        assert!(counts(&w));
        w.player_mut(owner).unwrap().kind.mKind = EeUnitsPlayerKindTag::Computer;
        assert!(!counts(&w));
        w.player_mut(owner).unwrap().kind.mKind = EeUnitsPlayerKindTag::Human;
        let header = FakeWorld::default();
        GameSession::publish(&mut w, WorldView::fixture(&header).fixture_records());
        assert!(!counts(&w));
    }

    #[test]
    fn a_town_unit_is_an_immobile_building_and_a_wall_only_for_humans() {
        let b =
            TownUnit { has_tile: true, family: 1, land_building: true, category: 1, max_velocity: 0.0, wall: false };
        assert!(town_unit_kind(&b, || unreachable!()));
        assert!(town_unit_kind(&TownUnit { land_building: false, category: 0x13, ..b }, || unreachable!()));
        assert!(!town_unit_kind(&TownUnit { land_building: false, ..b }, || unreachable!()));
        assert!(!town_unit_kind(&TownUnit { family: 0x23, ..b }, || unreachable!()));
        assert!(!town_unit_kind(&TownUnit { max_velocity: 1.0, ..b }, || unreachable!()));
        assert!(!town_unit_kind(&TownUnit { has_tile: false, ..b }, || unreachable!()));
        assert!(town_unit_kind(&TownUnit { wall: true, ..b }, || true));
        assert!(!town_unit_kind(&TownUnit { wall: true, ..b }, || false));
    }
}
