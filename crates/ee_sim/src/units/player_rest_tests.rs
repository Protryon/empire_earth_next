use super::*;
use crate::ids::{PlayerHandle, UnitHandle};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Call {
    ContinentId,
    TownContinent,
    TownClosest,
    ClassStats,
    StatsMediaCount,
    ButtonLoads,
    SetManagerContains,
    Waypoints,
    NextWaypoint,
    PathStart,
    TileEmpty,
    MeshValid,
    TechApplySaved,
    UnloadClassMedia,
    KillKilled,
}
use Call::*;

use crate::units::player_lists::PlayerList;

/// Model game state separately from the trace. Queries read typed values, including
/// full-width handles, regardless of the representation used to log their arguments.
#[derive(Default)]
struct World {
    towns: Vec<u64>,
    closest: Vec<(u64, (i32, i32))>,
    warnings: Vec<std::ffi::CString>,

    continent: u16,
    town_continents: Vec<(u64, u16)>,
    stats: Vec<u64>,
    media: Vec<(u64, i32)>,
    waypoint_unit: Option<u64>,
    valid_mesh_x: Option<i32>,
    tiles_empty: bool,
    copied_tree: Option<crate::ids::TechTreeId>,

    calls: Vec<(Call, u64, i64, i64)>,
    refs: Vec<(char, u64)>,
    rect_units: Vec<u64>,
    ring: Vec<[i32; 2]>,
}

impl World {
    fn tile(&self, _: u64) -> (i32, i32) {
        (3, 4)
    }

    fn observe(&mut self, op: Call, a: u64, b: i64, c: i64) {
        self.calls.push((op, a, b, c));
    }
}

impl ReloadHost for World {
    fn apply_research(&mut self, _: crate::tech::nodes::BoundTree, research: bool, _sim_world: &mut crate::World) {
        self.observe(TechApplySaved, 0, research as i64, 0);
    }
    fn unload_player_class(&mut self, _: PlayerHandle, class: i32, _sim_world: &mut crate::World) {
        self.observe(UnloadClassMedia, 0, class as i64, 0);
    }
    fn copy_database(&mut self, tree: crate::ids::TechTreeId, _sim_world: &mut crate::World) {
        self.copied_tree = Some(tree);
        self.refs.push(('t', 0));
    }
    fn deliver_upgrade(&mut self, action: crate::units::selection::UpgradeAction, _sim_world: &mut crate::World) {
        let crate::units::selection::UpgradeAction::Media(handle, _) = action else { panic!("expected class media") };
        self.refs.push(('u', handle.raw_u64()));
    }
}

impl FootprintRecords for World {
    fn advance_outside(&mut self, unit: UnitHandle, _: [f32; 4]) -> Option<[f32; 3]> {
        let unit = unit.raw_u64();
        self.observe(Waypoints, unit, 0, 0);
        if self.waypoint_unit != Some(unit) {
            return None;
        }
        self.observe(NextWaypoint, unit, 0, 0);
        self.observe(PathStart, unit, 0, 0);
        Some([0.; 3])
    }
    fn free_tile(&mut self, _: UnitHandle, (x, y): (i32, i32)) -> Option<bool> {
        self.observe(TileEmpty, 0, x as i64, y as i64);
        if !self.tiles_empty || x == 9 {
            return None;
        }
        self.observe(MeshValid, 0, x as i64, y as i64);
        Some(self.valid_mesh_x == Some(x))
    }
    fn footprint(&mut self, building: UnitHandle) -> Option<Footprint> {
        let (x, y) = self.tile(building.raw_u64());
        self.observe(SetManagerContains, 0, 5, SET_NO_FOOTPRINT);
        Some(Footprint { x, y, size: 2 })
    }
    fn movable_complex(&mut self, u: u64, building: UnitHandle) -> Option<UnitHandle> {
        UnitHandle::from_u64(u).filter(|&u| u != building && u.raw() != 0x66)
    }
    fn units_in_rectangle(&mut self, bounds: [f32; 4], units: &mut Vec<u64>) {
        self.refs.push(('r', bounds[2] as u64));
        units.extend_from_slice(&self.rect_units);
    }
    fn block_ring(&mut self, _: &Footprint, tiles: &mut Vec<[i32; 2]>) {
        self.refs.push(('b', 0));
        tiles.clone_from(&self.ring);
    }
}

impl MediaCheck for World {
    fn missing_media(&mut self, _p: PlayerHandle, class: i32, buttons: bool) -> Option<Vec<u8>> {
        self.observe(ClassStats, 0, class as i64, 0);
        let stats = *self.stats.get(class as u32 as usize)?;
        if stats == 0 {
            return None;
        }
        self.observe(if buttons { ButtonLoads } else { StatsMediaCount }, stats, 0, 0);
        (buttons || !self.media.iter().any(|v| v.0 == stats && v.1 != 0)).then(|| media_warning(b"Archer", buttons, 3))
    }
    fn media_warning(&mut self, _: PlayerHandle, text: Vec<u8>) {
        self.warnings.push(std::ffi::CString::from_vec_with_nul(text).unwrap());
    }
}
impl TownSearch for World {
    fn continent_id(&mut self, x: i32, y: i32) -> u16 {
        self.observe(ContinentId, 0, x as i64, y as i64);
        self.continent
    }
    fn nearest_town(&mut self, _player: PlayerHandle, (x, y): (i32, i32), continent: Option<u16>) -> u64 {
        closest_in_order((x, y), &self.towns.clone(), |town| {
            if let Some(expected) = continent {
                self.observe(TownContinent, town, 0, 0);
                if self.town_continents.iter().find(|v| v.0 == town).map_or(0, |v| v.1) != expected {
                    return None;
                }
            }
            self.calls.push((TownClosest, town, x as i64, y as i64));
            Some(self.closest.iter().find(|(id, _)| *id == town).unwrap().1)
        })
    }
}

