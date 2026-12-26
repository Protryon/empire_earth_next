use super::*;
use crate::tech::area_effect::{EeAreaEffectCount, EeAreaEffectTemplateLinks};

use crate::world::game_hooks::{GameWorld, WorldAccess};
use std::panic::Location;
use std::sync::Mutex;

struct TestOwner(Mutex<WorldAccess>);
impl GameWorld for TestOwner {
    fn read(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&crate::World)) {
        self.0.lock().unwrap().read(caller, f);
    }
    fn write(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
        self.0.lock().unwrap().write(caller, f);
    }
}

#[test]
fn template_rows_keep_empty_slots_and_their_graphics_outlive_a_new_table() {
    use crate::world::graphic_effects::EffectRow;
    let records = AreaRecords::default();
    let graphic = || Some(EffectRow { fields: Default::default(), object: None, linked: [0; 3] });
    records.graphic_effects.replace(vec![None, graphic(), graphic()]);
    let effects = [1, 2].map(|index| records.graphic_effects.id(index));
    let media = Some(GraphicObjectHandle::fixture(70));
    let mut data = ae::EeAreaEffectData {
        kind: EEAreaEffectKind::kAreaEffectHealing as i32,
        radius: 3.,
        graphic_effect: 2,
        graphic_effect18: 1,
        media: 7,
        ..Default::default()
    };
    let mut slots = Vec::new();
    for id in [0, -1] {
        data.id = id;
        assert_eq!(data.media_index(), None);
        slots.push(records.make_template(&data, media));
    }
    data.id = 4;
    assert_eq!(data.media_index(), Some(7));
    slots.push(records.make_template(&data, media));
    data.media = 0;
    data.graphic_effect = -1;
    data.graphic_effect18 = 5;
    slots.push(records.make_template(&data, media));
    assert!(slots[..2].iter().all(Option::is_none));
    let template = slots[2].take().unwrap();
    let (fields, graphics, sound) = records.capture_template(&template);
    assert_eq!((fields.id, fields.kind, fields.radius), (4, Some(EEAreaEffectKind::kAreaEffectHealing), 3.));
    assert_eq!(template.fields.radius, 3.);
    assert_eq!((graphics, sound), ([2, 1], 70));
    let empty = slots[3].take().unwrap();
    assert_eq!(empty.links, EeAreaEffectTemplateLinks::default());
    drop(empty);
    records.graphic_effects.replace(Vec::new());
    let live = effects.map(|effect| records.graphic_effects.read(effect, |_| ()).is_some());
    assert_eq!(live, [true, true]);
    drop(template);
}

#[test]
fn area_lookup_records_only_the_first_in_range_effect_in_its_world() {
    use crate::app::capture::{record_bytes, tests::recorded_on};
    use crate::astar::cm_capture::CNTQ;
    use ee_base::math::types::Ge2DPoint;

    let mut world = crate::World::new();
    crate::astar::world_view::install_manager(&mut world);
    let handle = AreaEffectHandle::fixture(1);
    let candidate = |x| Candidate {
        handle,
        template: EeAreaEffectTemplateFields { shape: 1, radius: 2., unit_set: 0, ..Default::default() },
        location: Ge2DPoint { x, y: 6. },
        scale: 1.,
    };
    let search = AreaSearch(vec![candidate(30.), candidate(4.), candidate(5.)]);
    let bytes = recorded_on("area region", world.shared.recording.clone(), |_| {
        assert_eq!(search.find_in(&world, Ge2DPoint { x: 5., y: 6. }), Some(handle));
    });
    // The first candidate is outside the square. The second queries the
    // effect position and finds region zero on this empty map, ending the search.
    let payload: Vec<_> = [17u32, 4, 6, 4, 0].into_iter().flat_map(u32::to_le_bytes).collect();
    assert_eq!(bytes, record_bytes(CNTQ, &payload));
}

