use super::*;
use crate::units::cls_dispatch::*;

#[test]
fn projection_preserves_ship_height_and_uses_the_seabed_only_when_needed() {
    let mut p = [1., 2., -3.];
    project_ground(4, 0, 0., &mut p, |_, _| unreachable!());
    assert_eq!(p[2], 0.);
    project_ground(0x20, 0, 9., &mut p, |_, _| unreachable!());
    assert_eq!(p[2], 9.);
    project_ground(0xa, 0, 0., &mut p, |_, _| 10.);
    assert_eq!(p[2], 10.);
    project_ground(0xa, 0, 0., &mut p, |_, _| 8.);
    assert_eq!(p[2], 10.);
}

#[test]
fn creation_and_sound_match_each_category() {
    use Creation::*;
    let creation_rows = [Base, Mining, Naval, Space, Building, Submerged];
    let sound_rows = [
        SoundKind::Base,
        SoundKind::Air,
        SoundKind::HelicopterPriest,
        SoundKind::Moving,
        SoundKind::LandPriest,
        SoundKind::Moving,
        SoundKind::Air,
    ];
    for (category, &kinds) in EE_UNIT_CLASS_KINDS.iter().enumerate() {
        for row in [EE_UNITS_BODY_CREATE_UNIT, EE_UNITS_BODY_CREATE_UNIT_AT] {
            assert_eq!(creation(kinds), creation_rows[EE_UNIT_CLASS_BODIES[row][category] as usize]);
        }
        assert_eq!(
            sound_kind(kinds),
            sound_rows[EE_UNIT_CLASS_BODIES[EE_UNITS_BODY_GET_SOUND_PARAMETERS][category] as usize]
        );
    }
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
