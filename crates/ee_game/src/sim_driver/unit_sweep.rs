//! Five-minute EE-SIM unit exercise. Each gameplay command runs after
//! the read that chose it, so placement and production can reenter.
use ee_sim::units::{
    sweep_game::UnitSweepHost,
    unit_sweep::{ring_tiles, Command, Orders, ProducerPlans, Production},
};
use ee_sim::world::{game_hooks::GameWorld, PlayerView, UnitView, WorldView};

trait PlacementHost {
    fn create_unit(&mut self, class: u64, player_id: i32, tile: (i64, i64)) -> u64;
    fn add_pending(&mut self, player: u64);
    fn flush_placements(&mut self);
    fn finish(&mut self, unit: u64);
    fn place_on_ground(&mut self, world: &mut ee_sim::World, unit: u64);
}

impl PlacementHost for UnitSweepHost<'_> {
    fn create_unit(&mut self, class: u64, player_id: i32, (x, y): (i64, i64)) -> u64 {
        ee_sim::units::uck_dispatch::game::create_unit(self.0, class, 0, [x as i32, y as i32], player_id, false) as u64
    }
    fn add_pending(&mut self, player: u64) {
        ee_sim::units::player_units::add_pending_units(self.0, player, false, true);
    }
    fn flush_placements(&mut self) {
        ee_sim::units::placement::flush_in(self.0);
    }
    fn finish(&mut self, unit: u64) {
        ee_sim::units::cu_body::game::set_built(self.0, unit, true, false, true);
    }
    fn place_on_ground(&mut self, world: &mut ee_sim::World, unit: u64) {
        ee_sim::units::cu_more::game::place_unit_on_ground(world, unit);
    }
}
/// Class `class`'s new unit at (x, y) for `player`: its id first (the player's insert gives it: finishing it
/// activates it, and the active list holds ids), the queued placements flushed, built when it has a tile node, put
/// on the ground -> its id (0: none).
fn create(h: &mut impl PlacementHost, owner: &dyn GameWorld, class: u64, player: u64, (x, y): (i64, i64)) -> i64 {
    let player_id = owner.inspect(|world| {
        world
            .player_id_of_addr(player as usize)
            .and_then(|slot| world.player(slot))
            .map_or(0, |pl| pl.rts.mPlayerID as i32)
    });
    let unit = h.create_unit(class, player_id, (x, y));
    if unit == 0 {
        return 0;
    }
    h.add_pending(player);
    h.flush_placements();
    // Placement and completion can both change the arena. Resolve the unit
    // after the flush, release the borrow, then finish it before grounding it.
    let placed = owner.inspect(|world| {
        UnitView::from_world_handle(world, unit)
            .filter(UnitView::has_tile_node)
            .map(|u| u.complex_unit_handle_in(world))
    });
    if let Some(producer) = placed {
        h.finish(producer);
    }
    owner.update(|world| {
        h.place_on_ground(world, unit);
        world.units().get_by_handle(unit).map_or(0, |u| i64::from(u.rts.mUnitID))
    })
}

/// Production can transfer or remove the producer before the pending list is flushed.
fn produce(h: &mut UnitSweepHost<'_>, owner: &dyn GameWorld, request: &Production) -> bool {
    let done = h.produce(request.producer, request.class);
    let player = owner.inspect(|world| {
        let id = world.units().get_by_handle(request.producer.unit).and_then(|u| u.rts.mPlayer);
        id.map_or(0, |pid| world.player_handle(pid))
    });
    h.add_pending(player);
    h.flush_placements();
    done
}

fn find_spot(
    owner: &dyn GameWorld,
    world: WorldView<'_>,
    player: u64,
    ty: i64,
    (cx, cy): (i64, i64),
) -> Option<(i64, i64)> {
    // Re-read the published map after every placement callback.
    let map = world.map()?;
    ring_tiles(cx, cy, 40).into_iter().find(|&(x, y)| {
        x >= 0
            && y >= 0
            && map.tile(x, y).is_some()
            && ee_sim::units::uu_ffi::can_build_at(owner, player, ty as i32, [x as i32, y as i32], true)
    })
}

fn make_producers(
    h: &mut UnitSweepHost<'_>,
    owner: &dyn GameWorld,
    world: WorldView<'_>,
    producers: &mut [u32; 5],
    player: PlayerView<'_>,
) -> u64 {
    // The anchor is chosen once. A placement may change its position or
    // remove it, so revalidate it before planning another producer.
    let mut pending = ProducerPlans::default();
    loop {
        let plan = owner.inspect(|w| pending.next(w, player, producers));
        let Some((i, ty, class, origin)) = plan else { break };
        let Some((x, y)) = find_spot(owner, world, player.handle(), ty, origin) else { continue };
        let id = create(h, owner, class, player.handle(), (x, y));
        if id != 0 {
            producers[i] = id as u32;
        }
    }
    pending.anchor()
}

/// Producer IDs persist between invocations on the simulation driver's five-minute schedule.
/// Host calls may access the world while this state is borrowed.
#[derive(Default)]
pub struct UnitSweep {
    calls: i32,
    producers: Vec<[u32; 5]>,
}

