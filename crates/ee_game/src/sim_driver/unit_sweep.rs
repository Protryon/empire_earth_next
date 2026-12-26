//! Five-minute EE-SIM unit exercise. Each gameplay command runs after
//! the read that chose it, so placement and production can reenter.
use ee_sim::ids::{PlayerHandle, SavedUnitId, UnitClassHandle, UnitHandle};
use ee_sim::units::{
    sweep_game::UnitSweepHost,
    unit_sweep::{ring_tiles, Command, Orders, ProducerIds, ProducerPlans, Production},
};
use ee_sim::world::{game_hooks::GameWorld, Header, PlayerView, UnitView, WorldView};

trait PlacementHost {
    fn create_unit(
        &mut self,
        class: UnitClassHandle,
        player_id: ee_sim::ids::PlayerId,
        tile: (i64, i64),
        sim_world: &mut ee_sim::World,
    ) -> Option<UnitHandle>;
    fn add_pending(&mut self, player: PlayerHandle, sim_world: &mut ee_sim::World);
    fn flush_placements(&mut self, sim_world: &mut ee_sim::World);
    fn finish(&mut self, unit: Option<UnitHandle>, sim_world: &mut ee_sim::World);
    fn place_on_ground(&mut self, world: &mut ee_sim::World, unit: UnitHandle);
}

impl PlacementHost for UnitSweepHost<'_> {
    fn create_unit(
        &mut self,
        class: UnitClassHandle,
        player_id: ee_sim::ids::PlayerId,
        (x, y): (i64, i64),
        sim_world: &mut ee_sim::World,
    ) -> Option<UnitHandle> {
        ee_sim::units::uck_dispatch::game::create_unit(
            self.0,
            Some(class),
            None,
            [x as i32, y as i32],
            player_id,
            false,
            sim_world,
        )
    }
    fn add_pending(&mut self, player: PlayerHandle, sim_world: &mut ee_sim::World) {
        ee_sim::units::player_units::add_pending_units(self.0, player, false, true, sim_world);
    }
    fn flush_placements(&mut self, sim_world: &mut ee_sim::World) {
        ee_sim::units::placement::flush_in(self.0, sim_world);
    }
    fn finish(&mut self, unit: Option<UnitHandle>, sim_world: &mut ee_sim::World) {
        ee_sim::units::cu_body::game::set_built(self.0, unit, true, false, sim_world);
    }
    fn place_on_ground(&mut self, world: &mut ee_sim::World, unit: UnitHandle) {
        ee_sim::units::cu_more::game::place_unit_on_ground(world, Some(unit));
    }
}
enum Construction {
    Complete,
    Foundation(i32),
}

/// The host may remove the unit during placement, completion or grounding.
/// Update a surviving foundation by its live handle before returning its
/// saved identity to the caller.
fn create(
    h: &mut impl PlacementHost,
    owner: &dyn GameWorld,
    class: UnitClassHandle,
    player: PlayerHandle,
    tile: (i64, i64),
    construction: Construction,
    sim_world: &mut ee_sim::World,
) -> Option<SavedUnitId> {
    let player_id = {
        let world = &*sim_world;
        world
            .player_id_of_addr(player)
            .and_then(|slot| world.player(slot))
            .map_or(ee_sim::ids::PlayerId::GAIA, ee_sim::world::Player::player_id)
    };
    let unit = h.create_unit(class, player_id, tile, sim_world)?;
    h.add_pending(player, sim_world);
    h.flush_placements(sim_world);
    // Placement and completion can both change the arena. Resolve the unit
    // after the flush, release the borrow, then finish it before grounding it.
    let placed = {
        let world = &*sim_world;
        UnitView::from_world_handle(world, unit).filter(UnitView::has_tile_node).map(|u| u.complex_key_in(world))
    };
    if let Some(producer) = placed.filter(|_| matches!(construction, Construction::Complete)) {
        h.finish(producer, sim_world);
    }
    owner.update_in(sim_world, |world| {
        h.place_on_ground(world, unit);
        let record = world.units().get_by_handle(unit)?;
        let id = SavedUnitId::new(record.rts.unit_id);
        if let Construction::Foundation(percent) = construction {
            if percent > 0 {
                let whole = world.upgrade(record.unit.stats).map_or(0, |s| s.fields.max_hit_points);
                let building = world.units_mut().get_by_handle_mut(unit)?;
                building.unit.hit_points = (i64::from(whole) * i64::from(percent) / 100) as i32;
                building.complex.is_foundation = false;
            }
        }
        Some(id)
    })
}

/// The UI fixture can request a complete unit or a partly built foundation.
pub(crate) fn create_for_fixture(
    owner: &dyn GameWorld,
    class: UnitClassHandle,
    player: PlayerHandle,
    tile: (i64, i64),
    percent: i32,
    sim_world: &mut ee_sim::World,
) -> Option<SavedUnitId> {
    let construction = if percent < 100 { Construction::Foundation(percent) } else { Construction::Complete };
    create(&mut UnitSweepHost(owner), owner, class, player, tile, construction, sim_world)
}