impl RestHost for World {
    fn kill_herd_unit(&mut self, unit: UnitHandle, killed: bool, _sim_world: &mut crate::World) {
        self.observe(KillKilled, unit.raw_u64(), killed as i64, 0);
    }
}

#[test]
fn the_nearest_town_is_the_last_of_equals_from_the_end() {
    let mut w = World {
        towns: vec![10, 0, 11, 12],
        town_continents: vec![(11, 7)],
        closest: vec![(10, (2, 0)), (11, (0, -2)), (12, (5, 5))],
        ..Default::default()
    };
    // town 11 (distance 4) is found before town 10 (also 4): the strict compare keeps 11
    assert_eq!(nearest_area(&mut w, PlayerHandle::fixture(1), 0, 0, false), 11);
    // on continent 7 only town 11
    w.continent = 7;
    assert_eq!(nearest_area(&mut w, PlayerHandle::fixture(1), 0, 0, true), 11);
    assert_eq!(nearest_area(&mut World::default(), PlayerHandle::fixture(1), 0, 0, false), 0);
}

#[test]
fn the_checksum_sums_the_resources_and_population_unsigned() {
    let mut world = crate::World::new();
    let mut pl = Box::new(crate::world::Player::new());
    pl.saved.mResourceCaps = [1, 2, 3, 4, 5, 6, -1];
    pl.saved.mPopulationCount = 10;
    pl.rts.mPlayerID = 2;
    pl.rts.mUnitCount = 3;
    pl.rts.mNextUniqueID = 7;
    let player = world.register_unplaced_player(pl);
    let mut out = ErrorChecksum::new(true);
    let staged = checksum(&world, player, &mut out);
    assert!(out.entries.is_empty());
    world.install_player_from_handle(crate::ids::PlayerId::new(2).unwrap(), player);
    let installed = checksum(&world, player, &mut out);
    assert_eq!(out.entries.len(), 3);
    assert_eq!(out.entries[2].description, b"RTSPlayer");
    assert_eq!(out.entries[2].checksum, 30);
    // Neither the World nor output is borrowed while reporting verification errors.
    drop(world);
    let expected = [(b"EETechTree".as_slice(), 0), (b"EEPlayer".as_slice(), 30)];
    assert_eq!(staged.verified(), expected);
    assert_eq!(installed.verified(), expected);
}

#[test]
fn herds_of_type_skip_unmatched_and_stale_entries_in_reverse_order() {
    use crate::units::player_lists::{matching_herds, EeUnitsPlayerLists};
    let mut world = crate::World::new();
    let mut player = crate::world::Player::new();
    let [first, other, last] = [3, 4, 3].map(|animal| {
        let (_, herd) = world.areas_mut().alloc_herd(0);
        world.areas_mut().herd_fields_mut(herd).unwrap().mAnimalID = animal;
        herd
    });
    let mut lists = EeUnitsPlayerLists::default();
    lists[PlayerList::Herds] = [first, other, last].map(crate::ids::HerdHandle::raw_u64).to_vec();
    player.lists = Some(Box::new(lists));
    assert_eq!(matching_herds(&world, &player, 3), vec![last.raw(), first.raw()]);
    assert!(matching_herds(&world, &player, 9).is_empty());
    world.areas_mut().remove_herd(first);
    assert_eq!(matching_herds(&world, &player, 3), vec![last.raw()]);
}

#[test]
fn restore_removes_only_the_first_matching_ally_from_each_retained_player() {
    let mut world = crate::World::new();
    let players = [1, 2, 3].map(|id| {
        let mut player = Box::new(crate::world::Player::new());
        player.lists.get_or_insert_with(Default::default)[PlayerList::Allies].extend([4, 5, 5]);
        let handle = world.name_player(&mut player);
        world.set_player(crate::ids::PlayerId::new(id).unwrap(), player);
        handle
    });
    remove_ally(&mut world, &players[..2].iter().map(|p| p.raw_u64()).collect::<Vec<_>>(), PlayerHandle::fixture(5));
    let allies = |p| &world.player_by_handle(p).unwrap().lists.as_ref().unwrap()[PlayerList::Allies];
    assert_eq!(allies(players[0]), &[4, 5]);
    assert_eq!(allies(players[1]), &[4, 5]);
    assert_eq!(allies(players[2]), &[4, 5, 5]);
}

