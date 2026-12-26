//! A scenario area's queries (`EESMArea::ContainsTile`, `ContainsUnit`, `GetCenterTile`): a rectangle, the anchor's
//! continent or the towns whose hull holds the anchor, read from one borrowed world.

use crate::ids::PlayerId;
use crate::scenario::area_fields::NO_TILE;
use crate::scenario::ftol;
type Point = (i32, i32);

/// A camera uses installed terrain height. A flare checks the published
/// map separately, so a missing installed tile must retain its coordinates.
#[derive(Debug, PartialEq)]
pub struct AreaCenter {
    pub tile: Point,
    pub height: Option<f32>,
}

/// Queries for a single area evaluation. No query invokes gameplay or reopens the arena.
pub(super) trait AreaMap {
    fn players(&self) -> usize;
    fn towns(&self, player: PlayerId) -> i32;
    fn contains(&self, player: PlayerId, town: i32, tile: (i32, i32)) -> bool;
    fn continent(&mut self, x: i32, y: i32) -> i32;
    fn continent_center(&self, id: i32) -> Point;
    fn town_center(&self, player: PlayerId, town: i32) -> Point;
    fn tile_exists(&self, x: i32, y: i32) -> bool;
    fn continent_tiles(&self, id: i32) -> Vec<Point>;
    fn town_tiles(&self, player: PlayerId, town: i32) -> Vec<Point>;
}

/// The published slots and map select the same records throughout a query.
pub(super) struct Geography<'a, 'view> {
    world: &'a crate::World,
    view: Option<crate::world::WorldView<'view>>,
    pub(super) capture: crate::astar::area_ops::GeometryCapture,
    pub(super) continents: Option<&'a crate::astar::cm::EeAStarCmRecord>,
}

/// The live area can be queried by tile, or by a saved unit ID that
/// must be resolved again after a scenario callback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaPoint {
    Unit(crate::ids::SavedUnitId),
    Tile(i32, i32),
}

/// The active manager selects the queried area. Captures separately use
/// the retained publication to number the resulting element.
pub(super) fn area_id(world: &crate::World, index: u32) -> Option<crate::ids::ScenarioElementId> {
    let lists = super::store::ScenarioLists::new(world.scenario(), super::entry::current_manager_in(world));
    lists.list(super::lists::ScenarioElementKind::Areas).get(index as usize).copied()
}

impl<'a, 'view> Geography<'a, 'view> {
    pub(super) fn new(world: &'a crate::World, view: Option<crate::world::WorldView<'view>>) -> Self {
        Self { world, view, continents: None, capture: crate::astar::area_ops::GeometryCapture::TopLevel }
    }

    fn manager(&self) -> Option<&crate::astar::cm::EeAStarCmRecord> {
        self.continents.or_else(|| crate::units::rec::order_terrain(self.world))
    }
    #[cfg(not(test))]
    pub(super) fn has_continents(&self) -> bool {
        self.manager().is_some()
    }
    #[cfg(not(test))]
    pub(super) fn has_map(&self) -> bool {
        self.world.map().is_some()
    }

