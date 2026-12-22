//! World views over borrowed world records and owned player, class and unit fixtures.

use super::check::{digest, EeWorldViewDigest};
use super::unit::Unit;
use super::unit_class::UnitClass;
use super::unit_class_upgrade::UnitClassUpgrade;
use super::view::{ClassView, GroupView, MapView, PlayerView, TileView, UnitView, WorldRead, WorldView};
use crate::records::{EeRtsWorldFields, EeWorldFields};

#[repr(C)]
#[derive(Default)]
pub(crate) struct FakePlayer {
    /// the vtable pointer and the four record bases, as every `EEPlayer` starts (with its colours)
    pub(crate) head: crate::world::Player,
}

#[derive(Default)]
pub(crate) struct FakeWorld {
    pub(crate) rts: EeRtsWorldFields,
    pub(crate) fields: EeWorldFields,
    pub(crate) options: crate::app::options_fields::EeAppOptionsFields,
    pub(crate) lobby: crate::app::options_fields::EeAppOptionsFields,
}

/// The handle of every [`FakeWorld`].
pub(crate) const FAKE_HEADER: usize = 0x10;

fn read_token() -> WorldRead<'static> {
    // SAFETY: tests construct live owned fixtures on the current thread
    {
        WorldRead::unpublished_for(&crate::units::atc::Fixture)
    }
}

fn player_view(p: &FakePlayer) -> PlayerView<'_> {
    PlayerView::from_player(&p.head)
}

impl FakeWorld {
    /// Publish a copy of this header in `world`, as the header of its session.
    pub(crate) fn publish_in(&self, world: &mut crate::World) -> crate::world::Header {
        crate::world::game_hooks::GameSession::publish(world, WorldView::fixture(self).fixture_records());
        world.published().unwrap()
    }

    /// Publish a copy of this header in the thread's test World.
    pub(crate) fn publish_installed(&self) -> crate::world::Header {
        crate::world::game_hooks::with_world_mut(|world| self.publish_in(world))
    }
}

/// A small world: player 1 with an EEUnit (a tree) and a complex unit carrying cargo, a 2 x 2 map with one tile
/// missing; the units and the player live in the installed world.
pub(crate) struct Fixture {
    pub(crate) world: Box<FakeWorld>,
    pub(crate) player: Box<FakePlayer>,
    pub(crate) tree_id: crate::ids::UnitId,
    pub(crate) soldier_id: crate::ids::UnitId,
    pub(crate) cargo_id: crate::ids::UnitId,
    pub(crate) tree_addr: usize,
    pub(crate) soldier_addr: usize,
    /// The soldier's class (in the World's class table) by handle.
    pub(crate) class_addr: usize,
    stats: u64,
    pub(crate) goal: Option<crate::ids::GoalId>,

    pub(crate) map_addr: usize,
    pub(crate) player_addr: usize,
    pub(crate) tile_array: Box<[usize; 4]>,
    _class_guard: crate::world::unit_class::TestClassTable,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        crate::world::game_hooks::with_world_mut(|w| {
            w.units_mut().remove(self.tree_id);
            w.units_mut().remove(self.soldier_id);
            w.units_mut().remove(self.cargo_id);
            let _ = w.take_player(crate::ids::PlayerId::new(1).unwrap());
            let _ = w.take_map();
            w.remove_upgrade(self.stats);
            crate::units::goal_obj::dealloc(self.goal, w);
        });
    }
}

pub(crate) fn fixture(sim_world: &mut crate::World) -> Fixture {
    fixture_with_category(6, sim_world)
}

