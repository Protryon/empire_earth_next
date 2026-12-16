//! A full tree sends the gatherer along a line from its last eligible nearby drop site (or itself)
//! to the target. The nearby units and each tile's contents are detached before callbacks.

const RESOURCE_WOOD: u32 = 3;

/// Read-only map and unit facts. A route is planned entirely before any
/// gather callbacks, while each later tile is read from the live map.
pub trait GatherMap {
    fn resource_type(&mut self, unit: u64) -> u32;
    fn animal(&mut self, resource: u64) -> bool;
    fn tile(&mut self, unit: u64) -> [i32; 2];
    fn forest_id(&mut self, tile: [i32; 2]) -> u16;
    fn forest_size(&mut self, id: u16) -> u32;
    fn sight(&mut self, unit: u64) -> f32;
    fn units_in_radius(&mut self, center: [f32; 2], radius: f32) -> Vec<u64>;
    fn player(&mut self, unit: u64) -> u64;
    fn accepts_wood(&mut self, unit: u64) -> bool;
    fn snapshot_units(&mut self, tile: [i32; 2]) -> Vec<u64>;
}

pub trait GtHost {
    type Map<'w>: GatherMap;
    fn map<R>(&mut self, f: impl FnOnce(&mut Self::Map<'_>) -> R) -> R;
    fn load(&mut self, unit: u64, resource: u64) -> (i32, u32, u32);
    fn clear_load(&mut self, unit: u64);
    fn free_spot(&mut self, unit: u64, tree: u64) -> bool;
    fn set_gathered(&mut self, unit: u64, resource: u64);
    fn can_gather(&mut self, unit: u64, tree: u64, tile: [i32; 2]) -> bool;
    fn has_gather_point(&mut self, unit: u64, tree: u64) -> bool;
}

struct Route {
    forest: u16,
    start: [i32; 2],
    target: [i32; 2],
}

fn route(h: &mut impl GatherMap, unit: u64, resource: u64) -> Option<Route> {
    let tree_tile = h.tile(resource);
    let forest = h.forest_id(tree_tile);
    if h.forest_size(forest) <= 1 {
        return None;
    }
    let radius = h.sight(unit);
    let nearby = h.units_in_radius(tree_tile.map(|n| n as f32), radius);
    let player = h.player(unit);
    let from = nearby
        .into_iter()
        .rev()
        .find(|&site| h.player(site) == player && h.accepts_wood(site))
        .filter(|&site| site != 0)
        .unwrap_or(unit);
    let start = h.tile(from);

    Some(Route { forest, start, target: tree_tile })
}

/// Return the first reachable alternative tree in the same forest, or zero.
pub fn gather_next_tree<H: GtHost + ?Sized>(h: &mut H, unit: u64, resource: u64) -> u64 {
    let (amount, carried, kind) = h.load(unit, resource);
    if amount > 0 && carried != kind {
        h.clear_load(unit);
    }
    if kind != RESOURCE_WOOD || h.free_spot(unit, resource) {
        if !h.map(|map| map.animal(resource)) {
            h.set_gathered(unit, resource);
        }
        return 0;
    }
    let Some(Route { forest, start, target }) = h.map(|map| route(map, unit, resource)) else {
        return 0;
    };
    if start == target {
        return 0;
    }
    for tile in ee_base::math::u2d::line_tiles(start, target, 1.0) {
        for tree in h.map(|map| map.snapshot_units(tile)) {
            if tree != 0
                && h.map(|map| map.resource_type(tree)) == RESOURCE_WOOD
                && h.can_gather(unit, tree, tile)
                && h.has_gather_point(unit, tree)
                && h.map(|map| map.forest_id(tile)) == forest
            {
                return tree;
            }
        }
    }
    0
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::units::{rec, unit_geom, uu_cases::View};
    struct Game<'a> {
        owner: &'a dyn crate::world::game_hooks::GameWorld,
        history: Option<std::sync::Arc<std::sync::Mutex<[f32; 3]>>>,
    }

    impl GatherMap for View<'_> {
        fn resource_type(&mut self, unit: u64) -> u32 {
            rec::unit_in(self.0, unit).map(|u| u.unit.mResourceType).unwrap_or_default()
        }
        fn animal(&mut self, resource: u64) -> bool {
            rec::unit_and_class_in(self.0, resource)
                .map(|(_, cls)| cls.is_some_and(|c| c.fields.mFamily == 0x11))
                .unwrap_or(false)
        }
        fn tile(&mut self, unit: u64) -> [i32; 2] {
            rec::unit_in(self.0, unit).map(|u| [u.rts.mTileX, u.rts.mTileY]).unwrap_or_default()
        }
        fn forest_id(&mut self, [x, y]: [i32; 2]) -> u16 {
            let w = self.0;
            let Some(cm) = crate::astar::world_view::RegisteredManager::in_world(w).record() else { return 0 };
            let forest = cm.area_at_in(
                w,
                crate::astar::cm_queries::CmArea::Forest,
                crate::astar::continent_grid::TilePoint { x, y },
            );
            if forest == 0 {
                return 0;
            }
            crate::astar::objects::inspect_forest_in(w, forest, |f| f.id).unwrap_or(0)
        }
        fn forest_size(&mut self, id: u16) -> u32 {
            let w = self.0;
            let Some(cm) = crate::astar::world_view::RegisteredManager::in_world(w).record() else { return 0 };
            let forest = cm.tables().tables[crate::astar::cm::EeAStarCmTable::Forests as usize]
                .get(usize::from(id))
                .copied()
                .unwrap_or(0);
            if forest == 0 {
                0
            } else {
                crate::astar::cm_io::area_tile_count_in(w, forest) as u32
            }
        }
        fn sight(&mut self, unit: u64) -> f32 {
            unit_geom::geometry_in(self.0, unit, |_, u| {
                Some(u.stats().map_or(0., |s| s.upgrade().fields.mLineOfSight + u.sight()))
            })
            .unwrap_or_default()
        }
        fn units_in_radius(&mut self, center: [f32; 2], radius: f32) -> Vec<u64> {
            use crate::units::{uu_ffi, uu_reads};
            let mut units = Vec::new();
            if let Some(rect) = uu_reads::radius_rect(center, radius) {
                uu_ffi::collect_matching(self.0, rect, uu_ffi::RegionFilter::All, &mut units);
            }
            units
        }
        fn player(&mut self, unit: u64) -> u64 {
            rec::player_handle_in(self.0, rec::unit_in(self.0, unit).and_then(|u| u.rts.mPlayer))
        }
        fn accepts_wood(&mut self, unit: u64) -> bool {
            if !rec::unit_and_class_in(self.0, unit)
                .map(|(_, cls)| cls.is_some_and(|c| c.fields.is_drop_site()))
                .unwrap_or(false)
            {
                return false;
            }
            let kind = self.resource_type(unit);
            kind == RESOURCE_WOOD || u64::from(kind) == crate::units::goal_view::RESOURCE_ANY
        }
        fn snapshot_units(&mut self, [x, y]: [i32; 2]) -> Vec<u64> {
            self.0
                .map()
                .and_then(|map| map.tile(x.into(), y.into()))
                .map(crate::world::Tile::unit_snapshot)
                .unwrap_or_default()
        }
    }

