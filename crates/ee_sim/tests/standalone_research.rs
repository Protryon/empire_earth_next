//! A portable save restores live research decisions without replaying effects.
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
    store.node_data_mut(second).unwrap().fields.mID = 1;
    store.fields_mut(second).mEpoch = 1;
    store.fields_mut(second).mRequiredSOL = 5;
    let node = store.prepare_node(first);
    store.node_data_mut(node).unwrap().fields.mID = 1130;
    store.index_database_node(first, 0, node);
    store.finish_database(tree, 2);
    store.tree_fields_mut(tree).mPlayerIndex = slot.into();
    world.player_mut(PlayerId::new(slot).unwrap()).unwrap().objects.mTechnologies = Some(tree);
    (tree, second, node)
}

#[test]
fn research_binds_new_handles_without_replaying_research_or_reseeding() {
    let mut source = source_world();
    let (tree, age, tech) = player(&mut source, 1);
    player(&mut source, 3);
    let t = source.tech_mut().tree_fields_mut(tree);
    t.mCurrentEpoch = 1;
    t.mEpochsBeforeWonders = 2;
    t.mIsLoaded = true;
    t.mSaved.get_or_insert_with(Box::default).obsolete.push(1130);
    let f = source.tech_mut().fields_mut(age);
    f.mIsCountingSOL = true;
    f.mCurrentSOL = 8;
    f.mIsResearched = true;
    let f = source.tech_mut().fields_mut(tech);
    f.mIsAllowed = false;
    f.mIsAvailable = true;
    f.mScenEditorObsoleted = true;
    f.mPrerequisiteFlags = 0x13;
    f.mResearchDelay = 7;
    let bytes = save(source);
    let archive = MatchArchive::decode(&bytes).unwrap();

    let mut dest = World::new();
    archive.roster.install(&mut dest).unwrap();
    let (_, other, _) = player(&mut dest, 3);
    let (local, second, node) = player(&mut dest, 1);
    assert_ne!(tech, node);
    dest.tech_mut().fields_mut(node).mIsUnitMediaLoaded = true;
    let data = dest.tech().fields(node).mData;
    let session = dest.shared.clone();
    assert!(dest.install_gameplay_seed(&session, 721));
    drop(dest.take_outputs());
    archive.install_progress(&mut dest).unwrap();
    assert_eq!(dest.gameplay_seed(), 721);
    assert!(dest.take_outputs().unwrap_or_default().is_empty());
    let t = dest.tech().tree_fields(local);
    assert!(t.mSaved.is_none() && t.mIsLoaded);
    assert_eq!((t.mCurrentEpoch, t.mEpochsBeforeWonders), (1, 2));
    let fields = dest.tech().fields(second);
    assert!(fields.mIsResearched && fields.mIsCountingSOL);
    assert_eq!(fields.mCurrentSOL, 8);
    assert_eq!(dest.tech().fields(other).mCurrentSOL, 0);
    let fields = dest.tech().fields(node);
    assert_eq!((fields.mData, fields.mTree), (data, Some(local)));
    assert!(fields.mIsAvailable && !fields.mIsAllowed && !fields.mIsObsolete && fields.mScenEditorObsoleted);
    assert!(fields.mIsUnitMediaLoaded);
    assert_eq!((fields.mPrerequisiteFlags, fields.mResearchDelay), (0x13, 7));
    let again = save(dest);
    assert_eq!(&again[research(&again)], &bytes[research(&bytes)]);
}

#[test]
fn research_refuses_late_mismatches_before_installing_any_seat() {
    let mut source = source_world();
    let (_, first, _) = player(&mut source, 1);
    player(&mut source, 3);
    source.tech_mut().fields_mut(first).mCurrentSOL = 3;
    let bytes = save(source);
    let archive = MatchArchive::decode(&bytes).unwrap();
    let mut dest = World::new();
    archive.roster.install(&mut dest).unwrap();
    let (_, early, _) = player(&mut dest, 1);
    assert!(archive.install_progress(&mut dest).is_err());
    let (tree, late, tech) = player(&mut dest, 3);
    dest.tech_mut().tree_fields_mut(tree).mPlayerIndex = 1;
    assert!(archive.install_progress(&mut dest).is_err());
    assert_eq!(dest.tech().fields(early).mCurrentSOL, 0);
    dest.tech_mut().tree_fields_mut(tree).mPlayerIndex = 3;
    dest.tech_mut().fields_mut(late).mRequiredSOL += 1;
    assert!(archive.install_progress(&mut dest).is_err());
    assert_eq!(dest.tech().fields(early).mCurrentSOL, 0);
    dest.tech_mut().fields_mut(late).mRequiredSOL -= 1;
    dest.tech_mut().node_data_mut(tech).unwrap().fields.mID = 1131;
    assert!(archive.install_progress(&mut dest).is_err());
    assert_eq!(dest.tech().fields(early).mCurrentSOL, 0);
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
