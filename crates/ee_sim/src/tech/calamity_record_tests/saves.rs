//! The casts and their numbers through a saved game.

use super::*;

#[test]
fn reset_sets_the_numbers_of_a_new_calamity() {
    let mut f = sample();
    reset(&mut f);
    assert_eq!(
        f,
        EeCalamityFields {
            epicenter_factor: 1.0,
            target_unit_id: !0,
            originating_unit_id: !0,
            ..EeCalamityFields::default()
        }
    );
}

#[test]
fn the_checksum_sums_bits_ids_and_flags() {
    let f = sample();
    let target = [10.5f32, 20.25, 1.0];
    let want = [
        target[0].to_bits() as i32 as i64,
        target[1].to_bits() as i32 as i64,
        target[2].to_bits() as i32 as i64,
        4,
        6,
        7,
        -1,
        4321,
        99,
        3,
        1 + 1 + 1,
        1.5f32.to_bits() as i32 as i64,
        (-2.0f32).to_bits() as i32 as i64,
        3.25f32.to_bits() as i32 as i64,
        100.0f32.to_bits() as i32 as i64,
        12.5f32.to_bits() as i32 as i64,
    ]
    .iter()
    .fold(0i64, |a, b| a.wrapping_add(*b));
    assert_eq!(checksum(&f, target, [4, 6]) as i64 as i32, want as i32);
    // the wrap of a 32-bit long
    let big =
        EeCalamityFields { target_unit_id: 0xffff_fff0, originating_unit_id: 0x20, ..EeCalamityFields::default() };
    assert_eq!(checksum(&big, [0.0; 3], [0, 0]), 0x10);
}

#[test]
fn save_writes_the_original_order_and_load_reads_it_back() {
    let sim_world = &mut crate::World::new();
    let f = sample();
    let mut io = MockIo { target_id: 4321, caster_id: 99, ..MockIo::default() };
    assert_eq!(save(&mut io, &f, sim_world), 0);
    assert_eq!(
        io.ops,
        [
            Field::Rectangle,
            Field::TargetLocation,
            Field::ShakeLocation,
            Field::EffectGeneration,
            Field::TargetId,
            Field::WriteUlong,
            Field::Class,
            Field::WriteFloat,
            Field::WriteFloat,
            Field::WriteFloat,
            Field::WriteFloat,
            Field::WriteLong,
            Field::WriteLong,
            Field::WriteFloat,
            Field::CasterId,
            Field::WriteUlong,
            Field::WriteUlong,
            Field::WriteFloat,
            Field::WriteFloat,
            Field::TileX,
            Field::TileY,
            Field::EffectHandle,
            Field::WriteBool,
            Field::WriteBool,
            Field::WriteBool,
            Field::WriteBool,
            Field::WriteBool,
        ]
    );
    let mut back = EeCalamityFields::default();
    let mut io = MockIo { words: io.words, loading: true, ..MockIo::default() };
    assert_eq!(load(&mut io, &mut back), 0);
    assert_eq!(back, f);
    assert_eq!(io.ops.len(), 25);
}

#[test]
fn a_failed_read_stops_the_load_with_its_error() {
    let sim_world = &mut crate::World::new();
    let mut io = MockIo { target_id: 1, caster_id: 2, ..MockIo::default() };
    save(&mut io, &sample(), sim_world);
    let mut back = EeCalamityFields { height: 9.0, ..EeCalamityFields::default() };
    // the 10th operation is the height's read
    let mut io = MockIo { words: io.words, fail_at: Some(9), loading: true, ..MockIo::default() };
    assert_eq!(load(&mut io, &mut back), 9);
    assert_eq!(io.ops.len(), 10);
    assert_eq!((back.float_place_holder2, back.height, back.time_alive), (-2.0, 9.0, 0.0));
}

#[test]
fn a_failed_write_stops_the_save_with_its_error() {
    let sim_world = &mut crate::World::new();
    let mut io = MockIo { fail_at: Some(2), ..MockIo::default() };
    assert_eq!(save(&mut io, &sample(), sim_world), 9);
    assert_eq!(io.ops.len(), 3);
    let mut io = MockIo { fail_at: Some(12), ..MockIo::default() };
    assert_eq!(save(&mut io, &sample(), sim_world), 9);
    assert_eq!(io.ops.len(), 13);
}