impl UnitSweep {
    /// Finish each placed producer synchronously on the invoking driver's input stream.
    pub(super) fn run(&mut self, owner: &dyn GameWorld, world: Option<WorldView<'_>>) {
        let call = i64::from(self.calls);
        self.calls += 1;
        let (made, failed) = self.sweep(&mut UnitSweepHost(owner), call & 1 != 0, owner, world);
        eprintln!("EE-UNIT-SWEEP {call} made {made} failed {failed}");
    }

    /// One call of the sweep -> (made, failed).
    fn sweep(
        &mut self,
        h: &mut UnitSweepHost<'_>,
        odd_sweep: bool,
        owner: &dyn GameWorld,
        world: Option<WorldView<'_>>,
    ) -> (i64, i64) {
        let Some(world) = world else { return (0, 0) };
        let n = world.num_players() as usize;
        let producers = &mut self.producers;
        if producers.len() < n {
            producers.resize(n, [0; 5]);
        }
        let mut anchors = vec![0u64; n];
        for (p, a) in anchors.iter_mut().enumerate().skip(1) {
            let Some(player) = world.player(p) else { continue };
            *a = make_producers(h, owner, world, &mut producers[p], player);
        }
        let (mut made, mut failed) = (0, 0);
        let mut class_count = None;
        for p in 1..n {
            if anchors[p] == 0 {
                continue;
            }
            let Some(player) = world.player(p) else { continue };
            let mut q = p;
            loop {
                q = if q + 1 < n { q + 1 } else { 1 };
                if q == p || anchors[q] != 0 {
                    break;
                }
            }
            if q == p {
                continue;
            }
            let town = anchors[q];
            // Freeze the class range for the sweep and targets for this player.
            // No callback precedes the first candidate scan. Subsequent scans
            // still resolve each class and producer afresh after every order.
            let mut scan = None;
            let mut pending = None;
            loop {
                let step = owner.inspect(|w| {
                    let cursor = scan.get_or_insert_with(|| {
                        let end = *class_count.get_or_insert_with(|| w.class_count());
                        Orders::start(w, (p + usize::from(odd_sweep)) & 1, end, &producers[q], town)
                    });
                    cursor.next(w, player, anchors[p], &producers[p], pending.take(), &mut failed)
                });
                match step {
                    None => break,
                    Some(Command::Produce(request)) => {
                        if produce(h, owner, &request) {
                            pending = Some(request);
                        } else {
                            failed += 1;
                        }
                    }
                    Some(Command::Issue(unit, order)) => {
                        made += 1;
                        h.order(unit, order);
                    }
                }
            }
        }
        (made, failed)
    }
}

#[test]
fn completion_runs_after_placement_and_before_grounding() {
    use ee_sim::world::game_hooks::WorldStore;
    struct Placement<'a> {
        owner: &'a WorldStore,
        unit: u64,
        player: u64,
        placed: bool,
    }
    impl PlacementHost for Placement<'_> {
        fn create_unit(&mut self, class: u64, player_id: i32, tile: (i64, i64)) -> u64 {
            assert_eq!((class, player_id, tile), (1, 2, (3, 4)));
            self.unit
        }
        fn add_pending(&mut self, player: u64) {
            assert_eq!(player, self.player);
        }
        fn flush_placements(&mut self) {
            self.owner.update(|w| {
                let u = w.units_mut().get_by_handle_mut(self.unit).unwrap();
                u.rts.mTileNode = ee_sim::ids::TileNodeHandle::from_u64(u64::from(self.placed));
            });
        }
        fn finish(&mut self, complex: u64) {
            assert_eq!(complex, self.unit);
            self.owner.update(|w| {
                let u = w.units_mut().get_by_handle_mut(complex).unwrap();
                assert!(u.rts.mTileNode.is_some());
                u.rts.mUnitID += 1;
            });
        }
        fn place_on_ground(&mut self, world: &mut ee_sim::World, unit: u64) {
            assert_eq!(unit, self.unit);
            assert_eq!(world.units().get_by_handle(unit).unwrap().rts.mUnitID, if self.placed { 8 } else { 7 });
        }
    }
    let mut world = ee_sim::World::new();
    let mut p = Box::new(ee_sim::world::Player::new());
    p.rts.mPlayerID = 2;
    let slot = ee_sim::ids::PlayerId::new(2).unwrap();
    world.set_player(slot, p);
    let player = world.player_handle(slot);
    let mut u = Box::new(ee_sim::world::unit::Unit::new(true));
    u.rts.mObjectKind.mValue = ee_sim::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    u.rts.mUnitID = 7;
    let (id, unit) = world.units_mut().insert(u, false);
    world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
    let owner = WorldStore::new(world);
    let mut host = Placement { owner: &owner, unit, player, placed: false };
    assert_eq!(create(&mut host, &owner, 1, player, (3, 4)), 7);
    host.placed = true;
    assert_eq!(create(&mut host, &owner, 1, player, (3, 4)), 8);
}
