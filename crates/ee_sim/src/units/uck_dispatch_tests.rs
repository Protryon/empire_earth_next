use super::*;
use crate::units::uc_mock::Mock;

fn run(h: &mut Mock, row: usize, a: u64, b: i64, c: i64) -> i64 {
    dispatch(h, row, 1, 2, a, b, c, None)
}

#[test]
fn creation_passes_its_arguments_to_the_chosen_body() {
    let mut h = Mock::default().answer(EE_UNITS_UCK_BODY, 3).answer(EE_UNITS_UCK_D_SPACE_BUILDING_CREATE_UNIT, 40);
    assert_eq!(run(&mut h, EE_UNITS_BODY_CREATE_UNIT, 5, 6, 7), 40);
    assert_eq!(h.args(EE_UNITS_UCK_D_SPACE_BUILDING_CREATE_UNIT), [(5, 6, 7)]);
    let mut h = Mock::default().answer(EE_UNITS_UCK_D_BASE_CREATE_UNIT_AT, 41);
    assert_eq!(run(&mut h, EE_UNITS_BODY_CREATE_UNIT_AT, 5, 6, 7), 41);
}

#[test]
fn the_plain_answers() {
    let mut h = Mock::default().answer(EE_UNITS_UCK_BODY, 1);
    assert_eq!(run(&mut h, EE_UNITS_BODY_CHECK_WATER_IMPACT, 0, 0, 0), 0);
}

#[test]
fn the_ground_location_lifts_or_drops_the_point() {
    let mut p = [1.0f32, 2.0, -3.0];
    let mut h = Mock::default().answer(EE_UNITS_UCK_BODY, 2);
    dispatch(&mut h, EE_UNITS_BODY_GROUND_LOCATION, 1, 0, 0, 0, 0, Some(&mut p));
    assert_eq!(p[2], 0.0);
    let mut h = Mock::default().answer(EE_UNITS_UCK_BODY, 3).cruise(9.0);
    dispatch(&mut h, EE_UNITS_BODY_GROUND_LOCATION, 1, 0, 0, 0, 0, Some(&mut p));
    assert_eq!(p[2], 9.0);
}

#[test]
fn creation_matches_all_categories() {
    let bodies = [
        Initializer::Base,
        Initializer::AirAnimal,
        Initializer::Fortress,
        Initializer::Gate,
        Initializer::Helicopter,
        Initializer::HelicopterTransport,
        Initializer::SpaceBuilding,
        Initializer::SpaceTransport,
        Initializer::Building,
        Initializer::Land,
        Initializer::Landable,
        Initializer::Missile,
        Initializer::Naval,
        Initializer::Projectile,
        Initializer::Transport,
    ];
    for (cat, &kinds) in crate::units::kinds::EE_UNIT_CLASS_KINDS.iter().enumerate() {
        let expected = EE_UNIT_CLASS_BODIES[EE_UNITS_BODY_UNIT_CREATED][cat] as usize;
        assert_eq!(initializer(kinds), bodies[expected], "category {cat}");
    }
}

#[test]
fn the_air_sound_hands_its_out_pointers() {
    let mut h = Mock::default().answer(EE_UNITS_UCK_BODY, 6);
    let (mut v, mut p, mut q) = (1.0f32, 2.0f32, 3.0f32);
    let mut outs = SoundOuts { volume: &mut v, pan: &mut p, pitch: &mut q };
    sound(&mut h, 1, 2, 3, &mut outs);
    assert_eq!(h.args(EE_UNITS_UCK_D_AIR_SOUND).len(), 1);
    assert_eq!(h.args(EE_UNITS_UCK_D_AIR_SOUND)[0].0, 2);
}

#[test]
fn tile_membership_and_priest_media_follow_all_class_categories() {
    use TilePlacement::*;
    for (category, &kinds) in crate::units::kinds::EE_UNIT_CLASS_KINDS.iter().enumerate() {
        let added = [Base, Footprint, OwnTile, Ambient, Resource, Submerged];
        let removed = [Base, Footprint, OwnTile, Ambient];
        assert_eq!(
            tile_placement(kinds, true),
            added[EE_UNIT_CLASS_BODIES[EE_UNITS_BODY_ADD_TO_TILE][category] as usize]
        );
        assert_eq!(
            tile_placement(kinds, false),
            removed[EE_UNIT_CLASS_BODIES[EE_UNITS_BODY_REMOVE_FROM_TILE][category] as usize]
        );
        for row in [EE_UNITS_BODY_LOAD_MEDIA, EE_UNITS_BODY_UNLOAD_MEDIA] {
            assert_eq!(priest_media(kinds), matches!(EE_UNIT_CLASS_BODIES[row][category], 1 | 2));
        }
    }
}
