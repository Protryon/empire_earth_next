//! A storm first picks its destination, then its origin. Each draw and
//! capture write can change the area consulted by the next read.

use super::{is_rain, is_snow};
use crate::astar::{
    cm::{EeAStarCmRecord, EeAStarCmTable},
    cm_inline::{AreaResult, AreaSample, TerrainRegion},
    modifier_obj::GraphPlanner,
};
use crate::ids::PlayerId;
use crate::units::player_lists::StormTowns;
use crate::world::{game_hooks::GameWorld, WorldView};
use ee_base::random::RandomStream;
#[cfg(test)]
use std::sync::Arc;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct StormRoute {
    pub start: [i32; 2],
    pub goal: [i32; 2],
}

/// Route geometry depends on precipitation. Severity is handled by the storm timer.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Precipitation {
    Rain,
    Snow,
    Other,
}

impl From<i32> for Precipitation {
    fn from(value: i32) -> Self {
        if is_rain(value) {
            Self::Rain
        } else if is_snow(value) {
            Self::Snow
        } else {
            Self::Other
        }
    }
}

#[derive(Clone, Copy)]
struct RouteInputs<'a> {
    last_slot: PlayerId,
    terrain: &'a EeAStarCmRecord,
}

enum Request<'a> {
    Endpoints(&'a RandomStream),
    Spawn(&'a RandomStream),
    Existing(StormRoute),
}

impl Request<'_> {
    fn random(&self) -> &RandomStream {
        match self {
            Self::Endpoints(random) | Self::Spawn(random) => random,
            Self::Existing(_) => unreachable!("an existing route never samples endpoints"),
        }
    }
}

struct RoutePlan {
    route: StormRoute,
    map_size: Option<i32>,
}

impl RoutePlan {
    fn read(world: &crate::World, route: StormRoute) -> Self {
        let size = crate::astar::world_view::storm_map(world).expect("storm map").rts.mSize;
        Self { route, map_size: Some(size) }
    }
}

enum Choice {
    Footprint(StormRoute),
    Player,
    Town(usize),
    Destination(u64),
    Origin,
    Fallback,
    Sample(AreaSample),
}

enum Draw {
    Ready(RoutePlan),
    Slot(i32),
    Town(StormTowns),
    Point(crate::astar::cm_inline::PointDraw),
}

impl Choice {
    /// Resolve all consecutive lookups in the current world. Only owned draw
    /// inputs leave this phase, since tracing can replace the roster or terrain.
    fn prepare(
        self,
        world: &crate::World,
        inputs: Option<RouteInputs<'_>>,
        climate: Precipitation,
        goal: &mut Option<[i32; 2]>,
    ) -> Draw {
        let terrain = inputs.map(|setup| setup.terrain);
        let largest = |category| {
            let cm = terrain.or(world.continent_record.as_deref()).expect("registered continent manager");
            let index = cm.largest_continent_in(world, category) as u16 as usize;
            cm.table(EeAStarCmTable::Continents)[index]
        };
        let published = || WorldView::from_world(world).expect("published weather world");
        let area = match self {
            Self::Footprint(route) => return Draw::Ready(RoutePlan::read(world, route)),
            Self::Player => return Draw::Slot(published().num_players() as i32),
            Self::Town(slot) => {
                let player = match inputs {
                    Some(_) => PlayerId::from_index(slot)
                        .and_then(|id| world.player(id))
                        .filter(|player| player.lists.is_some())
                        .map_or(0, crate::world::Player::as_handle),
                    None => published().rts().get().mPlayers[slot] as u64,
                };
                if player != 0 {
                    if let Some(towns) = StormTowns::read(world, player) {
                        return Draw::Town(towns);
                    }
                }
                largest(1)
            }
            Self::Destination(0) => largest(1),
            Self::Destination(town) => town,
            Self::Origin => largest(2),
            Self::Fallback => 0,
            Self::Sample(next) => {
                let point = next.read_with_terrain(world, terrain);
                match point.resolved() {
                    // No cliff or hill. Reuse this read for the largest fallback.
                    Some(AreaResult::Miss) => 0,
                    // A town hull can supply the destination immediately.
                    // Snow still needs its coin draw before selecting terrain.
                    Some(AreaResult::Hit(at)) if goal.is_none() && climate != Precipitation::Snow => {
                        *goal = Some(at);
                        if climate == Precipitation::Rain {
                            largest(2)
                        } else {
                            0
                        }
                    }
                    _ => return Draw::Point(point),
                }
            }
        };
        let area = if area == 0 { largest(0) } else { area };
        Draw::Point(AreaSample::at(area).read(world))
    }
}

