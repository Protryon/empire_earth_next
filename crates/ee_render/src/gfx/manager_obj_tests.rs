//! manager_obj.rs' tests: the manager as a Rust object over effect_obj.rs' fake world (the effects' calls logged
//! there): the entry points' plans and registrations under new handles, the lookups, the
//! destruction queue at the next update, the clear and the free; the sweep's case table.

// the C longs' widths differ by platform (a cast to the same type on Windows)
#![allow(clippy::unnecessary_cast)]

use super::*;
use crate::gfx::effect_obj::tests::{setup, take, world_with_a_map};

#[test]
fn a_retained_effect_manager_cannot_extend_the_worker_clock_lifetime() {
    use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
    let mut world = ee_sim::World::new();
    let worker = std::sync::Arc::downgrade(&world.shared.clock);
    world.install_legacy_physics(EeUnitsPhysicsSaved { game_time: 42, ..Default::default() });
    let manager = EeGfxEffectManager::new(
        &obj::tests::MockUnits,
        std::sync::Arc::new(crate::renderer::system::Graphics::new(Default::default())),
        world.shared.effect_resources().clone(),
    );
    assert!(std::sync::Arc::ptr_eq(&manager.session().graphics, &world.shared.graphics));
    // Each sample is a copy.
    let sample = world.effect_tick();
    world.install_legacy_physics(EeUnitsPhysicsSaved { game_time: 56, ..Default::default() });
    assert_eq!(sample.game_time, 42);
    assert_eq!(world.effect_tick().game_time, 56);
    drop(world);
    assert!(worker.upgrade().is_none());
}

#[test]
fn entry_points_register_effects_that_the_queue_or_their_step_ends() {
    let sim_world = &mut world_with_a_map();
    let (_l, g, _o) = setup();
    let graphics = &obj::tests::stage();
    let owner: &dyn ee_sim::world::game_hooks::GameWorld = &crate::gfx::effect_reads::tests::TestArena::new();
    let session = ee_sim::world::game_hooks::test_shared();
    let token = EffectScope {
        graphics,
        world: &ee_sim::world::WorldRead::unpublished_for(owner),
        session: session.effect_resources(),
    };
    session.graphic_effects.set_detail(0xff);
    let baseline = std::sync::Arc::strong_count(&session);
    let m =
        Box::new(EeGfxEffectManager::new(&obj::tests::MockUnits, graphics.clone(), session.effect_resources().clone()));
    assert!(std::sync::Arc::ptr_eq(session.effect_resources(), &m.session()));
    assert_eq!(std::sync::Arc::strong_count(&session), baseline);
    // a kind the unit entry does not make: refused, nothing made
    token.graphic(g.id()).lend_kind(Some(ee_sim::world::graphic_effects::GraphicKind(0x50)));
    let args = EeGfxEffectArgs { graphic_effect: g.id(), ..EeGfxEffectArgs::default() };
    assert_eq!(m.create_in(token, &args, None, sim_world), (Err(Stop::NotMade), None));
    assert_eq!(m.count(false), 0);
    // the explosion (4) on no unit: made, set up and registered under handles 1 and 2, newest first
    token.graphic(g.id()).lend_kind(Some(ee_sim::world::graphic_effects::GraphicKind(4)));
    assert_eq!(m.create_in(token, &args, None, sim_world), (Ok(()), Some(1)));
    assert_eq!(m.create_in(token, &args, None, sim_world), (Ok(()), Some(2)));
    let (first, second) = (m.find(1).unwrap(), m.find(2).unwrap());
    assert_ne!(first, second);
    assert_eq!((m.first(), m.next(second)), (Some(second), Some(first)));
    let refs = m.effect(first).with(|fx| (fx.head.references, fx.record.base.handle));
    assert_eq!(refs, (2, 1), "the store's reference");
    m.destroy(1);
    assert_eq!(m.count(true), 1);
    // the update destroys the first; the second, an explosion without parts, ends at its first step (7)
    m.update(token.world, effect_world::tick(token, sim_world), sim_world);
    assert_eq!((m.count(false), m.count(true)), (0, 0));
    assert!(m.find(1).is_none() && m.find(2).is_none());
    assert_eq!(m.create_in(token, &args, None, sim_world), (Ok(()), Some(3)));
    assert_eq!(m.count(false), 1);
    m.clear(token.world, sim_world);
    assert_eq!(m.count(false), 0);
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

#[test]
fn the_manager_s_capture_folds_the_index_the_list_and_the_queue() {
    let mut s = EffectStore::new();
    let a = s.add(0x100, true, 0);
    let b = s.add(0x200, true, 0);
    s.queue_destroy(a);
    let words = capture_words(&s, &|e| (e / 0x100, if e == 0x100 { a } else { b }));
    assert_eq!(words[0], s.last_handle());
    assert_eq!(words[1..4], [2, 2, 1]);
    let empty = capture_words(&EffectStore::<u32>::new(), &|_| (0, 0));
    assert_eq!(empty[4..], [0x84222325, 0xcbf29ce4]);
    assert_ne!(words[4..], empty[4..]);
}