pub(crate) fn fixture_with_category(category: u32, sim_world: &mut crate::World) -> Fixture {
    let goal =
        crate::world::game_hooks::with_world_mut(|sim_world| crate::units::goal_obj::goal_new(11, false, sim_world));
    crate::units::goal_obj::goal_set_id(goal, 0x1234);
    let (tree_id, tree_h, soldier_id, soldier_h, cargo_id, _cargo_h) = crate::world::game_hooks::with_world_mut(|w| {
        let (tid, th) = w.units_mut().insert(Box::new(Unit::new(false)), false);
        let (sid, sh) = w.units_mut().insert(Box::new(Unit::new(true)), true);
        let (cid, ch) = w.units_mut().insert(Box::new(Unit::new(true)), true);
        (tid, th, sid, sh, cid, ch)
    });
    let mut class = UnitClass::new();
    class.fields.mCategory = category;
    class.fields.mUnitType = 0x2e7;
    class.fields.mFamily = 9;
    class.fields.mRange = 4.5;
    class.fields.mUnloadRange = 2.0;
    class.fields.mTechnology = 12;
    class.fields.mIsWall = true;
    let (class_guard, class_handles) = crate::world::unit_class::install_test_classes(vec![Some(class)]);
    let class_addr = crate::ids::UnitClassHandle::opt_u64(class_handles[0]) as usize;

    let mut map = Box::new(crate::world::Map::new(1.0));
    // the map: 2 x 2, tile (1, 0) missing
    map.rts.mSize = 2;
    map.rts.mU19561C = 3;
    map.rts.mL195610 = 7;
    map.rts.mL195614 = 8;
    map.fields.mMapCharacteristics = 0x40;
    crate::world::game_hooks::with_world_mut(|w| w.name_map(&mut map));
    map.reserve_tiles(3);
    map.reset_grid(4);
    let mut tile_addrs = [0usize; 3];
    for (i, slot) in [(0, (0, 0)), (1, (0, 1)), (2, (1, 1))] {
        let (idx, handle) = map.take_next_tile(0.5 * i as f32).unwrap();
        map.set_grid_slot(slot.0, slot.1, Some(idx));
        let t = map.tile_by_array_index_mut(idx as usize).unwrap();
        t.set_terrain_type(i as i32 + 1);
        t.set_ai_value(-3 + i as i8);
        tile_addrs[i] = handle as usize;
    }
    let t0 = map.tile_by_array_index_mut(0).unwrap();
    t0.set_visibility_word(0, 0x0002_0102);
    t0.set_visibility_word(1, 0x0000_00ff);
    // tile 0 holds the tree and a 0 entry (H5 prepend order: insert 0 first, then tree)
    t0.add_unit_raw(0);
    t0.add_unit_raw(tree_h);

    let mut sim_player = Box::new(crate::world::Player::new());
    sim_player.rts.mPlayerID = 1;
    sim_player.rts.mSlot = 0xff;
    sim_player.rts.mSeesAll = true;
    sim_player.objects.mColor = ee_base::math::types::GeColor { red: 0.25, green: 0.5, blue: 0.75 };
    sim_player.saved.mEnemies[2] = 1;
    sim_player.saved.mResourceCaps[3] = 500;
    sim_player.fields.mTributeFee = 0.4;
    sim_player.objects.mSelectedGroup = Some(crate::ids::GroupId::from_parts(0x77, 1));
    sim_player.objects.mViewedUnit = crate::units::player_objects::RtsUnitHandle::from_raw(0x55);
    sim_player.objects.mSelectedViewedUnit = crate::units::player_objects::RtsUnitHandle::from_raw(0x66);
    sim_player.objects.mFirstUnit = crate::units::player_objects::UnitPtrHandle::from_raw(tree_h as usize);
    let player_addr = crate::world::game_hooks::with_world_mut(|w| w.name_player(&mut sim_player)) as usize;

    let map_addr = crate::world::game_hooks::with_world_mut(|w| {
        w.set_player(crate::ids::PlayerId::new(1).unwrap(), sim_player);
        w.install_map(map) as usize
    });

    let mut f = Fixture {
        world: Box::default(),
        player: Box::default(),
        tree_id,
        soldier_id,
        cargo_id,
        tree_addr: tree_h as usize,
        soldier_addr: soldier_h as usize,
        class_addr,
        stats: 0,
        goal: Some(goal),

        map_addr,
        player_addr,
        tile_array: Box::new([tile_addrs[0], 0, tile_addrs[1], tile_addrs[2]]),
        _class_guard: class_guard,
    };
    let mut stats = UnitClassUpgrade::new(None);
    stats.fields.mRange = 5.5;
    stats.fields.mScale = 1.25;
    stats.fields.mMaxHitPoints = 150;
    let (stats_addr, action_addr) = crate::world::game_hooks::with_world_mut(|w| {
        let mut sources = crate::units::script::UnitScripts::default();
        let name = b"unit view idle";
        sources.insert(name, vec![]).unwrap();
        let mut class = UnitClass::new();
        class.links.mAIScript = sources.prepare(name).unwrap().install(w, name);
        (w.register_upgrade(stats) as usize, crate::units::script::class_action(w, &class, 5000) as usize)
    });
    f.stats = stats_addr as u64;
    let tree_addr = f.tree_addr;
    crate::world::game_hooks::with_world_mut(|w| {
        let tree = w.units_mut().get_mut(tree_id).unwrap();
        tree.rts.mObjectKind.mValue = 1;
        tree.rts.mUnitID = 0x0100_0001;
        tree.rts.mTileX = 0;
        tree.rts.mTileY = 0;
        tree.rts.mIsValid = true;
        tree.rts.mNext = Some(soldier_id);
        tree.rts.mPlayer = crate::ids::PlayerId::new(1);
        tree.rts.mTile = Some(crate::ids::TilePos::new(0, 0));
        tree.unit.mHitPoints = 40;
        tree.unit.mResourceAmount = 300;
        tree.unit.mResourceType = 2;
        tree.hidden_flags.store(0x10, std::sync::atomic::Ordering::Relaxed);
        let soldier = w.units_mut().get_mut(soldier_id).unwrap();
        soldier.rts.mObjectKind.mValue = 2;
        soldier.rts.mUnitID = 0x0100_0002;
        soldier.rts.mTileX = 1;
        soldier.rts.mTileY = 1;
        soldier.rts.mIsValid = true;
        soldier.rts.mPlayer = crate::ids::PlayerId::new(1);
        soldier.rts.mTile = Some(crate::ids::TilePos::new(1, 1));
        soldier.unit.mHitPoints = 90;
        soldier.unit.mUnitClass = Some(crate::ids::ClassId::new(0));
        soldier.unit.mStats = crate::ids::StatsHandle::from_raw(stats_addr);
        soldier.unit.mComplexUnit = Some(soldier_id);
        soldier.complex.mHeight = 1.5;
        soldier.complex.mSight = 8.0;
        soldier.complex.mFacing = 3;
        soldier.complex.mExperience = 7;
        soldier.complex.mPower = -2;
        soldier.physical_model.location.m[0][3] = 10.0;
        soldier.physical_model.location.m[1][3] = 20.0;
        soldier.physical_model.location.m[2][3] = 30.0;
        soldier.complex.mCommand = crate::ids::ActionHandle::from_raw(action_addr);
        soldier.complex.mGoalState = f.goal;
        soldier.complex.mContainer = Some(crate::ids::UnitId::from_parts(1, 1));
        soldier.complex.mBuildQueue = vec![
            crate::world::unit_fields::EeUnitsProductionEntry { mTechnology: 40, mFlag: 1 },
            crate::world::unit_fields::EeUnitsProductionEntry { mTechnology: 41, mFlag: 0 },
        ];
        soldier.complex.mNextPart = Some(crate::ids::UnitId::from_parts(2, 1));
        soldier.complex.mCurrentResearch = 40;
        soldier.complex.mCargo = vec![Some(cargo_id), None];
        soldier.complex.mIsBuilt = crate::units::unit_load::loaded_built_flag(2, sim_world);
        let cargo = w.units_mut().get_mut(cargo_id).unwrap();
        cargo.rts.mObjectKind.mValue = 2;
        cargo.rts.mUnitID = 0x0100_0003;
        cargo.unit.mComplexUnit = Some(cargo_id);
    });
    // keep f.player populated for direct FakePlayer checks
    f.player.head.rts.mPlayerID = 1;
    f.player.head.rts.mSlot = 0xff;
    f.player.head.rts.mSeesAll = true;
    f.player.head.objects.mColor = ee_base::math::types::GeColor { red: 0.25, green: 0.5, blue: 0.75 };
    f.player.head.saved.mEnemies[2] = 1;
    f.player.head.saved.mResourceCaps[3] = 500;
    f.player.head.fields.mTributeFee = 0.4;
    f.player.head.objects.mSelectedGroup = Some(crate::ids::GroupId::from_parts(0x77, 1));
    f.player.head.objects.mViewedUnit = crate::units::player_objects::RtsUnitHandle::from_raw(0x55);
    f.player.head.objects.mSelectedViewedUnit = crate::units::player_objects::RtsUnitHandle::from_raw(0x66);
    f.player.head.objects.mFirstUnit = crate::units::player_objects::UnitPtrHandle::from_raw(tree_addr);
    // the world: slot 1 and the map
    f.world.rts.mPlayers[1] = f.player_addr;
    f.world.rts.mMap = f.map_addr;
    f.world.rts.mNumPlayers = 2;
    f.world.fields.mCurrentPlayer = 1;
    f.world.rts.mGameSpeed = 1.5;
    f.world.rts.mPopulationLimit = 800;
    f.world.fields.mNumberOfWondersToWin = 1;
    f.world.fields.mVictoryEnabled = true;
    f.world.fields.mCheatsEnabled = true;
    f.world.fields.mUsingCarbon = true;
    f
}

#[test]
fn published_influence_is_replaced_without_reusing_other_sessions() {
    let mut header = FakeWorld::default();
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.mSize = 18;
    header.rts.mMap = world.install_map(map) as usize;
    header.rts.mNumPlayers = 2;
    world.published_rts = Some(WorldView::fixture(&header).fixture_records());
    world.create_influence_table();
    let table = world.live_influence.as_mut().unwrap();
    assert_eq!((table.players(), table.region_size()), (2, 9));
    table.add(1, 17, 1, 3);
    assert_eq!(table.value(1, 0, 0), 17);
    world.create_influence_table();
    assert_eq!(world.live_influence.as_ref().unwrap().value(1, 0, 0), 0);
    world.clear_influence_table();
    assert!(world.live_influence.is_none());
}