/// Reserve the archive slot even when graphics detail suppresses the
/// corresponding effect. Later gameplay requests share this sequence.
pub struct StormFootprint {
    pub handle: u32,
    pub tiles: Vec<[i32; 2]>,
}

/// The live effects manager may attach a visual between footprint creation
/// and path submission. A standalone match submits the same request directly.
#[cfg(not(test))]
#[must_use]
pub struct PendingStorm<'a> {
    owner: &'a dyn GameWorld,
    state: super::StormState,
    footprint: StormFootprint,
}

#[cfg(not(test))]
impl<'a> PendingStorm<'a> {
    pub fn prepare(
        owner: &'a dyn GameWorld,
        kind: super::StormKind,
        random: &RandomStream,
        sim_world: &mut crate::World,
    ) -> Self {
        Self::create(owner, kind, random, None, sim_world)
    }

    fn create(
        owner: &'a dyn GameWorld,
        kind: super::StormKind,
        random: &RandomStream,
        inputs: Option<RouteInputs<'_>>,
        sim_world: &mut crate::World,
    ) -> Self {
        let climate = (kind as i32).into();
        let plan = StormRoute::plan(owner, climate, Request::Spawn(random), inputs, sim_world);
        let state =
            super::StormState { fields: super::new_fields(kind as i32), route: plan.route, ..Default::default() };
        let footprint = plan.search(owner, climate, random, sim_world);
        Self { owner, state, footprint }
    }

    pub fn footprint(&self) -> &StormFootprint {
        &self.footprint
    }

    pub fn begin(mut self, sim_world: &mut crate::World) -> super::StormState {
        self.state.begin(self.owner, self.footprint.tiles, sim_world);
        self.state
    }
}

#[cfg(not(test))]
impl super::StormState {
    /// Stage a storm under its simulation archive number. The caller installs
    /// the manager once all initial storms have submitted their route requests.
    pub fn spawn_standalone(
        store: &crate::world::game_hooks::WorldStore,
        manager: usize,
        kind: super::StormKind,
        last_slot: PlayerId,
        terrain: &EeAStarCmRecord,
        sim_world: &mut crate::World,
    ) -> u32 {
        let shared = store.shared();
        let pending =
            PendingStorm::create(store, kind, &shared.random, Some(RouteInputs { last_slot, terrain }), sim_world);
        let handle = pending.footprint().handle;
        let state = pending.begin(sim_world);
        sim_world.storms.add_state(manager, handle as usize, state);
        handle
    }
}

impl StormRoute {
    /// Draw the slot before resolving the player and finish the destination
    /// before selecting a water or snow origin.
    pub fn choose(
        owner: &dyn GameWorld,
        climate: Precipitation,
        random: &RandomStream,
        sim_world: &mut crate::World,
    ) -> Self {
        Self::plan(owner, climate, Request::Endpoints(random), None, sim_world).route
    }

    /// Choose endpoints using the supplied continent tables and installed
    /// simulation players. Slot zero is Gaia. Vacant slots below the upper
    /// bound remain eligible and use the same land fallback as empty towns.
    /// Supply the owning world's random stream and its restored continent
    /// tables, including slot zero, as returned by
    /// [crate::astar::pm::install_standalone].
    pub fn choose_standalone(
        owner: &dyn GameWorld,
        climate: Precipitation,
        random: &RandomStream,
        last_slot: PlayerId,
        terrain: &EeAStarCmRecord,
        sim_world: &mut crate::World,
    ) -> Self {
        Self::plan(owner, climate, Request::Endpoints(random), Some(RouteInputs { last_slot, terrain }), sim_world)
            .route
    }