#[test]
fn local_coverage_obeys_the_installed_surface_regions_without_a_live_manager() {
    use crate::astar::cm::{EeAStarCmRecord, EeAStarCmTable as Table};
    use ee_base::math::types::Ge2DPoint;

    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 2;
    map.reserve_tiles(2);
    map.reset_grid(4);
    let mut terrain = EeAStarCmRecord::new();
    terrain.width = 2;
    terrain.height = 2;
    terrain.sub_sector_ids = Some(vec![1, 2, 0, 0].into());
    let tables = &mut terrain.tables_mut().tables;
    tables[Table::PathAreas as usize] = vec![None];
    tables[Table::PathSubSectors as usize] = vec![None];
    for y in 0..2 {
        let (index, _) = map.take_next_tile(0.).unwrap();
        map.set_grid_slot(0, y, Some(index));
        let (id, area) = world.areas_mut().alloc(Table::PathAreas);
        let region = y as u16 + 1;
        let path = &mut world.areas_mut().path_area_mut(id).unwrap().rec;
        path.id = region;
        path.surface_region = region;
        let (_, sub) = world.areas_mut().alloc(Table::PathSubSectors);
        let record = &mut world.areas_mut().sub_mut(sub).unwrap().rec;
        record.is_stale = false;
        record.path_area_id = region;
        tables[Table::PathAreas as usize].push(Some(area));
        tables[Table::PathSubSectors as usize].push(Some(sub));
    }
    world.install_map(map);
    crate::astar::pm::install_standalone(&mut world, terrain);
    let template = EeAreaEffectTemplateFields { shape: 1, radius: 2., unit_set: 5, ..Default::default() };
    let covers = |y| {
        ae::is_within(&mut Regions(&world), &template, Ge2DPoint { x: 0., y: 0. }, Ge2DPoint { x: 0., y }, 1., false)
    };
    assert!(covers(0.));
    assert!(!covers(1.));
}

#[test]
fn coverage_checks_the_unit_set_build_state_and_template_radius() {
    use crate::app::unit_sets::{DbUnitSet, ReplaceSets};
    use ee_base::math::types::Ge2DPoint;
    let mut world = crate::World::new();
    let records = AreaRecords::default();
    let template = Some(records.template_from_parts(
        EeAreaEffectTemplateFields {
            kind: Some(EEAreaEffectKind::kAreaEffectConversionImmunity),
            mode: 4,
            shape: 1,
            unit_set: 4,
            radius: 2.,
            ..Default::default()
        },
        Default::default(),
    ));
    let effect = world.area_effects.construct(template, || 0).unwrap();
    let (id, unit) = {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        u.complex.is_built = false;
        u.physical_model.location.m[0][3] = 5.;
        u.physical_model.location.m[1][3] = 6.;
        world.units_mut().insert(u, false)
    };
    let covers = |w: &crate::World, x| {
        w.area_effects
            .coverage_in(w, effect, unit, Some((0, Ge2DPoint { x, y: 6. })))
            .is_some_and(|check| check.covers_in(w))
    };
    ReplaceSets(&[]).apply_in(&mut world);
    assert!(!covers(&world, 5.));
    let mut rows = vec![DbUnitSet::default(); 5];
    rows[4].id = 4;
    ReplaceSets(&rows).apply_in(&mut world);
    assert!(!covers(&world, 5.));
    world.units_mut().get_mut(id).unwrap().complex.is_built = true;
    assert!(covers(&world, 7.));
    assert!(!covers(&world, 7.1));
    ReplaceSets(&[]).apply_in(&mut world);
    assert!(!covers(&world, 5.));
}

#[test]
fn lookup_respects_immunity_direction_exclusions_and_protected_owners() {
    use ee_base::math::types::Ge2DPoint;
    let mut world = crate::World::new();
    let records = world.shared.areas.clone();
    let immunity = EEAreaEffectKind::kAreaEffectConversionImmunity;
    let t = Some(records.template_from_parts(
        EeAreaEffectTemplateFields { kind: Some(immunity), mode: 1, ..Default::default() },
        Default::default(),
    ));
    let a = world.area_effects.construct(t.clone(), || 0).unwrap();
    let b = world.area_effects.construct(t, || 0).unwrap();
    world.active_area_effects.items = vec![a, b];
    let (id, unit) = {
        let mut owner = Box::new(crate::world::Unit::new(true));
        owner.complex.area_effects.items.push(a);
        world.units_mut().insert(owner, false)
    };
    let owner = Some(unit);
    world.area_effects.effects.update(a, |r| r.fields.unit = owner);
    let at = Ge2DPoint { x: 3., y: 4. };
    let player = world.area_effects.fields(a).player as u32;
    let other = player.wrapping_add(1);
    let find = |w: &crate::World, search, at, player, exclude| {
        w.area_effects.search_in(w, search, player, exclude).find_in(w, at)
    };
    assert_eq!(find(&world, Search::Effect(immunity), at, player, None), Some(a));
    assert_eq!(find(&world, Search::Immunity(immunity), at, player, None), None);
    assert_eq!(find(&world, Search::Immunity(immunity), at, other, owner), Some(b));
    {
        let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
        cx.is_disabled = true;
        cx.disabled_reason = Some(ee_data::known::calamity::MIND_CONTROL);
    }
    assert_eq!(find(&world, Search::Effect(immunity), at, player, None), Some(b));
}