    fn player(&self, slot: PlayerId) -> Option<crate::world::PlayerView<'_>> {
        super::world_views::roster_player(self.world, self.view, slot)
    }

    pub(super) fn query(
        &mut self,
        lists: &super::store::ScenarioLists<'_>,
        index: u32,
        point: AreaPoint,
    ) -> Option<(crate::ids::ScenarioElementId, bool, super::sm_capture::AreaResult)> {
        let id = *lists.list(super::lists::ScenarioElementKind::Areas).get(index as usize)?;
        let (hit, result) = self.probe(id, point);
        Some((id, hit, result))
    }

    /// Placement uses the installed terrain, which may differ from the
    /// map selected by the published header during a scenario load.
    pub(super) fn tile(&self, x: i32, y: i32) -> Option<&crate::world::Tile> {
        self.world.map()?.tile(x.into(), y.into())
    }

    fn probe(
        &mut self,
        area: crate::ids::ScenarioElementId,
        point: AreaPoint,
    ) -> (bool, super::sm_capture::AreaResult) {
        use super::sm_capture::AreaResult;
        let world = self.world;
        let record = || world.scenario().element(area).and_then(|e| e.as_area()).expect("live area").fields.record();
        match point {
            AreaPoint::Tile(x, y) => {
                let hit = contains_tile(self, &record(), x, y);
                (hit, AreaResult::Tile { x, y, hit })
            }
            AreaPoint::Unit(unit) => {
                let handle = super::unit_views::SavedUnit::resolve(world, unit.raw()).handle;
                let (id, hit) = if handle.is_none() {
                    (-1, false)
                } else {
                    let source = world.units().get_by_handle(handle);
                    let position = source.map(|u| u.rts.tile_or_far().into()).unwrap_or_default();
                    let previous = source.and_then(|u| u.unit.complex_unit).map(|id| {
                        world
                            .units()
                            .get(id)
                            .map(|u| (u.complex.u0dc.x as i32, u.complex.u0dc.y as i32))
                            .unwrap_or_default()
                    });
                    let hit = contains_unit(self, &record(), position, previous);
                    (source.map_or(0, |u| u.rts.unit_id as i32), hit)
                };
                (hit, AreaResult::Unit { id, hit })
            }
        }
    }

    fn town(&self, player: PlayerId, town: i32) -> Option<&crate::astar::area::EeAStarAreaRecord> {
        let handle = self.player(player)?.key();
        crate::units::player_lists::town_area_in(self.world, handle, town as usize)
    }
}

impl AreaMap for Geography<'_, '_> {
    fn players(&self) -> usize {
        self.view.map_or_else(
            || self.world.players().last().map_or(0, |(id, _)| id.index() + 1),
            |v| v.num_players() as usize,
        )
    }
    fn towns(&self, player: PlayerId) -> i32 {
        self.player(player).map_or(0, |p| p.towns().len() as i32)
    }
    fn contains(&self, player: PlayerId, town: i32, (x, y): (i32, i32)) -> bool {
        self.town(player, town).is_some_and(|area| {
            crate::astar::area_ops::hull_contains_with_capture(
                &self.world.shared.recording,
                area,
                crate::astar::continent_grid::TilePoint { x, y },
                self.capture,
            )
        })
    }
    fn continent(&mut self, x: i32, y: i32) -> i32 {
        let manager = self.manager().expect("live continent manager");
        i32::from(manager.continent_id_with_capture(self.world, ee_base::sparse::TilePoint { x, y }, self.capture))
    }
    fn continent_center(&self, id: i32) -> Point {
        let center = self.manager().expect("live continent manager").continent_center_in(self.world, id as u16);
        (center.x, center.y)
    }
    fn town_center(&self, player: PlayerId, town: i32) -> Point {
        self.town(player, town).map(|t| (t.hull_center.x, t.hull_center.y)).unwrap_or_default()
    }
    fn tile_exists(&self, x: i32, y: i32) -> bool {
        match self.view {
            Some(view) => {
                view.in_arena(self.world).map().and_then(|m| m.tile(x as u32 as i64, y as u32 as i64)).is_some()
            }
            None => self.tile(x, y).is_some(),
        }
    }
    fn continent_tiles(&self, id: i32) -> Vec<Point> {
        self.manager()
            .expect("live continent manager")
            .continent_tiles_in(self.world, id as u16, &[])
            .unwrap_or_default()
            .into_iter()
            .map(|p| (p.x, p.y))
            .collect()
    }
    fn town_tiles(&self, player: PlayerId, town: i32) -> Vec<Point> {
        let Some(area) = self.town(player, town) else { return Vec::new() };
        crate::astar::area_ops::area_get_tiles(&self.world.shared.recording, area, 0)
            .into_iter()
            .map(|p| (p.x, p.y))
            .collect()
    }
}

/// One area's cache and capture metadata, bound to the same generation.
/// The retained view supplies geometry and the capture's manager index.
pub struct AreaCache<'a, 'view> {
    continents: Option<&'view crate::astar::cm::EeAStarCmRecord>,
    world: &'a mut crate::World,
    header: Option<crate::world::view::Header>,
    id: crate::ids::ScenarioElementId,
}

