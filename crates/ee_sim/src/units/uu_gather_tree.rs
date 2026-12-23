//! A full tree sends the gatherer along a line from its last eligible nearby drop site (or itself)
//! to the target. The nearby units and each tile's contents are detached before callbacks.

use crate::ids::{PlayerHandle, UnitClassHandle, UnitHandle};

const RESOURCE_WOOD: u32 = 3;

trait ForestMap {
    fn forest_id(&mut self, tile: [i32; 2]) -> u16;
    fn forest_size(&mut self, id: u16) -> u32;
}

impl ForestMap for super::uu_cases::View<'_> {
    fn forest_id(&mut self, [x, y]: [i32; 2]) -> u16 {
        let w = self.0;
        let Some(cm) = super::rec::order_terrain(w) else { return 0 };
        let forest = cm.area_at_in(
            w,
            crate::astar::cm_queries::CmArea::Forest,
            crate::astar::continent_grid::TilePoint { x, y },
        );
        crate::astar::objects::inspect_forest_in(w, forest, |f| f.id).unwrap_or(0)
    }
    fn forest_size(&mut self, id: u16) -> u32 {
        let w = self.0;
        let Some(cm) = super::rec::order_terrain(w) else { return 0 };
        cm.table_at(crate::astar::cm::EeAStarCmTable::Forests, usize::from(id))
            .map_or(0, |forest| crate::astar::cm_io::area_tile_count_in(w, forest) as u32)
    }
}

/// Read-only map and unit facts. A route is planned entirely before any
/// gather callbacks, while each later tile is read from the live map.
trait GatherMap: ForestMap {
    fn gather_class(
        &mut self,
        unit: Option<UnitHandle>,
        tree: Option<UnitHandle>,
        tile: [i32; 2],
    ) -> Option<Option<UnitClassHandle>>;
    fn resource_type(&mut self, unit: Option<UnitHandle>) -> u32;
    fn animal(&mut self, resource: Option<UnitHandle>) -> bool;
    fn tile(&mut self, unit: Option<UnitHandle>) -> [i32; 2];
    fn sight(&mut self, unit: Option<UnitHandle>) -> f32;
    fn units_in_radius(&mut self, center: [f32; 2], radius: f32) -> Vec<u64>;
    fn player(&mut self, unit: Option<UnitHandle>) -> Option<PlayerHandle>;
    fn accepts_wood(&mut self, unit: Option<UnitHandle>) -> bool;
    fn snapshot_units(&mut self, tile: [i32; 2]) -> Vec<u64>;
}

enum Load {
    Wood,
    Done,
}