#[test]
fn goal_completion_decides_on_the_live_group_before_callbacks() {
    use crate::units::player_kind::EeUnitsPlayerKindTag;
    let mut world = crate::World::new();
    use crate::units::step::UnitStep;
    let slot = crate::ids::PlayerId::new(2).unwrap();
    world.set_player(slot, Box::new(crate::world::Player::new()));
    let player = world.player_key(slot).unwrap();
    let group = world.groups_mut().alloc(Default::default());
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mPlayer = Some(slot);
    unit.complex.mActiveGroup = Some(group);
    unit.complex.mIsDetachedFromAI = true;
    unit.complex.mCitizenBuildQueue.push(None);
    let (id, unit) = world.units_mut().insert(unit, false);
    world.player_by_handle_mut(player).unwrap().kind.mKind = EeUnitsPlayerKindTag::Computer;
    assert_eq!(UnitStep::new(&mut world, unit, false).finish_goal(), GoalFinish::Computer(player));
    assert!(world.units().get(id).unwrap().complex.mIsDetachedFromAI);
    let human = crate::ids::PlayerId::new(3).unwrap();
    world.set_player(human, Box::new(crate::world::Player::new()));
    world.units_mut().get_mut(id).unwrap().rts.mPlayer = Some(human);
    assert_eq!(UnitStep::new(&mut world, unit, false).finish_goal(), GoalFinish::Done);
    let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
    assert!(!cx.mIsDetachedFromAI);
    cx.mCitizenBuildQueue.clear();
    assert_eq!(UnitStep::new(&mut world, unit, false).finish_goal(), GoalFinish::Leave(group));
}

#[test]
fn class_media_load_and_unload() {
    use crate::world::{Player, UnitClass, UnitClassUpgrade};
    let mut w = crate::World::new();
    let id = crate::ids::ClassId::new(3);
    w.unit_classes_mut().insert(id, UnitClass::new());
    let up = w.register_upgrade(UnitClassUpgrade::new(Some(id)));
    w.upgrade_mut(up).unwrap().fields.mMediaCount = 1;
    let mut p = Box::new(Player::new());
    p.lists = Some(Box::default());
    p.objects.upgrades = vec![0, 0, up, up];
    let owner = w.register_unplaced_player(p);
    let mut load = EditorClassMedia::load(owner);
    let work = load.advance(&mut w).unwrap();
    assert!(work.load);
    assert!(std::sync::Arc::ptr_eq(&work.catalog, &w.shared.areas));
    assert!(work.links.mModel.is_null());
    let slots =
        |w: &crate::World| w.player_by_handle(owner).unwrap().lists.as_ref().unwrap()[PlayerList::SoundClasses].clone();
    assert!(slots(&w).is_empty());
    let handle = w.class(id).unwrap().as_handle();
    w.unit_classes_mut().by_handle_mut(handle).unwrap().fields.mUnitType = 3;
    w.upgrade_mut(up).unwrap().fields.mMediaCount = 0;
    assert!(load.advance(&mut w).is_none());
    assert_eq!(slots(&w), [3]);
    let mut unload = EditorClassMedia::unload(owner);
    assert!(!unload.advance(&mut w).unwrap().load);
    assert_eq!(slots(&w), [3]);
    w.player_by_handle_mut(owner).unwrap().lists.as_mut().unwrap()[PlayerList::SoundClasses].extend([999, 3]);
    assert!(!unload.advance(&mut w).unwrap().load);
    assert!(unload.advance(&mut w).is_none());
    assert!(slots(&w).is_empty());
}

#[test]
fn a_zero_camouflage_delay_is_distinct_from_disabling_the_power() {
    let mut w = crate::World::new();
    let (id, unit) = w.units_mut().insert(Box::new(crate::world::unit::Unit::new(true)), false);
    let unit = UnitHandle::from_u64(unit).unwrap();
    let c = &mut w.units_mut().get_mut(id).unwrap().complex;
    c.mIsCloakable = true;
    c.mIsCloaked = true;
    c.mCamouflageTimer = 73;
    c.mU32C = 88;
    camouflage_timer(w.units_mut(), unit, Some(0));
    let c = &w.units().get(id).unwrap().complex;
    assert_eq!((c.mIsCloakable, c.mIsCloaked, c.mCamouflageTimer, c.mU32C), (true, true, 0, 88));
    camouflage_timer(w.units_mut(), unit, None);
    let c = &w.units().get(id).unwrap().complex;
    assert_eq!((c.mIsCloakable, c.mIsCloaked, c.mCamouflageTimer, c.mU32C), (false, false, 0, 0));
}

#[test]
fn delay_visits_repeated_wonders_and_wraps_time() {
    let mut world = crate::World::new();
    let (id, wonder) = world.units_mut().insert(Box::new(crate::world::unit::Unit::new(true)), false);
    let mut p = Box::new(crate::world::Player::new());
    p.lists = Some(Box::default());
    p.lists.as_mut().unwrap()[PlayerList::Wonders].extend([wonder, 0, wonder]);
    let player = world.register_unplaced_player(p);
    WonderChange::Delay(-1).update(&mut world, player);
    assert_eq!(world.units().get(id).unwrap().complex.mCloaked, u32::MAX - 1);
}

#[test]
fn alliance_resets_both_wonder_lists() {
    let mut world = crate::World::new();
    let [a, b, c] = [(); 3].map(|_| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.complex.mCloaked = 77;
        let (_, handle) = world.units_mut().insert(u, false);
        let mut pl = Box::new(crate::world::Player::new());
        pl.lists.get_or_insert_with(Default::default)[PlayerList::Wonders].push(handle);
        world.register_unplaced_player(pl)
    });
    WonderChange::Restart { other: b }.update(&mut world, a);
    assert_eq!([a, b, c].map(|p| wonder_time(&world, p, 0)), [0, 0, 77]);
}

#[test]
fn editor_resources_are_set_before_the_player_is_installed() {
    let mut world = crate::World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let pl = world.player_by_handle_mut(player).unwrap();
    pl.saved.mResourceCaps = [1, 2, 3, 4, 5, 6, 7];
    set_all_resources(&mut world, player, 7);
    assert_eq!(world.player_by_handle(player).unwrap().saved.mResourceCaps, [1, 2, 7, 7, 7, 7, 7]);
}

