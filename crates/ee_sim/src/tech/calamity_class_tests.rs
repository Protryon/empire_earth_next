use super::*;
use crate::tech::calamity_cast::{EeCalamityCast, EeCalamityCastMode};
use crate::world::graphic_effects::GraphicEffectId;

fn data(class_enum: Calamity) -> EeCalamityData {
    EeCalamityData { class_enum: class_enum as i32, ..EeCalamityData::default() }
}

/// Bit `i` of `present`: effect `i + 1` is set.
fn media(present: u32, duration: [u32; 4]) -> EeCalamityClassMedia {
    let present = std::array::from_fn(|effect| present & (1 << effect) != 0);
    EeCalamityClassMedia { present, duration, ..EeCalamityClassMedia::default() }
}

#[test]
fn the_db_record_is_236_bytes_with_the_cpp_offsets() {
    assert_eq!(std::mem::size_of::<EeCalamityData>(), 236);
    assert_eq!(std::mem::offset_of!(EeCalamityData, float_param1), 0x64);
    assert_eq!(std::mem::offset_of!(EeCalamityData, class_enum), 0x84);
    assert_eq!(std::mem::offset_of!(EeCalamityData, graphic_effect_id1), 0x94);
    assert_eq!(std::mem::offset_of!(EeCalamityData, unit_class_index), 0xb0);
    assert_eq!(std::mem::offset_of!(EeCalamityData, int_param6), 0xc8);
    assert_eq!(std::mem::offset_of!(EeCalamityData, bool_param1), 0xcd);
    assert_eq!(std::mem::offset_of!(EeCalamityData, is_cast_by_all_selected), 0xd0);
    assert_eq!(std::mem::offset_of!(EeCalamityData, sound_id), 0xd4);
    assert_eq!(std::mem::offset_of!(EeCalamityData, name_id), 0xe4);
    assert_eq!(std::mem::offset_of!(EeCalamityData, unused_class_flag), 0xe8);
}

#[test]
fn the_base_fields_and_the_class_flag() {
    let mut d = data(Calamity::kCalamityFire);
    d.life_time = 30000;
    d.unit_set = 7;
    d.cost = 250;
    d.range = 2.5; // lrintf: half to even
    d.is_blocked_by_immunity = true;
    d.name_id = 9;
    d.id = 140;
    d.unused_class_flag = true;
    let mut f = EeCalamityClassFields::default();
    initialize_base(&mut f, &d);
    assert_eq!((d.class_enum, f.class_enum), (10, Some(Calamity::kCalamityFire)));
    assert_eq!(f.life_time, 30000.0);
    assert_eq!((f.unit_set, f.cost, f.range), (7, 250, 2));
    assert!(f.is_blocked_by_immunity && !f.is_cast_by_all_selected && f.b24);
    assert_eq!((f.name_id, f.id, f.class_flags), (9, 140, 4));
    assert_eq!(class_flags(Calamity::kCalamityPlague), 1);
    assert_eq!(class_flags(Calamity::kCalamityLeprosy), 2);
    assert_eq!(class_flags(Calamity::kCalamityAEExtraDamage), 0x40);
    assert_eq!(class_flags(Calamity::kCalamityAEMindControl), 0x80);
    assert_eq!(class_flags(Calamity::kCalamitySpecialAttack), 4);
    assert_eq!(class_flags(Calamity::kCalamityTimeWarp), 0);
}

#[test]
fn the_get_modes_and_their_tests() {
    assert_eq!(get_mode(Calamity::kCalamityEarthquake, 0), Fetch::Always);
    assert_eq!(get_mode(Calamity::kCalamityFire, 0), Fetch::Positive);
    assert_eq!(get_mode(Calamity::kCalamityTimeWarp, 3), Fetch::Nonzero);
    assert_eq!(get_mode(Calamity::kCalamityTimeWarp, 5), Fetch::Always);
    assert_eq!(get_mode(Calamity::kCalamityLineOfSight, 4), Fetch::Never);
    assert_eq!(get_mode(Calamity::kCalamityAreaEffect, 6), Fetch::Never);
    assert!(Fetch::Always.accepts(0));
    assert!(!Fetch::Nonzero.accepts(0) && Fetch::Nonzero.accepts(-1));
    assert!(!Fetch::Positive.accepts(-1) && Fetch::Positive.accepts(1));
    assert!(!Fetch::Never.accepts(5));
}