trait GtHost {
    type Map<'w>: GatherMap;
    fn map<R>(&mut self, f: impl FnOnce(&mut Self::Map<'_>) -> R, sim_world: &crate::World) -> R;
    fn prepare(
        &mut self,
        unit: Option<UnitHandle>,
        resource: Option<UnitHandle>,
        after_search: bool,
        sim_world: &mut crate::World,
    ) -> Load;
    fn free_spot(&mut self, unit: Option<UnitHandle>, tree: Option<UnitHandle>, sim_world: &crate::World) -> bool;
    fn has_gather_point(&mut self, unit: Option<UnitHandle>, probe: Probe, sim_world: &crate::World) -> bool;
}

struct Route {
    forest: u16,
    start: [i32; 2],
    target: [i32; 2],
}

fn route(h: &mut impl GatherMap, unit: Option<UnitHandle>, resource: Option<UnitHandle>) -> Option<Route> {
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
        .find(|&site| h.player(UnitHandle::from_u64(site)) == player && h.accepts_wood(UnitHandle::from_u64(site)))
        .filter(|&site| site != 0)
        .unwrap_or(UnitHandle::opt_u64(unit));
    let start = h.tile(UnitHandle::from_u64(from));

    Some(Route { forest, start, target: tree_tile })
}

/// Keep the current tile's original unit order across a gather-point callback.
/// Read the next tile and every candidate's eligibility from the live world.
struct Walk {
    forest: u16,
    tiles: std::vec::IntoIter<[i32; 2]>,
    tile: [i32; 2],
    trees: std::vec::IntoIter<u64>,
}
#[derive(Clone, Copy)]
struct Probe {
    tree: Option<UnitHandle>,
    class: Option<UnitClassHandle>,
}
enum Decision {
    Finish(Option<UnitHandle>),
    Check(Probe),
}

impl Walk {
    fn start(
        map: &mut impl GatherMap,
        unit: Option<UnitHandle>,
        resource: Option<UnitHandle>,
    ) -> Option<(Self, Probe)> {
        let Route { forest, start, target } = route(map, unit, resource)?;
        if start == target {
            return None;
        }
        let mut walk = Self {
            forest,
            tiles: ee_base::math::u2d::line_tiles(start, target, 1.).into_iter(),
            tile: start,
            trees: Default::default(),
        };
        let probe = walk.next(map, unit)?;
        Some((walk, probe))
    }
    fn next(&mut self, map: &mut impl GatherMap, unit: Option<UnitHandle>) -> Option<Probe> {
        loop {
            for tree in self.trees.by_ref() {
                if tree != 0 && map.resource_type(UnitHandle::from_u64(tree)) == RESOURCE_WOOD {
                    if let Some(class) = map.gather_class(unit, UnitHandle::from_u64(tree), self.tile) {
                        return Some(Probe { tree: UnitHandle::from_u64(tree), class });
                    }
                }
            }
            self.tile = self.tiles.next()?;
            self.trees = map.snapshot_units(self.tile).into_iter();
        }
    }
}

/// Return the first reachable alternative tree in the same forest, or zero.
fn gather_next_tree<H: GtHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    resource: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> Option<UnitHandle> {
    if matches!(h.prepare(unit, resource, false, sim_world), Load::Done) {
        return None;
    }
    if h.free_spot(unit, resource, sim_world) {
        // Recheck the live class after the spot search. Never discard the
        // worker's load a second time if the target changed during a draw.
        h.prepare(unit, resource, true, sim_world);
        return None;
    }
    let Some((mut walk, mut probe)) = h.map(|map| Walk::start(map, unit, resource), sim_world) else { return None };
    loop {
        let available = h.has_gather_point(unit, probe, sim_world);
        match h.map(
            |map| {
                if available && map.forest_id(walk.tile) == walk.forest {
                    return Decision::Finish(probe.tree);
                }
                walk.next(map, unit).map_or(Decision::Finish(None), Decision::Check)
            },
            sim_world,
        ) {
            Decision::Finish(found) => return found,
            Decision::Check(next) => probe = next,
        }
    }
}

fn prepare_load(world: &mut crate::World, unit: Option<UnitHandle>, resource: Option<UnitHandle>) -> u32 {
    use crate::units::rec;
    let kind = rec::unit_in(world, resource).map_or(0, |target| target.unit.mResourceType);
    if let Some(worker) = rec::unit_mut_in(world, unit) {
        if worker.unit.mResourceAmount > 0 && worker.unit.mResourceType != kind {
            worker.unit.mResourceAmount = 0;
        }
    }
    kind
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::units::{rec, unit_geom, uu_cases::View};
    struct Game<'a> {
        owner: &'a dyn crate::world::game_hooks::GameWorld,
    }

    impl GatherMap for View<'_> {
        fn gather_class(
            &mut self,
            unit: Option<UnitHandle>,
            tree: Option<UnitHandle>,
            [x, y]: [i32; 2],
        ) -> Option<Option<UnitClassHandle>> {
            crate::units::eu_body::gather_class_in(
                self.0,
                (UnitHandle::opt_u64(unit), UnitHandle::opt_u64(tree)),
                (x.into(), y.into()),
                (false, false),
            )
        }
        fn resource_type(&mut self, unit: Option<UnitHandle>) -> u32 {
            rec::unit_in(self.0, unit).map(|u| u.unit.mResourceType).unwrap_or_default()
        }
        fn animal(&mut self, resource: Option<UnitHandle>) -> bool {
            rec::unit_and_class_in(self.0, resource)
                .map(|(_, cls)| cls.is_some_and(|c| c.fields.mFamily == 0x11))
                .unwrap_or(false)
        }
        fn tile(&mut self, unit: Option<UnitHandle>) -> [i32; 2] {
            rec::unit_in(self.0, unit).map(|u| [u.rts.mTileX, u.rts.mTileY]).unwrap_or_default()
        }
        fn sight(&mut self, unit: Option<UnitHandle>) -> f32 {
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
        fn player(&mut self, unit: Option<UnitHandle>) -> Option<PlayerHandle> {
            PlayerHandle::from_u64(rec::player_handle_in(
                self.0,
                rec::unit_in(self.0, unit).and_then(|u| u.rts.mPlayer),
            ))
        }
        fn accepts_wood(&mut self, unit: Option<UnitHandle>) -> bool {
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
        fn map<R>(&mut self, f: impl FnOnce(&mut Self::Map<'_>) -> R, sim_world: &crate::World) -> R {
            crate::units::uu_cases::read_records_in(self.owner, f, sim_world)
        }

        fn prepare(
            &mut self,
            unit: Option<UnitHandle>,
            resource: Option<UnitHandle>,
            after_search: bool,
            sim_world: &mut crate::World,
        ) -> Load {
            use crate::units::{cu_body::game::Game as Host, cu_misc, step::StepUnit};
            let mut host = Host::for_owner(self.owner);
            cu_misc::replace_resource_if(
                &mut host,
                StepUnit::Handle(unit),
                resource,
                |step| {
                    if !after_search && prepare_load(step.world, step.handle, resource) == RESOURCE_WOOD {
                        return Err(Load::Wood);
                    }
                    if View(step.world).animal(resource) {
                        return Err(Load::Done);
                    }
                    Ok(())
                },
                sim_world,
            )
            .map_or_else(|state| state, |_| Load::Done)
        }
        fn free_spot(&mut self, unit: Option<UnitHandle>, tree: Option<UnitHandle>, sim_world: &crate::World) -> bool {
            crate::units::uu_note::gather_spot(&sim_world.unit_diagnostics.gather_spot, |spot| {
                crate::units::uu_ffi::find_resource_spot_in(self.owner, unit, tree, spot, sim_world)
            })
        }
        fn has_gather_point(&mut self, unit: Option<UnitHandle>, probe: Probe, sim_world: &crate::World) -> bool {
            crate::units::ucn_noted::has_gather_point(
                self.owner,
                crate::units::unit_queries::UnitQueries { class: probe.class, unit: UnitHandle::opt_u64(unit) },
                UnitHandle::opt_u64(probe.tree),
                sim_world,
            )
        }
    }
    pub fn ee_units_gather_next_tree(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        resource: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        gather_next_tree(&mut Game { owner }, unit, resource, sim_world)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_gatherers_find_the_target_forest_and_its_remaining_size() {
        use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable as Table};
        use crate::astar::continent::EeAStarContinentList;
        use crate::astar::continent_grid::TilePoint;
        use crate::units::uu_cases::View;

        let mut w = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.));
        map.rts.mSize = 4;
        w.install_map(map);
        let (_, land) = w.areas_mut().alloc(Table::Continents);
        w.areas_mut().continent_mut(land).unwrap().rec.lists_mut().add_id(EeAStarContinentList::Forests, 1);
        let (_, forest) = w.areas_mut().alloc(Table::Forests);
        w.areas_mut().forest_mut(forest).unwrap().rec.id = 1;
        let points: Vec<_> = (0..3).flat_map(|y| (0..3).rev().map(move |x| TilePoint { x, y })).collect();
        crate::astar::cm_host::area_create_in(&mut w, forest, &points);
        let mut cm = EeAStarCmRecord::new();
        cm.width = 4;
        cm.height = 4;
        cm.continent_ids = Some(vec![1; 16].into());
        cm.tables_mut().tables[Table::Continents as usize] = vec![None, Some(land)];
        cm.tables_mut().tables[Table::Forests as usize] = vec![None, Some(forest)];
        crate::astar::pm::install_standalone(&mut w, cm);

        assert_eq!(View(&w).forest_id([1, 1]), 0);
        w.set_standalone_rate(2, 1.);
        let mut view = View(&w);
        let id = view.forest_id([1, 1]);
        assert_eq!(id, 1);
        assert_eq!(view.forest_size(id), 9);
        assert_eq!(view.forest_id([3, 3]), 0);
        assert_eq!(view.forest_size(0), 0);
        crate::astar::cm_host::area_create_in(&mut w, forest, &points[..1]);
        assert_eq!(View(&w).forest_size(id), 1);
    }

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
        became_animal: bool,
        gathered: Option<u64>,
        tiles: Vec<[i32; 2]>,
        forests: Vec<[i32; 2]>,
        tried: Vec<u64>,
        target: [i32; 2],
        tree_forest: u16,
        change_class: bool,
        checked: Vec<Probe>,
        forest_size: u32,
    }
    impl ForestMap for Mock {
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
    }
    impl GatherMap for Mock {
        fn gather_class(
            &mut self,
            unit: Option<UnitHandle>,
            tree: Option<UnitHandle>,
            tile: [i32; 2],
        ) -> Option<Option<UnitClassHandle>> {
            match (UnitHandle::opt_u64(unit), UnitHandle::opt_u64(tree), tile) {
                (UNIT, 9, [7, 7]) => Some(Some(UnitClassHandle::fixture(42))),
                (UNIT, 10, [7, 7]) if self.change_class && !self.checked.is_empty() => {
                    Some(Some(UnitClassHandle::fixture(43)))
                }
                _ => None,
            }
        }
        fn resource_type(&mut self, _: Option<UnitHandle>) -> u32 {
            self.kind
        }
        fn animal(&mut self, _: Option<UnitHandle>) -> bool {
            self.is_animal
        }
        fn tile(&mut self, unit: Option<UnitHandle>) -> [i32; 2] {
            match UnitHandle::opt_u64(unit) {
                UNIT => [5, 5],
                TREE => self.target,
                unit => [unit as i32, 0],
            }
        }
        fn sight(&mut self, _: Option<UnitHandle>) -> f32 {
            7.5
        }
        fn units_in_radius(&mut self, center: [f32; 2], radius: f32) -> Vec<u64> {
            self.queries.push((center, radius));
            std::mem::take(&mut self.nearby)
        }
        fn player(&mut self, unit: Option<UnitHandle>) -> Option<PlayerHandle> {
            if unit == UnitHandle::from_raw(6) {
                PlayerHandle::from_raw(77)
            } else {
                None
            }
        }
        fn accepts_wood(&mut self, unit: Option<UnitHandle>) -> bool {
            self.tried.push(UnitHandle::opt_u64(unit));
            unit != UnitHandle::from_raw(5)
        }
        fn snapshot_units(&mut self, tile: [i32; 2]) -> Vec<u64> {
            self.tiles.push(tile);
            if tile == [7, 7] && self.change_class && self.checked.is_empty() {
                vec![9, 10]
            } else if tile == [7, 7] {
                vec![9]
            } else {
                vec![]
            }
        }
    }