#[test]
fn tokens_resolve_matching_unit_keys_in_their_own_arenas() {
    let session = |saved| {
        let mut world = crate::World::new();
        world.skip_handles(saved);
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mUnitID = saved;
        let (id, handle) = world.units_mut().insert(unit, true);
        (crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world)), id, handle)
    };
    let (first, id, handle) = session(101);
    let (second, other_id, other_handle) = session(202);
    assert_eq!(id, other_id);
    let a = WorldRead::unpublished_for(&first);
    let b = WorldRead::unpublished_for(&second);
    assert_eq!(a.with_unit(id, |u| u.id()).unwrap(), 101);
    assert_eq!(b.with_unit(id, |u| u.id()).unwrap(), 202);
    assert!(a.with_unit(other_handle, |_| ()).is_none());
    assert!(b.with_unit(handle, |_| ()).is_none());
}

#[test]
fn reading_handles_and_following_links_does_not_require_a_published_world() {
    let sim_world = &mut crate::World::new();
    let f = fixture(sim_world);
    let published = read_token();
    assert!(published.view().is_none());
    let handle = published.with_unit(f.soldier_id, |u| u.handle()).unwrap();
    drop(published);
    super::view::RecordRead::scope_for(&crate::units::atc::Fixture, |records| {
        records
            .with_unit(handle, |soldier| {
                assert_eq!(soldier.id(), 0x0100_0002);
                assert_eq!(soldier.cargo(0).unwrap().id(), 0x0100_0003);
                assert_eq!(soldier.class().unwrap().category(), 6);
            })
            .unwrap();
    });
}

#[test]
fn overlapping_reads_can_end_in_either_order() {
    let sim_world = &mut crate::World::new();
    let f = fixture(sim_world);
    crate::world::game_hooks::with_world(|arena| {
        let first = WorldRead::borrowed(arena);
        let second = WorldRead::borrowed(arena);
        let soldier = UnitView::from_world_key(second.arena().unwrap(), f.soldier_id).unwrap();
        drop(first);
        assert_eq!(soldier.hit_points(), 90);
        {
            let nested = WorldRead::borrowed(arena);
            assert!(UnitView::from_world_key(nested.arena().unwrap(), f.tree_id).is_some());
        }
        assert_eq!(soldier.id(), 0x0100_0002);
    });
}

#[test]
fn a_unit_view_reads_its_records_and_pointer_members() {
    let sim_world = &mut crate::World::new();
    let f = fixture(sim_world);
    crate::world::game_hooks::with_world(|arena| {
        let t = WorldRead::borrowed(arena);
        let s = UnitView::from_world_key(t.arena().unwrap(), f.soldier_id).unwrap();
        assert!(s.is_unit() && s.is_complex());
        assert_eq!((s.id(), s.tile_xy(), s.valid(), s.hit_points()), (0x0100_0002, (1, 1), true, 90));
        assert!(s.is_built(), "the byte 2 is true");
        assert_eq!((s.height(), s.sight(), s.facing(), s.experience(), s.power()), (1.5, 8.0, 3, 7, -2));
        assert_eq!(s.location(), [10.0, 20.0, 30.0]);
        assert_eq!((s.command_type(), s.goal(), s.active_goal()), (5000, Some((11, 0x1234)), None));
        assert_eq!(s.complex_unit().map(|u| u.handle()), Some(s.handle()));
        assert_eq!(s.container_id(), Some(crate::ids::UnitId::from_parts(1, 1)));
        assert_eq!(
            (s.cargo_len(), s.cargo(0).map(|u| u.id()), s.cargo_handle(1), s.cargo_handle(2)),
            (2, Some(0x0100_0003), 0, 0)
        );
        let c = s.class().unwrap();
        assert_eq!((c.category(), c.unit_type(), c.family(), c.range(), c.unload_range()), (6, 0x2e7, 9, 4.5, 2.0));
        assert_eq!(
            (s.build_queue_len(), s.build_queue_technology(1), s.build_queue_technology(2)),
            (2, Some(41), None)
        );
        assert_eq!(
            (s.previous_part_id(), s.next_part_id(), s.current_research()),
            (None, Some(crate::ids::UnitId::from_parts(2, 1)), 40)
        );
        assert_eq!((c.technology(), c.wall(), c.tree(), c.vital()), (12, true, false, false));
        let st = s.stats().unwrap();
        assert_eq!((st.range(), st.scale(), st.max_hit_points()), (5.5, 1.25, 150));
        assert_eq!(s.player().map(|p| p.id()), Some(1));
        assert_eq!(s.tile().map(|t| t.terrain_type()), Some(3));
        // a record member through the record accessor
        let flags: u32 = s.complex().get().mFacing;
        assert_eq!(flags, 3);
        // an EEUnit: no class, its plain members
        let tree = UnitView::from_world_key(t.arena().unwrap(), f.tree_id).unwrap();
        assert!(tree.is_unit() && !tree.is_complex());
        assert_eq!((tree.resource_amount(), tree.resource_type(), tree.hidden_flags()), (300, 2, 0x10));
        assert!(tree.class().is_none() && tree.stats().is_none() && tree.complex_unit().is_none());
        // SAFETY: none
        assert!({ UnitView::from_world_key(t.arena().unwrap(), 0) }.is_none());
        // the class and stats views of their own handles
        // SAFETY: the fixture's
        assert_eq!(
            { ClassView::from_world_handle(arena, crate::ids::UnitClassHandle::from_raw(f.class_addr)) }
                .map(|c| c.family()),
            Some(9)
        );
    });
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "not a unit")]
fn debug_builds_refuse_an_object_of_no_unit_kind() {
    let mut w = crate::World::new();
    let mut u = Box::new(Unit::new(true));
    u.rts.mObjectKind.mValue = 7;
    let (id, _) = w.units_mut().insert(u, true);
    let _ = UnitView::from_world_id(&w, id);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "an EEComplexUnit member")]
fn debug_builds_refuse_a_complex_member_of_an_eeunit() {
    let mut w = crate::World::new();
    let mut u = Box::new(Unit::new(false));
    u.rts.mObjectKind.mValue = 1;
    let (id, _) = w.units_mut().insert(u, true);
    let tree = UnitView::from_world_id(&w, id).unwrap();
    let _ = tree.height();
}

#[test]
fn player_scan_distinguishes_published_slots_from_the_installed_roster() {
    let sim_world = &mut crate::World::new();
    use super::view::{PlayerSlots, PlayerUnitScan};

    #[derive(Default)]
    struct Scan(Vec<(usize, Vec<u32>)>);
    impl PlayerUnitScan for Scan {
        fn player<'a>(&mut self, _: &'a crate::World, slot: usize, units: impl Iterator<Item = UnitView<'a>>) {
            self.0.push((slot, units.map(|u| u.id()).collect()));
        }
    }

    let mut f = fixture(sim_world);
    f.world.rts.mPlayers.swap(0, 1);
    let world = WorldView::fixture(&f.world);
    crate::world::game_hooks::with_world(|arena| {
        let run = |slots: PlayerSlots, first| {
            let mut scan = Scan::default();
            assert!(slots.scan_in(arena, Some(&world), first, &mut scan));
            scan.0
        };
        assert_eq!(run(PlayerSlots::Published, 0), [(0, vec![0x0100_0001, 0x0100_0002])]);
        assert!(run(PlayerSlots::Published, 1).is_empty());
        assert_eq!(run(PlayerSlots::Installed, 1), [(1, vec![0x0100_0001, 0x0100_0002])]);
        let mut all = Scan::default();
        assert!(PlayerSlots::AllInstalled.scan_in(arena, None, 1, &mut all));
        assert_eq!(all.0, [(1, vec![0x0100_0001, 0x0100_0002])]);
    });
}