    impl GtHost for Game<'_> {
        type Map<'w> = View<'w>;
        fn map<R>(&mut self, f: impl FnOnce(&mut Self::Map<'_>) -> R) -> R {
            crate::units::uu_cases::read_records_in(self.owner, f)
        }

        fn load(&mut self, unit: u64, resource: u64) -> (i32, u32, u32) {
            crate::units::unit_queries::UnitQueries { unit, class: 0 }.inspect_link_for(self.owner, |world, u| {
                self.history = Some(world.unit_diagnostics.gather_spot.get_or_init(Default::default).clone());
                let (amount, carried) = u.map(|u| (u.unit.mResourceAmount, u.unit.mResourceType)).unwrap_or_default();
                (amount, carried, View(world).resource_type(resource))
            })
        }
        fn clear_load(&mut self, unit: u64) {
            self.owner.update(|w| crate::units::cu_view::UnitEdit::ResourceAmount(0).apply_in(w, unit));
        }
        fn free_spot(&mut self, unit: u64, tree: u64) -> bool {
            crate::units::uu_note::gather_spot(
                self.history.as_deref().expect("tree load precedes the search"),
                |spot| crate::units::uu_ffi::find_resource_spot_in(self.owner, unit, tree, spot),
            )
        }
        fn set_gathered(&mut self, unit: u64, resource: u64) {
            crate::units::cu_misc::set_gathered_resource(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                unit,
                resource,
            );
        }
        fn can_gather(&mut self, unit: u64, tree: u64, [x, y]: [i32; 2]) -> bool {
            crate::units::eu_body::game::run_can_gather_in(
                self.owner,
                (unit, tree),
                (x.into(), y.into()),
                (false, false),
            )
        }
        fn has_gather_point(&mut self, unit: u64, tree: u64) -> bool {
            crate::units::ucn_noted::ee_units_ucn_has_gather_point(
                self.owner,
                self.owner.inspect(|w| rec::unit_class_handle_in(w, unit)),
                unit,
                tree,
            )
        }
    }
    pub fn ee_units_gather_next_tree(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, resource: u64) -> u64 {
        gather_next_tree(&mut Game { owner, history: None }, unit, resource)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const UNIT: u64 = 1;
    const TREE: u64 = 2;
    #[derive(Default)]
    struct Mock {
        map_reads: usize,
        nearby: Vec<u64>,
        queries: Vec<([f32; 2], f32)>,
        load: (i32, u32),
        kind: u32,
        is_animal: bool,
        free: bool,
        gathered: Option<u64>,
        tiles: Vec<[i32; 2]>,
        forests: Vec<[i32; 2]>,
        tried: Vec<u64>,
        target: [i32; 2],
        tree_forest: u16,
        forest_size: u32,
    }
    impl GatherMap for Mock {
        fn resource_type(&mut self, _: u64) -> u32 {
            self.kind
        }
        fn animal(&mut self, _: u64) -> bool {
            self.is_animal
        }
        fn tile(&mut self, unit: u64) -> [i32; 2] {
            match unit {
                UNIT => [5, 5],
                TREE => self.target,
                _ => [unit as i32, 0],
            }
        }
        fn forest_id(&mut self, tile: [i32; 2]) -> u16 {
            self.forests.push(tile);
            if tile == self.target {
                4
            } else {
                self.tree_forest
            }
        }
        fn forest_size(&mut self, id: u16) -> u32 {
            assert_eq!(id, 4);
            self.forest_size
        }
        fn sight(&mut self, _: u64) -> f32 {
            7.5
        }
        fn units_in_radius(&mut self, center: [f32; 2], radius: f32) -> Vec<u64> {
            self.queries.push((center, radius));
            std::mem::take(&mut self.nearby)
        }
        fn player(&mut self, unit: u64) -> u64 {
            if unit == 6 {
                77
            } else {
                0
            }
        }
        fn accepts_wood(&mut self, unit: u64) -> bool {
            self.tried.push(unit);
            unit != 5
        }
        fn snapshot_units(&mut self, tile: [i32; 2]) -> Vec<u64> {
            self.tiles.push(tile);
            if tile == [7, 7] {
                vec![9]
            } else {
                vec![]
            }
        }
    }

    impl GtHost for Mock {
        type Map<'w> = Self;
        fn map<R>(&mut self, f: impl FnOnce(&mut Self::Map<'_>) -> R) -> R {
            self.map_reads += 1;
            f(self)
        }

        fn load(&mut self, _: u64, _: u64) -> (i32, u32, u32) {
            (self.load.0, self.load.1, self.kind)
        }
        fn clear_load(&mut self, _: u64) {
            self.load.0 = 0
        }
        fn free_spot(&mut self, _: u64, _: u64) -> bool {
            self.free
        }
        fn set_gathered(&mut self, _: u64, resource: u64) {
            self.gathered = Some(resource)
        }
        fn can_gather(&mut self, unit: u64, tree: u64, tile: [i32; 2]) -> bool {
            (unit, tree, tile) == (UNIT, 9, [7, 7])
        }
        fn has_gather_point(&mut self, unit: u64, tree: u64) -> bool {
            (unit, tree) == (UNIT, 9)
        }
    }
    #[test]
    fn another_resource_but_an_animal_is_gathered_directly() {
        let mut h = Mock { kind: 1, load: (8, RESOURCE_WOOD), ..Default::default() };
        assert_eq!(gather_next_tree(&mut h, UNIT, TREE), 0);
        assert_eq!(h.load.0, 0);
        assert_eq!(h.gathered, Some(TREE));
        h.is_animal = true;
        h.gathered = None;
        gather_next_tree(&mut h, UNIT, TREE);
        assert_eq!(h.gathered, None);
    }
    #[test]
    fn a_tree_with_a_free_spot_is_kept() {
        let mut h = Mock { kind: RESOURCE_WOOD, free: true, load: (5, RESOURCE_WOOD), ..Default::default() };
        assert_eq!(gather_next_tree(&mut h, UNIT, TREE), 0);
        assert_eq!(h.load.0, 5);
        assert!(h.forests.is_empty());
        assert_eq!(h.gathered, Some(TREE));
    }
    #[test]
    fn a_full_tree_gives_way_to_one_on_the_line() {
        let mut h =
            Mock { kind: RESOURCE_WOOD, target: [10, 10], forest_size: 3, tree_forest: 4, ..Default::default() };
        assert_eq!(gather_next_tree(&mut h, UNIT, TREE), 9);
        assert_eq!(h.tiles, [[5, 5], [6, 6], [7, 7]]);
        h.tree_forest = 5;
        assert_eq!(gather_next_tree(&mut h, UNIT, TREE), 0);
    }
    #[test]
    fn choosing_the_target_tile_as_drop_site_ends_after_one_map_read() {
        let mut h = Mock {
            kind: RESOURCE_WOOD,
            target: [4, 0],
            nearby: vec![3, 4, 5, 6],
            forest_size: 2,
            ..Default::default()
        };
        assert_eq!(gather_next_tree(&mut h, UNIT, TREE), 0);
        assert_eq!(h.map_reads, 1);
        assert_eq!(h.tried, [5, 4]);
        assert!(h.tiles.is_empty());
    }

    #[test]
    fn the_last_friendly_drop_site_that_accepts_the_load_starts_the_line() {
        let mut h = Mock {
            kind: RESOURCE_WOOD,
            target: [8, 12],
            nearby: vec![3, 4, 5, 6],
            forest_size: 2,
            ..Default::default()
        };
        assert_eq!(gather_next_tree(&mut h, UNIT, TREE), 0);
        assert_eq!(h.queries, [([8., 12.], 7.5)]);
        assert_eq!(h.tried, [5, 4]);
        assert_eq!(h.tiles[0], [4, 0]);
    }
}