    impl GtHost for Mock {
        type Map<'w> = Self;
        fn map<R>(&mut self, f: impl FnOnce(&mut Self::Map<'_>) -> R, _sim_world: &crate::World) -> R {
            self.map_reads += 1;
            f(self)
        }

        fn prepare(
            &mut self,
            _: Option<UnitHandle>,
            resource: Option<UnitHandle>,
            after_search: bool,
            _sim_world: &mut crate::World,
        ) -> Load {
            if !after_search {
                if self.load.0 > 0 && self.load.1 != self.kind {
                    self.load.0 = 0;
                }
                if self.kind == RESOURCE_WOOD {
                    return Load::Wood;
                }
            }
            if !self.animal(resource) {
                self.gathered = Some(UnitHandle::opt_u64(resource));
            }
            Load::Done
        }
        fn free_spot(&mut self, _: Option<UnitHandle>, _: Option<UnitHandle>, _sim_world: &crate::World) -> bool {
            if self.became_animal {
                self.is_animal = true;
                self.load = (8, 2);
            }
            self.free
        }
        fn has_gather_point(&mut self, unit: Option<UnitHandle>, probe: Probe, _sim_world: &crate::World) -> bool {
            self.checked.push(probe);
            if self.change_class {
                (unit, probe.tree, probe.class)
                    == (UnitHandle::from_u64(UNIT), UnitHandle::from_raw(10), Some(UnitClassHandle::fixture(43)))
            } else {
                (unit, probe.tree, probe.class)
                    == (UnitHandle::from_u64(UNIT), UnitHandle::from_raw(9), Some(UnitClassHandle::fixture(42)))
            }
        }
    }
    #[test]
    fn another_resource_but_an_animal_is_gathered_directly() {
        let sim_world = &mut crate::World::new();
        let mut h = Mock { kind: 1, load: (8, RESOURCE_WOOD), ..Default::default() };
        assert_eq!(gather_next_tree(&mut h, UnitHandle::from_u64(UNIT), UnitHandle::from_u64(TREE), sim_world), None);
        assert_eq!(h.load.0, 0);
        assert_eq!(h.gathered, Some(TREE));
        h.is_animal = true;
        h.gathered = None;
        gather_next_tree(&mut h, UnitHandle::from_u64(UNIT), UnitHandle::from_u64(TREE), sim_world);
        assert_eq!(h.gathered, None);
        assert_eq!(h.map_reads, 0);
    }
    #[test]
    fn a_tree_with_a_free_spot_is_kept() {
        let sim_world = &mut crate::World::new();
        let mut h = Mock { kind: RESOURCE_WOOD, free: true, load: (5, RESOURCE_WOOD), ..Default::default() };
        assert_eq!(gather_next_tree(&mut h, UnitHandle::from_u64(UNIT), UnitHandle::from_u64(TREE), sim_world), None);
        assert_eq!(h.load.0, 5);
        assert!(h.forests.is_empty());
        assert_eq!(h.map_reads, 0);
        assert_eq!(h.gathered, Some(TREE));
    }
    #[test]
    fn a_spot_search_can_change_the_target_and_the_load_before_assignment() {
        let sim_world = &mut crate::World::new();
        let mut h = Mock { kind: RESOURCE_WOOD, free: true, became_animal: true, ..Default::default() };
        assert_eq!(gather_next_tree(&mut h, UnitHandle::from_u64(UNIT), UnitHandle::from_u64(TREE), sim_world), None);
        assert_eq!(h.load, (8, 2));
        assert_eq!(h.gathered, None);
    }
    #[test]
    fn a_full_tree_gives_way_to_one_on_the_line() {
        let sim_world = &mut crate::World::new();
        let mut h =
            Mock { kind: RESOURCE_WOOD, target: [10, 10], forest_size: 3, tree_forest: 4, ..Default::default() };
        assert_eq!(
            gather_next_tree(&mut h, UnitHandle::from_u64(UNIT), UnitHandle::from_u64(TREE), sim_world),
            UnitHandle::from_raw(9)
        );
        assert_eq!(h.tiles, [[5, 5], [6, 6], [7, 7]]);
        h.tree_forest = 5;
        assert_eq!(gather_next_tree(&mut h, UnitHandle::from_u64(UNIT), UnitHandle::from_u64(TREE), sim_world), None);
    }
    #[test]
    fn choosing_the_target_tile_as_drop_site_ends_after_one_map_read() {
        let sim_world = &mut crate::World::new();
        let mut h = Mock {
            kind: RESOURCE_WOOD,
            target: [4, 0],
            nearby: vec![3, 4, 5, 6],
            forest_size: 2,
            ..Default::default()
        };
        assert_eq!(gather_next_tree(&mut h, UnitHandle::from_u64(UNIT), UnitHandle::from_u64(TREE), sim_world), None);
        assert_eq!(h.map_reads, 1);
        assert_eq!(h.tried, [5, 4]);
        assert!(h.tiles.is_empty());
    }