    fn plan(
        _owner: &dyn GameWorld,
        climate: Precipitation,
        request: Request<'_>,
        inputs: Option<RouteInputs<'_>>,
        sim_world: &mut crate::World,
    ) -> RoutePlan {
        use std::ops::ControlFlow::{Break, Continue};
        let mut choice = match request {
            Request::Existing(route) => Choice::Footprint(route),
            Request::Endpoints(random) | Request::Spawn(random) => match inputs {
                Some(setup) => {
                    assert_ne!(setup.last_slot.raw(), 0, "storm routes need a non-Gaia slot");
                    Choice::Town(RandomStream::integer_from_draw(
                        random.generate_in(sim_world),
                        1,
                        i32::from(setup.last_slot.raw()),
                    ) as usize)
                }
                None => Choice::Player,
            },
        };
        let mut goal = None;
        let mut point_random = None;
        loop {
            let draw = (|world: &crate::World| {
                let draw = choice.prepare(world, inputs, climate, &mut goal);
                // A resolved origin has neither a pending draw nor a capture.
                // Only then can its search bounds use the current map.
                if let (Request::Spawn(_), Some(goal), Draw::Point(point)) = (&request, goal, &draw) {
                    if let Some(AreaResult::Hit(start)) = point.resolved() {
                        return Draw::Ready(RoutePlan::read(world, Self { start, goal }));
                    }
                }
                if matches!(&draw, Draw::Point(point) if point.starts_point()) {
                    // The slot draw may have replaced the map's session.
                    // Keep that replacement only for the current point.
                    point_random = (!std::ptr::eq(request.random(), world.shared.random.as_ref()))
                        .then(|| world.shared.random.clone());
                }
                draw
            })(sim_world);
            choice = match draw {
                Draw::Ready(plan) => return plan,
                Draw::Slot(count) => {
                    Choice::Town(
                        RandomStream::integer_from_draw(request.random().generate_in(sim_world), 1, count - 1) as usize
                    )
                }
                Draw::Town(towns) => Choice::Destination(towns.draw(request.random())),
                Draw::Point(point) => match point
                    .try_draw(|| {
                        Some(point_random.as_deref().unwrap_or_else(|| request.random()).generate_in(sim_world))
                    })
                    .unwrap()
                {
                    Continue(next) => Choice::Sample(next),
                    Break(None) => Choice::Fallback,
                    Break(Some(p)) => {
                        point_random = None;
                        let position = [p.mX, p.mY];
                        if let Some(goal) = goal {
                            let route = Self { start: position, goal };
                            if matches!(request, Request::Endpoints(_)) {
                                return RoutePlan { route, map_size: None };
                            }
                            choice = Choice::Footprint(route);
                            continue;
                        }
                        goal = Some(position);
                        match climate {
                            Precipitation::Rain => Choice::Origin,
                            Precipitation::Snow => {
                                let random = request.random();
                                let region = if random.generate_in(sim_world) <= 0.5 {
                                    TerrainRegion::Cliff
                                } else {
                                    TerrainRegion::Hill
                                };
                                Choice::Sample(AreaSample::terrain(region))
                            }
                            Precipitation::Other => Choice::Fallback,
                        }
                    }
                },
            };
        }
    }

    /// The footprint is the ordered list of visited tiles, not the returned
    /// path. Keep the map-size read before the step draw and the map after.
    #[cfg(not(test))]
    pub fn footprint(
        self,
        owner: &dyn GameWorld,
        climate: Precipitation,
        random: &RandomStream,
        sim_world: &mut crate::World,
    ) -> StormFootprint {
        Self::plan(owner, climate, Request::Existing(self), None, sim_world).search(owner, climate, random, sim_world)
    }

