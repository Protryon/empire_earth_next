//! The resource centres' unit tests over the placement tests' fake world.

use super::file::test_file::{self, Bytes};
use super::file::OK;
use super::lists::CpCenter;
use super::place_host::Tile;
use super::placement_tests::Fake;
use super::resource_center::*;
use crate::game_ids::ResourceType;
use crate::ids::ClassId;
use crate::ids::{CenterHandle, PlayerHandle, UnitHandle};
use crate::save_versions::SaveVersion;
use crate::tech_consts::EEAreaEffectKind;
use ee_data::known;

fn center(h: &mut Fake, units: &[UnitHandle], main: Option<UnitHandle>, active: bool) -> CenterHandle {
    let ids = units.iter().map(|&u| h.record(u).id).collect();
    let main = main.map_or(u32::MAX, |main| h.record(main).id);
    h.centers.push((ids, main, active));
    CenterHandle::fixture(0x1000 + h.centers.len() - 1)
}

#[test]
fn get_center_of_one_unit_and_of_many() {
    let mut h = Fake::default();
    let mine = h.add(ClassId::new(0x60), [10, 10], false);
    let c = center(&mut h, &[mine], None, true);
    let mut out: Tile = [-5, -5];
    get_center(&mut h, c, &mut out);
    // the block ring's first free tile: the left side
    assert_eq!(out, [9, 10]);
    // nothing to measure: unchanged
    let empty = center(&mut h, &[], None, true);
    let mut out: Tile = [-5, -5];
    get_center(&mut h, empty, &mut out);
    assert_eq!(out, [-5, -5]);
    // two units: the free tile nearest the middle of their box
    let a = h.add(ClassId::new(0x60), [20, 20], false);
    let b = h.add(ClassId::new(0x60), [24, 20], false);
    let c = center(&mut h, &[a, b], None, true);
    let mut out: Tile = [0, 0];
    get_center(&mut h, c, &mut out);
    assert_eq!(out, [22, 20]);
    assert!(is_within_radius(&mut h, c, a) && contains(&mut h, c, b) && !contains(&mut h, c, mine));
}

#[test]
fn borrowed_center_keeps_stale_slots_and_uses_the_first_blocked_tile_as_fallback() {
    let resolve = |id| (id == 7).then_some(([20, 16], 1));
    // A missing singleton cannot silently fall back to the main building.
    assert_eq!(center_tile(&[4], 7, resolve, |_| true, None), None);
    assert_eq!(center_tile(&[], 7, resolve, |_| false, None), Some([19, 16]));
    assert_eq!(center_tile(&[], 7, resolve, |t| t == [21, 16], None), Some([21, 16]));
    // Multi-unit bounds keep an unresolved member at the default origin.
    assert_eq!(center_tile(&[4, 7], 7, resolve, |_| true, None), Some([10, 8]));
}

#[test]
fn temple_and_university_pair_their_own_influence_with_the_other_building() {
    use EEAreaEffectKind::*;
    let temple = CenterEffects::for_class(known::unit::B_TEMPLE).unwrap();
    let university = CenterEffects::for_class(known::unit::B_UNIVERSITY).unwrap();
    assert_eq!(temple.primary, kAreaEffectCalamityImmunity);
    assert_eq!(university.primary, kAreaEffectConversionImmunity);
    assert_eq!(temple.paired, Some((known::unit::B_UNIVERSITY, university.primary)));
    assert_eq!(university.paired, Some((known::unit::B_TEMPLE, temple.primary)));
    assert_eq!(
        CenterEffects::for_class(known::unit::B_HOSPITAL),
        Some(CenterEffects { primary: kAreaEffectHealing, paired: None })
    );
    assert_eq!(CenterEffects::for_class(known::unit::B_SETTLEMENT), None);
}

#[test]
fn a_proposed_effect_building_checks_both_unfinished_building_lists() {
    use known::unit::{B_HOSPITAL, B_TEMPLE, B_UNIVERSITY};
    for (class, under_construction, blocked) in [
        (B_TEMPLE, B_TEMPLE, true),
        (B_TEMPLE, B_UNIVERSITY, true),
        (B_UNIVERSITY, B_TEMPLE, true),
        (B_UNIVERSITY, B_UNIVERSITY, true),
        (B_HOSPITAL, B_HOSPITAL, true),
        (B_HOSPITAL, B_TEMPLE, false),
        (B_TEMPLE, B_HOSPITAL, false),
    ] {
        let mut h = Fake::default();
        let resource = h.add(ClassId::new(0x90), [12, 12], false);
        let c = center(&mut h, &[resource], None, true);
        let mut origin = [0, 0];
        get_center(&mut h, c, &mut origin);
        let pending = h.add(under_construction, origin, true);
        h.record(pending).complex_built = 0;
        let mut out = [-1, -1];
        assert_eq!(find_build_site(&mut h, c, class, &mut out), !blocked, "{class:?} near {under_construction:?}");
        if blocked {
            assert_eq!(out, [-1, -1]);
            assert!(h.draws.is_empty());
        }
        h.record(pending).complex_built = 1;
        assert!(find_build_site(&mut h, c, class, &mut out));
    }
}