#[test]
fn prevention_and_batch_resets_are_session_local() {
    let mut a = crate::World::new();
    let mut b = crate::World::new();
    let report = crate::units::player_rest::DefeatReport::default();
    a.defeat_guard.begin_report(&report);
    a.defeat_guard.configure(true);
    assert!(a.defeat_guard.prevent_local_defeat());
    assert!(!b.defeat_guard.prevent_local_defeat());
    assert_eq!(b.defeat_guard.hits(), 0);
    b.defeat_guard.configure(true);
    assert!(b.defeat_guard.prevent_local_defeat());
    a.clear();
    assert_eq!(report.hits(), 1);
    assert!(a.defeat_guard.prevent_local_defeat());
    assert_eq!(report.hits(), 2);
    a.defeat_guard.begin_report(&report);
    assert_eq!(report.hits(), 0);
    drop(report);
    assert_eq!(a.defeat_guard.hits(), 0);
    assert_eq!(b.defeat_guard.hits(), 1);
    assert!(a.defeat_guard.prevent_local_defeat());
    assert_eq!(a.defeat_guard.hits(), 1);
    a.defeat_guard.configure(false);
    assert!(!a.defeat_guard.prevent_local_defeat());
    assert!(b.defeat_guard.prevent_local_defeat());
    assert_eq!(b.defeat_guard.hits(), 2);
}

#[test]
fn a_game_result_is_announced_once_for_another_player() {
    use crate::ids::PlayerId;
    use crate::units::player_kind::EeUnitsPlayerKindTag;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Player, WorldView};
    let mut header = FakeWorld::default();
    let mut world = crate::World::new();
    let mut pl = Box::new(Player::new());
    pl.names.mName = crate::wide_text::WideText::from_bytes(b"Ann");
    pl.kind.mKind = EeUnitsPlayerKindTag::Human;
    pl.saved.mGameResult = 0;
    let player = world.name_player(&mut pl);
    header.fields.mCurrentPlayer = 1;
    header.rts.mPlayers[1] = player.raw();
    header.rts.mNumPlayers = 2;
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    world.set_player(PlayerId::new(1).unwrap(), pl);
    world.defeat_guard.configure(true);
    assert!(GameResult::prepare(&mut world, player, 2).is_none());
    assert_eq!(world.defeat_guard.hits(), 1);
    assert_eq!(world.player_by_handle(player).unwrap().saved.mGameResult, 0);
    assert!(GameResult::prepare(&mut world, player, 1).is_none());
    assert_eq!(world.player_by_handle(player).unwrap().saved.mGameResult, 1);

    let mut other = crate::World::new();
    let mut pl = Box::new(Player::new());
    pl.names.mName = crate::wide_text::WideText::from_bytes(b"Ann");
    pl.kind.mKind = EeUnitsPlayerKindTag::Human;
    pl.saved.mGameResult = 0;
    let remote = other.name_player(&mut pl);
    other.set_player(PlayerId::new(1).unwrap(), pl);
    let change = ResultChange::Request { player: remote, state: 2 }.advance(&mut other).unwrap();
    let pl = other.player_by_handle_mut(remote).unwrap();
    assert_eq!(pl.saved.mGameResult, 0, "chat precedes the saved result");
    pl.names.mName.assign_str("new name");
    assert_eq!(
        other.take_outputs().unwrap(),
        [crate::world::outputs::Output::ResultAnnouncement { won: false, name: b"Ann".to_vec() }]
    );
    assert!(world.take_outputs().is_none());
    assert!(ResultChange::Announced(change).advance(&mut other).is_none());
    assert_eq!(other.player_by_handle(remote).unwrap().saved.mGameResult, 2);
    assert!(GameResult::prepare(&mut other, remote, 2).is_none());
    assert!(GameResult::prepare(&mut other, remote, 0).is_none());
    assert_eq!(other.player_by_handle(remote).unwrap().saved.mGameResult, 0);
    assert_eq!(world.player_by_handle(player).unwrap().saved.mGameResult, 1);
}

#[test]
fn a_dead_unit_counts_by_its_class() {
    assert_eq!(dead_unit_statistic(1, 0, 5, 1.0), 0, "a resource");
    assert_eq!(dead_unit_statistic(6, 0x11, 5, 1.0), 0, "an animal first");
    assert_eq!(dead_unit_statistic(0x16, 8, 5, 0.0), 14, "a citizen before a hero");
    assert_eq!(dead_unit_statistic(3, 8, 5, 0.0), 15);
    assert_eq!(dead_unit_statistic(3, 2, 5, 2.5), 13);
    assert_eq!(dead_unit_statistic(3, 2, 5, 0.0), 0, "a building does not move");
    assert_eq!(dead_unit_statistic(0xc, 2, 5, 9.0), 0, "a missile");
    assert_eq!(dead_unit_statistic(3, 2, 0xdf, 9.0), 0, "a path point");
}