#[test]
fn spawn_cloak_preserves_first_match_even_without_a_valid_owner() {
    use ee_base::math::types::Ge2DPoint;
    let mut world = crate::World::new();
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let records = &world.shared.areas;
    let template = Some(records.template_from_parts(
        EeAreaEffectTemplateFields { kind: Some(EEAreaEffectKind::kAreaEffectCloaking), mode: 4, ..Default::default() },
        Default::default(),
    ));
    let mut create = || world.area_effects.construct(template.clone(), || 0).unwrap();
    let first = create();
    let second = create();
    world.active_area_effects.items = vec![first, second];
    let point = Ge2DPoint { x: 1., y: 2. };
    let check = world.area_effects.spawn_cloak_in(&world, unit, 0, point);
    assert_eq!(check.checks.len(), 1);
    assert_eq!(check.checks[0].0.handle, first);
    assert!(!check.covered_in(&world));
    world.area_effects.effects.update(first, |r| r.fields.unit = Some(unit));
    world.units_mut().remove(id);
    assert!(!world.area_effects.spawn_cloak_in(&world, unit, 0, point).covered_in(&world));
}

#[test]
fn silent_areas_release_together_after_any_queued_observer_sees_the_first_owner() {
    use crate::world::{
        effects::EffectHandle,
        game_hooks::{Access, LocalHost, WorldStore},
    };
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Probe {
        store: WorldStore,
        first: AreaEffectHandle,
        key: crate::ids::UnitId,
        edits: AtomicUsize,
        callbacks: AtomicUsize,
    }
    impl GameWorld for Probe {
        fn access(&self, _: &'static Location<'static>) -> Access<'_> {
            self.edits.fetch_add(1, Ordering::SeqCst);
            Access::Connected(self)
        }
    }
    impl LocalHost for Probe {
        fn store(&self) -> &WorldStore {
            &self.store
        }
        fn deliver_in(&self, batch: Vec<crate::world::outputs::Output>, sim_world: &mut crate::World) {
            assert_eq!(batch.len(), 1);
            self.callbacks.fetch_add(1, Ordering::SeqCst);
            {
                let w = &mut *sim_world;
                {
                    assert_eq!(w.units().holders(self.key), Some(3));
                    w.area_effects.effects.read(self.first, |effect| {
                        assert_eq!(effect.count.reference_count, 0);
                        assert!(effect.fields.unit.is_some());
                    });
                }
            };
        }
    }
    for queued in [false, true] {
        let mut world = crate::World::new();
        let records = world.shared.areas.clone();
        let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let items = [(); 2].map(|_| {
            world.units_mut().add_holder(key).unwrap();
            let template = records.template_from_parts(
                EeAreaEffectTemplateFields { kind: Some(EEAreaEffectKind::kAreaEffectHealing), ..Default::default() },
                Default::default(),
            );
            let effect = world.area_effects.construct(Some(template), || 0).unwrap();
            world.area_effects.effects.update(effect, |r| r.fields.unit = Some(unit));
            effect
        });
        if queued {
            world.destroy_effect(EffectHandle(1));
        }
        let owner = Probe {
            store: WorldStore::new(world),
            first: items[0],
            key,
            edits: Default::default(),
            callbacks: Default::default(),
        };
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| records.release_all(&owner, &items, &[], sim_world));
        assert_eq!(owner.callbacks.load(Ordering::SeqCst), usize::from(queued));
        assert_eq!(owner.edits.load(Ordering::SeqCst), 1 + usize::from(queued));
        owner.store.inspect(|w| {
            assert_eq!(w.units().holders(key), Some(1));
            assert!(w.area_effects.effects.objects.is_empty());
        });
    }
}