#[test]
fn restored_infection_commits_helper_timers_without_overwriting_live_links() {
    use crate::world::game_hooks::TestOwner;
    for &kind in INFECTIONS {
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(crate::World::new()));
        let db = Calamities::default();
        let mut classes = CalamityClasses::default();
        let class =
            ClassSnapshot { kind: Some(kind), handle: Some(CalamityClassHandle::fixture(39)), ..Default::default() };
        classes.replace_classes(vec![Some(class)]);
        let mut head = CalamityHead::empty();
        head.links.class = Some(CalamityClassHandle::fixture(39));
        head.fields.time_alive = 15.;
        head.fields.int_place_holder1 = 5;
        head.fields.bool_place_holder1 = true;
        let saved = classes.stage_restore(head, SaveVersion::minor(30)).unwrap();
        let (handle, mut step) = owner.update(|w| {
            let (handle, _) = w.active_casts.activate_order(Box::new(saved), &class);
            (handle, db.unit_spell_in(w, owner, &class, 0))
        });
        assert_eq!(step.fields.time_alive, 15.);
        assert_eq!(step.fields.int_place_holder1, 5);
        owner.update(|w| {
            w.active_casts.edit_order(0, handle, |head| {
                head.links.sound = node(77);
                head.links.secondary_sound = node(78);
                head.links.target_location.x = 42.;
            })
        });
        let extra = owner.update(|w| activate_fixture(&mut w.active_casts, Calamity::kCalamityVolcano, 300));
        step.fields.discrete_update_time = 20.;
        step.fields.time_elapsed_since_last_update = 2.;
        step.links.effect_handle.value = 11;
        owner.update(|sim_world| step.commit(sim_world));
        let (_, _, fields, links) = owner.inspect(|w| w.active_casts.order(0).unwrap());
        assert_eq!(fields.time_alive, 15.);
        assert_eq!(fields.discrete_update_time, 20.);
        assert_eq!(fields.time_elapsed_since_last_update, 2.);
        assert_eq!(links.effect_handle.value, 11);
        assert_eq!((links.sound, links.secondary_sound), (node(77), node(78)));
        assert_eq!(links.target_location.x, 42.);
        step.fields.time_alive = 25.;
        owner.update(|sim_world| step.commit(sim_world));
        assert_eq!(owner.inspect(|w| w.active_casts.order(0).unwrap()).2.time_alive, 25.);
        assert_eq!(owner.inspect(|w| w.active_casts.active_handles()), [handle, extra]);
    }
}

#[test]
fn only_the_pre_030_contagion_classes_are_omitted_on_restore() {
    for version in [SaveVersion::minor(29), SaveVersion::minor(30), SaveVersion::new(1, 0)] {
        let mut classes = CalamityClasses::default();
        let mut active = ActiveCasts::default();
        let rows = [
            Calamity::kCalamityFire,
            Calamity::kCalamityVolcano,
            Calamity::kCalamityPlague,
            Calamity::kCalamityLeprosy,
        ];
        classes.replace_classes(
            rows.into_iter()
                .enumerate()
                .map(|(i, kind)| {
                    Some(ClassSnapshot {
                        handle: CalamityClassHandle::from_u64(i as u64 + 1),
                        kind: Some(kind),
                        ..Default::default()
                    })
                })
                .collect(),
        );
        let handle = CalamityClassHandle::from_u64;
        let slots = [1, 2, 3, 4].map(|class| {
            let mut record = CalamityHead::empty();
            record.links.class = handle(class);
            let saved = classes.stage_restore(record, version)?;
            let restored = saved.links.class;
            let class = classes.class(ClassKey::Handle(restored)).unwrap();
            active.activate_order(Box::new(saved), &class);
            restored
        });
        assert_eq!(slots, if version == SaveVersion::minor(29) { [0, 2, 0, 0] } else { [1, 2, 3, 4] }.map(handle));
        let expected =
            if version == SaveVersion::minor(29) { vec![handle(2)] } else { [1, 2, 3, 4].map(handle).to_vec() };
        let actual = (0..active.active_count()).map(|i| active.order(i).unwrap().3.class).collect::<Vec<_>>();
        assert_eq!(actual, expected);
    }
}