#[test]
fn area_effects_and_radius() {
    let mut h = Fake::default();
    let immunity = EEAreaEffectKind::kAreaEffectCalamityImmunity;
    h.effects.push((immunity, [6, 6]));
    // a 2 x 2 footprint at (5, 5) covers (6, 6)
    assert!(is_in_area_effect(&mut h, [5, 5], ClassId::new(0x27), Some(immunity)));
    assert!(!is_in_area_effect(&mut h, [6, 7], ClassId::new(0x27), Some(immunity)));
    assert!(!is_in_area_effect(&mut h, [5, 5], ClassId::new(0x27), None));
    // the smallest template radius (lrintf of 3.6)
    assert_eq!(min_effect_radius(&mut h, ClassId::new(0x27)), 4);
}

#[test]
fn drop_site_adoption_and_resource_units() {
    let mut h = Fake::default();
    let gold = h.add(ClassId::new(0x61), [10, 10], false);
    h.record(gold).resource_type = ResourceType::GOLD;
    let c = center(&mut h, &[gold], None, true);
    let camp = h.add(ClassId::new(0x30), [12, 12], true);
    h.record(camp).player = Some(PlayerHandle::fixture(0x77));
    h.record(camp).drop_site = 1;
    assert!(adopt_drop_site(&mut h, c, camp));
    // not a granary, not someone else's
    h.record(camp).unit_type = known::unit::B_GRANARY;
    assert!(!adopt_drop_site(&mut h, c, camp));
    h.record(camp).unit_type = ClassId::new(0x30);
    h.record(camp).player = Some(PlayerHandle::fixture(0x78));
    assert!(!adopt_drop_site(&mut h, c, camp));
    assert_eq!(find_resource_unit(&mut h, c, ResourceType::GOLD), Some(gold));
    assert_eq!(find_resource_unit(&mut h, c, ResourceType::IRON), None);
    h.record(gold).resource_amount = 0;
    assert_eq!(find_resource_unit(&mut h, c, ResourceType::GOLD), None);
}

#[test]
fn morale_fill() {
    let mut h = Fake::default();
    let tc = h.add(ClassId::new(0x23), [10, 10], true);
    let c = center(&mut h, &[], Some(tc), true);
    // no effect: full
    assert_eq!(super::resource_center::morale_fill(&mut h, c), 1.0);
    h.morale = Some((1, 4, 3.0));
    // the level plus the units in the rectangle (the fake's filter takes all: the centre's own building), over 4
    assert_eq!(super::resource_center::morale_fill(&mut h, c), 0.5);
}

#[test]
fn settlement_site_in_the_rings() {
    let mut h = Fake::default();
    let tree = h.add(ClassId::new(0x62), [15, 15], false);
    let c = center(&mut h, &[tree], None, true);
    let mut out: Tile = [0, 0];
    assert!(find_build_site(&mut h, c, known::unit::B_SETTLEMENT, &mut out));
    // ring 2 round the centre's tile (14, 15), with the margin free of the tree
    assert_eq!((out[0] - 14).abs().max((out[1] - 15).abs()), 2);
    let _ = known::unit::B_HOUSE;
}

#[test]
fn save_then_load() {
    let mut h = Fake::default();
    let a = h.add(ClassId::new(0x61), [1, 1], false);
    let b = h.add(ClassId::new(0x61), [2, 2], false);
    h.record(b).valid = 0;
    let tc = h.add(ClassId::new(0x23), [3, 3], true);
    let c = center(&mut h, &[a, b], Some(tc), true);
    let mut bytes = Bytes::default();
    let record = save_record(&mut h, c);
    let r = save(&mut test_file::file(&mut bytes), &record);
    assert_eq!(r, OK);
    // the valid unit only, the main building, the flag
    let (ida, idtc) = (h.record(a).id, h.record(tc).id);
    let mut want = Bytes::default();
    want.u32(1).u32(ida).u32(idtc).b(true);
    assert_eq!(bytes.data, want.data);
    let mut back = CpCenter { units: vec![9], ..Default::default() };
    assert_eq!(load_into(&mut test_file::file(&mut bytes), CP_ACTIVE_FLAG_VERSION, &mut back), OK);
    assert_eq!(back, CpCenter { units: vec![ida], main: idtc, active: true });
    // before 0.141 no flag; a short file: the read's error
    let mut short = Bytes::default();
    short.u32(2).u32(5);
    let mut back = CpCenter::default();
    assert_eq!(load_into(&mut test_file::file(&mut short), 0x8c, &mut back), 0xa);
    assert_eq!(back.units, vec![5]);
}