#[test]
fn line_of_sight_snapshot_keeps_the_fractional_bonus() {
    let mut row = data(Calamity::kCalamityLineOfSight);
    row.float_param1 = 3.75;
    let media = EeCalamityClassMedia::default();
    let mut fields = EeCalamityClassFields::default();
    initialize_base(&mut fields, &row);
    fill(&mut fields, &row, &media);
    let snapshot = ClassSnapshot::read(Some(CalamityClassHandle::fixture(123)), &fields);
    assert_eq!(snapshot.sight_bonus, row.float_param1);
}

#[test]
fn morale_snapshot_preserves_polarity_and_the_signed_effect_delay() {
    for (positive, present, duration, delay) in [(true, 1, 1750, 1750), (false, 1, u32::MAX, -1), (false, 0, 1750, 0)] {
        let mut row = data(Calamity::kCalamityMorale);
        row.bool_param1 = positive;
        let media = media(present, [duration, 0, 0, 0]);
        let mut fields = EeCalamityClassFields::default();
        initialize_base(&mut fields, &row);
        fill(&mut fields, &row, &media);
        let snapshot = ClassSnapshot::read(Some(CalamityClassHandle::fixture(123)), &fields);
        assert_eq!((snapshot.positive, snapshot.morale_delay), (positive, delay));
    }
}

#[test]
fn logic_bomb_snapshot_matches_unsigned_mark_and_disable_times() {
    let (first, second) = (1, 2);
    for (present, durations, expected) in [
        (0, [100, 200], (600, 0)),
        (first, [100, 200], (100, 0)),
        (second, [100, 200], (600, 800)),
        (first | second, [100, 200], (100, 300)),
        (first | second, [u32::MAX, 2], (u32::MAX, 1)),
        (first | second, [2, u32::MAX - 2], (2, u32::MAX)),
    ] {
        let row = data(Calamity::kCalamityLogicBomb);
        let media = media(present, [durations[0], durations[1], 0, 0]);
        let mut fields = EeCalamityClassFields::default();
        initialize_base(&mut fields, &row);
        fill(&mut fields, &row, &media);
        let snapshot = ClassSnapshot::read(Some(CalamityClassHandle::fixture(123)), &fields);
        let times = (snapshot.bomb_time2, snapshot.bomb_time3);
        assert_eq!(times, expected);
    }
}