#[test]
fn template_lifetime_spans_the_last_effect() {
    let mut world = crate::World::new();
    let records = world.shared.areas.clone();
    let make = |kind, links| {
        records.template_from_parts(EeAreaEffectTemplateFields { kind, max_level: 4, ..Default::default() }, links)
    };
    world.area_templates = vec![Some(make(None, Default::default())), None];
    for i in 0..3 {
        let template = world.area_template(AreaEffectId::new(i)).cloned();
        assert!(world.area_effects.construct(template, || panic!()).is_none());
    }
    let healing = world
        .area_effects
        .construct(Some(make(Some(EEAreaEffectKind::kAreaEffectHealing), Default::default())), || panic!("no bonus"))
        .unwrap();
    let mut cursor = Releases { keep: &[], items: &[healing], dying: None };
    assert_eq!(cursor.advance(&mut world.area_effects.effects), Some(None));
    assert!(cursor.advance(&mut world.area_effects.effects).is_none());
    records.graphic_effects.replace(vec![
        None,
        Some(crate::world::graphic_effects::EffectRow { fields: Default::default(), object: None, linked: [0; 3] }),
    ]);
    let g = records.graphic_effects.id(1).unwrap();
    let sound = GraphicObjectHandle::fixture(8);
    let links = EeAreaEffectTemplateLinks { graphic_effect: None, graphic_effect18: Some(g), media: Some(sound) };
    world.area_templates[0] = Some(make(Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings), links));
    let template = world.area_template(AreaEffectId::default()).unwrap();
    let weak = std::sync::Arc::downgrade(template);
    let (_, indices, media_id) = records.capture_template(template);
    assert_eq!((indices, media_id), ([-1, 1], 8));
    records.graphic_effects.replace(Vec::new());
    let head = AreaEffects::prepare(world.area_template(AreaEffectId::default()).cloned(), || 2).unwrap();
    world.release_area_templates();
    let effect = world.area_effects.effects.insert(head);
    assert_eq!(weak.strong_count(), 1);
    assert!(records.graphic_effects.read(g, |_| ()).is_some());
    assert!(world.area_templates.is_empty());
    assert_eq!(world.area_effects.fields(effect).max, 6);
    let before_attachment = world.area_effects.snapshot(effect);
    let owner = UnitHandle::fixture(1);
    world.area_effects.effects.update(effect, |r| r.fields.unit = Some(owner));
    let mut cursor = Releases { keep: &[], items: &[effect], dying: None };
    assert_eq!(cursor.advance(&mut world.area_effects.effects), Some(Some(owner)));
    assert_eq!(world.area_effects.fields(effect).unit, Some(owner));
    assert!(weak.upgrade().is_none());
    assert!(cursor.advance(&mut world.area_effects.effects).is_none());
    assert_eq!(before_attachment.fields.unit, None);
    assert_eq!(before_attachment.template.max_level, 4);
    assert_eq!(before_attachment.template.kind, Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings));
}

#[test]
fn generated_effect_binds_the_current_owner_and_transfers_one_reference() {
    let mut world = crate::World::new();
    let player = crate::ids::PlayerId::new(2).unwrap();
    let mut owner = Box::new(crate::world::Player::new());
    owner.rts.player_id = crate::ids::PlayerId::new(5).unwrap();
    world.set_player(player, owner);
    let effect = world.area_effects.effects.insert(AreaEffectHead {
        template: None,
        count: EeAreaEffectCount { reference_count: 1 },
        fields: Default::default(),
    });
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let count = world.units().holders(key).unwrap();
    world.units_mut().get_mut(key).unwrap().rts.player = Some(player);
    assert_eq!(
        AreaRecords::attach_generated(crate::units::step::UnitStep::retained(&mut world, key), effect),
        Some(effect)
    );
    assert_eq!(world.area_effects.fields(effect).unit, Some(unit));
    assert_eq!(world.area_effects.fields(effect).player, 5);
    assert_eq!(world.units().holders(key), Some(count + 1));
    assert_eq!(world.units().get(key).unwrap().complex.area_effects.items, [effect]);
    assert_eq!(world.area_effects.effects.read(effect, |r| r.count.reference_count), 1);
    let missing = world.area_effects.effects.insert(AreaEffectHead {
        template: None,
        count: EeAreaEffectCount { reference_count: 1 },
        fields: Default::default(),
    });
    world.units_mut().remove(key);
    assert!(AreaRecords::attach_generated(crate::units::step::UnitStep::retained(&mut world, key), missing).is_none());
    assert!(world.area_effects.fields(missing).unit.is_none());
}