    #[test]
    fn the_last_friendly_drop_site_that_accepts_the_load_starts_the_line() {
        let sim_world = &mut crate::World::new();
        let mut h = Mock {
            kind: RESOURCE_WOOD,
            target: [8, 12],
            nearby: vec![3, 4, 5, 6],
            forest_size: 2,
            ..Default::default()
        };
        assert_eq!(gather_next_tree(&mut h, UnitHandle::from_u64(UNIT), UnitHandle::from_u64(TREE), sim_world), None);
        assert_eq!(h.queries, [([8., 12.], 7.5)]);
        assert_eq!(h.tried, [5, 4]);
        assert_eq!(h.tiles[0], [4, 0]);
    }

    #[test]
    fn callback_retains_the_tile_snapshot_but_refreshes_the_worker_class() {
        let sim_world = &mut crate::World::new();
        let mut h = Mock {
            kind: RESOURCE_WOOD,
            target: [10, 10],
            forest_size: 3,
            tree_forest: 4,
            change_class: true,
            ..Default::default()
        };
        assert_eq!(
            gather_next_tree(&mut h, UnitHandle::from_u64(UNIT), UnitHandle::from_u64(TREE), sim_world),
            UnitHandle::from_raw(10)
        );
        assert_eq!(h.tiles, [[5, 5], [6, 6], [7, 7]]);
        assert_eq!(
            h.checked
                .iter()
                .map(|p| (UnitHandle::opt_u64(p.tree), UnitClassHandle::opt_u64(p.class)))
                .collect::<Vec<_>>(),
            [(9, 42), (10, 43)]
        );
        assert_eq!(h.map_reads, 3);
    }

    #[test]
    fn prepare_load_only_discards_positive_incompatible_cargo() {
        use crate::world::Unit;
        let mut world = crate::World::new();
        let (worker, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        let mut tree = Box::new(Unit::new(false));
        tree.unit.mResourceType = RESOURCE_WOOD;
        let (_, resource) = world.units_mut().insert(tree, false);
        for (kind, amount, expected) in [(2, 5, 0), (2, -5, -5), (RESOURCE_WOOD, 5, 5)] {
            let u = world.units_mut().get_mut(worker).unwrap();
            u.unit.mResourceType = kind;
            u.unit.mResourceAmount = amount;
            assert_eq!(
                prepare_load(&mut world, UnitHandle::from_u64(unit), UnitHandle::from_u64(resource)),
                RESOURCE_WOOD
            );
            assert_eq!(world.units().get(worker).unwrap().unit.mResourceAmount, expected);
        }
    }
}