#[test]
fn a_footprint_is_cleared_onto_waypoints_or_the_free_ring() {
    // the building 0x40 at (3, 4), size 2: units 0x40 (itself), 0x66 (not movable), 0x70 (a waypoint outside), 0x71
    // (no path: every free tile but x 9)
    let mut w = World {
        rect_units: vec![0x40, 0x66, 0x70, 0x71],
        ring: vec![[9, 4], [5, 5], [5, 4]],
        waypoint_unit: Some(0x70),
        valid_mesh_x: Some(5),
        tiles_empty: true,
        ..Default::default()
    };
    // the building's tile is (3, 4) (World::tile)
    let mut scan = Clearance::begin(&mut w, UnitHandle::fixture(0x40)).unwrap();
    let mut moves = Vec::new();
    while let Some((unit, target)) = scan.next(&mut w) {
        moves.push((unit, target.point(1.0, |x, y| x + y), matches!(target, FootprintTarget::Ring { .. })));
    }
    assert_eq!(w.refs[0], ('r', 4), "the rectangle's right: 3 + 2 - 1");
    // The waypoint keeps its z. The two valid ring tiles sample the mesh at their centers.
    assert_eq!(
        moves,
        vec![
            (UnitHandle::fixture(0x70), [0.0; 3], false),
            (UnitHandle::fixture(0x71), [5.5, 4.5, 10.0], true),
            (UnitHandle::fixture(0x71), [5.5, 5.5, 11.0], true)
        ]
    );
    // the ring sorted by the distance to the building's top right (4, 4): (5, 4) before (5, 5)
    let moved: Vec<i64> = w.calls.iter().filter(|c| c.0 == MeshValid).map(|c| c.3).collect();
    assert_eq!(moved, vec![4, 5]);
}

#[test]
fn clearance_rechecks_occupancy_after_each_move_without_restarting_the_ring() {
    let mut w = World { rect_units: vec![0x71], ring: vec![[5, 5], [5, 4]], tiles_empty: true, ..Default::default() };
    let mut scan = Clearance::begin(&mut w, UnitHandle::fixture(0x40)).unwrap();
    let (unit, target) = scan.next(&mut w).unwrap();
    assert_eq!(unit.raw(), 0x71);
    assert_eq!(target.point(8.0, |_, _| panic!("invalid mesh")), [5.5, 4.5, 8.0]);
    w.tiles_empty = false;
    assert!(scan.next(&mut w).is_none());
    assert_eq!(w.refs, vec![('r', 4), ('b', 0)]);
    let checked: Vec<_> = w.calls.iter().filter(|c| c.0 == TileEmpty).map(|c| c.3).collect();
    assert_eq!(checked, vec![4, 5]);
}

#[test]
fn the_tech_tree_reloads_through_a_memory_file() {
    let sim_world = &mut crate::World::new();
    use crate::world::game_hooks::{GameWorld, TestOwner};
    for status in [0, 5] {
        let mut world = crate::World::new();
        let store = world.tech_mut();
        let tree = store.new_tree();
        let replacement = store.new_tree();
        store.tree_fields_mut(tree).mStartEpoch = 2;
        store.tree_fields_mut(tree).mEndEpoch = 9;
        for (key, class) in [(0, 31), (1, 32)] {
            let epoch = store.prepare_epoch(tree, key);
            let destination = store.prepare_epoch(replacement, key);
            for slot in [epoch, destination] {
                store.node_data_mut(slot).unwrap().fields.mID = key as i32;
            }
            store.fields_mut(epoch).mCurrentSOL = 10 + key as i32;
            let node = store.prepare_node(epoch);
            let data = &mut store.node_data_mut(node).unwrap().fields;
            data.mUnitClass = class;
            data.mID = 1000 + key as i32;
            store.index_database_node(epoch, key as i32, node);
            store.fields_mut(node).mIsUnitMediaLoaded = true;
        }
        let class = crate::ids::ClassId::new(1);
        let mut base = crate::world::UnitClass::new();
        base.fields.mHitPoints = 73;
        world.unit_classes_mut().insert(class, base);
        let upgrade = crate::units::uc_rest::create_upgrade(&mut world, class);
        world.upgrade_mut(upgrade).unwrap().fields.mMaxHitPoints = 42;
        let mut pl = Box::new(crate::world::Player::new());
        pl.objects.upgrades = vec![0, upgrade];
        pl.objects.mTechnologies = Some(tree);
        pl.fields.mPopulationLimitBonus = 7;
        let player = world.name_player(&mut pl);
        world.set_player(crate::ids::PlayerId::new(1).unwrap(), pl);
        let session = TestOwner(std::sync::Mutex::new(world));
        let owner: &dyn GameWorld = &session;
        let mut host = World::default();
        let before = owner.inspect(|w| w.tech().tree_fields(replacement).mEndEpoch);
        let mut reload = TechTreeReload::new(player, false);
        let mut refreshed = false;
        loop {
            let work = owner.update(|world| reload.advance(world));
            match reload.apply_with(&mut host, work, sim_world) {
                ReloadProgress::Continue => {
                    if matches!(reload.step, ReloadStep::Refresh) {
                        owner.update(|w| {
                            assert_eq!(w.upgrade(upgrade).unwrap().fields.mMaxHitPoints, 42);
                            let p = w.player_by_handle_mut(player).unwrap();
                            assert_eq!(p.fields.mPopulationLimitBonus, 0);
                            p.fields.mPopulationLimitBonus = 11;
                        });
                    }
                }
                ReloadProgress::Finished => break,
                ReloadProgress::RefreshPurchased => {
                    assert!(!refreshed);
                    refreshed = true;
                    assert!(reload.file.state().position() >= 32);
                    if status != 0 {
                        // Replace the stream with an empty file to force a real short read.
                        reload.file = MemoryFile::new(ee_base::fs::MemoryBuffer::new(1000, true, 1));
                    }
                    owner.update(|w| {
                        assert_eq!(w.tech().tree_fields(tree).mPlayer.raw(), player.raw());
                        assert_eq!(w.upgrade(upgrade).unwrap().fields.mMaxHitPoints, 73);
                        let p = w.player_by_handle_mut(player).unwrap();
                        assert_eq!(p.fields.mPopulationLimitBonus, 11);
                        p.objects.mTechnologies = Some(replacement);
                    });
                }
            }
        }
        assert!(refreshed);
        assert_eq!(host.copied_tree, Some(tree));
        assert_eq!(host.refs, [('t', 0), ('u', upgrade)]);
        assert_eq!(host.calls.contains(&(TechApplySaved, 0, 1, 0)), status == 0);
        let unloads: Vec<i64> = host.calls.iter().filter(|c| c.0 == UnloadClassMedia).map(|c| c.2).collect();
        assert_eq!(unloads, [31, 32]);
        assert_eq!(host.calls.last(), Some(&(UnloadClassMedia, 0, 32, 0)));
        owner.inspect(|w| {
            let fields = w.tech().tree_fields(replacement);
            if status == 0 {
                assert_eq!((fields.mCurrentEpoch, fields.mStartEpoch, fields.mEndEpoch), (2, 2, 9));
                assert_eq!(fields.mSaved.as_deref().unwrap().sols, [(0, 10), (1, 11)]);
            } else {
                assert_eq!(fields.mEndEpoch, before);
            }
        });
    }
}