#[test]
fn generated_effects_use_owner_id_and_mark_only_building_morale_dirty() {
    use crate::units::uc_body::UnitEdit;
    let session: &dyn GameWorld = &TestOwner(Mutex::new(WorldAccess::new(crate::World::new())));
    let (id, unit) = session.update(|w| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.rts.unit_id = 0x123;
        w.units_mut().insert(u, false)
    });
    let make = |kind| {
        session.update(|w| {
            let template = w.shared.areas.template_from_parts(
                EeAreaEffectTemplateFields { kind: Some(kind), ..Default::default() },
                Default::default(),
            );
            w.units_mut().add_holder(id).unwrap();
            let effect = w.area_effects.effects.insert(AreaEffectHead {
                template: Some(template.into()),
                count: EeAreaEffectCount { reference_count: 1 },
                fields: EeAreaEffectFields { kind: Some(kind), unit: Some(unit), player: 5, ..Default::default() },
            });
            let handle = effect;
            UnitEdit::AddGeneratedEffect(handle).apply_in(w, unit).unwrap();
            handle
        })
    };
    let morale = make(EEAreaEffectKind::kAreaEffectMoraleFromBuildings);
    let healing = make(EEAreaEffectKind::kAreaEffectHealing);
    session.update(|world| {
        let mut owner = Box::new(crate::world::Player::new());
        owner.objects.first_unit = Some(unit);
        world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
        let player = world.register_unplaced_player(owner);
        crate::units::uu_body::mark_generated(world, Some(player));
        world.take_player_by_addr(player).unwrap();
    });
    session.inspect(|w| assert_eq!(w.units().get(id).unwrap().complex.area_effects.items, [morale, healing]));
    session.inspect(|w| {
        assert!(w.area_effects.fields(morale).dirty);
        assert!(!w.area_effects.fields(healing).dirty);
        assert_eq!(AreaEffects::checksum_in(w, morale), 0x123 + 5);
        assert!(w.area_effects.dump_in(w, healing).contains("#00000123"));
    });
    let links = session.update(|w| AreaLinks::clear_unit(w, unit, UnitEffectList::Generated)).unwrap();
    session.update(|sim_world| links.release(session, sim_world));
    session.update(|w| {
        assert!(w.area_effects.effects.objects.is_empty());
        UnitEdit::ClearReleasedEffects(UnitEffectList::Generated).apply_in(w, unit).unwrap();
        assert!(w.units().get(id).unwrap().complex.area_effects.items.is_empty());
        w.units_mut().remove(id);
    });
}

#[test]
fn winner_is_retained_before_the_first_destructor_and_the_old_list_remains_visible() {
    let mut world = crate::World::new();
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);

    let winner = world.area_effects.fixture_healing(6);
    let loser = world.area_effects.fixture_healing(1);
    let trailing = world.area_effects.fixture_healing(3);
    world.area_effects.effects.retain(trailing);
    // The winner is itself a final reference before selection. The
    // extra trailing holder must survive the loser's release callback.
    let original = vec![winner, loser, trailing];
    world.units_mut().get_mut(key).unwrap().complex.affecting_area_effects.items = original.clone();
    let (links, kept) = AreaLinks::select(&mut world, unit).unwrap();
    assert_eq!(kept.items, [winner]);
    assert_eq!(links.items, [loser, trailing]);
    let count =
        |w: &crate::World, effect: AreaEffectHandle| w.area_effects.effects.read(effect, |e| e.count.reference_count);
    let counts = |w: &crate::World| [winner, loser, trailing].map(|effect| count(w, effect));
    assert_eq!(counts(&world), [1, 1, 2]);
    world.area_effects.effects.update(loser, |e| e.fields.unit = Some(unit));
    let mut releases = Releases { items: &links.items, keep: &[], dying: None };
    let owner = releases.advance(&mut world.area_effects.effects).unwrap();
    assert_eq!(owner.unwrap().raw(), unit.raw());
    assert_eq!(world.units().get(key).unwrap().complex.affecting_area_effects.items, original);
    assert_eq!(counts(&world), [1, 0, 2]);
    world.area_effects.effects.retain(trailing);
    assert!(releases.advance(&mut world.area_effects.effects).is_none());
    assert_eq!(count(&world, trailing), 2);
    world.units_mut().get_mut(key).unwrap().complex.affecting_area_effects = kept;
    assert!(AreaLinks::select(&mut world, unit).is_none());
    assert_eq!(count(&world, winner), 1);
}