#[test]
fn restore_drops_missing_and_duplicate_units_and_stops_at_the_first_missing_main() {
    use crate::world::{Player, Unit, WorldView};
    let mut record = crate::world::view_tests::FakeWorld::default();
    let mut world = crate::World::new();
    let mut owner = Box::new(Player::new_computer());
    let player = world.name_player(&mut owner);
    let mut insert = |id| {
        let mut u = Box::new(Unit::new(true));
        u.rts.unit_id = id;
        u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        let (key, handle) = world.units_mut().insert(u, false);
        let bucket = &mut owner.buckets[id as usize & 0x7f];
        bucket.first = Some(handle);
        bucket.count = 1;
        (key, handle)
    };
    let resource = 0x0100_0007;
    let building = 0x0100_0008;
    let (member, _) = insert(resource);
    let (main, handle) = insert(building);
    world.unit_ids = crate::units::ffi::UnitIds::reload_fixture(&[(building, handle)], false);
    let f = &mut owner.computer_mut().unwrap().fields;
    f.lists = Some(Box::default());
    f.lists_mut().centers.extend([
        CpCenter { units: vec![resource, 999, resource], main: building, active: true },
        CpCenter { units: vec![], main: 999, active: true },
        CpCenter { units: vec![999], ..Default::default() },
    ]);
    world.set_player(crate::ids::PlayerId::new(0).unwrap(), Box::new(Player::new()));
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), owner);
    record.rts.num_players = 2;
    record.rts.players[1] = Some(world.player_by_handle(player).unwrap().handle());
    crate::world::game_hooks::GameSession::publish(&mut world, WorldView::fixture(&record).fixture_records());
    assert_eq!(restore_all(&mut world, player, crate::save_versions::SaveVersion::new(1, 1)), 3);
    let centers = &world.player_by_handle(player).unwrap().computer().unwrap().fields.lists().centers;
    assert_eq!(centers[0].units, [resource]);
    assert_eq!(centers[0].main, building);
    assert!(centers[0].active);
    assert_eq!(centers[1].main, u32::MAX);
    assert_eq!(centers[2].units, [999]);
    assert_eq!(world.units().holders(member), Some(2));
    assert_eq!(world.units().holders(main), Some(2));
}

#[test]
fn capture_load_before_listing_even_on_short_read() {
    let mut words = Vec::new();
    let minor = CP_ACTIVE_FLAG_VERSION;
    let mut bytes = Bytes::default();
    bytes.u32(2).u32(7).u32(9).u32(42).b(true);
    let (r, c) =
        super::lists::load(SaveVersion::minor(minor), &mut test_file::file(&mut bytes), |word| words.push(word));
    assert_eq!(r, OK);
    assert_eq!(c, CpCenter { units: vec![7, 9], main: 42, active: true });
    assert_eq!(words, [0, minor, 0, 2, 7, 9, 42, 1]);

    words.clear();
    let mut short = Bytes::default();
    short.u32(2).u32(7);
    let (r, c) =
        super::lists::load(SaveVersion::minor(minor), &mut test_file::file(&mut short), |word| words.push(word));
    assert_eq!(r, 0xa);
    assert_eq!(c, CpCenter { units: vec![7], ..Default::default() });
    assert_eq!(words, [0, minor, 0xa, 1, 7, u32::MAX, 2]);
}

#[test]
fn the_centre_capture_reports_both_words_but_only_the_minor_selects_the_active_flag() {
    let version = SaveVersion::new(1, CP_ACTIVE_FLAG_VERSION - 1);
    let mut words = Vec::new();
    let mut bytes = Bytes::default();
    bytes.u32(0).u32(17).b(true);
    let (r, _) = super::lists::load(version, &mut test_file::file(&mut bytes), |word| words.push(word));
    assert_eq!(r, OK);
    assert_eq!(bytes.at, 8);
    assert_eq!(words, [1, version.minor, 0, 0, 17, 2]);
}