    /// First requested after the weather effect is installed, and repeated
    /// after a loaded or expired request is cancelled.
    pub fn request(self, owner: &dyn GameWorld, climate: Precipitation, sim_world: &mut crate::World) -> u64 {
        use crate::astar::{pm, request::EePathAsgFlags};
        let Self { start, goal } = self;
        pm::call(
            owner,
            pm::PathCall::RequestPath {
                player: 0,
                from: (start[0], start[1]),
                to: (goal[0], goal[1]),
                flags: EePathAsgFlags { player: 0, flags: [true; 17] },
                kind: 1,
                revs: 500,
                modifier: Some(GraphPlanner::storm(climate == Precipitation::Rain)),
                unlimited: false,
            },
            sim_world,
        )
        .request()
    }
}

#[cfg(not(test))]
impl RoutePlan {
    fn search(
        self,
        owner: &dyn GameWorld,
        climate: Precipitation,
        random: &RandomStream,
        sim_world: &mut crate::World,
    ) -> StormFootprint {
        use crate::astar::{modifier_obj::TilePlan, pm_entry, world_view::storm_map};
        use crate::world::environment::StormRect;
        let StormRoute { start, goal } = self.route;
        let size = self.map_size.expect("search requires footprint bounds");
        let inner = StormRect::at(start).grown(4, size);
        let outer = inner.grown(4, size);
        let steps = random.generate_int(0x2d, 0x87);
        let shaper = TilePlan::storm(
            inner.astar(),
            outer.astar(),
            steps,
            climate == Precipitation::Rain,
            climate == Precipitation::Snow,
        );
        let bounds = StormRect::at(start).grown(30, size);
        let window =
            pm_entry::EePathWindow { top: bounds.top, left: bounds.left, bottom: bounds.bottom, right: bounds.right };
        let search = pm_entry::WindowSearch {
            unit: 0,
            from: start.into(),
            to: goal.into(),
            window,
            kind: 4,
            revs: 0x6e,
            modifier: Some(shaper),
            visited: true,
        };
        let (handles, (_, seen)) = pm_entry::find_path_with_map(
            owner,
            search,
            |w| {
                let map = match WorldView::from_world(w) {
                    Some(view) => view.map_handle().unwrap_or(0),
                    None => storm_map(w).expect("storm map after step draw").as_handle(),
                };
                (map, w.shared.effect_handles.clone())
            },
            sim_world,
        );
        StormFootprint { handle: handles.reserve(), tiles: seen.into_iter().map(|tile| [tile.x, tile.y]).collect() }
    }
}
#[cfg(test)]
struct Probe {
    owner: crate::world::game_hooks::TestOwner,
    reads: std::sync::atomic::AtomicUsize,
}

#[cfg(test)]
impl GameWorld for Probe {
    fn read(&self, caller: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
        self.reads.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.owner.read(caller, f);
    }
    fn write(&self, caller: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
        self.owner.write(caller, f)
    }
}

#[test]
fn footprint_bounds_follow_the_last_draw_and_share_an_empty_origin_read() {
    use crate::astar::continent_grid::TilePoint;
    use crate::world::{game_hooks::TestOwner, Map};
    use std::sync::atomic::Ordering;
    for populated in [true, false] {
        let mut world = crate::World::new();
        world.set_standalone_rate(3, 1.);
        let mut map = Box::new(Map::new(1.));
        map.rts.mSize = 12;
        world.install_map(map);
        let mut terrain = EeAStarCmRecord::new();
        let table = EeAStarCmTable::Continents;
        let continents = &mut terrain.tables_mut().tables[table as usize];
        continents.push(0);
        for category in [1, 2] {
            let (_, handle) = world.areas_mut().alloc(table);
            let obj = world.areas_mut().continent_mut(handle).unwrap();
            obj.rec.id = u16::from(category);
            obj.rec.category = category;
            if category == 1 || populated {
                obj.base.tiles.set.create(&[TilePoint { x: 4, y: 6 }]);
            }
            continents.push(handle);
        }
        let random = world.shared.random.clone();
        let cell = Arc::new(Probe { owner: TestOwner(std::sync::Mutex::new(world)), reads: Default::default() });

        random.set_seed(27);
        random.set_trace_in(move |_, _, world: &mut crate::World| {
            world.map_mut().unwrap().rts.mSize += 1;
        });
        let inputs = RouteInputs { terrain: &terrain, last_slot: PlayerId::new(1).unwrap() };
        let plan = (cell.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            StormRoute::plan(cell.as_ref(), Precipitation::Rain, Request::Spawn(&random), Some(inputs), sim_world)
        });
        random.set_trace(None);
        assert_eq!(plan.route.goal, [4, 6]);
        assert_eq!(plan.route.start, if populated { [4, 6] } else { [0, 0] });
        // One slot plus three draws for each populated endpoint.
        assert_eq!(plan.map_size, Some(if populated { 19 } else { 16 }));
        assert_eq!(cell.reads.swap(0, Ordering::Relaxed), 0);
        let existing = (cell.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
            StormRoute::plan(cell.as_ref(), Precipitation::Rain, Request::Existing(plan.route), None, sim_world)
        });
        assert_eq!(existing.map_size, plan.map_size);
        assert_eq!(cell.reads.load(Ordering::Relaxed), 0);
    }
}