#[test]
fn shared_duplicate_lists_clear_without_a_callback_but_queued_output_delays_release() {
    let mut world = crate::World::new();
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);

    let effect = world.area_effects.fixture_healing(6);
    for _ in 0..2 {
        world.area_effects.effects.retain(effect);
    }
    world.units_mut().get_mut(key).unwrap().complex.affecting_area_effects.items = vec![effect, effect];
    world.destroy_effect(crate::world::effects::EffectHandle(7));
    let pending = AreaLinks::clear_unit(&mut world, unit, UnitEffectList::Affecting).unwrap();
    assert_eq!(pending.items, [effect, effect]);
    assert_eq!(world.area_effects.effects.read(effect, |e| e.count.reference_count), 3);
    assert_eq!(world.take_outputs().unwrap().len(), 1);
    // Pending work has no automatic release. Recalculate after dropping
    // the plan, with no intervening callback.
    drop(pending);
    assert!(AreaLinks::clear_unit(&mut world, unit, UnitEffectList::Affecting).is_none());
    assert!(world.units().get(key).unwrap().complex.affecting_area_effects.is_empty());
    assert_eq!(world.area_effects.effects.read(effect, |e| e.count.reference_count), 1);
}

#[test]
fn strongest_groups_preserve_ties_apply_unsigned_order_and_append_winners() {
    let mut world = crate::World::new();

    let make = |world: &mut crate::World, kind, level| {
        let t = world.shared.areas.template_from_parts(
            EeAreaEffectTemplateFields { kind: Some(kind), level, ..Default::default() },
            Default::default(),
        );
        world.area_effects.effects.insert(AreaEffectHead {
            template: Some(t.clone().into()),
            count: EeAreaEffectCount { reference_count: 1 },
            fields: EeAreaEffectFields { kind: Some(kind), max: level, count: level, ..Default::default() },
        })
    };
    let first = make(&mut world, EEAreaEffectKind::kAreaEffectMoraleFromBuildings, 3);
    let other = make(&mut world, EEAreaEffectKind::kAreaEffectHealing, 9);
    for (level, replace) in [(2, false), (3, false), (5, true), (-1, true)] {
        let next = make(&mut world, EEAreaEffectKind::kAreaEffectMorale, level);
        let got = world.area_effects.winners_in(&world, &[first, other, next]);
        assert_eq!(got.items, if replace { [other, next] } else { [first, other] });
    }
    let mut unit = crate::world::Unit::new(true);
    world.units_mut().name(&mut unit);
    unit.complex.affecting_area_effects.items =
        vec![first, other, make(&mut world, EEAreaEffectKind::kAreaEffectMorale, 5)];
    let mut damage = ModifierPass::damage(100);
    assert!(damage.advance(&world, &unit).is_none());
    assert_eq!(damage.value, 50);
    let mut cloak = ModifierPass::cloak();
    assert!(!cloak.has_cloak(&world, &unit));
    assert!(cloak.advance(&world, &unit).is_none());
    assert_eq!(cloak.value, 0);

    // Pause to emit the graphic, then see the updated list.
    // The replacement modifies the original 100.
    world.area_effects.replace_graphic(first, GraphicEffectId::from_handle(7));
    let mut pass = ModifierPass::damage(100);
    let graphic = pass.advance(&world, &unit).unwrap();
    assert_eq!(pass.value, 70);
    use crate::world::effects::{EffectPlace, EffectRequest};
    use crate::world::game_hooks::{GameWorld, TestOwner};
    use crate::world::outputs::Output;
    let replacement = make(&mut world, EEAreaEffectKind::kAreaEffectMorale, 2);
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
    owner.update(|sim_world| graphic.show(owner, sim_world));
    let request = EffectRequest {
        graphic_effect: GraphicEffectId::from_handle(7),
        place: EffectPlace::Unit { unit: unit.key(), keeps_unit: false, tag_point: 0, goal_index: 0 },
    };
    assert_eq!(owner.update(crate::World::take_outputs).unwrap(), [Output::Effect { request, reserved: None }]);
    unit.complex.affecting_area_effects.items[2] = replacement;
    assert!(owner.inspect(|world| pass.advance(world, &unit)).is_none());
    assert_eq!(pass.value, 80);
}