#[test]
fn contagion_snapshots_keep_constructor_inputs_and_graphic_links_without_a_game_functor() {
    let (e2, e3) = (GraphicEffectId::from_handle(0x20), GraphicEffectId::from_handle(0x30));
    for (class, flags, graphics) in [
        (Calamity::kCalamityFire, 4, [e2, None, None]),
        (Calamity::kCalamityPlague, 1, [None; 3]),
        (Calamity::kCalamityLeprosy, 2, [None; 3]),
        (Calamity::kCalamityAreaEffect, 0, [None, e2, e3]),
        (Calamity::kCalamityAEExtraDamage, 0x40, [None; 3]),
        (Calamity::kCalamityAEMindControl, 0x80, [e3, None, None]),
    ] {
        for blocked in [false, true] {
            let row = EeCalamityData {
                int_param1: 13,
                int_param2: 25,
                int_param3: 5,
                int_param4: 300,
                float_param1: 1.5,
                float_param2: 0.25,
                bool_param1: true,
                unit_set: 7,
                is_blocked_by_immunity: blocked,
                ..data(class)
            };
            let mut fields = EeCalamityClassFields { graphic_effect2: e2, graphic_effect3: e3, ..Default::default() };
            initialize_base(&mut fields, &row);
            fill(&mut fields, &row, &media(7, [400, 900, 0, 0]));
            let snapshot = ClassSnapshot::read(Some(CalamityClassHandle::fixture(31)), &fields);
            assert_eq!(snapshot.class_flags, flags);
            assert_eq!(snapshot.cast.blocked_by_immunity, blocked);
            assert_eq!(snapshot.functor_handle, None);
            let functor = snapshot.functor.unwrap();
            assert_eq!(functor.fields, EeContagionFunctorFields::new(&fields, functor_kind(class).unwrap()));
            assert_eq!(functor.effects, graphics);
            assert_eq!(functor.fields.mode, if blocked { 2 } else { 3 });
            assert_eq!(functor.fields.unit_set, 7);
            fields.functor = Some(CalamityClassHandle::fixture(0x40));
            assert_eq!(
                ClassSnapshot::read(Some(CalamityClassHandle::fixture(31)), &fields).functor_handle,
                fields.functor
            );
        }
    }
    // Special attack shares the fire flag without creating a helper.
    let fields = EeCalamityClassFields {
        class_enum: Some(Calamity::kCalamitySpecialAttack),
        class_flags: 4,
        ..Default::default()
    };
    assert!(ClassSnapshot::read(Some(CalamityClassHandle::fixture(31)), &fields).functor.is_none());
}

#[test]
fn area_snapshot_uses_resolved_media_times_including_missing_and_wrapping_effects() {
    for class in [
        Calamity::kCalamityAreaEffect,
        Calamity::kCalamityAEExtraDamage,
        Calamity::kCalamityAEMindControl,
        Calamity::kCalamityLeprosy,
    ] {
        let row = EeCalamityData { int_param1: 9, ..data(class) };
        for (present, durations) in
            [(0, [0; 4]), (1, [400, 0, 0, 0]), (2, [0, 900, 0, 0]), (3, [400, 900, 0, 0]), (3, [u32::MAX, 2, 0, 0])]
        {
            let media = media(present, durations);
            let mut fields = EeCalamityClassFields::default();
            initialize_base(&mut fields, &row);
            fill(&mut fields, &row, &media);
            let snapshot = ClassSnapshot::read(Some(CalamityClassHandle::fixture(31)), &fields);
            assert_eq!(snapshot.radius_tiles, 9);
            let expected = match class {
                Calamity::kCalamityAreaEffect => (if present & 1 == 0 { 600 } else { durations[0] }, 0),
                Calamity::kCalamityAEExtraDamage => {
                    (durations[0], if present & 2 == 0 { 0 } else { durations[0].wrapping_add(durations[1]) as i32 })
                }
                Calamity::kCalamityAEMindControl => {
                    (durations[0], if present & 2 == 0 { 0 } else { durations[0] as i32 })
                }
                Calamity::kCalamityLeprosy => (durations[0], 0),
                _ => unreachable!(),
            };
            assert_eq!((snapshot.area_delay, snapshot.area_time2), expected);
        }
    }
}

#[test]
fn movement_snapshots_keep_placement_range_and_resolved_media_times() {
    for (present, hold, depart, away) in
        [(0, 2000, 0, 3000), (1, 730, 730, 3000), (2, 2000, 0, 1900), (3, 730, 730, 1900)]
    {
        let media = media(present, [730, 1900, 0, 0]);
        for kind in [Calamity::kCalamityTeleport, Calamity::kCalamityTimeWarp] {
            let row = EeCalamityData { range: 31.0, int_param1: 7, float_param1: 0.375, ..data(kind) };
            let mut fields = EeCalamityClassFields::default();
            initialize_base(&mut fields, &row);
            fill(&mut fields, &row, &media);
            let class = ClassSnapshot::read(Some(CalamityClassHandle::fixture(123)), &fields);
            assert_eq!((class.range, class.placement_range), (31, 7));
            if kind == Calamity::kCalamityTeleport {
                assert_eq!(class.teleport_damage_share, 0.375);
                assert_eq!(class.teleport_hold_time, hold);
            } else {
                let times = (class.warp_depart_time, class.warp_away_time);
                assert_eq!(times, (depart, away));
            }
        }
    }
}

