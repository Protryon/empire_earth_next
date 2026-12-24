//! A portable save restores live research decisions without replaying effects.
use ee_sim::ids::TechnologyId;
use ee_sim::{
    ids::{PlayerId, TechNodeId, TechTreeId},
    units::tick_driver::offline::{MatchArchive, MatchSections, MatchUnits, Roster, Seat, Server},
    world::game_hooks::WorldStore,
    World,
};

fn source_world() -> World {
    let mut world = World::new();
    let seats = [1, 3].map(|id| Seat::human(PlayerId::new(id).unwrap())).to_vec();
    Roster { seats, teams: vec![] }.install(&mut world).unwrap();
    world
}

fn save(mut world: World) -> Vec<u8> {
    world.set_standalone_rate(4, 1.);
    world.start_offline_projectiles();
    drop(world.take_outputs());
    let sections = MatchSections { terrain: false, units: MatchUnits::All, round: None, ai: false };
    MatchArchive::save_with_progress(&WorldStore::new(world), &Server::default(), sections).unwrap()
}

// EEMA v4 stores research after seven match blocks and civilizations.
fn research(bytes: &[u8]) -> std::ops::Range<usize> {
    assert!(bytes.starts_with(b"EEMA\x04"));
    let mut offset = 5;
    let size = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    for _ in 0..8 {
        offset += 4 + size(offset);
    }
    offset + 4..offset + 4 + size(offset)
}

fn player(world: &mut World, slot: u8) -> (TechTreeId, TechNodeId, TechNodeId) {
    let store = world.tech_mut();
    let tree = store.new_tree();
    let first = store.prepare_epoch(tree, 0);
    let second = store.prepare_epoch(tree, 1);
    store.node_data_mut(second).unwrap().fields.id = TechnologyId::new(1);
    store.fields_mut(second).epoch = 1;
    store.fields_mut(second).required_sol = 5;
    let node = store.prepare_node(first);
    store.node_data_mut(node).unwrap().fields.id = TechnologyId::new(1130);
    store.index_database_node(first, 0, node);
    store.finish_database(tree, 2);
    store.tree_fields_mut(tree).player_index = slot.into();
    world.player_mut(PlayerId::new(slot).unwrap()).unwrap().objects.technologies = Some(tree);
    (tree, second, node)
}

#[test]
fn research_binds_new_handles_without_replaying_research_or_reseeding() {
    let mut source = source_world();
    let (tree, age, tech) = player(&mut source, 1);
    player(&mut source, 3);
    let t = source.tech_mut().tree_fields_mut(tree);
    t.current_epoch = 1;
    t.epochs_before_wonders = 2;
    t.is_loaded = true;
    t.saved.get_or_insert_with(Box::default).obsolete.push(TechnologyId::new(1130));
    let f = source.tech_mut().fields_mut(age);
    f.is_counting_sol = true;
    f.current_sol = 8;
    f.is_researched = true;
    let f = source.tech_mut().fields_mut(tech);
    f.is_allowed = false;
    f.is_available = true;
    f.scen_editor_obsoleted = true;
    f.prerequisite_flags = 0x13;
    f.research_delay = 7;
    let bytes = save(source);
    let archive = MatchArchive::decode(&bytes).unwrap();

    let mut dest = World::new();
    archive.roster.install(&mut dest).unwrap();
    let (_, other, _) = player(&mut dest, 3);
    let (local, second, node) = player(&mut dest, 1);
    assert_ne!(tech, node);
    let data = dest.tech().fields(node).data;
    let session = dest.shared.clone();
    assert!(dest.install_gameplay_seed(&session, 721));
    drop(dest.take_outputs());
    archive.install_progress(&mut dest).unwrap();
    assert_eq!(dest.gameplay_seed(), 721);
    assert!(dest.take_outputs().unwrap_or_default().is_empty());
    let t = dest.tech().tree_fields(local);
    assert!(t.saved.is_none() && t.is_loaded);
    assert_eq!((t.current_epoch, t.epochs_before_wonders), (1, 2));
    let fields = dest.tech().fields(second);
    assert!(fields.is_researched && fields.is_counting_sol);
    assert_eq!(fields.current_sol, 8);
    assert_eq!(dest.tech().fields(other).current_sol, 0);
    let fields = dest.tech().fields(node);
    assert_eq!((fields.data, fields.tree), (data, Some(local)));
    assert!(fields.is_available && !fields.is_allowed && !fields.is_obsolete && fields.scen_editor_obsoleted);
    assert_eq!((fields.prerequisite_flags, fields.research_delay), (0x13, 7));
    let again = save(dest);
    assert_eq!(&again[research(&again)], &bytes[research(&bytes)]);
}

#[test]
fn research_refuses_late_mismatches_before_installing_any_seat() {
    let mut source = source_world();
    let (_, first, _) = player(&mut source, 1);
    player(&mut source, 3);
    source.tech_mut().fields_mut(first).current_sol = 3;
    let bytes = save(source);
    let archive = MatchArchive::decode(&bytes).unwrap();
    let mut dest = World::new();
    archive.roster.install(&mut dest).unwrap();
    let (_, early, _) = player(&mut dest, 1);
    assert!(archive.install_progress(&mut dest).is_err());
    let (tree, late, tech) = player(&mut dest, 3);
    dest.tech_mut().tree_fields_mut(tree).player_index = 1;
    assert!(archive.install_progress(&mut dest).is_err());
    assert_eq!(dest.tech().fields(early).current_sol, 0);
    dest.tech_mut().tree_fields_mut(tree).player_index = 3;
    dest.tech_mut().fields_mut(late).required_sol += 1;
    assert!(archive.install_progress(&mut dest).is_err());
    assert_eq!(dest.tech().fields(early).current_sol, 0);
    dest.tech_mut().fields_mut(late).required_sol -= 1;
    dest.tech_mut().node_data_mut(tech).unwrap().fields.id = TechnologyId::new(1131);
    assert!(archive.install_progress(&mut dest).is_err());
    assert_eq!(dest.tech().fields(early).current_sol, 0);
}

#[test]
fn malformed_research_is_rejected_inside_the_full_match() {
    let empty = save(source_world());
    assert!(research(&empty).is_empty());
    MatchArchive::decode(&empty).unwrap();

    let mut source = source_world();
    player(&mut source, 1);
    let mut bytes = save(source);
    let range = research(&bytes);
    for n in 1..range.len() {
        let mut truncated = bytes.clone();
        truncated[range.start - 4..range.start].copy_from_slice(&(n as u32).to_le_bytes());
        truncated.drain(range.start + n..range.end);
        assert!(MatchArchive::decode(&truncated).is_err());
    }
    let mut extra = bytes.clone();
    extra[range.start - 4..range.start].copy_from_slice(&((range.len() + 1) as u32).to_le_bytes());
    extra.insert(range.end, 0);
    assert!(MatchArchive::decode(&extra).is_err());
    bytes[range.end - 1] = 0x80;
    assert!(MatchArchive::decode(&bytes).is_err());
}