#[test]
fn worlds_do_not_share_area_tables_and_records_remain_accessible_during_teardown() {
    use crate::world::game_hooks::WorldAccess;
    let a = WorldAccess::new(crate::World::new());
    let b = WorldAccess::new(crate::World::new());
    let areas = a.areas();
    a.update(|world| assert!(std::sync::Arc::ptr_eq(&world.shared.areas, &a.areas())));
    assert!(!std::sync::Arc::ptr_eq(&areas, &b.areas()));
    let owned = std::sync::Arc::downgrade(&a.shared());
    let catalog = std::sync::Arc::downgrade(&a.shared().graphic_effects);
    let env = a.shared().environment.clone();
    a.update(|world| {
        assert!(std::sync::Arc::ptr_eq(&areas.graphics, &world.shared.graphics));
        assert!(std::sync::Arc::ptr_eq(&areas.graphic_effects, &world.shared.graphic_effects));
        assert!(std::sync::Arc::ptr_eq(&areas.sounds, &world.shared.sounds));
        assert!(std::sync::Arc::ptr_eq(&areas.graphic_effects, world.shared.environment.graphic_effects()));
    });
    drop(a);
    assert!(owned.upgrade().is_none());
    assert!(!std::sync::Arc::ptr_eq(&areas.graphics, &b.areas().graphics));
    assert!(!std::sync::Arc::ptr_eq(&areas.graphic_effects, b.shared().environment.graphic_effects()));
    assert!(std::sync::Arc::ptr_eq(&areas, &env.areas));
    drop(areas);
    assert!(catalog.upgrade().is_some());
    drop(env);
    assert!(catalog.upgrade().is_none());
}

#[test]
fn last_reference_keeps_records_live_during_nested_destruction() {
    let records = AreaRecords::default();
    let template = records.template_from_parts(
        EeAreaEffectTemplateFields { kind: Some(EEAreaEffectKind::kAreaEffectHealing), level: 2, ..Default::default() },
        Default::default(),
    );
    let mut world = crate::World::new();
    let effect = world.area_effects.construct(Some(template.clone()), || 0).unwrap();
    world.area_effects.effects.retain(effect);
    world.area_effects.effects.update(effect, |e| {
        e.fields.location.x = 12.5;
        e.fields.unit = Some(UnitHandle::fixture(1));
    });
    let mut first = Releases { items: &[effect], keep: &[], dying: None };
    assert!(first.advance(&mut world.area_effects.effects).is_none());
    assert_eq!(world.area_effects.effects.read(effect, |e| e.count.reference_count), 1);
    let mut last = Releases { items: &[effect], keep: &[], dying: None };
    let owner = last.advance(&mut world.area_effects.effects).unwrap();
    assert_eq!(owner, Some(UnitHandle::fixture(1)));
    assert_eq!(std::sync::Arc::strong_count(&template), 1);
    let nested = world.area_effects.fixture_healing(4);
    let mut inner = Releases { items: &[nested], keep: &[], dying: None };
    assert!(inner.advance(&mut world.area_effects.effects).is_some());
    assert!(inner.advance(&mut world.area_effects.effects).is_none());
    assert_eq!(world.area_effects.fields(effect).location.x, 12.5);
    assert_eq!(world.area_effects.template_fields(effect).level, 2);
    assert!(last.advance(&mut world.area_effects.effects).is_none());
    assert!(world.area_effects.effects.objects.is_empty());
}