#[test]
fn the_earthquake_fill() {
    let mut d = data(Calamity::kCalamityEarthquake);
    d.float_param1 = 0.25;
    d.float_param2 = 0.5;
    d.quake_minimum_strength = 0.75;
    d.quake_strength = 1.0;
    d.int_param1 = 3;
    d.int_param2 = 11;
    d.int_param3 = 12;
    d.int_param4 = 7;
    d.int_param5 = 500;
    d.int_param6 = 6;
    let mut m = media(3, [3000, 250, 0, 0]);
    m.size[0] = 9.0;
    let mut f = EeCalamityClassFields::default();
    initialize_base(&mut f, &d);
    fill(&mut f, &d, &m);
    assert_eq!(f.radius, 9.0);
    assert_eq!(f.source_speed, 250.0f32 * 0.01f32);
    assert_eq!(f.falloff, 1.0f32 / 3.0f32);
    assert_eq!(f.shake_interval, 1.0f32 / 7.0f32);
    assert_eq!(f.duration, 3000.0f32 * 0.001f32);
    assert_eq!(f.speed, 9.0f32 / (3000.0f32 * 0.001f32));
    assert_eq!((f.damage, f.shake, f.tick_time, f.crack_count), (11, 12, 500, 6));
    assert_eq!((f.minimum_factor, f.volume, f.quake_minimum_factor, f.quake_volume), (0.25, 0.5, 0.75, 1.0));
    let class = ClassSnapshot::read(Some(CalamityClassHandle::fixture(17)), &f);
    assert_eq!(class.crack_count, 6);
    assert_eq!(class.quake_source_speed, f.source_speed);
    assert_eq!((class.damage, class.quake_tick_time, class.quake_shake), (11, 500, 12));
    assert_eq!((class.quake_duration, class.radius, class.quake_shake_interval), (f.duration, 9.0, f.shake_interval));
    assert_eq!((class.quake_volume, class.quake_quake_volume), (0.5, 1.0));
    assert_eq!((class.quake_minimum_factor, class.quake_quake_minimum_factor), (0.25, 0.75));
    assert_eq!((class.quake_speed, class.quake_falloff), (f.speed, f.falloff));
}

#[test]
fn disaster_snapshots_keep_the_class_media_values_used_by_start_and_update() {
    for kind in [Calamity::kCalamityHurricane, Calamity::kCalamityMeteorStorm, Calamity::kCalamityVolcano] {
        let data = EeCalamityData {
            unit_class_index: Some(ClassId::new(71)),
            int_param1: 13,
            int_param2: 750,
            int_param3: 1300,
            float_param1: 4.25,
            ..data(kind)
        };
        for present in [0, 1, 2, 3] {
            let mut media = media(present, [2200, 300, 0, 0]);
            media.size = [3.5, 7.25, 0., 0.];
            media.time1 = [400, 120, 0, 0];
            let mut fields = EeCalamityClassFields::default();
            initialize_base(&mut fields, &data);
            fill(&mut fields, &data, &media);
            let class = ClassSnapshot::read(Some(CalamityClassHandle::fixture(93)), &fields);
            assert_eq!(class.unit_class, Some(ClassId::new(71)));
            match kind {
                Calamity::kCalamityHurricane => {
                    assert_eq!(class.start_size, 7.25);
                    assert_eq!(class.storm_delay, if present & 1 != 0 { 2200 } else { 0 });
                    assert_eq!((class.damage, class.storm_tick_time, class.radius), (13, 750, 4.25));
                }
                Calamity::kCalamityMeteorStorm => {
                    assert_eq!(class.radius, 4.25);
                    assert_eq!((class.meteor_minimum_interval, class.meteor_maximum_interval), (750., 1300.));
                }
                Calamity::kCalamityVolcano => {
                    assert_eq!(class.start_size, 3.5);
                    assert_eq!(class.volcano_delay, 400);
                    assert_eq!(class.lifetime, 2600.);
                }
                _ => unreachable!(),
            }
        }
    }
}