#[test]
fn players_world_map_and_tiles() {
    let sim_world = &mut crate::World::new();
    let f = fixture(sim_world);
    crate::world::game_hooks::with_world(|arena| {
        let w = WorldView::fixture(&f.world).in_arena(arena);
        assert_eq!((w.num_players(), w.current_player_index()), (2, 1));
        assert!(w.player(0).is_none() && w.player(17).is_none());
        assert_eq!((w.game_speed(), w.population_limit(), w.wonders_to_win()), (1.5, 800, 1));
        assert_eq!(*w.game_options().get(), f.world.options);
        let flags = [
            w.victory_enabled(),
            w.game_screen_active(),
            w.loading_saved_game(),
            w.cheats_enabled(),
            w.in_cinematic(),
            w.user_paused(),
            w.using_carbon(),
        ];
        assert_eq!(flags, [true, false, false, true, false, false, true]);
        let p = w.current_player().unwrap();
        assert_eq!((p.id(), p.slot(), p.sees_all(), p.observer()), (1, 0xff, true, false));
        assert_eq!(
            (p.color(), p.selected_group_handle(), p.enemy(2), p.enemy(3), p.enemy(99)),
            ([0.25, 0.5, 0.75], crate::ids::GroupId::from_parts(0x77, 1).to_raw(), 1, 0, 0)
        );
        assert_eq!((p.viewed_unit_handle(), p.selected_viewed_unit_handle()), (0x55, 0x66));
        let ids: Vec<u32> = {
            let world = arena;
            let ids = p.units_in(world).map(|u| u.id()).collect();
            assert!(p.units_in(world).nth(1).unwrap().class().is_some());
            ids
        };
        assert_eq!(ids, [0x0100_0001, 0x0100_0002]);
        assert_eq!(player_view(&f.player).id(), 1);
        let m = w.map().unwrap();
        assert_eq!((m.size(), m.player_count(), m.visibility_words()), (2, 3, 2));
        assert!(m.tile(1, 0).is_none() && m.tile(2, 0).is_none() && m.tile(-1, 0).is_none() && m.tile(0, 2).is_none());
        let t0 = m.tile(0, 0).unwrap();
        assert_eq!((t0.terrain_type(), t0.height(), t0.ai_value()), (1, 0.0, -3));
        // the players' counts, two to a word, masked to a byte as GetVisibility does
        assert_eq!((t0.visibility(0), t0.visibility(1), t0.visibility(2), t0.visibility(3)), (2, 2, 0xff, 0));
        let on_tile: Vec<Option<u32>> = t0.units_in(arena).map(|u| u.map(|u| u.id())).collect();
        assert_eq!(on_tile, [Some(0x0100_0001), None]);
        assert_eq!(m.tile(1, 1).unwrap().units_in(arena).count(), 0);
        // SAFETY: the fixture's
        assert_eq!({ TileView::from_world_handle(arena, f.tile_array[3] as u64) }.map(|t| t.terrain_type()), Some(3));
        // SAFETY: as above
        assert_eq!({ MapView::from_world_handle(arena, f.map_addr as u64) }.map(|m| m.size()), Some(2));
    });
}

