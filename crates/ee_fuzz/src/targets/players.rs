//! A saved game's players and calamities, loaded into a world as the game does it.

use super::orders::{after_orders, small_world, CLASSES};
use ee_base::fs::spec::MemoryFile;
use ee_base::fs::{FsWrite as _, MemoryBuffer};
use ee_game::gamecpp::calamity_io::load_or_save_calamity;
use ee_game::gamecpp::player_alloc::{self, NewKind};
use ee_game::gamecpp::{persist_parts, player_archive};
use ee_sim::game_ids::EECalamityEnum as Calamity;
use ee_sim::ids::{PlayerHandle, PlayerId, TechnologyId};
use ee_sim::save_versions::{LoadSource, SaveVersion};
use ee_sim::tech::calamity_class::{CalamityClassRecord, ClassSnapshot, EeCalamityClassFields};
use ee_sim::tech::calamity_helper::CalamityHelper;
use ee_sim::tech::contagion_functor::ContagionFunctor;
use ee_sim::tech::tree_objects;
use ee_sim::units::player_rest;
use ee_sim::units::player_save::SaveFile;
use ee_sim::world::game_hooks::WorldStore;
use ee_sim::world::heads::CalamityHead;
use ee_sim::World;

fn kind(computer: bool) -> NewKind {
    if computer {
        NewKind::Computer
    } else {
        NewKind::Human
    }
}

/// The small world with a database of technologies: two epochs, the first with one that makes the citizen.
fn world_with_technologies() -> WorldStore {
    let store = small_world();
    store.update(|world| {
        let tech = world.tech_mut();
        let tree = tech.global_tree();
        tech.finish_database(tree, 2);
        let epochs = [0, 1].map(|index| tech.prepare_epoch(tree, index));
        for (epoch, id) in epochs.into_iter().zip([0, 1].map(TechnologyId::new)) {
            tech.node_data_mut(epoch).expect("a new epoch").fields.id = id;
        }
        let node = tech.prepare_node(epochs[0]);
        let data = &mut tech.node_data_mut(node).expect("a new node").fields;
        (data.id, data.makes_unit, data.unit_class) =
            (TechnologyId::new(117), true, Some(ee_sim::ids::ClassId::new(CLASSES[0].0)));
        tech.index_database_node(epochs[0], 0, node);
    });
    store
}

/// Loads the record into a new player of the world, with the load's status. An error is an answer.
fn load(
    store: &WorldStore,
    world: &mut World,
    computer: bool,
    version: SaveVersion,
    data: &[u8],
) -> (PlayerHandle, i32) {
    let player = player_alloc::new(store, kind(computer), None, world);
    let mut file = MemoryFile::new(MemoryBuffer::over(data.into(), 1024, true));
    file.state_mut().rewind();
    // as a saved game is once it is decompressed
    file.state_mut().close().expect("an open file");
    let file = SaveFile { source: LoadSource::SavedGame, file: file.as_mut(), version };
    (player, player_archive::load_player(store, player, file, world))
}

/// `[flags][record]`: a computer player (1), and how many versions the save is older (the other bits).
pub fn save_player(data: &[u8]) {
    let Some((&flags, record)) = data.split_first() else { return };
    let store = world_with_technologies();
    store.update(|world| {
        let mut version = SaveVersion::CURRENT;
        version.minor -= u32::from(flags >> 1);
        let (player, _) = load(&store, world, flags & 1 != 0, version, record);
        // as after a load that a later part of the file ends
        world.abandon_load();
        player_rest::forget_loaded_units(world, player);
        player_alloc::delete(&store, player, world);
    });
}

/// A plague, the class of the saved calamities.
fn add_plague(world: &mut World) -> CalamityHead {
    let mut fields = EeCalamityClassFields { class_enum: Some(Calamity::kCalamityPlague), id: 0, ..Default::default() };
    let functor = Some(ContagionFunctor::default());
    let handle = world.calamity_class_records.insert(CalamityClassRecord { fields, functor });
    fields.functor = Some(handle);
    world.calamity_class_records.get_mut(handle).expect("a new class").fields = fields;
    world.calamity_classes.replace_classes(vec![Some(ClassSnapshot::read(Some(handle), &fields))]);
    let mut plague = CalamityHead::empty();
    plague.links.class = Some(handle);
    plague
}