#[test]
fn the_durations_and_their_defaults() {
    let mut f = EeCalamityClassFields::default();
    fill(&mut f, &data(Calamity::kCalamityAreaEffect), &media(0, [0; 4]));
    assert_eq!(f.effect1_duration, 600);
    let mut f = EeCalamityClassFields::default();
    fill(&mut f, &data(Calamity::kCalamityAEExtraDamage), &media(3, [400, 300, 0, 0]));
    assert_eq!((f.effect1_duration, f.effect2_time), (400, 700));
    let mut f = EeCalamityClassFields::default();
    fill(&mut f, &data(Calamity::kCalamityAEMindControl), &media(3, [400, 300, 0, 0]));
    assert_eq!((f.effect1_duration, f.effect2_time), (400, 400));
    let mut f = EeCalamityClassFields::default();
    fill(&mut f, &data(Calamity::kCalamityLogicBomb), &media(2, [0, 300, 0, 0]));
    assert_eq!((f.effect_time2, f.effect_time3), (600, 900));
    let mut f = EeCalamityClassFields::default();
    fill(&mut f, &data(Calamity::kCalamityTeleport), &media(0, [0; 4]));
    assert_eq!(f.hold_time, 2000);
    let mut f = EeCalamityClassFields::default();
    fill(&mut f, &data(Calamity::kCalamityTimeWarp), &media(1, [800, 0, 0, 0]));
    assert_eq!((f.depart_time, f.away_time), (800, 3000));
    let mut f = EeCalamityClassFields { life_time: 5.0, ..Default::default() };
    fill(&mut f, &data(Calamity::kCalamityCloaking), &media(1, [1234, 0, 0, 0]));
    assert_eq!(f.life_time, 1234.0);
    let mut f = EeCalamityClassFields { life_time: 5.0, ..Default::default() };
    fill(&mut f, &data(Calamity::kCalamityCloaking), &media(0, [1234, 0, 0, 0]));
    assert_eq!(f.life_time, 5.0);
}

#[test]
fn the_volcano_life_time_sums_as_unsigned_long() {
    let mut d = data(Calamity::kCalamityVolcano);
    d.int_param4 = 3;
    d.int_param5 = 8;
    let mut m = media(7, [16_777_217, 0, 0, 0]);
    m.time1[0] = 2;
    let mut f = EeCalamityClassFields::default();
    fill(&mut f, &d, &m);
    assert_eq!(f.life_time, 16_777_219u32 as f32);
    assert_eq!((f.minimum_radius, f.maximum_radius), (3.0, 8.0));
    let mut m = media(7, [u32::MAX, 0, 0, 0]);
    m.time1[0] = 2;
    fill(&mut f, &d, &m);
    #[cfg(windows)]
    assert_eq!(f.life_time, 1.0);
}

