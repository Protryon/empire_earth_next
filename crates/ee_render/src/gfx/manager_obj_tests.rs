//! manager_obj.rs' tests: the manager as a Rust object over effect_obj.rs' fake world (the effects' calls logged
//! there) and a fake manager world: the entry points' plans and registrations under new handles, the lookups, the
//! destruction queue at the next update, the clear and the free; the sweep's case table.

// the C longs' widths differ by platform (a cast to the same type on Windows)
#![allow(clippy::unnecessary_cast)]

use std::sync::atomic::{AtomicPtr, Ordering};

use super::*;
use crate::gfx::effect_obj::tests::{setup, take, unused};

static CURRENT: AtomicPtr<EeGfxEffectManager> = AtomicPtr::new(std::ptr::null_mut());

fn current_manager(_: &ee_sim::world::WorldRead<'_>) -> Option<&'static EeGfxEffectManager> {
    // SAFETY: the test's manager, cleared before it is freed
    unsafe { CURRENT.load(Ordering::Relaxed).as_ref() }
}
fn player_zero(_: &dyn ee_sim::world::game_hooks::GameWorld, _: &ee_sim::World) -> u32 {
    0
}
fn no_units(
    _: &dyn ee_sim::world::game_hooks::GameWorld,
    _: &ee_sim::World,
) -> (u32, Option<ee_sim::ids::GroupId>, crate::gfx::goal_markers::EeGfxGoalPlayer) {
    (0, None, crate::gfx::goal_markers::EeGfxGoalPlayer { late_epoch: false, shift_mode: false, unit_count: 0 })
}

fn world_once() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let w = Box::leak(Box::new(EeGfxManagerWorld {
            damaged_tick: unused(),
            current: current_manager,
            goals: EeGfxGoalHost {
                player_count: player_zero,
                player: no_units,
                unit: unused(),
                goal_count: unused(),
                goal: unused(),
                ground: unused(),
            },
            memory_file: unused(),
            memory_file_data: unused(),
            memory_file_rewind: unused(),
            memory_file_free: unused(),
            save_version: SaveVersion::minor(0x100),
        }));
        register_manager_world(w);
    });
}

#[test]
fn a_retained_effect_manager_cannot_extend_the_worker_clock_lifetime() {
    use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
    let mut world = ee_sim::World::new();
    let worker = std::sync::Arc::downgrade(&world.shared.clock);
    world.install_legacy_physics(EeUnitsPhysicsSaved { mGameTime: 42, ..Default::default() });
    let manager =
        EeGfxEffectManager::new(&obj::tests::MockUnits, Default::default(), world.shared.effect_resources().clone());
    assert!(manager.session().collision.shares_storage(&world.shared.collision));
    // Constructors can sample during staging. Each sample is a copy.
    let sample = manager.session().clock.effect_tick().unwrap();
    world.install_legacy_physics(EeUnitsPhysicsSaved { mGameTime: 56, ..Default::default() });
    assert_eq!(sample.game_time, 42);
    assert_eq!(manager.session().clock.effect_tick().unwrap().game_time, 56);
    drop(world);
    assert!(worker.upgrade().is_none());
    assert!(manager.session().clock.effect_tick().is_none());
}

#[test]
fn entry_points_register_effects_that_the_queue_or_their_step_ends() {
    let sim_world = &mut ee_sim::World::new();
    let (_l, g, _o) = setup();
    world_once();
    let owner: &dyn ee_sim::world::game_hooks::GameWorld = &crate::gfx::effect_reads::tests::TestArena::new();
    let session = ee_sim::world::game_hooks::test_shared();
    let token = EffectScope {
        models: &Default::default(),
        world: &ee_sim::world::WorldRead::unpublished_for(owner),
        session: session.effect_resources(),
    };
    session.graphic_effects.set_detail(0xff);
    let baseline = std::sync::Arc::strong_count(&session);
    let m = Box::new(EeGfxEffectManager::new(
        &obj::tests::MockUnits,
        Default::default(),
        session.effect_resources().clone(),
    ));
    assert!(std::sync::Arc::ptr_eq(session.effect_resources(), &m.session()));
    assert_eq!(std::sync::Arc::strong_count(&session), baseline);
    CURRENT.store(std::ptr::from_ref(&*m).cast_mut(), Ordering::Relaxed);
    // a kind the unit entry does not make: refused, nothing made
    token.graphic(g.id()).set_kind(ee_sim::world::graphic_effects::GraphicKind(0x50));
    let args = EeGfxEffectArgs { graphic_effect: g.id(), ..EeGfxEffectArgs::default() };
    assert_eq!(m.create_in(token, &args, None, sim_world), (10, None));
    assert_eq!(m.count(false), 0);
    // the explosion (4) on no unit: made, set up and registered under handles 1 and 2, newest first
    token.graphic(g.id()).set_kind(ee_sim::world::graphic_effects::GraphicKind(4));
    assert_eq!(m.create_in(token, &args, None, sim_world), (0, Some(1)));
    assert_eq!(m.create_in(token, &args, None, sim_world), (0, Some(2)));
    let (first, second) = (m.find(1).unwrap(), m.find(2).unwrap());
    assert_ne!(first, second);
    assert_eq!((m.first(), m.next(second)), (Some(second), Some(first)));
    let refs = crate::gfx::effect_arena::with(first, |fx| (fx.head.references, fx.record.handle));
    assert_eq!(refs, (2, 1), "the store's reference");
    m.destroy(1);
    assert_eq!(m.count(true), 1);
    // the update destroys the first; the second, an explosion without parts, ends at its first step (7)
    m.update(token.world, (obj::world().tick)(token), sim_world);
    assert_eq!((m.count(false), m.count(true)), (0, 0));
    assert!(m.find(1).is_none() && m.find(2).is_none());
    assert_eq!(m.create_in(token, &args, None, sim_world), (0, Some(3)));
    assert_eq!(m.count(false), 1);
    m.clear(token.world, sim_world);
    assert_eq!(m.count(false), 0);
    CURRENT.store(std::ptr::null_mut(), Ordering::Relaxed);
    m.free(token.world, sim_world);
    assert_eq!(std::sync::Arc::strong_count(&session), baseline);
    take();
}

#[test]
fn the_sweeps_cases_are_the_captures() {
    use crate::gfx::effect_sweep::tests::cases;
    let c = cases();
    assert_eq!(c.len(), 70);
    assert_eq!((c[0], c[11], c[69]), ((0x18, 0, 0, false), (0x43, 3, 0x18, false), (0x0f, 0, 0x10, false)));
    assert_eq!(c.iter().filter(|x| x.3).count(), 5, "the armed unit's");
    assert!(c.iter().all(|x| x.1 <= 6), "the C++ entry numbers");
}

#[test]
fn capture_preserves_header_endianness_and_appends_save_bytes() {
    assert_eq!(capture_payload(&[EFMU, EFST, 0x7856_3412], &[0, 0xff]), b"EFMUEFST\x12\x34\x56\x78\0\xff");
    assert_eq!(capture_payload(&[EFST], &[]), b"EFST");
}
