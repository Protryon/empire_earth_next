//! Exercise civilization state through the full portable match archive.
use ee_data::{generated::rules_gen::CivAttribute, tables::SimulationData};
use ee_sim::{
    ids::{CivUpgrade, PlayerId},
    tech::civ::{CivDatabase, CivRecord, EeTechCivCategory},
    units::tick_driver::offline::{MatchArchive, MatchSections, MatchUnits, Roster, Seat, Server},
    wide_text::WideText,
    world::game_hooks::WorldStore,
    World,
};

fn definitions(world: &mut World) {
    let mut data = SimulationData::default();
    for level in [2, 21] {
        data.rules.civ_builder.attributes.push(CivAttribute { level, ..Default::default() });
    }
    let categories = CivDatabase::categories(0, &data.rules, &[]);
    world.install_data(data.into());
    let mut bytes = 1u32.to_le_bytes().to_vec();
    EeTechCivCategory { index: 1, ..Default::default() }.write_le_bytes(&mut bytes);
    assert_eq!(categories.install(world.tech_mut(), &bytes), Ok(()));
}

fn source(ids: &[PlayerId]) -> WorldStore {
    let mut world = World::new();
    definitions(&mut world);
    let seats = ids.iter().copied().map(Seat::human).collect();
    Roster { seats, teams: Vec::new() }.install(&mut world).unwrap();
    world.set_standalone_rate(4, 1.);
    world.start_offline_projectiles();
    drop(world.take_outputs());
    WorldStore::new(world)
}

fn save(store: &WorldStore) -> Result<Vec<u8>, &'static str> {
    let sections = MatchSections { units: MatchUnits::All, ai: false, round: None, terrain: false };
    MatchArchive::save_with_progress(store, &Server::default(), sections)
}

#[test]
fn sparse_civilizations_restore_without_charging_or_replaying() {
    let gaia = PlayerId::new(0).unwrap();
    let last = PlayerId::new(16).unwrap();
    let store = source(&[gaia, last]);
    let empty = save(&store).unwrap();
    assert!(!empty.windows(5).any(|w| w == b"EECV\x01"));
    MatchArchive::decode(&empty).unwrap().install_progress(&mut World::new()).unwrap();

    let expected = store.update(|world| {
        world.player_mut(gaia).unwrap().civilization.name = WideText::new();
        let player = world.player_mut(last).unwrap();
        player.fields.population_limit_bonus = 17;
        player.saved.civ_upgrades_purchased = true;
        let civ = &mut player.civilization;
        civ.name = WideText::from_bytes("México".as_bytes());
        civ.max_points = 100;
        civ.available_points = u32::MAX;
        civ.unchanged = true;
        civ.no_points_added = true;
        for level in [21, 2, 21] {
            civ.purchased_upgrades.push(CivUpgrade::new(0, level));
        }
        civ.deferred_upgrades.push(CivUpgrade::new(0, 21));
        civ.clone()
    });
    let bytes = save(&store).unwrap();
    let archive = MatchArchive::decode(&bytes).unwrap();
    let mut dest = World::new();
    assert_eq!(archive.install_progress(&mut dest), Err("missing civilization owner"));
    archive.roster.install(&mut dest).unwrap();
    assert_eq!(archive.install_progress(&mut dest), Err("unknown civilization upgrade"));
    assert!(dest.player(gaia).unwrap().civilization.name.is_null());
    definitions(&mut dest);
    for _ in 0..2 {
        archive.install_progress(&mut dest).unwrap();
        assert_eq!(dest.player(gaia).unwrap().civilization.name, WideText::new());
        let player = dest.player(last).unwrap();
        assert_eq!(player.civilization, expected);
        assert_eq!(player.fields.population_limit_bonus, 17);
        assert!(player.saved.civ_upgrades_purchased);
        assert!(dest.take_outputs().unwrap_or_default().is_empty());
    }
}

#[test]
fn damaged_civilizations_fail_before_installation() {
    let id = PlayerId::new(3).unwrap();
    let store = source(&[id]);
    store.update(|world| {
        let civ = &mut world.player_mut(id).unwrap().civilization;
        civ.name = WideText::from_bytes(b"A");
        civ.deferred_upgrades.push(CivUpgrade::new(0, 21));
    });
    let bytes = save(&store).unwrap();
    let start = bytes.windows(5).position(|w| w == b"EECV\x01").unwrap();
    let size = u32::from_le_bytes(bytes[start - 4..start].try_into().unwrap()) as usize;
    let end = start + size;
    for len in 1..size {
        let mut invalid = bytes.clone();
        invalid[start - 4..start].copy_from_slice(&(len as u32).to_le_bytes());
        invalid.drain(start + len..end);
        assert!(MatchArchive::decode(&invalid).is_err());
    }
    let mut trailing = bytes.clone();
    trailing.insert(end, 0);
    trailing[start - 4..start].copy_from_slice(&((size + 1) as u32).to_le_bytes());
    assert!(MatchArchive::decode(&trailing).is_err());
    let mut flags = bytes.clone();
    flags[start + 9] |= 0x80;
    assert!(MatchArchive::decode(&flags).is_err());
    for (offset, value) in [(start + 5, u32::MAX), (end - 8, u32::MAX), (end - 4, CivUpgrade::new(0, 2).to_record())] {
        let mut invalid = bytes.clone();
        invalid[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        assert!(MatchArchive::decode(&invalid).is_err());
    }
    store.update(|world| world.player_mut(id).unwrap().civilization.deferred_upgrades.count = 0);
    assert_eq!(save(&store), Err("invalid civilization upgrades"));
}