#[test]
fn the_functors() {
    assert_eq!(functor_kind(Calamity::kCalamityAreaEffect), Some(FunctorKind::AreaEffect));
    assert_eq!(functor_kind(Calamity::kCalamityAEExtraDamage), Some(FunctorKind::ExtraDamage));
    assert_eq!(functor_kind(Calamity::kCalamityAEMindControl), Some(FunctorKind::MindControl));
    assert_eq!(functor_kind(Calamity::kCalamityFire), Some(FunctorKind::Fire));
    assert_eq!(functor_kind(Calamity::kCalamityLeprosy), Some(FunctorKind::Leprosy));
    assert_eq!(functor_kind(Calamity::kCalamityPlague), Some(FunctorKind::Plague));
    assert_eq!(functor_kind(Calamity::kCalamityVolcano), None);
    let mut d = data(Calamity::kCalamityPlague);
    d.int_param1 = 4;
    d.int_param2 = 1000;
    d.float_param1 = 3.5;
    d.float_param2 = 0.1;
    let mut f = EeCalamityClassFields::default();
    fill(&mut f, &d, &media(0, [0; 4]));
    assert_eq!((f.damage, f.spread_time, f.radius, f.chance), (4, 1000, 3.5, 0.1));
}

#[test]
fn the_media_steps_keep_each_class_order() {
    use ClassAsset::*;
    let effects = [1, 2, 3, 4].map(GraphicEffectId::from_handle);
    let [e1, e2, e3, e4] = effects.map(|effect| Effect(effect.unwrap()));
    let [s1, s2] = [5, 6].map(crate::ids::SoundObjectHandle::fixture);
    let snapshot = |kind| ClassSnapshot {
        kind: Some(kind),
        effects,
        sounds: [Some(s1), Some(s2)],
        unit_class: Some(ClassId::new(7)),
        ..Default::default()
    };
    let assets = |kind| snapshot(kind).assets().collect::<Vec<_>>();
    let release = |kind| snapshot(kind).releases();
    assert_eq!(assets(Calamity::kCalamityEarthquake), [e2, e1, Sound(s1)]);
    assert_eq!(assets(Calamity::kCalamityMorale), [e1, Sound(s1), Sound(s2)]);
    assert_eq!(assets(Calamity::kCalamityTeleport), [e2, e1, Sound(s1), Sound(s2)]);
    assert_eq!(
        assets(Calamity::kCalamityHurricane),
        [e2, e3, Sound(s1), Unit(Some(ClassId::new(7))), Buttons(Some(ClassId::new(7)))]
    );
    assert_eq!(assets(Calamity::kCalamityMeteorStorm), [Sound(s1), Unit(Some(ClassId::new(7)))]);
    assert_eq!(
        assets(Calamity::kCalamityVolcano),
        [e1, e2, e3, e4, Sound(s1), Unit(Some(ClassId::new(7))), Buttons(Some(ClassId::new(7)))]
    );
    assert!(assets(Calamity::kCalamityLineOfSight).is_empty());
    assert_eq!(release(Calamity::kCalamityMeteorStorm), None);
    assert_eq!(release(Calamity::kCalamityHurricane), None);
    assert_eq!(release(Calamity::kCalamityVolcano), Some(Release::Sample(s1)));
    assert_eq!(release(Calamity::kCalamityFire), Some(Release::Functor));
    assert_eq!(release(Calamity::kCalamityAEMindControl), Some(Release::Functor));
}

#[test]
fn the_sound_modes() {
    assert_eq!(sound_mode(Calamity::kCalamityEarthquake), Playback::Node);
    assert_eq!(sound_mode(Calamity::kCalamityVolcano), Playback::Node);
    assert_eq!(sound_mode(Calamity::kCalamityMeteorStorm), Playback::AtTarget);
    assert_eq!(sound_mode(Calamity::kCalamityTimeWarp), Playback::Silent);
}