#[test]
fn replacing_the_session_during_slot_and_tile_draws_binds_each_endpoint_once() {
    use crate::astar::continent_grid::TilePoint;
    use crate::world::game_hooks::TestOwner;
    let mut world = crate::World::new();
    let original = world.shared.clone();
    let alternate = crate::World::new().shared.clone();
    let mut terrain = EeAStarCmRecord::new();
    let table = EeAStarCmTable::Continents;
    let continents = &mut terrain.tables_mut().tables[table as usize];
    continents.push(0);
    for category in [1, 2] {
        let (_, handle) = world.areas_mut().alloc(table);
        let obj = world.areas_mut().continent_mut(handle).unwrap();
        obj.rec.id = u16::from(category);
        obj.rec.category = category;
        obj.base.tiles.set.create(&[TilePoint { x: i32::from(category), y: 6 }]);
        continents.push(handle);
    }
    let owner = Arc::new(TestOwner(std::sync::Mutex::new(world)));
    original.random.set_seed(27);
    alternate.random.set_seed(41);
    // The slot draw selects the alternate session. During its first
    // coordinate draw the original session takes over for the next endpoint.

    let replacement = alternate.clone();
    original.random.set_trace_in(move |rng, _, world: &mut crate::World| {
        rng.set_trace(None);
        world.shared = replacement.clone();
    });

    let replacement = original.clone();
    alternate.random.set_trace_in(move |rng, _, world: &mut crate::World| {
        rng.set_trace(None);
        world.shared = replacement.clone();
    });
    let route = (owner.as_ref() as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| {
        StormRoute::choose_standalone(
            owner.as_ref(),
            Precipitation::Rain,
            &original.random,
            PlayerId::new(1).unwrap(),
            &terrain,
            sim_world,
        )
    });
    assert_eq!(route, StormRoute { goal: [1, 6], start: [2, 6] });
    let seed_after = |seed, draws| {
        let mut random = ee_base::random::URandom::new(seed);
        for _ in 0..draws {
            random.generate();
        }
        random.seed
    };
    assert_eq!(original.random.seed(), seed_after(27, 4));
    assert_eq!(alternate.random.seed(), seed_after(41, 3));
}