impl<'a> AreaCache<'a, 'a> {
    /// Resolve an area by its position in an explicit manager's list. A
    /// standalone world supplies its own roster, map and physics clock.
    /// Continent mode requires the continent manager to be installed first.
    pub fn for_manager(
        world: &'a mut crate::World,
        manager: crate::ids::ScenarioManagerId,
        index: usize,
    ) -> Option<Self> {
        let store = world.scenario();
        let id = *store.manager(manager)?.lists.list(super::lists::ScenarioElementKind::Areas).get(index)?;
        let fields = &store.element(id)?.as_area()?.fields;
        if fields.select_mode == 1 {
            crate::units::rec::order_terrain(world)?;
        }
        Some(Self::new(world, None, id, None))
    }
}

impl<'a, 'view> AreaCache<'a, 'view> {
    pub(super) fn new(
        world: &'a mut crate::World,
        header: Option<crate::world::view::Header>,
        id: crate::ids::ScenarioElementId,
        continents: Option<&'view crate::astar::cm::EeAStarCmRecord>,
    ) -> Self {
        Self { world, header, id, continents }
    }

    fn view(&self) -> Option<crate::world::WorldView<'_>> {
        self.header.map(|header| header.of(self.world))
    }

    fn geography(&self) -> Geography<'_, '_> {
        let view = self.view().or_else(|| crate::world::WorldView::header_of(self.world));
        Geography { continents: self.continents, ..Geography::new(self.world, view) }
    }

    pub(super) fn effect_center(&mut self) -> Option<AreaCenter> {
        let fields = &self.world.scenario().element(self.id)?.as_area()?.fields;
        if fields.is_unset() || fields.is_off_map() {
            return None;
        }
        let tile = self.center();
        let height = self.geography().tile(tile.0, tile.1).map(crate::world::Tile::height);
        Some(AreaCenter { tile, height })
    }

    pub fn contains_tile(&self, tile: Point) -> bool {
        self.geography().probe(self.id, AreaPoint::Tile(tile.0, tile.1)).0
    }

    pub fn contains_unit(&self, unit: crate::ids::SavedUnitId) -> bool {
        self.geography().probe(self.id, AreaPoint::Unit(unit)).0
    }

    pub fn center(&mut self) -> Point {
        let mut record =
            self.world.scenario().element(self.id).and_then(|e| e.as_area()).expect("live area").fields.record();
        let point = center_tile(&mut self.geography(), &mut record);
        let area = self.world.scenario_mut().element_mut(self.id).and_then(|e| e.as_area_mut()).expect("live area");
        area.fields.center_tile.x = record.center_x;
        area.fields.center_tile.y = record.center_y;
        point
    }

    /// Refresh an empty cache or one unread for 3000 ticks. Every read
    /// restarts the timer and returns a snapshot for the caller.
    pub fn refresh_tiles(&mut self) -> (Vec<Point>, u32) {
        use super::area_fields::EeScenarioAreaPoint;
        use crate::world::unit_arrays::VecMember;
        let world = &mut *self.world;
        let id = self.id;
        let tick = match crate::world::WorldView::header_of(world) {
            Some(view) => view.physics().map_or(0, |p| p.current_tick),
            None => world.saved_physics().current_tick,
        };
        let area = world.scenario_mut().element_mut(id).and_then(|e| e.as_area_mut()).expect("live area");
        let count = area.tiles.len();
        let stale = if area.fields.tiles_stale(count, tick) {
            area.tiles.clear();
            Some(area.fields.record())
        } else {
            None
        };
        // Geometry reads only borrowed terrain and town data. End the
        // mutable element borrow during the walk, keeping the same world.
        let rebuilt = stale.map(|record| {
            tiles(&mut self.geography(), &record)
                .into_iter()
                .map(|(x, y)| EeScenarioAreaPoint { x, y })
                .collect::<Vec<_>>()
        });
        let area = self.world.scenario_mut().element_mut(id).and_then(|e| e.as_area_mut()).expect("live area");
        if let Some(tiles) = rebuilt {
            area.tiles.with(|v| v.extend_from_slice(&tiles));
        }
        area.fields.tiles_time = tick;
        let tiles_xy: Vec<_> = area.tiles.as_slice().iter().map(|p| (p.x, p.y)).collect();

        (tiles_xy, tick)
    }

    pub(super) fn capture(
        &self,
        scope: super::sm_capture::CaptureScope,
        result: super::sm_capture::AreaResult,
    ) -> Option<crate::app::capture_record::Record> {
        let lists =
            super::store::ScenarioLists::new(self.world.scenario(), super::world_views::published_manager(self.view()));
        super::sm_capture::area(scope, &lists, self.id, result)
    }
}