#[test]
fn restored_teleport_respects_each_saved_threshold_even_at_expiry() {
    let class = ClassSnapshot { lifetime: 5000., teleport_hold_time: 2000, ..Default::default() };
    let due = |time, held, jumped| {
        let fields = EeCalamityFields {
            time_alive: time,
            bool_place_holder1: held,
            bool_place_holder2: jumped,
            ..Default::default()
        };
        fields.teleport_steps(&class, true).unwrap().collect::<Vec<_>>()
    };
    assert!(due(1999., false, false).is_empty());
    assert_eq!(due(2000., false, false), [TeleportStep::Hold]);
    assert!(due(2999., true, false).is_empty());
    assert_eq!(due(3000., true, false), [TeleportStep::Jump]);
    assert_eq!(due(5000., false, true), [TeleportStep::Hold]);
    assert_eq!(due(5000., false, false), [TeleportStep::Hold, TeleportStep::Jump]);
}

#[test]
fn teleport_does_not_require_a_hold_before_an_early_jump() {
    let class = ClassSnapshot { lifetime: 5000., teleport_hold_time: 4000, ..Default::default() };
    let fields = EeCalamityFields { time_alive: 1000., ..Default::default() };
    assert_eq!(fields.teleport_steps(&class, true).unwrap().collect::<Vec<_>>(), [TeleportStep::Jump]);
}

#[test]
fn restored_cloak_keeps_its_age_and_media_when_earlier_orders_are_removed() {
    let mut classes = CalamityClasses::default();
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamityCloaking),
        handle: Some(CalamityClassHandle::fixture(23)),
        lifetime: 750.,
        effects: [84, 0, 0, 0].map(GraphicEffectId::from_handle),
        sounds: [Some(crate::ids::SoundObjectHandle::fixture(12)), None],
        ..Default::default()
    };
    classes.replace_classes(vec![Some(class)]);
    let mut saved = CalamityHead::empty();
    saved.links.class = class.handle;
    saved.links.target_location = Ge3DPoint::new(3., 4., 5.);
    saved.fields.time_alive = 700.;
    let mut repaired = classes.stage_restore(saved, SaveVersion::minor(30)).unwrap();
    repaired.links.caster_unit = Some(UnitHandle::fixture(44));
    let mut active = ActiveCasts::default();
    activate_fixture(&mut active, Calamity::kCalamityVolcano, 17);
    let (address, slot) = active.activate_order(Box::new(repaired), &class);
    assert_eq!(slot, 1);
    active.remove_active(0);
    let (handle, kind, fields, links) = active.order(0).unwrap();
    assert_eq!(address, handle);
    assert_eq!(Some(kind), class.kind);
    assert!(class.owns_media());
    assert_eq!(links.caster_unit, Some(UnitHandle::fixture(44)));
    assert_eq!(links.target_location, Ge3DPoint::new(3., 4., 5.));
    assert_eq!(fields.time_alive, 700.);
    let mut destruction = Destruction::default();
    let mut links = links;
    assert_eq!(destruction.advance(&mut links), Some(Release::StopSounds));
    assert_eq!(destruction.advance(&mut links), Some(Release::Unit(UnitHandle::fixture(44))));
}

#[test]
fn a_saved_special_observation_cannot_expose_the_record_after_clear() {
    use crate::app::capture::tests::recorded_on;
    use crate::world::outputs::Output;
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    map.set_grid_slot(0, 0, Some(0));
    world.install_map(map);
    let db = world.shared.environment.calamities.clone();
    world.calamity_classes.replace_classes(vec![Some(ClassSnapshot {
        handle: Some(CalamityClassHandle::fixture(53)),
        kind: Some(Calamity::kCalamitySpecialLocation),
        ..Default::default()
    })]);
    recorded_on("queued special", db.recording.clone(), |_| {
        let order =
            CastOrder { class: CalamityId::new(0), caster: u32::MAX, player: 0, target: CastTarget::Location(0, 0) };
        assert!(order.issue(&mut world).accepted());
        let Some(Output::ObserveCalamity(observation)) = world.take_outputs().unwrap().pop() else {
            panic!("missing special observation")
        };
        assert_eq!(observation.active(&world), Some((world.active_casts.active_handle(0).unwrap(), 0)));
        world.clear();
        assert!(observation.active(&world).is_none());
    });
}