/// The calamities in play and the contagions.
pub fn save_calamities(data: &[u8]) {
    let store = small_world();
    store.update(|world| {
        add_plague(world);
        let mut loaded = CalamityHelper::new(None);
        let mut file = MemoryFile::new(MemoryBuffer::over(data.into(), 1024, true));
        file.state_mut().rewind();
        if persist_parts::pch_load(&store, &mut loaded, SaveVersion::CURRENT, file.as_mut(), world).is_ok() {
            let helper = world.calamity_helpers.insert(loaded);
            persist_parts::pch_repair(&store, helper, world);
        }
    });
}

/// One calamity and one contagion of it with two units.
pub fn saved_calamities() -> Vec<u8> {
    let mut out = MemoryFile::new(MemoryBuffer::new(1024, true, 1));
    let file = out.as_mut();
    file.write_i32(1).expect("written");
    let mut world = World::new();
    let mut plague = add_plague(&mut world);
    // the number of its contagion
    plague.fields.int_place_holder1 = 1;
    let status = load_or_save_calamity(&mut plague, file, false, &world);
    assert_eq!(status, 0, "the calamity is saved");
    // the contagions: how many; the calamity, how many units, their ids, its own id, two timers; the last id
    for word in [1, 0, 2, 0x0100_0001, 0x0200_0002, 1, 0, 0, 1] {
        file.write_u32(word).expect("written");
    }
    out.state().contents().to_vec()
}

/// The record of a new player.
pub fn saved(computer: bool) -> Vec<u8> {
    let store = world_with_technologies();
    store.update(|world| {
        let player = player_alloc::new(&store, kind(computer), None, world);
        let tree = world.player_by_handle(player).and_then(|p| p.objects.technologies);
        tree_objects::copy_database(world, tree.expect("a new player's technologies"));
        save(&store, player, world)
    })
}

/// The records of the small world's first player, whose units are doing what a message told them. Orders that leave as
/// long a record as others are left out.
pub fn saved_with_units() -> Vec<Vec<u8>> {
    let mut all = std::collections::BTreeMap::new();
    for orders in crate::seeds::run_messages().into_iter().chain(crate::seeds::run_host_messages()) {
        let store = after_orders(&orders);
        let record = store.update(|world| {
            let player = world.player(PlayerId::new(1)?)?.handle();
            Some(save(&store, player, world))
        });
        let Some(record) = record else { continue };
        all.entry(record.len()).or_insert(record);
    }
    all.into_values().collect()
}

fn save(store: &WorldStore, player: PlayerHandle, world: &mut World) -> Vec<u8> {
    let mut out = MemoryFile::new(MemoryBuffer::new(1024, true, 1));
    let file = SaveFile { source: LoadSource::SavedGame, file: out.as_mut(), version: SaveVersion::CURRENT };
    assert_eq!(player_archive::save_player(store, player, file, world), 0, "the player is saved");
    out.state().contents().to_vec()
}

#[test]
fn a_new_player_loads_from_its_own_record() {
    for computer in [false, true] {
        let record = saved(computer);
        let store = world_with_technologies();
        let status = store.update(|world| load(&store, world, computer, SaveVersion::CURRENT, &record).1);
        assert_eq!(status, 0, "computer: {computer}, {} bytes", record.len());
    }
}

#[test]
fn a_player_with_units_loads_from_its_own_record() {
    let records = saved_with_units();
    assert!(records.len() > 5, "{} records", records.len());
    for record in records {
        let store = world_with_technologies();
        store.update(|world| {
            let before = world.units().len();
            assert_eq!(load(&store, world, false, SaveVersion::CURRENT, &record).1, 0, "{} bytes", record.len());
            assert!(world.units().len() >= before + CLASSES.len(), "{} bytes", record.len());
        });
    }
}