/// An area's settings and its cached centre (`EESMArea`'s plain members).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScenarioAreaRecord {
    pub select_mode: u32,
    pub anchor_x: i32,
    pub anchor_y: i32,
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    /// `center_tile` (in and out: the cache, -10000 while unset)
    pub center_x: i32,
    pub center_y: i32,
}

impl EeScenarioAreaRecord {
    /// `IsUnset`: an anchor coordinate is the no-area value.
    pub fn is_unset(&self) -> bool {
        self.anchor_x == NO_TILE || self.anchor_y == NO_TILE
    }

    /// `IsOffMap`: a negative anchor coordinate (compared as floats, as the original).
    pub fn is_off_map(&self) -> bool {
        (self.anchor_x as f32) < 0.0 || (self.anchor_y as f32) < 0.0
    }
}

/// The towns whose hull holds the anchor, from the last player down to player 1 and each player's last town down.
fn anchor_towns<H: AreaMap>(host: &mut H, a: &EeScenarioAreaRecord) -> Vec<(PlayerId, i32)> {
    let mut towns = Vec::new();
    for i in seats(host.players()) {
        let mut j = host.towns(i) - 1;
        while j >= 0 {
            if host.contains(i, j, (a.anchor_x, a.anchor_y)) {
                towns.push((i, j));
            }
            j -= 1;
        }
    }
    towns
}

/// The players from the last down to player 1. Nature has no towns.
fn seats(players: usize) -> impl Iterator<Item = PlayerId> {
    (1..players).rev().filter_map(PlayerId::from_index)
}

/// `EESMArea::ContainsTile`.
pub(super) fn contains_tile<H: AreaMap>(host: &mut H, a: &EeScenarioAreaRecord, x: i32, y: i32) -> bool {
    match a.select_mode {
        0 => {
            let (px, py) = (x as f32, y as f32);
            px >= a.left && px <= a.right && py >= a.top && py <= a.bottom
        }
        1 => {
            if x >= 0 && y >= 0 {
                let anchor = host.continent(a.anchor_x, a.anchor_y);
                host.continent(x, y) == anchor
            } else {
                false
            }
        }
        2 => {
            let towns = anchor_towns(host, a);
            let mut result = false;
            for &(p, t) in towns.iter().rev() {
                if result {
                    break;
                }
                result = host.contains(p, t, (x, y));
            }
            result
        }
        _ => false,
    }
}

/// Off-map checks compare the previous position only for complex units.
pub(super) fn contains_unit<H: AreaMap>(
    host: &mut H,
    a: &EeScenarioAreaRecord,
    (x, y): Point,
    previous: Option<Point>,
) -> bool {
    if a.is_unset() {
        x == NO_TILE
    } else if a.is_off_map() {
        previous.is_none_or(|p| p == (x, y))
    } else {
        contains_tile(host, a, x, y)
    }
}

/// `EESMArea::GetCenterTile`: the cached centre, else the rectangle's centre, the continent's or the hull centre of
/// the first town holding the anchor (else the anchor), cached into `a`.
pub(super) fn center_tile<H: AreaMap>(host: &mut H, a: &mut EeScenarioAreaRecord) -> (i32, i32) {
    if a.center_x != NO_TILE {
        return (a.center_x, a.center_y);
    }
    if a.select_mode == 0 {
        let cx = (a.right - a.left) * 0.5 + a.left;
        let cy = (a.bottom - a.top) * 0.5 + a.top;
        a.center_x = ftol(cx);
        a.center_y = ftol(cy);
    } else if a.select_mode == 1 {
        let continent = host.continent(a.anchor_x, a.anchor_y);
        (a.center_x, a.center_y) = host.continent_center(continent);
    } else {
        let mut found = false;
        'players: for i in seats(host.players()) {
            for j in (0..host.towns(i)).rev() {
                if host.contains(i, j, (a.anchor_x, a.anchor_y)) {
                    (a.center_x, a.center_y) = host.town_center(i, j);
                    found = true;
                    break 'players;
                }
            }
        }
        if !found {
            (a.center_x, a.center_y) = (a.anchor_x, a.anchor_y);
        }
    }
    (a.center_x, a.center_y)
}