/// FNV-1a 64 of the words, little-endian.
fn fold(words: &[u32]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for w in words {
        for b in w.to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

#[test]
fn the_check_digests_the_cpp_list_in_its_order() {
    let sim_world = &mut crate::World::new();
    // an empty world: the counts, the 17 empty slots, no map
    let w0 = Box::<FakeWorld>::default();
    let d = digest(&crate::World::new(), &WorldView::fixture(&w0));
    let mut want = vec![0u32, 0];
    want.extend([0u32; 17]);
    want.push(0);
    assert_eq!(d, EeWorldViewDigest { players: 0, units: 0, tiles: 0, digest: fold(&want) });

    // the fixture, word by word as EEWorldViewCheck.cpp lists them
    let f = fixture(sim_world);
    let d = crate::world::game_hooks::with_world(|world| digest(world, &WorldView::fixture(&f.world)));
    let b = |v: f32| v.to_bits();
    let mut w: Vec<u32> = vec![2, 1, 0, 1];
    // the player
    w.extend([1, 0, 0, 0xff, 1, 0, 0, b(0.25), b(0.5), b(0.75), 1]);
    w.extend([0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    w.extend([0, 0, 0, 500, 0, 0, 0, 0, 0, 0, 0, b(0.4), 0, 0]);
    // the tree: RTSUnit, then EEUnit (no class, no stats, no complex unit)
    w.extend([0x0100_0001, 0, 0, 1, 0, 0, 1, 1, 1, 1]);
    w.extend([2, 40, 300, 0x10, 0xffff_ffff, 0xffff_ffff, 0]);
    // the soldier
    w.extend([0x0100_0002, 1, 1, 1, 0, 0, 2, 1, 3, 1]);
    w.extend([0, 90, 0, 0, 6, 0x2e7, 9, b(4.5), b(5.5), b(1.25), 150, 1]);
    w.extend([b(1.5), b(8.0), 3, 1, 0, 0, 7, 0, (-2i32) as u32, b(10.0), b(20.0), b(30.0), 5000, 11, 0x1234]);
    w.extend([0xffff_ffff, 2, 0x0100_0003, 0]);
    w.push(2);
    // 16 empty slots, the map
    w.extend([0u32; 15]);
    w.push(1);
    w.extend([2, 3, 7, 8, 0x40]);
    // (0, 0): terrain 1, its two words, the tree and an empty node
    w.extend([1, 1, b(0.0), (-3i32) as u32, 0x0002_0102, 0xff, 0x0100_0001, 0, 2]);
    // (1, 0) missing; (0, 1) and (1, 1)
    w.push(0);
    w.extend([1, 2, b(0.5), (-2i32) as u32, 0, 0, 0]);
    w.extend([1, 3, b(1.0), (-1i32) as u32, 0, 0, 0]);
    assert_eq!(d, EeWorldViewDigest { players: 1, units: 2, tiles: 3, digest: fold(&w) });
}

#[test]
fn a_unit_by_id_is_the_stores_object() {
    let sim_world = &mut crate::World::new();
    let f = fixture(sim_world);
    let id = 0x7e00_0001;
    let object = f.soldier_addr as u64;
    crate::world::game_hooks::with_world_mut(|world| {
        let unit = world.units().id_of_handle(object).unwrap();
        world.insert_listing(id, crate::units::store::Listing { unit, object, owner: 0, player: 0 });
    });
    let t = read_token();
    assert_eq!(t.with_unit(crate::ids::SavedUnitId::new(id), |u| u.handle()), Some(object));
    assert!(t.with_unit(crate::ids::SavedUnitId::new(id + 1), |_| ()).is_none());
    // Simulate a disagreement between the saved index and the plain-state
    // store, then an absent index and finally a stale store entry.
    let saved = crate::ids::SavedUnitId::new(id);
    crate::world::game_hooks::with_world_mut(|w| w.units_mut().register_saved_id(saved, f.tree_id));
    assert_eq!(t.with_unit(crate::ids::SavedUnitId::new(id), |u| u.handle()), Some(f.tree_addr as u64));
    crate::world::game_hooks::with_world_mut(|w| w.units_mut().unregister_saved_id(saved, f.tree_id));
    assert_eq!(t.with_unit(crate::ids::SavedUnitId::new(id), |u| u.handle()), Some(object));
    crate::world::game_hooks::with_world_mut(|w| w.units_mut().remove(f.soldier_id));
    assert!(t.with_unit(crate::ids::SavedUnitId::new(id), |_| ()).is_none());
    crate::world::game_hooks::with_world_mut(|world| world.unit_store.clear());
}

#[test]
fn unit_view_reads_arena_unit_by_id_saved_id_and_dying_h6() {
    use crate::ids::SavedUnitId;
    use crate::world::unit::{Unit, UnitLife};

    let mut world = crate::World::new();
    let saved = SavedUnitId::new(0x7d00_0042);
    let (uid, handle) = {
        let units = world.units_mut();
        let mut u = Box::new(Unit::new(true));
        u.rts.mUnitID = saved.raw();
        u.rts.mObjectKind.mValue = 2;
        u.unit.mHitPoints = 120;
        u.physical_model.scale = 1.5;
        u.physical_model.frame = 7;
        u.physical_model.location.m[0][3] = 10.0;
        u.physical_model.location.m[1][3] = 20.0;
        u.physical_model.location.m[2][3] = 3.0;
        u.add_contact_head(0x5000);
        u.push_owned_goal_queue(Box::default());
        let (id, h) = units.insert(u, true);
        units.register_saved_id(saved, id);
        (id, h)
    };

    let v = UnitView::from_world_id(&world, uid).expect("arena unit visible by UnitId");
    assert_eq!(v.unit_id(), Some(uid));
    assert_eq!(v.handle(), handle);
    assert_eq!(v.id(), saved.raw());
    assert_eq!(v.hit_points(), 120);
    assert_eq!(v.life_in(&world), Some(UnitLife::Live));
    assert_eq!(v.model_scale_in(&world), 1.5);
    assert_eq!(v.model_frame_in(&world), 7);
    assert_eq!(v.location_in(&world), [10.0, 20.0, 3.0]);
    assert_eq!(v.contacts_in(&world), (1, vec![0x5000]));
    assert_eq!(v.goal_queue_count_in(&world), 1);

    // SavedUnitId lookup resolves directly to the arena unit.
    let by_saved = UnitView::from_world_saved_id(&world, saved.raw()).expect("arena unit visible by SavedUnitId");
    assert_eq!(by_saved.unit_id(), Some(uid));

    // H6: Dying unit stays readable while holders > 0.
    assert!(world.units_mut().mark_dying(uid));
    let dying = UnitView::from_world_id(&world, uid).expect("dying unit remains readable while held");
    assert_eq!(dying.life_in(&world), Some(UnitLife::Dying));

    world.units_mut().remove(uid);
    assert!(UnitView::from_world_id(&world, uid).is_none());
    assert!(UnitView::from_world_saved_id(&world, saved.raw()).is_none());
}

#[test]
fn the_world_by_address_the_class_table_and_the_lane_s_members() {
    let mut w = Box::<FakeWorld>::default();
    w.fields.mTeamsLocked = true;
    w.rts.mNumPlayers = 3;
    let mut p = Box::<FakePlayer>::default();
    p.head.objects.mComputerPlayer = crate::units::player_objects::ComputerPlayerHandle::from_raw(0x1234);
    let mut arena = crate::World::new();
    w.rts.mPlayers[1] = arena.register_unplaced_player(Box::new(p.head)) as usize;
    let (classes_guard, classes) =
        crate::world::unit_class::install_test_classes(vec![Some(UnitClass::new()), None, Some(UnitClass::new())]);
    let world = WorldView::fixture(&w).in_arena(&arena);
    assert_eq!(world.handle(), FAKE_HEADER as u64);
    assert_eq!(world.num_players(), 3);
    assert!(world.teams_locked());
    assert!(world.player(1).unwrap().has_computer_player());
    crate::world::game_hooks::with_world(|arena| {
        let table = arena.unit_classes();
        assert_eq!(table.len(), 3);
        assert_eq!(table.handle_at(0), classes[0]);
        assert!(table.at(1).is_none());
        assert_eq!(table.handle_at(2), classes[2]);
        assert!(table.at(3).is_none());
    });
    // no registered table: an empty one
    drop(classes_guard);
    let (_empty_guard, _) = crate::world::unit_class::install_test_classes(Vec::new());
    crate::world::game_hooks::with_world(|arena| assert!(arena.unit_classes().is_empty()));
}

/// The HUD's reads (the UI thread lane): a selected group's units in place, the stats' own class and button.
#[test]
fn group_and_stats_links() {
    let (g, empty) = crate::world::game_hooks::with_world_mut(|w| {
        (crate::units::group_obj::detached(w, &[0x1000, 0x2000]), crate::units::group_obj::detached(w, &[]))
    });
    let mut p = Box::<FakePlayer>::default();
    p.head.objects.mSelectedGroup = Some(g);
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(0);
    let class = world.unit_classes_mut().insert(id, UnitClass::new());
    let mut s = UnitClassUpgrade::new(Some(id));
    s.links.mButton = crate::world::unit_class_fields::ButtonHandle::from_raw(0x7700);
    let t = read_token();
    let player = player_view(&p);
    let group = player.selected_group(&t).unwrap();
    assert_eq!(group.handle(), g.to_raw());
    assert_eq!(group.len(), 2);
    assert!(!group.is_empty());
    assert_eq!(group.first_unit_handle(), 0x1000);
    assert_eq!(group.unit_handle(1), 0x2000);
    assert_eq!(group.unit_handle(2), 0);
    assert!(group.contains(0x2000) && !group.contains(0x3000));
    let group = GroupView::of(&t, empty.to_raw()).unwrap();
    assert!(group.is_empty());
    assert_eq!(group.first_unit_handle(), 0);
    let stats = super::view::StatsView::from_upgrade(&s);
    let owner = stats.upgrade().class_id().unwrap();
    assert_eq!(owner, id);
    assert_eq!(ClassView::from_world(&world, owner).unwrap().handle(), class);
    assert_eq!(stats.button_handle(), 0x7700);
    p.head.objects.mSelectedGroup = None;
    assert!(player_view(&p).selected_group(&t).is_none());
    crate::world::game_hooks::with_world_mut(|w| {
        crate::units::group_obj::free_detached(w, g);
        crate::units::group_obj::free_detached(w, empty);
    });
}

#[test]
fn typed_from_world_views_and_no_raw_unit_fallback() {
    let mut world = crate::World::new();
    let cid = crate::ids::ClassId::new(12);
    let mut cls = UnitClass::new();
    cls.fields.mFamily = 7;
    let cls_handle = world.unit_classes_mut().insert(cid, cls);

    let pid = crate::ids::PlayerId::new(2).unwrap();
    let mut pl = Box::new(crate::world::player::Player::new());
    pl.rts.mPlayerID = 2;
    world.set_player(pid, pl);
    let pl_handle = world.player_handle(pid);

    let mut map = Box::new(crate::world::map::Map::new(1.0));
    map.rts.mSize = 2;
    world.name_map(&mut map);
    map.reserve_tiles(1);
    map.reset_grid(4);
    let pos = crate::ids::TilePos::new(1, 1);
    let (tile_idx, tile_handle) = map.take_next_tile(0.0).unwrap();
    map.set_grid_slot(1, 1, Some(tile_idx));
    map.tile_by_array_index_mut(tile_idx as usize).unwrap().set_terrain_type(5);
    let map_handle = world.install_map(map);

    let mut u = Box::new(Unit::new(true));
    u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    u.rts.mPlayer = Some(pid);
    u.rts.mTile = Some(pos);
    u.unit.mUnitClass = Some(cid);
    let (uid, uh) = world.units_mut().insert(u, false);

    let mut next = Box::new(Unit::new(true));
    next.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    next.unit.mUnitClass = Some(cid);
    let (next_id, next_handle) = world.units_mut().insert(next, false);
    world.units_mut().get_mut(uid).unwrap().rts.mNext = Some(next_id);

    // Typed &World constructors succeed without WorldRead.
    let uv = UnitView::from_world_id(&world, uid).expect("unit by id");
    assert_eq!(UnitView::from_world_handle(&world, uh).map(|v| v.handle()), Some(uh));
    assert_eq!(ClassView::from_world(&world, cid).map(|c| c.family()), Some(7));
    assert_eq!(ClassView::from_world_handle(&world, cls_handle).map(|c| c.family()), Some(7));
    assert_eq!(PlayerView::from_world(&world, pid).map(|p| p.id()), Some(2));
    assert_eq!(PlayerView::from_world_handle(&world, pl_handle).map(|p| p.id()), Some(2));
    assert_eq!(MapView::from_world(&world).map(|m| m.size()), Some(2));
    assert_eq!(MapView::from_world_handle(&world, map_handle).map(|m| m.size()), Some(2));
    assert_eq!(TileView::from_world(&world, pos).map(|t| t.terrain_type()), Some(5));
    assert_eq!(TileView::from_world_handle(&world, tile_handle).map(|t| t.terrain_type()), Some(5));
    // Follow links across multiple hops with no global world installed.
    assert_eq!(uv.next().map(|u| u.handle()), Some(next_handle));
    assert_eq!(uv.next_in(&world).and_then(|u| u.class()).map(|c| c.family()), Some(7));
    // Generations can coincide in different worlds. The linked view belongs to the first arena.
    let mut other = crate::World::new();
    other.units_mut().insert(Box::new(Unit::new(true)), false);
    let (same_id, _) = other.units_mut().insert(Box::new(Unit::new(true)), false);
    assert_eq!(same_id, next_id);
    assert!(uv.next_in(&other).is_none());
    assert_eq!(uv.next().and_then(|u| u.class()).map(|c| c.family()), Some(7));
    assert_eq!(uv.player().map(|p| p.id()), Some(2));
    assert_eq!(uv.tile().map(|t| t.terrain_type()), Some(5));
    assert_eq!(uv.class_in(&world).map(|c| c.family()), Some(7));
    assert_eq!(uv.player_in(&world).map(|p| p.id()), Some(2));
    assert_eq!(uv.tile_in(&world).map(|t| t.terrain_type()), Some(5));

    // A unit outside the arena is never dereferenced by with_unit / from_world_handle.
    other.skip_handles(9);
    let orphan_handle = other.units_mut().name(&mut Unit::new(true));
    let t = read_token();
    assert!(t.with_unit(orphan_handle, |_| ()).is_none());
    assert!(UnitView::from_world_handle(&world, orphan_handle).is_none());
    assert!(ClassView::from_world_handle(&world, Some(crate::ids::UnitClassHandle::fixture(0xdead_beef))).is_none());
    assert!(PlayerView::from_world_handle(&world, crate::ids::PlayerHandle::fixture(0xdead_beef)).is_none());
    assert!(TileView::from_world_handle(&world, 0xdead_beef).is_none());
    assert!(MapView::from_world_handle(&world, 0xdead_beef).is_none());
}

#[test]
fn bucket_cast_checks_the_entry_not_its_complex_link_or_allocation() {
    use crate::units::{kinds, player_units::UnitQuery};
    let mut record = FakeWorld::default();
    let mut owner = crate::World::new();
    let id = 0x0100_0007;
    let (part, handle) = owner.units_mut().insert(Box::new(Unit::new(true)), false);
    let (root, _) = owner.units_mut().insert(Box::new(Unit::new(true)), false);
    let u = owner.units_mut().get_mut(part).unwrap();
    u.rts.mUnitID = id;
    u.rts.mObjectKind.mValue = kinds::EE_OBJECT_UNIT;
    u.unit.mComplexUnit = Some(root);
    let mut player = Box::new(crate::world::Player::new());
    player.buckets[7].first = handle as usize;
    player.buckets[7].count = 1;
    record.rts.mPlayers[1] = owner.register_unplaced_player(player) as usize;
    record.rts.mNumPlayers = 2;
    owner.published_rts = Some(WorldView::fixture(&record).fixture_records());

    assert_eq!(UnitQuery::WorldId(id).resolve(&owner), Some(handle));
    assert_eq!(super::unit::UnitKey::PlayerBucket(id).resolve(&owner).unwrap().0, part);
    assert_eq!(UnitQuery::WorldComplex(id).resolve(&owner), None);
    owner.units_mut().get_mut(part).unwrap().rts.mObjectKind.mValue = kinds::EE_OBJECT_COMPLEX_UNIT;
    assert_eq!(UnitQuery::WorldComplex(id).resolve(&owner), Some(handle));
    assert_eq!(UnitQuery::WorldComplex(id + 128).resolve(&owner), None);
}

#[test]
fn rts_binding_survives_game_clear_and_stays_with_its_owner() {
    let mut record = FakeWorld::default();
    record.rts.mNumPlayers = 7;
    record.fields.mCurrentPlayer = 4;
    record.options.mVariant = 3;
    record.options.mIsScenarioGame = true;
    let mut owner = crate::World::new();
    let standalone = crate::World::new();
    owner.published_rts = Some(WorldView::fixture(&record).fixture_records());
    let view = WorldView::from_world(&owner).unwrap();
    let identity = view.handle();
    assert_ne!(identity, 0);
    assert_eq!(view.num_players(), 7);
    assert_eq!(view.current_player_index(), 4);
    assert!(view.game_options().get().mIsScenarioGame);
    assert!(!view.lobby_options().get().mIsScenarioGame);
    assert!(WorldView::from_world(&standalone).is_none());
    assert_eq!(super::view::game_variant_id(&owner), 3);
    assert_eq!(super::view::game_variant_id(&standalone), 0);
    owner.clear();
    assert_eq!(WorldView::from_world(&owner).unwrap().handle(), identity);
    assert!(read_token().view().is_none());
}

#[test]
fn shared_data_uses_each_worlds_selected_variant() {
    use ee_data::tables::{EeDataGameVariantFields, SimulationData};
    let mut record = FakeWorld::default();
    record.options.mVariant = 1;
    let mut game = crate::World::new();
    game.published_rts = Some(WorldView::fixture(&record).fixture_records());
    let mut standalone = crate::World::new();
    let mut data = SimulationData::default();
    data.variants.push(EeDataGameVariantFields { mWorkTimeFactor: 1.0, ..Default::default() });
    data.variants.push(EeDataGameVariantFields { mWorkTimeFactor: 2.0, ..Default::default() });
    let data = std::sync::Arc::new(data);
    game.install_data(data.clone());
    standalone.install_data(data);
    assert_eq!(super::view::game_variant(&game).unwrap().mWorkTimeFactor, 2.0);
    assert_eq!(super::view::game_variant(&standalone).unwrap().mWorkTimeFactor, 1.0);
    standalone.set_game_variant(1);
    assert_eq!(super::view::game_variant(&standalone).unwrap().mWorkTimeFactor, 2.0);
    standalone.clear();
    assert_eq!(super::view::game_variant(&standalone).unwrap().mWorkTimeFactor, 1.0);
    assert_eq!(super::view::game_variant(&game).unwrap().mWorkTimeFactor, 2.0);
}

#[test]
fn published_variant_zero_overrides_an_installed_nonzero_selection() {
    let record = FakeWorld::default();
    let mut world = crate::World::new();
    world.set_game_variant(2);
    assert_eq!(super::view::game_variant_id(&world), 2);
    world.standalone_options =
        Some(crate::app::options_fields::EeAppOptionsFields { mVariant: 4, ..Default::default() });
    assert_eq!(super::view::game_variant_id(&world), 4);
    world.published_rts = Some(WorldView::fixture(&record).fixture_records());
    assert_eq!(super::view::game_variant_id(&world), 0);
    world.set_game_variant(3);
    assert_eq!(super::view::game_variant_id(&world), 0);
    world.published_rts = None;
    assert_eq!(super::view::game_variant_id(&world), 3);
    world.clear();
    assert!(world.standalone_options.is_none());
    assert_eq!(super::view::game_variant_id(&world), 0);
}

#[test]
fn ai_reads_follow_the_staged_and_installed_player_across_owners() {
    let mut a = FakeWorld::default();
    a.rts.mNumPlayers = 3;
    let mut b = FakeWorld::default();
    b.rts.mNumPlayers = 8;
    let mut first = crate::World::new();
    let mut second = crate::World::new();
    first.published_rts = Some(WorldView::fixture(&a).fixture_records());
    second.published_rts = Some(WorldView::fixture(&b).fixture_records());
    let handle = first.register_unplaced_player(Box::new(crate::world::Player::new_computer()));
    let player = crate::ai::CpHandle::resolve(&first, handle).unwrap();
    assert_eq!(player.player_handle().raw_u64(), handle);
    assert!(crate::ai::CpHandle::resolve(&second, handle).is_none());
    assert!(crate::ai::CpHandle::resolve(&first, None).is_none());
    let plain = first.register_unplaced_player(Box::new(crate::world::Player::new()));
    assert!(crate::ai::CpHandle::resolve(&first, plain).is_none());
    let read = |world: &crate::World, cp: crate::ai::CpHandle| {
        use crate::cp::Selection;
        let seat = cp.select_in(world).map(|(player, _)| PlayerView::from_player(player));
        let publication = super::view::WorldPublication::for_player(seat);
        publication.read().view().map(|view| view.num_players())
    };
    assert_eq!(read(&first, player), Some(3));
    assert_eq!(read(&second, player), None);
    let slot = crate::ids::PlayerId::new(1).unwrap();
    first.stage_player(slot, handle as usize);
    assert_eq!(read(&first, player), Some(3));
    first.install_player_from_handle(slot, handle);
    assert_eq!(read(&first, player), Some(3));
    second.set_player(slot, first.take_player(slot).unwrap());
    assert_eq!(read(&second, player), Some(8));
    assert_eq!(read(&first, player), None);
    assert_eq!(read(&first, crate::ai::CpHandle(crate::ids::PlayerHandle::fixture(0xdead_beef))), None);
}

#[test]
fn simultaneous_world_views_keep_their_own_records_and_options() {
    let mut first = FakeWorld::default();
    first.rts.mNumPlayers = 4;
    first.options.mIsScenarioGame = true;
    let mut second = FakeWorld::default();
    second.rts.mNumPlayers = 2;
    second.lobby.mIsScenarioGame = true;
    let a = WorldView::fixture(&first);
    let b = WorldView::fixture(&second);
    assert_eq!((a.num_players(), b.num_players()), (4, 2));
    assert!(a.game_options().get().mIsScenarioGame);
    assert!(!b.game_options().get().mIsScenarioGame);
    assert!(!a.lobby_options().get().mIsScenarioGame);
    assert!(b.lobby_options().get().mIsScenarioGame);
    assert!(read_token().view().is_none());
}

#[test]
fn player_view_validates_staged_slots_before_install() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    world.stage_player(slot, crate::ids::PlayerHandle::fixture(1));
    assert!(PlayerView::from_slot_in(&world, slot).is_none());
    let addr = world.register_unplaced_player(Box::new(crate::world::player::Player::new()));
    world.stage_player(slot, addr as usize);
    assert!(PlayerView::from_world(&world, slot).is_none());
    assert_eq!(PlayerView::from_slot_in(&world, slot).unwrap().handle(), addr);
    world.install_player_from_handle(slot, addr);
    assert_eq!(PlayerView::from_slot_in(&world, slot).unwrap().handle(), addr);
}

#[test]
fn rebuilding_regions_uses_published_slots_and_reverse_herd_then_town_order() {
    use crate::astar::cm::EeAStarCmRecord;
    use crate::units::player_lists::PlayerList;
    let mut owner = crate::World::new();
    let mut record = FakeWorld::default();
    let (_, h1) = owner.areas_mut().alloc_herd(1);
    let (_, h2) = owner.areas_mut().alloc_herd(1);
    let (_, t1) = owner.towns_mut().alloc_town(None::<crate::ids::PlayerHandle>);
    let (_, t2) = owner.towns_mut().alloc_town(None::<crate::ids::PlayerHandle>);
    let (_, h3) = owner.areas_mut().alloc_herd(1);
    let mut first = Box::new(crate::world::Player::new());
    let lists = first.lists.get_or_insert_with(Default::default);
    lists[PlayerList::Herds] = vec![h1.raw_u64(), 0, h2.raw_u64()];
    lists[PlayerList::Towns] = vec![t1.raw_u64(), t2.raw_u64()];
    let mut second = Box::new(crate::world::Player::new());
    second.lists.get_or_insert_with(Default::default)[PlayerList::Herds] = vec![h3.raw_u64()];
    record.rts.mPlayers[2] = owner.register_unplaced_player(second) as usize;
    record.rts.mPlayers[0] = owner.register_unplaced_player(first) as usize;
    record.rts.mNumPlayers = 3;
    owner.published_rts = Some(WorldView::fixture(&record).fixture_records());
    let mut manager = EeAStarCmRecord::new();
    manager.last_serial = 50;
    assert!(manager.restore_loaded_in(&mut owner, &[0; 8]).is_none());
    manager.register_rebuilt_areas(&mut owner);
    assert_eq!(manager.last_serial, 55);
    assert_eq!(
        [51, 52, 53, 54, 55].map(|id| manager.tables().area(id)),
        [h2.into(), h1.into(), t2.into(), t1.into(), h3.into()].map(Some)
    );
}

#[test]
fn ai_checksum_follows_the_published_roster_of_the_supplied_arena() {
    let mut record = FakeWorld::default();
    let mut world = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.mPlayerID = 2;
    player.saved.mResourceCaps[2..7].copy_from_slice(&[0, 0, 0, 0, 5]);
    let handle = world.register_unplaced_player(player);
    record.rts.mNumPlayers = 2;
    record.rts.mPlayers[1] = world.player_by_handle(handle).unwrap().as_handle() as usize;
    assert_eq!(crate::ai::checksum(&world), 0);
    world.published_rts = Some(WorldView::fixture(&record).fixture_records());
    assert_eq!(crate::ai::checksum(&world), 15);
    assert_eq!(crate::ai::checksum(&crate::World::new()), 0);
}

#[test]
fn live_read_binds_once_and_rechecks_units_and_groups_in_the_bound_store() {
    use crate::world::game_hooks::{Access, GameWorld, WorldStore};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Selector {
        stores: [WorldStore; 2],
        selections: AtomicUsize,
    }
    impl GameWorld for Selector {
        fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
            let index = self.selections.fetch_add(1, Ordering::Relaxed);
            Access::Standalone(&self.stores[index])
        }
    }

    let owner = Selector { stores: Default::default(), selections: AtomicUsize::new(0) };
    let setup = |store: &WorldStore, saved| {
        store.update(|world| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mUnitID = saved;
            let (id, handle) = world.units_mut().insert(unit, true);
            let group = world.groups_mut().alloc(crate::world::Group { units: vec![handle], ..Default::default() });
            (id, handle, group.to_raw())
        })
    };
    let (id, first, group) = setup(&owner.stores[0], 100);
    let (other_id, second, other_group) = setup(&owner.stores[1], 200);
    assert_eq!((id, group), (other_id, other_group));

    let token = WorldRead::unpublished_for(&owner);
    let members = GroupView::of(&token, group).unwrap();
    assert_eq!(members.first_unit_handle(), first);
    assert_eq!(token.with_unit(id, |u| u.id()).unwrap(), 100);
    assert_eq!(owner.selections.load(Ordering::Relaxed), 1);
    super::view::RecordRead::scope_for(&owner, |records| {
        assert_eq!(records.with_unit(other_id, |u| u.id()).unwrap(), 200);
        assert_eq!(GroupView::of(records, group).unwrap().first_unit_handle(), second);
        assert!(members.contains(first));
    });
    owner.stores[0].update(|world| {
        world.groups_mut().remove_raw(group);
        world.units_mut().remove(id);
    });
    assert!(members.is_empty());
    assert!(token.with_unit(id, |_| ()).is_none());
    assert_eq!(owner.selections.load(Ordering::Relaxed), 2);
}

#[test]
#[should_panic(expected = "unit and group views require a world owner")]
fn a_timing_publication_exposes_settings_but_cannot_follow_arena_links() {
    let mut game = FakeWorld::default();
    game.rts.mNumPlayers = 2;
    let token = WorldRead::records_only(&WorldView::fixture(&game).fixture_records());
    assert_eq!(token.view().unwrap().num_players(), 2);
    let _ = token.with_unit(1_u64, |_| ());
}

#[test]
fn event_pump_can_resume_after_an_edit_or_unwind() {
    let store = crate::world::game_hooks::WorldStore::default();
    assert!(!store.borrowed_on_current_thread());
    store.inspect(|_| assert!(store.borrowed_on_current_thread()));
    assert!(!store.borrowed_on_current_thread());
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        store.update(|_| {
            assert!(store.borrowed_on_current_thread());
            panic!("abort the command");
        })
    }));
    assert!(result.is_err());
    assert!(!store.borrowed_on_current_thread());
}

