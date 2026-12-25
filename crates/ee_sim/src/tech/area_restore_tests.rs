use super::*;
use crate::ids::{AreaEffectId, PlayerId, UnitHandle};
use crate::tech::area_effect as ae;
use crate::tech::area_effect_save::{EeAreaEffectSavedOwn, SavedUnit};
use crate::tech::area_records::AreaVariant;
use crate::tech_consts::EEAreaEffectKind;
use crate::world::{
    game_hooks::{LoadQueue, WorldStore},
    heads::AreaEffectHead,
    Player, Unit,
};

const ID: u32 = 0x0100_0007;

fn fixture() -> (World, UnitId, UnitHandle) {
    let mut world = World::new();
    let player = PlayerId::new(1).unwrap();
    let mut u = Box::new(Unit::new(true));
    u.rts.unit_id = ID;
    u.rts.player = Some(player);
    let (key, handle) = world.units_mut().insert(u, false);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    let mut p = Box::new(Player::new());
    p.buckets[7].first = Some(handle);
    p.buckets[7].count = 1;
    world.set_player(player, p);
    (world, key, handle)
}

fn generated_effect(world: &mut World, key: UnitId, kind: EEAreaEffectKind) -> AreaEffectHandle {
    let handle = world.area_effects.effects.insert(AreaEffectHead {
        template: None,
        count: ae::EeAreaEffectCount { reference_count: 1 },
        fields: ae::EeAreaEffectFields { kind: Some(kind), ..Default::default() },
    });
    let effect = handle;
    world.units_mut().get_mut(key).unwrap().complex.area_effects.items.push(effect);
    effect
}

fn saved(index: i32) -> EeAreaEffectSavedRef {
    EeAreaEffectSavedRef { owner: ID, index }
}

#[test]
fn repeated_restore_preserves_reference_order_and_counts_each_occurrence() {
    let (mut world, key, _) = fixture();
    let morale = generated_effect(&mut world, key, EEAreaEffectKind::kAreaEffectMoraleFromBuildings);
    let healing = generated_effect(&mut world, key, EEAreaEffectKind::kAreaEffectHealing);
    let store = WorldStore::new(world);
    let first = EeAreaEffectSavedOwn { x: 1.5, y: -2., is_morale: true, dirty: true, count: 4 };
    let state = EeAreaEffectRunning {
        units: vec![SavedUnit {
            id: ID,
            own: vec![first, EeAreaEffectSavedOwn { x: 3., ..first }],
            affecting: vec![saved(1), saved(0), saved(1)],
        }],
        active: vec![saved(0), saved(0), saved(1)],
    };
    store.update(|world| {
        world.fixups.restore_areas(state.clone());
        assert!(!world.fixups.is_empty());
        world.fixups.discard();
        assert!(world.fixups.is_empty());
    });
    assert!(LoadQueue::records_for(&store).next().is_none());
    assert_eq!(store.inspect(|w| w.area_effects.fields(morale).count), 0);
    for _ in 0..2 {
        store.update(|world| world.fixups.restore_areas(state.clone()));
        assert!(LoadQueue::records_for(&store).next().is_none());
        store.inspect(|world| {
            let f = world.area_effects.fields(morale);
            assert_eq!((f.location.x, f.location.y, f.dirty, f.count), (1.5, -2., true, 4));
            let f = world.area_effects.fields(healing);
            assert_eq!((f.location.x, f.dirty, f.count), (3., false, 0));
            assert_eq!(
                world.units().get(key).unwrap().complex.affecting_area_effects.items,
                [healing, morale, healing]
            );
            assert_eq!(world.active_area_effects.items, [morale, morale, healing]);
            for effect in [morale, healing] {
                assert_eq!(world.area_effects.effects.read(effect, |e| e.count.reference_count), 4);
            }
        });
    }
}

#[test]
fn mismatch_skips_locations_but_resolves_valid_references() {
    let (mut world, key, _) = fixture();
    let effect = generated_effect(&mut world, key, EEAreaEffectKind::kAreaEffectHealing);
    let mut restore = AreaRestore::new(EeAreaEffectRunning {
        units: vec![
            SavedUnit { id: ID + 1, ..Default::default() },
            SavedUnit {
                id: ID,
                own: vec![EeAreaEffectSavedOwn { x: 1., ..Default::default() }; 2],
                affecting: vec![saved(-1), saved(0)],
            },
        ],
        active: vec![saved(1), EeAreaEffectSavedRef { owner: ID + 1, index: 0 }, saved(0)],
    });
    assert!(restore.advance(&mut world).is_none());
    assert_eq!(restore.lost, 5);
    assert_eq!(world.area_effects.fields(effect).location.x, 0.);
    assert_eq!(world.units().get(key).unwrap().complex.affecting_area_effects.items, [effect]);
    assert_eq!(world.active_area_effects.items, [effect]);
}

#[test]
fn last_active_release_reenters_the_same_world_to_drop_its_owner() {
    let (world, key, handle) = fixture();
    let store = WorldStore::new(world);
    let shared = store.shared();
    let template = shared.areas.make_template(
        &ae::EeAreaEffectData { id: 1, kind: EEAreaEffectKind::kAreaEffectHealing as i32, ..Default::default() },
        None,
    );
    let variant = store.update(|world| {
        world.area_templates.push(template);
        AreaVariant::capture(world, AreaEffectId::default())
    });
    let effect = (&store as &dyn crate::world::game_hooks::GameWorld)
        .update(|sim_world| shared.areas.install_generated(&store, handle, variant, sim_world))
        .unwrap();
    store.update(|world| {
        assert_eq!(world.units().holders(key), Some(2));
        assert_eq!(world.units_mut().get_mut(key).unwrap().complex.area_effects.items.pop(), Some(effect));
        world.active_area_effects.items.push(effect);
        world.fixups.restore_areas(Default::default());
    });
    assert!(LoadQueue::records_for(&store).next().is_none());
    assert!(store.inspect(|w| w.active_area_effects.is_empty()));
    assert_eq!(store.inspect(|world| world.units().holders(key)), Some(1));
}

#[test]
fn active_release_stops_at_first_destructor_and_keeps_old_order_visible() {
    let (mut world, key, _) = fixture();
    let first = generated_effect(&mut world, key, EEAreaEffectKind::kAreaEffectHealing);
    let last = generated_effect(&mut world, key, EEAreaEffectKind::kAreaEffectHealing);
    // Move the second generated reference into the active list. Its last
    // release must happen before consuming the trailing duplicate of first.
    assert_eq!(world.units_mut().get_mut(key).unwrap().complex.area_effects.items.pop(), Some(last));
    for _ in 0..2 {
        world.area_effects.effects.retain(first);
    }
    world.active_area_effects.items.extend([first, last, first]);
    let pending = AreaLinks::release_active(&mut world).unwrap();
    assert_eq!(pending.items, [last, first]);
    assert_eq!(world.active_area_effects.items, [first, last, first]);
    assert_eq!(world.area_effects.effects.read(first, |r| r.count.reference_count), 2);
    assert_eq!(world.area_effects.effects.read(last, |r| r.count.reference_count), 1);
}