/// `EESMArea::GetTiles`' rebuild of the area's tile cache: the rectangle's map tiles (column by column), the anchor's
/// continent, or the tiles of the towns holding the anchor (the first found last), else the anchor alone.
pub(super) fn tiles<H: AreaMap>(host: &mut H, a: &EeScenarioAreaRecord) -> Vec<(i32, i32)> {
    let mut tiles = Vec::new();
    match a.select_mode {
        0 => {
            let mut x = ftol(a.left);
            while (x as f32) <= a.right {
                let mut y = ftol(a.top);
                while (y as f32) <= a.bottom {
                    if host.tile_exists(x, y) {
                        tiles.push((x, y));
                    }
                    y = y.wrapping_add(1);
                }
                x = x.wrapping_add(1);
            }
        }
        1 => {
            let continent = host.continent(a.anchor_x, a.anchor_y);
            tiles = host.continent_tiles(continent);
        }
        2 => {
            for &(p, t) in anchor_towns(host, a).iter().rev() {
                tiles.extend(host.town_tiles(p, t));
            }
            if tiles.is_empty() {
                tiles.push((a.anchor_x, a.anchor_y));
            }
        }
        _ => {}
    }
    tiles
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// Towns as hulls of tile rectangles per player, continents by x / 10, one unit.
    #[derive(Default)]
    struct World {
        players: usize,
        towns: BTreeMap<i32, Vec<(i32, i32, i32, i32)>>,
        log: Vec<Point>,
    }

    impl AreaMap for World {
        fn players(&self) -> usize {
            self.players
        }
        fn towns(&self, player: PlayerId) -> i32 {
            self.towns.get(&i32::from(player.raw())).map_or(0, |t| t.len() as i32)
        }
        fn contains(&self, a: PlayerId, b: i32, (c, d): (i32, i32)) -> bool {
            let (l, t, r, bo) = self.towns[&i32::from(a.raw())][b as usize];
            c >= l && c <= r && d >= t && d <= bo
        }
        fn continent(&mut self, x: i32, y: i32) -> i32 {
            self.log.push((x, y));
            x / 10
        }
        fn continent_center(&self, a: i32) -> (i32, i32) {
            (a * 10 + 5, 7)
        }
        fn town_center(&self, a: PlayerId, b: i32) -> (i32, i32) {
            let (l, t, r, bo) = self.towns[&i32::from(a.raw())][b as usize];
            ((l + r) / 2, (t + bo) / 2)
        }
        fn tile_exists(&self, a: i32, b: i32) -> bool {
            a >= 0 && b >= 0
        }
        fn continent_tiles(&self, a: i32) -> Vec<Point> {
            vec![(a, 0), (a, 1)]
        }
        fn town_tiles(&self, a: PlayerId, b: i32) -> Vec<Point> {
            vec![(a.raw().into(), b)]
        }
    }

    #[test]
    fn cache_refresh_and_capture_share_the_borrowed_area() {
        use crate::scenario::{
            lists::ScenarioElementKind::Areas,
            sm_capture::{AreaResult, CaptureScope},
            world_views::ScenarioEdit,
        };
        let mut world = crate::World::new();
        assert!(ScenarioEdit::new(&mut world, None).area(0).is_none());
        let id = world.scenario_mut().new_element(Areas);
        let fields = &mut world.scenario_mut().element_mut(id).unwrap().as_area_mut().unwrap().fields;
        fields.select_mode = 2;
        fields.set_anchor(3, 7);
        let mut cache = AreaCache::new(&mut world, None, id, None);
        assert_eq!(cache.center(), (3, 7));
        assert_eq!(cache.refresh_tiles(), (vec![(3, 7)], 0));
        assert!(cache.capture(CaptureScope::Object, AreaResult::Center(3, 7)).is_none());
        assert!(cache.capture(CaptureScope::Scenario, AreaResult::Center(3, 7)).is_some());
        let fields = &mut world.scenario_mut().element_mut(id).unwrap().as_area_mut().unwrap().fields;
        fields.set_anchor(9, 4);
        let mut cache = AreaCache::new(&mut world, None, id, None);
        assert_eq!(cache.center(), (9, 4));
        assert_eq!(cache.refresh_tiles(), (vec![(3, 7)], 0));
    }

    #[test]
    fn camera_and_flare_share_the_center_even_when_installed_terrain_is_missing() {
        let mut world = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.size = 2;
        map.reserve_tiles(1);
        map.reset_grid(4);
        let (slot, _) = map.take_next_tile(3.25).unwrap();
        map.set_grid_slot(1, 0, Some(slot));
        world.install_map(map);
        let id = world.scenario_mut().new_element(super::super::lists::ScenarioElementKind::Areas);
        for (x, expected) in [
            (-1, None),
            (1, Some(AreaCenter { tile: (1, 0), height: Some(3.25) })),
            (0, Some(AreaCenter { tile: (0, 0), height: None })),
        ] {
            let fields = &mut world.scenario_mut().element_mut(id).unwrap().as_area_mut().unwrap().fields;
            fields.select_mode = 2;
            fields.set_anchor(x, 0);
            let mut cache = AreaCache::new(&mut world, None, id, None);
            assert_eq!(cache.effect_center(), expected);
        }
    }

    #[test]
    fn area_queries_distinguish_unpublished_indices_and_missing_units() {
        use super::super::sm_capture::AreaResult;
        let mut world = crate::World::new();
        let id = world.scenario_mut().new_element(super::super::lists::ScenarioElementKind::Areas);
        let area = world.scenario_mut().element_mut(id).unwrap().as_area_mut().unwrap();
        area.fields.set_rectangle(super::super::area_fields::EeScenarioAreaRect {
            left: 2.,
            top: 1.,
            right: 5.,
            bottom: 4.,
        });
        let mut map = Geography::new(&world, None);
        assert!(map.query(&super::super::store::ScenarioLists::current(&world), 0, AreaPoint::Tile(2, 4)).is_none());
        assert!(matches!(
            map.probe(id, AreaPoint::Unit(crate::ids::SavedUnitId::new(7))),
            (false, AreaResult::Unit { id: -1, hit: false })
        ));
        assert!(matches!(map.probe(id, AreaPoint::Tile(2, 4)), (true, AreaResult::Tile { x: 2, y: 4, hit: true })));
    }

    #[test]
    fn borrowed_geography_handles_missing_towns_and_map_without_an_owner() {
        let world = crate::World::new();
        let mut map = Geography::new(&world, None);
        assert!(!map.tile_exists(0, 0));
        assert!(!map.contains(PlayerId::new(1).unwrap(), 0, (1, 1)));
        assert!(map.town_tiles(PlayerId::new(16).unwrap(), 2).is_empty());
        let mut area =
            EeScenarioAreaRecord { select_mode: 2, anchor_x: 4, anchor_y: 7, center_x: -10000, ..Default::default() };
        assert_eq!(tiles(&mut map, &area), [(4, 7)]);
        assert_eq!(center_tile(&mut map, &mut area), (4, 7));
    }

    #[test]
    fn the_tiles_of_a_rectangle_a_continent_and_the_towns() {
        let mut w = World { players: 4, ..World::default() };
        // columns from the cut left edge while x <= right as a float; tiles off the map left out
        assert_eq!(tiles(&mut w, &rect(-1.0, 1.0, 1.5, 2.0)), [(0, 1), (0, 2), (1, 1), (1, 2)]);
        let a = EeScenarioAreaRecord { select_mode: 1, anchor_x: 23, anchor_y: 4, ..Default::default() };
        assert_eq!(tiles(&mut w, &a), [(2, 0), (2, 1)]);
        // the towns holding the anchor, player 3's found first and appended last
        w.towns.insert(1, vec![(0, 0, 10, 10), (50, 50, 60, 60)]);
        w.towns.insert(3, vec![(5, 5, 20, 20)]);
        let b = EeScenarioAreaRecord { select_mode: 2, anchor_x: 6, anchor_y: 6, ..Default::default() };
        assert_eq!(tiles(&mut w, &b), [(1, 0), (3, 0)]);
        let c = EeScenarioAreaRecord { anchor_x: 99, anchor_y: 99, ..b };
        assert_eq!(tiles(&mut w, &c), [(99, 99)]);
        assert!(tiles(&mut w, &EeScenarioAreaRecord { select_mode: 3, ..b }).is_empty());
    }

    fn rect(l: f32, t: f32, r: f32, b: f32) -> EeScenarioAreaRecord {
        EeScenarioAreaRecord {
            left: l,
            top: t,
            right: r,
            bottom: b,
            center_x: -10000,
            center_y: -10000,
            ..Default::default()
        }
    }

    #[test]
    fn rectangles_hold_their_edges_and_centre_on_the_cast() {
        let mut w = World::default();
        let mut a = rect(2.0, 3.0, 7.0, 8.5);
        assert!(contains_tile(&mut w, &a, 2, 3) && contains_tile(&mut w, &a, 7, 8));
        assert!(!contains_tile(&mut w, &a, 7, 9) && !contains_tile(&mut w, &a, 1, 5));
        assert_eq!(center_tile(&mut w, &mut a), (4, 5));
        // cached: a moved rectangle keeps the centre until the cache is cleared
        a.left = 100.0;
        assert_eq!(center_tile(&mut w, &mut a), (4, 5));
        let mut n = rect(-7.0, -7.0, -2.0, -2.0);
        assert_eq!(center_tile(&mut w, &mut n), (-4, -4));
        assert!(w.log.is_empty());
    }

    #[test]
    fn continents_compare_the_anchor_first() {
        let mut w = World::default();
        let mut a =
            EeScenarioAreaRecord { select_mode: 1, anchor_x: 23, anchor_y: 4, center_x: -10000, ..Default::default() };
        assert!(contains_tile(&mut w, &a, 29, 0));
        assert!(!contains_tile(&mut w, &a, 30, 0));
        assert!(!contains_tile(&mut w, &a, -1, 0));
        assert_eq!(w.log[0], (23, 4));
        assert_eq!(center_tile(&mut w, &mut a), (25, 7));
    }

    #[test]
    fn towns_holding_the_anchor_take_the_tile_last_first() {
        let mut w = World { players: 4, ..World::default() };
        w.towns.insert(1, vec![(0, 0, 10, 10), (50, 50, 60, 60)]);
        w.towns.insert(3, vec![(5, 5, 20, 20)]);
        let mut a =
            EeScenarioAreaRecord { select_mode: 2, anchor_x: 6, anchor_y: 6, center_x: -10000, ..Default::default() };
        assert!(contains_tile(&mut w, &a, 15, 15));
        assert!(contains_tile(&mut w, &a, 1, 1));
        assert!(!contains_tile(&mut w, &a, 55, 55));
        // the first holder is player 3's town
        assert_eq!(center_tile(&mut w, &mut a), (12, 12));
        let mut b =
            EeScenarioAreaRecord { select_mode: 2, anchor_x: 99, anchor_y: 99, center_x: -10000, ..Default::default() };
        assert_eq!(center_tile(&mut w, &mut b), (99, 99));
        assert!(!contains_tile(&mut w, &b, 99, 99));
        // another mode holds nothing
        let c = EeScenarioAreaRecord { select_mode: 3, ..Default::default() };
        assert!(!contains_tile(&mut w, &c, 0, 0));
    }

    #[test]
    fn units_unset_off_map_or_by_tile() {
        let mut w = World::default();
        let mut a = rect(0.0, 0.0, 5.0, 5.0);
        assert!(contains_unit(&mut w, &a, (3, 3), None));
        a.anchor_x = -10000;
        assert!(!contains_unit(&mut w, &a, (3, 3), None));
        assert!(contains_unit(&mut w, &a, (-10000, 4), None));
        a.anchor_x = -1;
        a.anchor_y = -1;
        assert!(contains_unit(&mut w, &a, (-10000, 4), None));
        assert!(contains_unit(&mut w, &a, (-1, -1), Some((-1, -1))));
        assert!(contains_unit(&mut w, &a, (-10000, 4), Some((-10000, 4))));
        assert!(!contains_unit(&mut w, &a, (-10000, 4), Some((1, 4))));
    }
}
