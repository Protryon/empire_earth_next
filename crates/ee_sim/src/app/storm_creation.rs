//! A storm first picks its destination, then its origin. Each draw and
//! capture write can change the area consulted by the next read.

use super::{is_rain, is_snow};
use crate::astar::{
    cm::EeAStarCmTable,
    cm_inline::{AreaSample, TerrainRegion},
    modifier_obj::GraphPlanner,
    world_view::RegisteredManager,
};
use crate::units::player_lists::StormTowns;
use crate::world::{game_hooks::GameWorld, WorldView};
use ee_base::random::RandomStream;
use std::sync::Arc;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct StormRoute {
    pub start: [i32; 2],
    pub goal: [i32; 2],
}

fn largest(world: &crate::World, kind: i32) -> u64 {
    let cm = RegisteredManager::in_world(world).record().expect("registered continent manager");
    let index = cm.largest_continent_in(world, kind) as u16 as usize;
    cm.table(EeAStarCmTable::Continents)[index]
}

fn sample(owner: &dyn GameWorld, mut next: AreaSample) -> Option<[i32; 2]> {
    loop {
        let draw = owner.inspect(|world| next.read(world));
        match draw.draw() {
            std::ops::ControlFlow::Break(result) => return result.map(|p| [p.mX, p.mY]),
            std::ops::ControlFlow::Continue(read) => next = read,
        }
    }
}

impl StormRoute {
    /// Town selection follows the published player slots, even when they
    /// differ from the installed roster. Read the slot after drawing it.
    pub fn choose(owner: &dyn GameWorld, kind: i32, random: &Arc<RandomStream>) -> Self {
        let count = owner.inspect(|w| WorldView::from_world(w).expect("published weather world").num_players() as i32);
        let slot = random.generate_int(1, count - 1) as usize;
        let towns = owner.inspect(|w| {
            let view = WorldView::from_world(w).expect("published weather world");
            let player = view.rts().get().mPlayers[slot].addr() as u64;
            (player != 0).then(|| StormTowns::read(w, player))
        });
        let town = towns.map_or(0, |towns| towns.draw(random));
        let destination = if town != 0 {
            town
        } else {
            let land = owner.inspect(|w| largest(w, 1));
            if land == 0 {
                owner.inspect(|w| largest(w, 0))
            } else {
                land
            }
        };
        let point = |area| sample(owner, AreaSample::at(area)).expect("supplied storm area");
        let goal = point(destination);
        let start = if is_rain(kind) {
            let water = owner.inspect(|w| largest(w, 2));
            (water != 0).then(|| point(water))
        } else if is_snow(kind) {
            let region = if random.generate() <= 0.5 { TerrainRegion::Cliff } else { TerrainRegion::Hill };
            sample(owner, AreaSample::terrain(region, random))
        } else {
            None
        };
        let start = start.unwrap_or_else(|| point(owner.inspect(|w| largest(w, 0))));
        Self { start, goal }
    }

    /// The footprint is the ordered list of visited tiles, not the returned
    /// path. Keep the map-size read before the step draw and the map after.
    #[cfg(not(test))]
    pub fn footprint(self, owner: &dyn GameWorld, kind: i32, random: &RandomStream) -> Vec<[i32; 2]> {
        use crate::astar::{modifier_obj::TilePlan, pm_entry, world_view::published_map};
        use crate::world::environment::StormRect;
        let Self { start, goal } = self;
        let size = owner.inspect(|w| published_map(w).expect("published storm map").rts.mSize);
        let inner = StormRect::at(start).grown(4, size);
        let outer = inner.grown(4, size);
        let steps = random.generate_int(0x2d, 0x87);
        let shaper = TilePlan::storm(inner.astar(), outer.astar(), steps, is_rain(kind), is_snow(kind));
        let bounds = StormRect::at(start).grown(30, size);
        let map = owner
            .inspect(|w| WorldView::from_world(w).expect("published weather world").rts().get().mMap.addr() as u64);
        let window =
            pm_entry::EePathWindow { top: bounds.top, left: bounds.left, bottom: bounds.bottom, right: bounds.right };
        let (_, seen) = pm_entry::find_path_visited(
            owner,
            0,
            map,
            (start[0], start[1]),
            (goal[0], goal[1]),
            window,
            4,
            0x6e,
            Some(shaper),
            true,
        );
        seen.into_iter().map(|tile| [tile.x, tile.y]).collect()
    }

    /// First requested after the weather effect is installed, and repeated
    /// after a loaded or expired request is cancelled.
    pub fn request(self, owner: &dyn GameWorld, kind: i32) -> u64 {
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
                modifier: Some(GraphPlanner::storm(is_rain(kind))),
                unlimited: false,
            },
        )
        .request()
    }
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
    install_manager(&mut world, |mut cm| {
        cm.width = 16;
        cm.height = 16;
        cm.tables_mut().tables[EeAStarCmTable::Continents as usize] = vec![0, 101, 102];
        Box::leak(Box::new(cm))
    });
    let cell = Arc::new(TestOwner(std::sync::Mutex::new(world)));
    let probe = cell.clone();
    random.set_trace(Some(Arc::new(move |_, _| {
        assert!(probe.0.try_lock().is_ok(), "draw while holding the storm world");
    })));
    for (kind, draws) in [(STORM_RAIN, 7), (STORM_SNOW, 8), (STORM_HURRICANE, 7), (STORM_BLIZZARD, 8)] {
        random.set_seed(27);
        let route = StormRoute::choose(cell.as_ref(), kind, &random);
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