#[test]
fn a_class_not_preloaded_leaves_a_warning() {
    let mut w = World { stats: vec![0x90; 8], ..Default::default() };
    media_check(&mut w, PlayerHandle::fixture(1), 7, true);
    assert_eq!(w.warnings.len(), 1);
    assert_eq!(
        media_warning(b"Archer", true, 3),
        b"The unit Archer BUTTONS might not have been preloaded for player 3 - have a programmer verify this.\n\0"
            .to_vec()
    );
    assert_eq!(&media_warning(b"Archer", false, 3)[..22], b"The unit Archer might ");
    // loaded media: no warning
    let mut w = World { stats: vec![0x90; 8], media: vec![(0x90, 2)], ..Default::default() };
    media_check(&mut w, PlayerHandle::fixture(1), 7, false);
    assert!(w.warnings.is_empty());
}

/// Parts 1 -> 2 -> 3 with their flags.
struct Chain {
    flags: Vec<[bool; 2]>,
    writes: Vec<(u64, u32, bool)>,
}

impl CloakHost for Chain {
    fn change_cloakable(&mut self, u: UnitHandle, value: bool) -> bool {
        if self.flags[u.raw() - 1][0] == value {
            return false;
        }
        self.writes.push((u.raw_u64(), 0, value));
        self.flags[u.raw() - 1][0] = value;
        true
    }
    fn change_cloaked(&mut self, u: UnitHandle, value: bool) -> bool {
        if self.flags[u.raw() - 1][1] == value {
            return false;
        }
        self.writes.push((u.raw_u64(), 1, value));
        self.flags[u.raw() - 1][1] = value;
        true
    }
    fn next_part(&mut self, u: UnitHandle) -> Option<UnitHandle> {
        (u.raw() < 3).then(|| UnitHandle::fixture(u.raw() + 1))
    }
}

#[test]
fn the_cloak_chains_walk_the_parts_until_one_is_so() {
    let mut c = Chain { flags: vec![[true, true], [true, true], [false, false]], writes: Vec::new() };
    set_cloakable_chain(&mut c, UnitHandle::fixture(1), false);
    // cloakable off down the chain (part 3 already off stops it), then each part uncloaked from its own call up
    assert_eq!(c.writes, vec![(1, 0, false), (2, 0, false), (2, 1, false), (1, 1, false)]);
    let mut c = Chain { flags: vec![[false, false], [false, true], [false, false]], writes: Vec::new() };
    set_cloaked_chain(&mut c, UnitHandle::fixture(1), true);
    assert_eq!(c.writes, vec![(1, 1, true)], "part 2 already cloaked stops the walk");
    set_cloakable_chain(&mut c, UnitHandle::fixture(2), true);
    assert_eq!(c.writes[1..], [(2, 0, true), (3, 0, true)]);
}

#[test]
fn a_herd_dies_from_its_last_unit() {
    let sim_world = &mut crate::World::new();
    let mut w = World::default();
    kill_herd_units(&mut w, &[0x41, 0x42], false, sim_world);
    let kills: Vec<u64> = w.calls.iter().filter(|c| c.0 == KillKilled).map(|c| c.1).collect();
    assert_eq!(kills, vec![0x42, 0x41]);
}