#[test]
#[should_panic(expected = "nested World access on same thread")]
fn a_concrete_read_token_still_checks_each_leaf_borrow() {
    let store = crate::world::game_hooks::WorldStore::default();
    let game = FakeWorld::default();
    let token = WorldRead::from_store(&store, &WorldView::fixture(&game).fixture_records());
    store.inspect(|_| {
        let _ = token.with_unit(1_u64, |_| ());
    });
}

#[test]
fn installed_time_is_explicit_and_never_replaces_a_live_header() {
    let header = FakeWorld::default();
    let mut world = crate::World::new();
    world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
        mGameTime: 37_500,
        ..world.shared.clock.saved()
    });
    assert_eq!(world.game_time_ms(), 0);
    assert_eq!(world.simulation_time_ms(), 0);
    assert!(!world.standalone_match());
    world.publish_clock();
    assert_eq!(world.simulation_time_ms(), 37_500);
    assert_eq!(world.game_time_ms(), 0);
    assert!(!world.standalone_match());
    world.retire_clock();
    assert_eq!(world.simulation_time_ms(), 0);
    world.set_standalone_rate(4, 1.);
    assert_eq!(world.game_time_ms(), 37_500);
    assert!(world.standalone_match());
    world.published_rts = Some(WorldView::fixture(&header).fixture_records());
    assert!(!world.standalone_match());
    assert_eq!(world.simulation_time_ms(), 37_500);
    assert_eq!(world.game_time_ms(), 0);
    world.published_rts = None;
    world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
        mGameTime: 37_750,
        ..world.shared.clock.saved()
    });
    assert_eq!(world.game_time_ms(), 37_750);
}