#[test]
fn morale_recount_uses_the_borrowed_owners_scale_and_caps_the_level() {
    use ee_base::math::types::Ge2DPoint;

    let mut world = crate::World::new();
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.area_effect_scale = 1.5;
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.unit.stats = Some(world.register_upgrade(stats));
    let (_, handle) = world.units_mut().insert(unit, false);

    let template = EeAreaEffectTemplateFields { radius: 4., ..Default::default() };
    let mut source = ModifierOwner { world: &world, owner: None };
    assert_eq!(ae::radius(&mut source, &template), 4.);
    source.owner = Some(handle);
    assert_eq!(ae::radius(&mut source, &template), 6.);
    let mut effect = ae::init(EEAreaEffectKind::kAreaEffectMoraleFromBuildings, 8, 0);
    effect.unit = source.owner;
    let at = Ge2DPoint { x: 10., y: 10. };
    ae::recount(&mut source, &mut effect, &template, at, |area| {
        assert_eq!(area.rect, crate::units::uu_tiles::TileRect::from([4, 4, 15, 15]));
        12
    });
    assert_eq!(ae::level(&mut source, &effect, &template), 8);
    assert!(!effect.dirty);
}

#[test]
fn two_world_owners_isolate_area_owner_queries_without_global_hooks() {
    let first = TestOwner(Mutex::new(WorldAccess::new(crate::World::new())));
    let second = TestOwner(Mutex::new(WorldAccess::new(crate::World::new())));
    let populate = |owner: &TestOwner, (unit_id, hp): (u32, i32), bonus: f32| {
        let areas = owner.0.lock().unwrap().areas();
        let t = areas.template_from_parts(
            EeAreaEffectTemplateFields {
                kind: Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings),
                radius: 10.0,
                level: 1,
                ..Default::default()
            },
            Default::default(),
        );
        let (unit_handle, effect_a, effect_b) = (owner as &dyn GameWorld).update(|w| {
            let cid = crate::ids::ClassId::new(1);
            let mut cls = crate::world::UnitClass::new();
            cls.fields.garrison_bonus = bonus;
            w.unit_classes_mut().insert(cid, cls);

            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.unit_id = unit_id;
            u.unit.hit_points = hp;
            u.unit.unit_class = Some(cid);
            let (uid, handle) = w.units_mut().insert(u, false);
            let owner_handle = Some(handle);

            let mut mk = |level| {
                w.area_effects.effects.insert(AreaEffectHead {
                    count: EeAreaEffectCount { reference_count: 1 },
                    template: Some(t.clone().into()),
                    fields: EeAreaEffectFields {
                        kind: Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings),
                        unit: owner_handle,
                        player: 2,
                        max: level,
                        count: level,
                        ..Default::default()
                    },
                })
            };
            let weak = mk(2);
            let strong = mk(6);
            w.units_mut().get_mut(uid).unwrap().complex.affecting_area_effects.items = vec![weak, strong];
            (handle, weak, strong)
        });
        (unit_handle, effect_a, effect_b)
    };

    let (unit_a, weak_a, strong_a) = populate(&first, (0x111, 50), 1.5);
    let (unit_b, weak_b, strong_b) = populate(&second, (0x222, 90), 3.0);

    for (owner, unit, weak, strong, id) in
        [(&first, unit_a, weak_a, strong_a, 0x111), (&second, unit_b, weak_b, strong_b, 0x222)]
    {
        (owner as &dyn GameWorld).inspect(|world| {
            let areas = &world.area_effects;
            let (winners, previous) = areas.strongest_in(world, unit);
            assert_eq!(winners.items, [strong]);
            assert_eq!(previous, [weak, strong]);
            assert_eq!(areas.level_in(world, weak), 2);
            assert_eq!(areas.level_in(world, strong), 6);
            assert_eq!(areas.radius_in(world, strong), 0.0);
            assert_eq!(AreaEffects::checksum_in(world, weak), id + 2);
            assert!(areas.dump_in(world, strong).contains(&format!("#{id:08x}")));
        });
    }
    // The same class ID has distinct garrison bonuses in these two worlds.
    for (owner, effect, expected) in [(&first, weak_a, 15), (&second, weak_b, 30)] {
        let strength = (owner as &dyn GameWorld).update(|w| {
            w.area_effects
                .effects
                .update(effect, |e| e.fields.kind = Some(EEAreaEffectKind::kAreaEffectEconomyFromUnits));
            w.area_effects.snapshot(effect).strength_in(w)
        });
        assert_eq!(strength, expected);
    }
}