/// The live checksum counts the id: a loaded storm must not name the unit the running one does not name.
#[test]
fn a_loaded_storm_names_no_target_and_a_loaded_cast_at_a_unit_does() {
    use crate::world::{Player, Unit};
    for (kind, named) in [
        (Calamity::kCalamityHurricane, false),
        (Calamity::kCalamityVolcano, false),
        (Calamity::kCalamityTimeWarp, true),
    ] {
        let mut w = crate::World::new();
        let seat = crate::ids::PlayerId::new(1).unwrap();
        let mut unit = Box::new(Unit::new(true));
        unit.rts.player = Some(seat);
        unit.rts.unit_id = 0x0100_0001;
        let (key, handle) = w.units_mut().insert(unit, false);
        let mut player = Box::new(Player::new());
        player.buckets[1].first = Some(handle);
        player.buckets[1].count = 1;
        w.set_player(seat, player);
        let class =
            ClassSnapshot { kind: Some(kind), handle: Some(CalamityClassHandle::fixture(17)), ..Default::default() };
        let mut head = Box::new(CalamityHead::empty());
        head.fields.has_target_unit = true;
        head.fields.target_unit_id = 0x0100_0001;
        let targeting = CastTargeting { target: TargetBinding::Saved, class: &class, missing_caster: false, head };
        let cast = targeting.bind_target(&mut w);
        assert!(!cast.missing_link);
        let head = w.active_casts.head(cast.handle);
        assert_eq!((head.links.target_unit, w.units().holders(key)), (Some(handle), Some(2)));
        assert_eq!(
            (head.fields.has_target_unit, head.fields.target_unit_id),
            (true, if named { 0x0100_0001 } else { u32::MAX })
        );
    }
}

/// A storm goes on after its caster has died, so a load must not end it.
#[test]
fn a_loaded_cast_keeps_its_dead_caster_from_the_saves_ghosts() {
    use crate::ids::{ClassId, PlayerId};
    use crate::units::world_save::{install_ghost_records, take_ghost_references, EeUnitsWorldGhost};
    use crate::world::{view_tests::FakeWorld, Player, UnitClass, UnitClassUpgrade};
    let mut world = crate::World::new();
    let seat = PlayerId::new(1).unwrap();
    let mut player = Box::new(Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    let mut unit_class = UnitClass::new();
    unit_class.fields.unit_type = ClassId::new(3);
    unit_class.fields.is_complex = 1;
    world.unit_classes_mut().insert(ClassId::new(3), unit_class);
    player.objects.upgrades.resize(4, None);
    player.objects.upgrades[3] = Some(world.register_upgrade(UnitClassUpgrade::new(Some(ClassId::new(3)))));
    let mut header = FakeWorld::default();
    header.rts.num_players = 2;
    header.rts.players[1] = Some(world.name_player(&mut player));
    world.set_player(seat, player);
    header.publish_in(&mut world);
    let class = ClassSnapshot {
        kind: Some(Calamity::kCalamityConscription),
        handle: Some(CalamityClassHandle::fixture(27)),
        ..Default::default()
    };
    world.calamity_classes.replace_classes(vec![Some(class)]);
    let saved = || {
        let mut head = CalamityHead::empty();
        head.links.class = Some(CalamityClassHandle::fixture(27));
        head.fields.originating_unit_id = 0x0100_0008;
        vec![Some(head)]
    };
    let owner = CountEdits(std::sync::Mutex::new((crate::World::new(), 0)));
    // Without a record of the unit the cast is dropped, as in saves from before.
    assert!(RepairedCasts::repair(&owner, saved(), &mut world).0[0].is_none());
    let dead = EeUnitsWorldGhost {
        id: 0x0100_0008,
        unit_type: Some(ClassId::new(3)),
        player: 1,
        is_complex: true,
        is_built: true,
        hit_points: -5,
        resource_type: u32::MAX,
        ..Default::default()
    };
    install_ghost_records(&mut world, vec![dead]);
    let repaired = RepairedCasts::repair(&owner, saved(), &mut world);
    let caster = repaired.0[0].as_ref().expect("the cast goes on").head.links.caster_unit;
    let key = world.units().id_of_handle(caster).unwrap();
    let unit = world.units().get(key).unwrap();
    assert_eq!((unit.rts.unit_id, unit.unit.hit_points, unit.rts.is_valid), (0x0100_0008, -5, false));
    // The load's own reference goes at the first tick, the cast's stays.
    assert_eq!(world.units().holders(key), Some(2));
    assert_eq!(take_ghost_references(&mut world).into_iter().map(Some).collect::<Vec<_>>(), [caster]);
}
