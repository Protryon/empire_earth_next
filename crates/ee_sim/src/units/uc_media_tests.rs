use super::*;

#[test]
fn class_media_visits_present_assets_in_order_for_load_and_unload() {
    let sound = SoundObjectHandle::from_raw;
    let links = EeUnitsUnitClassLinks {
        mAcknowledgeSounds: [sound(5), sound(0)],
        mSelectionSounds: [sound(0), sound(6)],
        mDeathSound: sound(9),
        mModel: GraphicObjectHandle::from_raw(7),
        mButton: ButtonHandle::from_raw(8),
        ..Default::default()
    };
    for load in [true, false] {
        let mut log = vec![];
        assets(&links, load, |asset, loading| log.push((asset, loading)));
        assert_eq!(
            log,
            [
                (Asset::Sound(sound(5)), load),
                (Asset::Sound(sound(6)), load),
                (Asset::Sound(sound(9)), load),
                (Asset::Model(links.mModel), load),
                (Asset::Button(links.mButton), load)
            ]
        );
    }
}

#[test]
fn buttons_skip_missing_nodes_and_load_calamities_even_for_computers() {
    let button = ButtonHandle::from_raw(40);
    for human in [true, false] {
        let mut log = vec![];
        let mut commands = vec![];
        research_assets(
            &[8, 9],
            [1, 2, 0x32, 7, 0, 0, 0, 0, 0],
            |id| (id == 9).then_some((button, Some(12))),
            || human,
            |asset| log.push(asset),
            |command| commands.push(command),
        );
        if human {
            assert_eq!(log, [ResearchAsset::Button(button), ResearchAsset::Calamity(12)]);
            assert_eq!(commands, [2, 7]);
        } else {
            assert_eq!(log, [ResearchAsset::Calamity(12)]);
            assert!(commands.is_empty());
        }
    }
}

#[test]
fn an_airport_marks_its_runways_and_flags_then_related_classes_and_effects() {
    let mut log = vec![];
    let mut visited = vec![];
    dependencies(
        0x42,
        true,
        |index| matches!(index, 0 | 4).then_some(0x99),
        |index| {
            visited.push(index);
            if index == 1 {
                4
            } else {
                0
            }
        },
        |dep, load| {
            assert!(load);
            log.push(dep)
        },
    );
    assert_eq!(visited, (0..29).collect::<Vec<_>>());
    assert_eq!(
        log,
        [
            Dependency::Unit(0xf0),
            Dependency::Graphic(0xd4),
            Dependency::Graphic(0xd5),
            Dependency::Graphic(0xd6),
            Dependency::Graphic(0xf5),
            Dependency::Unit(0x99),
            Dependency::Effect(4)
        ]
    );
}

#[test]
fn unloading_a_granary_unloads_its_farms() {
    for kind in [0x34, 0x2ba] {
        let mut log = vec![];
        dependencies(kind, false, |_| None, |_| 0, |dep, load| log.push((dep, load)));
        assert_eq!(log, [(Dependency::Unit(0x2a), false)]);
    }
}