#[test]
fn media_report_owns_player_lines_and_walks_only_pooled_units_in_reverse() {
    use crate::ids::{ClassId, PlayerId};
    use crate::world::{Player, Unit, UnitClass, UnitClassUpgrade};
    let mut world = crate::World::new();
    let class = ClassId::new(7);
    let mut knight = UnitClass::new();
    knight.set_name_bytes(b"Knight");
    world.unit_classes_mut().insert(class, knight);
    let mut upgrade = UnitClassUpgrade::new(Some(class));
    upgrade.fields.mMediaCount = 7;
    let handle = world.register_upgrade(upgrade);
    let mut p = Box::new(Player::new());
    p.rts.mPlayerID = 3;
    p.names.mName = crate::wide_text::WideText::from_bytes(b"Ann");
    p.objects.upgrades = vec![0, handle, 0];
    p.lists.get_or_insert_with(Default::default).warnings = vec![c"one".to_owned(), c"two".to_owned()];
    let players = [0, world.name_player(&mut p).raw_u64()];
    world.set_player(PlayerId::new(3).unwrap(), p);
    for id in 1..=3 {
        let mut u = Box::new(Unit::new(true));
        u.unit.mUnitClass = Some(class);
        u.rts.mUnitID = id;
        world.units_mut().insert(u, id != 2);
    }
    assert!(MediaReport::capture(&world, players, false).leaks.is_empty());
    let report = MediaReport::capture(&world, players, true);
    drop(world);
    assert!(report.players[0].is_none());
    assert_eq!(report.leaks.iter().map(|row| row.id).collect::<Vec<_>>(), [3, 1]);
    assert_eq!(report.leaks[0].class_name, "Knight");
    let mut out = Vec::new();
    report.players[1].as_ref().unwrap().write(|bytes| out.extend_from_slice(bytes));
    assert_eq!(out, b"Media Information For Player 3, The Players Name is Ann\n\n\tKnight has a media count of 7\n\n\n\t\tMedia that might not have been loaded correctly:\n\t\tone\t\ttwo");
}

#[test]
fn repatrol_follows_the_current_owner_and_retains_only_new_entries() {
    let mut world = crate::World::new();
    let [first, second] = [1, 2].map(|n| {
        let slot = crate::ids::PlayerId::new(n).unwrap();
        let mut pl = Box::new(crate::world::Player::new());
        pl.lists = Some(Box::default());
        let handle = world.register_unplaced_player(pl);
        world.stage_player(slot, handle.raw());
        slot
    });
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    for slot in [first, first, second] {
        world.units_mut().get_mut(id).unwrap().rts.mPlayer = Some(slot);
        add_to_repatrol(&mut world, UnitHandle::from_u64(unit).unwrap());
    }
    for slot in [first, second] {
        let pl = world.player_by_handle(world.player_handle(slot)).unwrap();
        assert_eq!(pl.lists.as_ref().unwrap()[PlayerList::Repatrol], [unit]);
    }
    assert_eq!(world.units().holders(id), Some(3));
}

#[test]
fn editor_restores_epochs_only_for_an_installed_tree() {
    let mut world = crate::World::new();
    let mut pl = Box::new(crate::world::Player::new());
    let tree = world.tech_mut().new_tree();
    pl.objects.mTechnologies = Some(tree);
    let player = world.register_unplaced_player(pl);
    assert!(restore_epochs(&mut world, player, (2, 9)).is_none());
    world.install_player_from_handle(crate::ids::PlayerId::new(2).unwrap(), player);
    let (_, owner) = restore_epochs(&mut world, player, (2, 9)).unwrap();
    let fields = world.tech().tree_fields(tree);
    assert_eq!(owner, fields.mPlayer.raw() as u64);
    assert_eq!((fields.mCurrentEpoch, fields.mStartEpoch, fields.mEndEpoch), (2, 2, 9));
}

#[test]
fn a_color_and_its_shade() {
    let (mut color, mut shade) = (ee_base::math::types::GeColor::default(), ee_base::math::types::GeColor::default());
    set_player_color(&mut color, &mut shade, [1.0, 0.5, 0.25]);
    assert_eq!([color.red, color.green, color.blue], [1.0, 0.5, 0.25]);
    assert_eq!([shade.red, shade.green, shade.blue], [1.0f32 * 0.6, 0.5 * 0.6, 0.25 * 0.6]);
}

#[test]
fn a_computer_players_result_names_its_civilization() {
    let mut world = crate::World::new();
    let mut pl = Box::new(crate::world::Player::new_computer());
    pl.names.mName = crate::wide_text::WideText::from_bytes(b"Ann");
    pl.civilization.mName = crate::wide_text::WideText::from_bytes(b"Rome");
    pl.kind.mKind = crate::units::player_kind::EeUnitsPlayerKindTag::Computer;
    pl.saved.mGameResult = 0;
    let player = world.name_player(&mut pl);
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), pl);
    let result = GameResult::prepare(&mut world, player, 1).unwrap();
    assert_eq!(result.announcement(), (true, b"Rome - (Ann)".as_slice()));
}

#[test]
fn cloak_chain_uses_live_part_links_and_clears_both_flags() {
    use crate::world::unit::{Unit, Units};

    let mut units = Units::new();
    let (child, part) = units.insert(Box::new(Unit::new(true)), false);
    let mut first = Unit::new(true);
    first.complex.mNextPart = Some(child);
    let (_, root) = units.insert(Box::new(first), false);
    let [root, part] = [root, part].map(|unit| UnitHandle::from_u64(unit).unwrap());
    set_cloakable_chain(&mut units, root, true);
    set_cloaked_chain(&mut units, root, true);
    let child = &units.get_by_handle(part).unwrap().complex;
    assert!(child.mIsCloakable && child.mIsCloaked);
    set_cloakable_chain(&mut units, root, false);
    for h in [root, part] {
        let fields = &units.get_by_handle(h).unwrap().complex;
        assert!(!fields.mIsCloakable && !fields.mIsCloaked);
    }
}