/// Production can transfer or remove the producer before the pending list is flushed.
fn produce(
    h: &mut UnitSweepHost<'_>,
    _owner: &dyn GameWorld,
    request: &Production,
    sim_world: &mut ee_sim::World,
) -> bool {
    let done = h.produce(request.producer, request.class, sim_world);
    let player = {
        let world = &*sim_world;
        let id = world.units().get_by_handle(request.producer.unit).and_then(|u| u.rts.player);
        id.and_then(|pid| world.player_key(pid))
    };
    if let Some(player) = player {
        h.add_pending(player, sim_world);
    }
    h.flush_placements(sim_world);
    done
}

fn find_spot(
    owner: &dyn GameWorld,
    world: WorldView<'_>,
    player: PlayerHandle,
    ty: ee_sim::ids::ClassId,
    origin: [i32; 2],
    sim_world: &ee_sim::World,
) -> Option<(i64, i64)> {
    // Re-read the published map after every placement callback.
    let map = world.in_arena(sim_world).map()?;
    ring_tiles(origin, 40).find(|&(x, y)| {
        x >= 0
            && y >= 0
            && map.tile(x, y).is_some()
            && ee_sim::units::uu_ffi::can_build_at(owner, Some(player), ty, [x as i32, y as i32], true, sim_world)
    })
}

fn make_producers(
    h: &mut UnitSweepHost<'_>,
    owner: &dyn GameWorld,
    world: Header,
    producers: &mut ProducerIds,
    player: PlayerHandle,
    sim_world: &mut ee_sim::World,
) -> Option<UnitHandle> {
    // The anchor is chosen once. A placement may change its position or
    // remove it, so revalidate it before planning another producer.
    let mut pending = ProducerPlans::default();
    while let Some(view) = PlayerView::from_world_handle(sim_world, player) {
        let plan = pending.next(sim_world, view, producers);
        let Some((i, ty, class, origin)) = plan else { break };
        let Some((x, y)) = find_spot(owner, world.of(sim_world), player, ty, origin, sim_world) else { continue };
        if let Some(id) = create(h, owner, class, player, (x, y), Construction::Complete, sim_world) {
            producers[i] = Some(id);
        }
    }
    pending.anchor()
}

/// Producer IDs persist between invocations on the simulation driver's five-minute schedule.
/// Host calls may access the world while this state is borrowed.
#[derive(Default)]
pub struct UnitSweep {
    calls: i32,
    producers: Vec<ProducerIds>,
}

impl UnitSweep {
    /// Finish each placed producer synchronously on the invoking driver's input stream.
    pub(super) fn run(&mut self, owner: &dyn GameWorld, world: Option<Header>, sim_world: &mut ee_sim::World) {
        let call = i64::from(self.calls);
        self.calls += 1;
        let (made, failed) = self.sweep(&mut UnitSweepHost(owner), call & 1 != 0, owner, world, sim_world);
        eprintln!("EE-UNIT-SWEEP {call} made {made} failed {failed}");
    }