#[test]
fn storm_origins_use_local_water_or_snow_fallback_and_keep_the_draw_order() {
    use super::{STORM_BLIZZARD, STORM_HURRICANE, STORM_RAIN, STORM_SNOW};
    use crate::astar::{continent_grid::TilePoint, objects::EeAStarContinentObj, world_view::install_manager};
    use crate::world::{
        game_hooks::{GameSession, TestOwner},
        view_tests::FakeWorld,
    };
    let mut header = FakeWorld::default();
    header.rts.mNumPlayers = 3;
    let mut world = crate::World::new();
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    let random = world.shared.random.clone();
    for (id, category, x, y) in [(1u16, 1, 3, 7), (2, 2, 8, 5)] {
        let mut obj = Box::<EeAStarContinentObj>::default();
        obj.rec.id = id;
        obj.rec.category = category;
        obj.base.tiles.set.create(&[TilePoint { x, y }]);
        world.areas_mut().insert_continent_for_test(100 + u64::from(id), obj);
    }
    {
        let cm = install_manager(&mut world);
        cm.width = 16;
        cm.height = 16;
        cm.tables_mut().tables[EeAStarCmTable::Continents as usize] = vec![0, 101, 102];
    }
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cell = Arc::new(Probe { owner: TestOwner(std::sync::Mutex::new(world)), reads: AtomicUsize::new(0) });
    let probe = cell.clone();
    random.set_trace_in(move |_, _, _world: &mut crate::World| {
        assert_eq!(probe.reads.load(Ordering::Relaxed), 0);
    });
    for (kind, draws) in [(STORM_RAIN, 7), (STORM_SNOW, 8), (STORM_HURRICANE, 7), (STORM_BLIZZARD, 8)] {
        random.set_seed(27);
        let route = (cell.as_ref() as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| StormRoute::choose(cell.as_ref(), kind.into(), &random, sim_world));
        // Slot, destination, origin. An empty snow query also prepares its
        // fallback during the origin read when no CNTQ is due.
        assert_eq!(cell.reads.swap(0, Ordering::Relaxed), 0);
        // Both continents have one point. Snow has neither cliffs nor
        // hills, so the reverse-order tie break picks water as well.
        assert_eq!(route, StormRoute { goal: [3, 7], start: [8, 5] });
        let mut expected = ee_base::random::URandom::new(27);
        // One player, three sparse-set draws per endpoint, snow coin.
        for _ in 0..draws {
            expected.generate();
        }
        assert_eq!(random.seed(), expected.seed);
    }
    random.set_trace(None);
}

#[test]
fn standalone_routes_use_installed_towns_and_borrowed_continents_without_registration() {
    use crate::astar::continent_grid::TilePoint;
    use crate::units::player_lists::{EeUnitsPlayerLists, PlayerList};
    use crate::world::{game_hooks::WorldStore, Player};

    let mut world = crate::World::new();
    let mut terrain = EeAStarCmRecord::new();
    let table = EeAStarCmTable::Continents;
    let continents = &mut terrain.tables_mut().tables[table as usize];
    continents.push(0);
    for (id, category, x, y) in [(1u16, 1, 3, 7), (2, 2, 8, 5)] {
        let (_, handle) = world.areas_mut().alloc(table);
        let obj = world.areas_mut().continent_mut(handle).unwrap();
        obj.rec.id = id;
        obj.rec.category = category;
        obj.base.tiles.set.create(&[TilePoint { x, y }]);
        continents.push(handle);
    }
    let slot = PlayerId::new(1).unwrap();
    let mut human = Box::<Player>::default();
    human.rts.mPlayerID = 1;
    let owner_handle = world.name_player(&mut human);
    let (_, town) = world.towns_mut().alloc_town(owner_handle);
    world.towns_mut().get_mut(town).unwrap().area.tiles.set.create(&[TilePoint { x: 4, y: 6 }]);
    let mut lists = Box::<EeUnitsPlayerLists>::default();
    lists[PlayerList::Towns].push(town);
    human.lists = Some(lists);
    world.set_player(slot, human);
    let random = world.shared.random.clone();
    let owner = WorldStore::new(world);
    for (climate, draws, goal) in [(Precipitation::Rain, 8, [4, 6]), (Precipitation::Snow, 8, [3, 7])] {
        random.set_seed(27);
        let route = (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| StormRoute::choose_standalone(&owner, climate, &random, slot, &terrain, sim_world));
        assert_eq!(route, StormRoute { start: [8, 5], goal });
        let mut expected = ee_base::random::URandom::new(27);
        // One slot, a town or snow draw, then three sparse draws per endpoint.
        for _ in 0..draws {
            expected.generate();
        }
        assert_eq!(random.seed(), expected.seed);
        if climate == Precipitation::Rain {
            assert!(owner.update(|world| world.take_player(slot)).is_some());
        }
    }
}