#[test]
fn finish_load_rechecks_the_roster_after_legacy_foundation_media() {
    let mut world = crate::World::new();
    let class_id = crate::ids::ClassId::new(3);
    let mut class = crate::world::UnitClass::new();
    class.fields.mUnitType = 43;
    class.fields.mCategory = 2;
    world.unit_classes_mut().insert(class_id, class);
    let mut foundation = || {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.unit.mUnitClass = Some(class_id);
        unit.unit.mHitPoints = 1;
        unit.complex.mIsBuilt = false;
        unit.complex.mIsFoundation = false;
        world.units_mut().insert(unit, false)
    };
    let (key, first) = foundation();
    let (skipped, _) = foundation();
    let (replacement, last) = foundation();
    world.units_mut().get_mut(key).unwrap().rts.mNext = Some(skipped);
    let mut player = Box::new(crate::world::Player::new());
    player.objects.mFirstUnit = crate::units::player_objects::UnitPtrHandle::from_raw(first as usize);
    let handle = world.register_unplaced_player(player);

    let mut current = LoadUnits::new(handle, (0, 201));
    assert!(current.advance(&mut world).is_none());
    assert!(!world.units().get(key).unwrap().complex.mIsFoundation);
    let mut old = LoadUnits::new(handle, (0, 200));
    let reload = old.advance(&mut world).unwrap();
    assert_eq!((reload.unit, reload.media.kind), (first, 43));
    world.units_mut().get_mut(key).unwrap().rts.mNext = Some(replacement);
    assert_eq!(old.advance(&mut world).unwrap().unit, last);
    assert!(old.advance(&mut world).is_none());
    assert!(!world.units().get(skipped).unwrap().complex.mIsFoundation);
}

#[test]
fn nearest_town_reads_one_players_live_slots_in_reverse() {
    use crate::units::player::PlayerQuery;
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new());
    let mut slots = Vec::new();
    for (x, continent) in [(2, 5), (4, 7)] {
        let owner_handle = world.name_player(&mut owner);
        let town = world.towns_mut().alloc_town(owner_handle).1;
        let record = world.towns_mut().get_mut(town).unwrap();
        record.area.tiles.set.insert(ee_base::sparse::TilePoint { x, y: 1 });
        record.town.mContinent = continent;
        slots.push(town.raw_u64());
    }
    owner.lists = Some(Box::default());
    owner.lists.as_mut().unwrap()[PlayerList::Towns].extend([slots[0], 0, slots[1]]);
    let handle = world.register_unplaced_player(owner);
    let nearest = |continent| NearestTown { point: (3, 1), continent }.read(&world, Some(handle));
    assert_eq!(nearest(None), slots[1]);
    assert_eq!(nearest(Some(5)), slots[0]);
    assert_eq!(nearest(Some(8)), 0);
}

#[test]
fn patrol_adoption_rechecks_the_towns_live_link() {
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new());
    let owner_handle = world.name_player(&mut owner);
    let town = world.towns_mut().alloc_town(owner_handle).1;
    owner.lists = Some(Box::default());
    owner.lists.as_mut().unwrap()[PlayerList::Towns].extend([0, town.raw_u64()]);
    let player = world.register_unplaced_player(owner);
    let route = world.patrol_groups_mut().alloc(Default::default());
    assert_eq!(town_needing_refresh(&mut world, player, 0, true), None);
    assert_eq!(town_needing_refresh(&mut world, player, 1, true), Some(town.raw_u64()));
    world.towns_mut().get_mut(town).unwrap().town.mPatrolGroup = Some(route);
    assert_eq!(town_needing_refresh(&mut world, player, 1, true), None);
}

#[test]
fn repair_refresh_rechecks_live_slots_within_the_original_length() {
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new());
    owner.kind.mKind = crate::units::player_kind::EeUnitsPlayerKindTag::Computer;
    owner.lists = Some(Box::default());
    let owner_handle = world.name_player(&mut owner);
    let towns = [(); 3].map(|_| world.towns_mut().alloc_town(owner_handle).1.raw_u64());
    owner.lists.as_mut().unwrap()[PlayerList::Towns].extend([towns[0], 0, towns[1]]);
    let player = world.register_unplaced_player(owner);
    assert_eq!(TownRefresh::Normal.next(&mut world, player, &mut None), None);
    assert_eq!(TownRefresh::Assigned.next(&mut world, player, &mut None), Some(towns[1]));
    let repair = TownRefresh::Repair { adopt: false };
    let mut remaining = None;
    assert_eq!(repair.next(&mut world, player, &mut remaining), Some(towns[1]));
    let lists = world.player_by_handle_mut(player).unwrap().lists.as_deref_mut().unwrap();
    lists[PlayerList::Towns][0] = towns[2];
    lists[PlayerList::Towns].push(towns[0]);
    assert_eq!(repair.next(&mut world, player, &mut remaining), Some(towns[2]));
    assert_eq!(repair.next(&mut world, player, &mut remaining), None);
}

#[test]
fn death_series_reads_the_live_class_and_ignores_missing_units() {
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(1);
    let mut class = crate::world::unit_class::UnitClass::new();
    class.fields.mCategory = 6;
    class.fields.mFamily = 0;
    class.fields.mUnitType = 5;
    world.unit_classes_mut().insert(id, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.unit.mUnitClass = Some(id);
    let (id, unit) = world.units_mut().insert(unit, false);
    let unit = UnitHandle::from_u64(unit).unwrap();
    world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
    assert_eq!(death_series(&world, unit), 14);
    world.units_mut().get_mut(id).unwrap().rts.mObjectKind.mValue = 0;
    assert_eq!(death_series(&world, unit), 0);
    world.units_mut().get_mut(id).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
    assert_eq!(death_series(&world, unit), 14);
    world.units_mut().get_mut(id).unwrap().unit.mUnitClass = None;
    assert_eq!(death_series(&world, unit), 0);
    world.units_mut().remove(id);
    assert_eq!(death_series(&world, unit), 0);
}