    /// One call of the sweep -> (made, failed).
    fn sweep(
        &mut self,
        h: &mut UnitSweepHost<'_>,
        odd_sweep: bool,
        owner: &dyn GameWorld,
        world: Option<Header>,
        sim_world: &mut ee_sim::World,
    ) -> (i64, i64) {
        let Some(world) = world else { return (0, 0) };
        let n = world.of(sim_world).num_players() as usize;
        let producers = &mut self.producers;
        if producers.len() < n {
            producers.resize(n, ProducerIds::default());
        }
        let mut anchors = vec![None; n];
        for (p, a) in anchors.iter_mut().enumerate().skip(1) {
            let Some(player) = world.of(sim_world).player_key(p) else { continue };
            *a = make_producers(h, owner, world, &mut producers[p], player, sim_world);
        }
        let (mut made, mut failed) = (0, 0);
        let mut class_count = None;
        for p in 1..n {
            let Some(anchor) = anchors[p] else { continue };
            let Some(player) = world.of(sim_world).player_key(p) else { continue };
            let mut q = p;
            loop {
                q = if q + 1 < n { q + 1 } else { 1 };
                if q == p || anchors[q].is_some() {
                    break;
                }
            }
            let Some(town) = anchors[q].filter(|_| q != p) else { continue };
            // Freeze the class range for the sweep and targets for this player.
            // No callback precedes the first candidate scan. Subsequent scans
            // still resolve each class and producer afresh after every order.
            let mut scan = None;
            let mut pending = None;
            loop {
                let step = {
                    let w = &*sim_world;
                    let cursor = scan.get_or_insert_with(|| {
                        let end = *class_count.get_or_insert_with(|| w.class_count());
                        Orders::start(w, (p + usize::from(odd_sweep)) & 1, end, &producers[q], town)
                    });
                    let Some(view) = PlayerView::from_world_handle(w, player) else { break };
                    cursor.next(w, view, anchor, &producers[p], pending.take(), &mut failed)
                };
                match step {
                    None => break,
                    Some(Command::Produce(request)) => {
                        if produce(h, owner, &request, sim_world) {
                            pending = Some(request);
                        } else {
                            failed += 1;
                        }
                    }
                    Some(Command::Issue(unit, order)) => {
                        made += 1;
                        h.order(unit, order, sim_world);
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
    struct Placement {
        unit: UnitHandle,
        player: PlayerHandle,
        placed: bool,
        refuse: bool,
    }
    impl PlacementHost for Placement {
        fn create_unit(
            &mut self,
            class: UnitClassHandle,
            player_id: ee_sim::ids::PlayerId,
            tile: (i64, i64),
            _sim_world: &mut ee_sim::World,
        ) -> Option<UnitHandle> {
            assert_eq!((class.raw_u64(), player_id.raw(), tile), (1, 2, (3, 4)));
            (!self.refuse).then_some(self.unit)
        }
        fn add_pending(&mut self, player: PlayerHandle, _sim_world: &mut ee_sim::World) {
            assert_eq!(player, self.player);
        }
        fn flush_placements(&mut self, sim_world: &mut ee_sim::World) {
            {
                let w = &mut *sim_world;
                let u = w.units_mut().get_by_handle_mut(self.unit).unwrap();
                u.rts.tile_node = self.placed.then(|| ee_sim::ids::UnitId::from_parts(1, u32::MAX));
            }
        }
        fn finish(&mut self, complex: Option<UnitHandle>, sim_world: &mut ee_sim::World) {
            assert_eq!(complex, Some(self.unit));
            {
                let w = &mut *sim_world;
                let u = w.units_mut().get_by_handle_mut(complex).unwrap();
                assert!(u.rts.tile_node.is_some());
                u.rts.unit_id += 1;
            }
        }
        fn place_on_ground(&mut self, world: &mut ee_sim::World, unit: UnitHandle) {
            assert_eq!(unit, self.unit);
            assert_eq!(world.units().get_by_handle(unit).unwrap().rts.unit_id, if self.placed { 8 } else { 7 });
        }
    }
    let mut world = ee_sim::World::new();
    let mut p = Box::new(ee_sim::world::Player::new());
    p.rts.player_id = ee_sim::ids::PlayerId::new(2).unwrap();
    let slot = ee_sim::ids::PlayerId::new(2).unwrap();
    world.set_player(slot, p);
    let player = world.player_key(slot).unwrap();
    let mut u = Box::new(ee_sim::world::unit::Unit::new(true));
    u.rts.object_kind = ee_sim::units::kinds::ObjectKind::ComplexUnit;
    u.rts.unit_id = 7;
    let (id, unit) = world.units_mut().insert(u, false);
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
    let owner = WorldStore::new(world);
    let mut host = Placement { unit, player, placed: false, refuse: false };
    let class = UnitClassHandle::from_raw(1).unwrap();
    let place = |host: &mut Placement, construction| {
        owner.update(|world| create(host, &owner, class, player, (3, 4), construction, world))
    };
    assert_eq!(place(&mut host, Construction::Complete), Some(SavedUnitId::new(7)));
    host.placed = true;
    assert_eq!(place(&mut host, Construction::Complete), Some(SavedUnitId::new(8)));

    // A saved number can still name an older generation after placement.
    // Never apply the new building's progress to that earlier unit.
    let previous = owner.update(|world| {
        let mut stats = ee_sim::world::UnitClassUpgrade::new(None);
        stats.fields.max_hit_points = 1000;
        let stats = world.register_upgrade(stats);
        let new = world.units_mut().get_mut(id).unwrap();
        new.unit.stats = Some(stats);
        new.complex.is_foundation = true;
        let mut prior = Box::new(ee_sim::world::Unit::new(true));
        prior.rts.unit_id = 8;
        prior.unit.hit_points = 99;
        prior.complex.is_foundation = true;
        let (old, _) = world.units_mut().insert(prior, false);
        world.units_mut().register_saved_id(SavedUnitId::new(8), old);
        old
    });
    assert_eq!(place(&mut host, Construction::Foundation(35)), Some(SavedUnitId::new(8)));
    owner.update(|world| {
        let new = world.units().get(id).unwrap();
        assert_eq!((new.unit.hit_points, new.complex.is_foundation), (350, false));
        world.units_mut().get_mut(previous).unwrap().rts.unit_id = 0;
        world.units_mut().register_saved_id(SavedUnitId::new(0), previous);
    });
    // Refused creation has no unit, even when saved zero resolves.
    host.refuse = true;
    assert_eq!(place(&mut host, Construction::Foundation(40)), None);
    owner.inspect(|world| {
        let prior = world.units().get(previous).unwrap();
        assert_eq!((prior.unit.hit_points, prior.complex.is_foundation), (99, true));
    });
}