#[test]
#[should_panic(expected = "Lua writes require an active script command")]
fn weak_lua_access_can_inspect_but_cannot_edit_its_store() {
    use crate::world::game_hooks::{GameWorld, WorldStore};
    use std::sync::Arc;

    let store = Arc::new(WorldStore::default());
    store.update(|world| world.set_ai_seed(91));
    let weak = Arc::downgrade(&store);
    let vm: &dyn GameWorld = &weak;
    assert_eq!(vm.inspect(|world| world.ai_game_seed), 91);
    vm.update(|world| world.set_ai_seed(11));
}

#[test]
fn a_script_command_draws_on_its_world_without_tick_authority() {
    use crate::world::game_hooks::{GameWorld, WorldStore};
    use std::sync::Arc;

    let store = Arc::new(WorldStore::default());
    let weak = Arc::downgrade(&store);
    let token = WorldRead::unpublished().publication().read_for_vm(&weak);
    let vm: &dyn GameWorld = &weak;
    let command = token.script_command(vm).unwrap();
    let owner: &dyn GameWorld = &command;
    assert!(owner.tick_session().is_none());
    let shared = store.shared();
    let mut expected = ee_base::random::LcgRandom::default();
    assert_eq!(owner.update(|world| owner.draw_after_delivery(&shared, world)), Some(expected.generate()));
    assert_eq!(store.inspect(|world| world.gameplay_seed()), expected.seed);
    owner.update(|w| w.set_ai_seed(73));
    assert_eq!(owner.inspect(|w| w.ai_game_seed), 73);
    drop(store);
    assert!(weak.upgrade().is_some());
    drop(command);
    assert!(weak.upgrade().is_none());
}

#[test]
#[should_panic(expected = "foreign Lua command owner")]
fn script_commands_reject_another_arenas_player_binding() {
    use crate::world::game_hooks::WorldStore;
    use std::sync::Arc;

    let original = Arc::new(WorldStore::default());
    let replacement = Arc::new(WorldStore::default());
    let token = WorldRead::unpublished().publication().read_for_vm(&Arc::downgrade(&original));
    let _command = token.script_command(&Arc::downgrade(&replacement));
}