#[test]
fn the_resets() {
    let mut r = EeCalamityReset { bool1: true, bool2: true, ..Default::default() };
    reset(Calamity::kCalamityTeleport, &mut r);
    assert!(!r.bool1 && !r.bool2);
    let mut r = EeCalamityReset { int1: 5, ..Default::default() };
    reset(Calamity::kCalamityFire, &mut r);
    assert!(r.create_helper);
    reset(Calamity::kCalamityHurricane, &mut r);
    assert_eq!(r.int1, 0);
    let mut r = EeCalamityReset {
        has_target: true,
        target_tile: Some([4, 6]),
        target_hit_points: 10,
        bool1: true,
        float1: 3.0,
        ..Default::default()
    };
    reset(Calamity::kCalamityTimeWarp, &mut r);
    assert_eq!((r.tile_x, r.tile_y, r.bool1, r.bool2, r.float1), (4, 6, false, false, 0.0));
    let mut r = EeCalamityReset { has_target: true, target_tile: None, target_hit_points: 10, ..Default::default() };
    reset(Calamity::kCalamityTimeWarp, &mut r);
    assert_eq!((r.int2, r.bool1, r.bool2), (-1, true, true));
    let mut r = EeCalamityReset { float1: 2.0, ..Default::default() };
    reset(Calamity::kCalamityTimeWarp, &mut r);
    assert_eq!((r.int2, r.bool1, r.float1), (0, false, 0.0));
}

#[test]
fn the_cast_questions() {
    assert!(
        targets_by_functor(Calamity::kCalamityFire)
            && targets_by_functor(Calamity::kCalamityPlague)
            && !targets_by_functor(Calamity::kCalamityMorale)
    );
    let mut cast = EeCalamityCast {
        mode: EeCalamityCastMode::Base,
        class_enum: None,
        x: 0,
        y: 0,
        cost: 0,
        radius: 0,
        area: 0,
        space_terrain: TerrainType::LAND,
        check: false,
        has_caster: false,
        blocked_by_immunity: false,
        over_water: false,
    };
    let f = EeCalamityClassFields {
        class_enum: Some(Calamity::kCalamityHurricane),
        over_water: true,
        area: 3,
        unit_class_index: Some(ClassId::new(77)),
        ..Default::default()
    };
    assert_eq!(cast_fields(&f, &mut cast, TerrainType::CLIFF), Some(ClassId::new(77)));
    assert!(cast.over_water && cast.area == 3 && cast.space_terrain == TerrainType::LAND);
    let f =
        EeCalamityClassFields { class_enum: Some(Calamity::kCalamityLeprosy), radius_tiles: 5, ..Default::default() };
    assert_eq!(cast_fields(&f, &mut cast, TerrainType::CLIFF), None);
    assert_eq!(cast.radius, 5);
    let f = EeCalamityClassFields { class_enum: Some(Calamity::kCalamityMeteorStorm), ..Default::default() };
    cast_fields(&f, &mut cast, TerrainType::CLIFF);
    assert_eq!(cast.space_terrain, TerrainType::CLIFF);
}

#[test]
fn every_kind_has_its_subclass_base() {
    // the twenty EECC* classes' bases (ee/EECC*.h as they were): global, location, unit
    let target_kind = |number: i32| Calamity::from_id(number as u32).map(target_kind);
    for k in [23, 25] {
        assert_eq!(target_kind(k), Some(TargetKind::Global), "kind {k}");
    }
    for k in [3, 4, 8, 9, 15, 16, 17, 19, 24, 26] {
        assert_eq!(target_kind(k), Some(TargetKind::Location), "kind {k}");
    }
    for k in [7, 10, 13, 14, 18, 20, 21, 22] {
        assert_eq!(target_kind(k), Some(TargetKind::Unit), "kind {k}");
    }
    for k in [-1, 0, 1, 2, 5, 6, 11, 12, 27, 30] {
        assert_eq!(target_kind(k), None, "kind {k}");
    }
}

#[test]
fn the_records_numbers_of_the_functors_and_targets_stay() {
    use FunctorKind::*;
    let functors = [Fire, Leprosy, Plague, AreaEffect, ExtraDamage, MindControl];
    assert_eq!(functors.map(|kind| kind as u32), [1, 2, 3, 4, 5, 6]);
    let targets = [TargetKind::Global, TargetKind::Location, TargetKind::Unit];
    assert_eq!(targets.map(|kind| kind as i32), [1, 2, 3]);
}
