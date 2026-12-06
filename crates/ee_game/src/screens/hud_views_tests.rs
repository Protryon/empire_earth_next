//! The HUD's reads over fake objects laid out like the C++ classes (their offsets this test thread's layout,
//! `ee_sim`'s `test_layout` feature).

use std::mem::offset_of;

use ee_sim::world::layout::{self, EeWorldLayout};
use ee_sim::world::player_fields::EePlayerHead;
use ee_sim::world::unit::{Unit, UnitPhysicalModel};
use ee_sim::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsUnitFields};

use super::*;

type FakeClass = ee_sim::world::unit_class::UnitClass;
type FakeStats = ee_sim::world::unit_class_upgrade::UnitClassUpgrade;

#[repr(C)]
#[derive(Default)]
struct FakePlayer {
    /// the vtable pointer and the four record bases, as every `EEPlayer` starts
    head: EePlayerHead,
}

#[repr(C)]
#[derive(Default)]
struct FakeWorld {
    rts: ee_sim::records::EeRtsWorldFields,
    fields: ee_sim::records::EeWorldFields,
}

fn addr<T>(v: &T) -> usize {
    v as *const T as usize
}

fn fake_layout(world: usize) -> EeWorldLayout {
    let u = offset_of!(Unit, unit);
    let cx = offset_of!(Unit, complex);
    EeWorldLayout {
        size: std::mem::size_of::<EeWorldLayout>() as u64,
        unit_class_fields: offset_of!(FakeClass, fields) as u64,
        unit_class: (u + offset_of!(EeUnitsUnitFields, mUnitClass)) as u64,
        unit_complex_unit: (u + offset_of!(EeUnitsUnitFields, mComplexUnit)) as u64,
        unit_stats: (u + offset_of!(EeUnitsUnitFields, mStats)) as u64,
        complex_container: (cx + offset_of!(EeUnitsComplexUnitFields, mContainer)) as u64,
        complex_previous_part: (cx + offset_of!(EeUnitsComplexUnitFields, mPreviousPart)) as u64,
        complex_goal_state: (cx + offset_of!(EeUnitsComplexUnitFields, mGoalState)) as u64,
        complex_command: (cx + offset_of!(EeUnitsComplexUnitFields, mCommand)) as u64,
        action_type: 0,
        complex_location: (offset_of!(Unit, physical_model) + offset_of!(UnitPhysicalModel, location)) as u64,
        build_entry_stride: 2 * std::mem::size_of::<i32>() as u64,
        build_entry_technology: 0,
        rts_world_fields: offset_of!(FakeWorld, rts) as u64,
        world_fields: offset_of!(FakeWorld, fields) as u64,
        world_address: world as u64,
        ..Default::default()
    }
}

/// A two-unit selection of the local player (1): a land citizen (complex, on the map, cargo of one, a queue of two)
/// and an enemy's airport (player 2) without a complex unit.
#[test]
fn hud_reads_over_the_views() {
    let mut world = Box::<FakeWorld>::default();
    let mut me = Box::<FakePlayer>::default();
    let mut enemy = Box::<FakePlayer>::default();
    me.head.rts.mPlayerID = 1;
    enemy.head.rts.mPlayerID = 2;
    enemy.head.saved.mEnemies[1] = 1;
    me.head.saved.mResourceCaps = [0, 0, 10, 20, 30, 40, 50];
    me.head.saved.mGameResult = 3;
    world.rts.mPlayers[1] = addr(&*me) as *mut _;
    world.rts.mPlayers[2] = addr(&*enemy) as *mut _;
    world.fields.mCurrentPlayer = 1;
    world.fields.mInCinematic = true;
    let _layout = layout::with_test_layout(fake_layout(addr(&*world)));

    let mut citizen_class = FakeClass::new();
    citizen_class.fields.mCategory = CATEGORY_LAND_CITIZEN as u32;
    citizen_class.fields.mUnitType = 7;
    citizen_class.fields.mL294 = -5;
    citizen_class.fields.mCommands = [1, 2, 3, 4, 5, 6, 7, 8, 9];
    citizen_class.fields.mNameStringID = 4321;
    citizen_class.fields.mHitPoints = 25;
    citizen_class.fields.mTransportCapacity = 2;
    citizen_class.fields.mUpgradesGunArmor = true;
    let mut base_class = FakeClass::new();
    base_class.fields.mAttack = 9;
    base_class.fields.mRange = 1.5;
    let mut stats = FakeStats::new(addr(&*base_class) as *mut _);
    stats.links.mButton = 0xb00 as *mut _;
    stats.fields.mMaxHitPoints = 40;
    stats.fields.mAttack = 3.25;
    stats.fields.mPower = 11;
    let mut airport_class = FakeClass::new();
    airport_class.fields.mUnitType = TYPE_AIRPORT as u32;
    airport_class.fields.mCategory = CATEGORY_GATE as u32;

    let mut sim_world = ee_sim::World::new();
    let (_, cargo_h) = sim_world.units_mut().insert(
        {
            let mut u = Box::new(Unit::new(true));
            u.rts.mObjectKind.mValue = 2;
            u
        },
        false,
    );
    let cargo_list: Vec<usize> = vec![cargo_h as usize];
    let queue: Vec<i32> = vec![101, 0, 202, 0];
    let (citizen_id, citizen_h) = sim_world.units_mut().insert(
        {
            let mut u = Box::new(Unit::new(true));
            u.rts.mObjectKind.mValue = 2;
            u.rts.mTileNode = std::ptr::dangling_mut();
            u.rts.mPlayer = addr(&*me) as *mut _;
            u.unit.mUnitClass = addr(&*citizen_class) as *mut _;
            u.unit.mStats = addr(&*stats) as *mut _;
            u.rts.mUnitID = 77;
            u.rts.mTileX = 5;
            u.rts.mTileY = -3;
            u.unit.mHitPoints = 19;
            u.complex.mProductionTime = 1234;
            u.complex.mCurrentResearch = -1;
            u.complex.mPower = 6;
            let cb = cargo_list.as_ptr() as usize;
            u.complex.mCargo =
                ee_sim::world::unit_fields::EeUnitsComplexUnitArray { mData: cb as *mut _, mCount: 1, mCapacity: 0 };
            let qb = queue.as_ptr() as usize;
            u.complex.mBuildQueue =
                ee_sim::world::unit_fields::EeUnitsProductionArray { mData: qb as *mut _, mCount: 2, mCapacity: 0 };
            u
        },
        false,
    );
    sim_world.units_mut().get_mut(citizen_id).unwrap().unit.mComplexUnit = citizen_h as usize as *mut _;
    let (_, airport_h) = sim_world.units_mut().insert(
        {
            let mut u = Box::new(Unit::new(false));
            u.rts.mObjectKind.mValue = 1;
            u.rts.mPlayer = addr(&*enemy) as *mut _;
            u.unit.mUnitClass = addr(&*airport_class) as *mut _;
            u.unit.mStats = addr(&*stats) as *mut _;
            u
        },
        false,
    );
    {
        let t = token();
        let v = UnitView::of_id_in(&t, &sim_world, citizen_id).expect("arena citizen view");
        assert_eq!((v.id(), v.hit_points(), v.complex_unit_handle()), (77, 19, citizen_h));
        assert_eq!(v.complex_unit_in(&sim_world).map(|u| u.id()), Some(77));
    }
    let selection: Vec<usize> = vec![citizen_h as usize, airport_h as usize];
    let units: Vec<u64> = selection.iter().map(|&u| u as u64).collect();
    let group = ee_sim::units::group_obj::detached(&units);
    me.head.objects.mSelectedGroup = group as usize as *mut _;
    me.head.objects.mSelectedViewedUnit = airport_h as usize as *mut _;
    let c = citizen_h as i64;
    let p = airport_h as i64;

    // the main panel group
    assert_eq!(main_group(EE_SCREENS_MGR_OP_IN_CINEMATIC, 0, 0, 0), Some(1));
    assert_eq!(main_group(EE_SCREENS_MGR_OP_SELECTED_COUNT, 0, 0, 0), Some(2));
    assert_eq!(main_group(EE_SCREENS_MGR_OP_SELECTED_UNIT, 1, 0, 0), Some(p));
    assert_eq!(main_group(EE_SCREENS_MGR_OP_VIEWED_UNIT, 0, 0, 0), Some(p));
    assert_eq!(main_group(EE_SCREENS_MGR_OP_UNIT_HP, c, 0, 0), Some(19));
    assert_eq!(main_group(EE_SCREENS_MGR_OP_UNIT_ID, c, 0, 0), Some(77));
    assert_eq!(main_group(EE_SCREENS_MGR_OP_UNIT_KIND, c, 0, 0), Some(1 | 2 | 4));
    assert_eq!(main_group(EE_SCREENS_MGR_OP_UNIT_KIND, p, 0, 0), Some(0));
    assert_eq!(main_group(EE_SCREENS_MGR_OP_UNIT_L294, c, 0, 0), Some(-5));
    assert_eq!(main_group(EE_SCREENS_MGR_OP_AIRPORT, c, 0, 0), Some(0));
    assert_eq!(main_group(EE_SCREENS_MGR_OP_COMPLEX_LOCAL, c, 0, 0), Some(1));
    assert_eq!(main_group(EE_SCREENS_MGR_OP_COMMAND, c, 8, 0), Some(9));
    assert_eq!(main_group(EE_SCREENS_MGR_OP_ON_MAP_LOCAL, c, 0, 0), Some(1));
    assert_eq!(main_group(EE_SCREENS_MGR_OP_ON_MAP_LOCAL, p, 0, 0), Some(0));
    assert_eq!(main_group(EE_SCREENS_MGR_OP_WORKER, c, 0, 0), Some(1));
    assert_eq!(main_group(EE_SCREENS_MGR_OP_QUEUE_SIZE, c, 0, 0), Some(2));
    assert_eq!(main_group(EE_SCREENS_MGR_OP_QUEUE_KEY, c, 0, 1), Some(202));
    // the citizens' queue and the C++'s own ops stay the host's
    assert_eq!(main_group(EE_SCREENS_MGR_OP_QUEUE_SIZE, c, 1, 0), None);
    assert_eq!(main_group(EE_SCREENS_MGR_OP_FIELD, 0, 0, 0), None);

    // the icon bar, the portrait, the improvement and command buttons
    assert_eq!(icon_bar(EE_SCREENS_IB_OP_GROUP_COUNT, 0, 0), Some(2));
    assert_eq!(icon_bar(EE_SCREENS_IB_OP_GROUP_UNIT, 0, 0), Some(c));
    assert_eq!(icon_bar(EE_SCREENS_IB_OP_CARGO_COUNT, c, 0), Some(1));
    assert_eq!(icon_bar(EE_SCREENS_IB_OP_CARGO, c, 0), Some(cargo_h as i64));
    assert_eq!(icon_bar(EE_SCREENS_IB_OP_UNIT_TYPE, c, 0), Some(7));
    assert_eq!(icon_bar(EE_SCREENS_IB_OP_TILE, c, 0), Some(5 | -3i64 << 32));
    assert_eq!(icon_bar(EE_SCREENS_IB_OP_MAX_HIT_POINTS, c, 0), Some(40));
    assert_eq!(icon_bar(EE_SCREENS_IB_OP_BUTTON, c, 0), Some(0xb00));
    assert_eq!(portrait(EE_SCREENS_PT_OP_LOCAL, c), Some(1));
    assert_eq!(portrait(EE_SCREENS_PT_OP_PRODUCTION, c), Some(1234));
    assert_eq!(portrait(EE_SCREENS_PT_OP_RESEARCH, c), Some(-1));
    assert_eq!(upgrade(EE_SCREENS_UP_OP_FIRST_UNIT), Some(c));
    assert_eq!(upgrade(EE_SCREENS_UP_OP_GROUP_COUNT), Some(2));
    assert_eq!(status_button(EE_SCREENS_SB_OP_UNIT_TYPE, 1), Some(TYPE_AIRPORT as i64));
    assert_eq!(status_button(EE_SCREENS_SB_OP_UNIT, 2), Some(0));

    // the main form
    assert_eq!(main_form(EE_SCREENS_MF_OP_HAS_PLAYER, 0), Some(1));
    assert_eq!(main_form(EE_SCREENS_MF_OP_GROUP_HAS_FIRST, 0), Some(1));
    assert_eq!(main_form(EE_SCREENS_MF_OP_RESOURCE, 1), Some(20));
    assert_eq!(main_form(EE_SCREENS_MF_OP_GAME_RESULT, 0), Some(3));
    assert_eq!(main_form(EE_SCREENS_MF_OP_VICTORY_ENABLED, 0), Some(0));

    // the box selection's, the command's and the mouse modes' reads (round 6)
    {
        use crate::screens::command_units::{EE_SCREENS_CU_CATEGORY, EE_SCREENS_CU_GROUP_COUNT};
        use crate::screens::mouse_modes::*;
        use crate::screens::select_units::{
            EE_SCREENS_SU_DRAW_LINES, EE_SCREENS_SU_HAS_COMPLEX, EE_SCREENS_SU_OWN_LIVE,
        };
        assert_eq!(select_units(EE_SCREENS_SU_OWN_LIVE, c), Some(1));
        assert_eq!(select_units(EE_SCREENS_SU_OWN_LIVE, p), Some(0));
        assert_eq!(select_units(EE_SCREENS_SU_HAS_COMPLEX, c), Some(1));
        assert_eq!(select_units(EE_SCREENS_SU_HAS_COMPLEX, p), Some(0));
        assert_eq!(select_units(EE_SCREENS_SU_DRAW_LINES, c), None);
        assert_eq!(command_units(EE_SCREENS_CU_GROUP_COUNT, 0), Some(2));
        assert_eq!(command_units(EE_SCREENS_CU_CATEGORY, 0), Some(CATEGORY_LAND_CITIZEN as i64));
        assert_eq!(command_units(EE_SCREENS_CU_CATEGORY, 1), Some(CATEGORY_GATE as i64));
        let unit = |field, picked: i64| mouse_mode(EE_SCREENS_MF_OP_MD_UNIT, field, picked as u64, c as u64);
        assert_eq!(unit(EE_SCREENS_MF_UNIT_ID, c), Some(77));
        assert_eq!(unit(EE_SCREENS_MF_UNIT_TILE_X, c), Some(5));
        assert_eq!(unit(EE_SCREENS_MF_UNIT_TILE_Y, c), Some(-3));
        assert_eq!(unit(EE_SCREENS_MF_UNIT_HAS_COMPLEX, c), Some(1));
        assert_eq!(unit(EE_SCREENS_MF_UNIT_HAS_COMPLEX, p), Some(0));
        assert_eq!(unit(EE_SCREENS_MF_UNIT_COMPLEX_BUILT, c), Some(0));
        assert_eq!(unit(EE_SCREENS_MF_UNIT_SAME_PLAYER, c), Some(1));
        assert_eq!(unit(EE_SCREENS_MF_UNIT_IS_WALL, c), Some(0));
        // the visibility, attack and wonder set reads stay the C++'s
        assert_eq!(unit(EE_SCREENS_MF_UNIT_HOSTILE_SEEN, c), None);
        let first = |field| mouse_mode(EE_SCREENS_MF_OP_MD_FIRST_FIELD, field, 0, c as u64);
        assert_eq!(first(EE_SCREENS_MF_FIRST_ALIVE), Some(1));
        assert_eq!(first(EE_SCREENS_MF_FIRST_HAS_COMPLEX), Some(1));
        assert_eq!(first(EE_SCREENS_MF_FIRST_CAN_RALLY), Some(0));
        assert_eq!(first(EE_SCREENS_MF_FIRST_IN_RANGE), None);
    }

    // the status box's view: the class's, the stats', the stats' class's values; the enemy is not friendly
    let v = status_box_view(c, true, true);
    assert_eq!((v.category, v.unit_type, v.class_hit_points, v.hit_points), (6, 7, 25, 19));
    assert_eq!((v.max_hit_points, v.stats_attack, v.stats_class_attack, v.stats_class_range), (40, 3.25, 9, 1.5));
    assert_eq!(v.upgrades_armor, [false, false, false, true, false, false]);
    assert!(v.friendly && v.complex && v.two_bars);
    assert_eq!((v.power, v.stats_power, v.complex_class_transport), (6, 11, 2));
    let (_, enemy_box_h) = sim_world.units_mut().insert(
        {
            let mut u = Box::new(Unit::new(false));
            u.rts.mObjectKind.mValue = 1;
            u.rts.mPlayer = addr(&*enemy) as *mut _;
            u.unit.mUnitClass = addr(&*citizen_class) as *mut _;
            u.unit.mStats = addr(&*stats) as *mut _;
            u
        },
        false,
    );
    let e = status_box_view(enemy_box_h as i64, false, true);
    assert!(!e.friendly && !e.complex && !e.two_bars);
    assert!(status_box_view(enemy_box_h as i64, false, false) == EeScreensHudUnit { friendly: false, ..e });
    // the read view's airport question: player 2 has none selected, player 1 has the airport in its selection
    assert!(airport_selected(None) && airport_selected(Some(1)));
    assert!(!airport_selected(Some(2)) && !airport_selected(Some(17)));

    // the diplomacy form's player: the enemy's enemies, resources from food on, the tribute fee
    enemy.head.saved.mResourceCaps = [9, 9, 1, 2, 3, 4, 5];
    enemy.head.saved.mSendChatMessage[4] = true;
    enemy.head.fields.mTributeFee = 0.25;
    enemy.head.rts.mSlot = 3;
    let d = diplomacy_player(2, || true).unwrap();
    assert_eq!((d.player_id, d.slot, d.human, d.resources, d.enemies[1]), (2, 3, true, [1, 2, 3, 4, 5], 1));
    assert!(d.send_chat[4] && !d.send_chat[3] && d.tribute_fee == 0.25);
    assert!(diplomacy_player(5, || true).is_none());

    // the hot keys' snapshot: the citizen (alive, on a tile, selected, carried, with a goal) then a dead unit
    // without a complex unit; the aircraft's distance from the target
    let goal = ee_sim::units::goal_obj::goal_new(7, false);
    ee_sim::units::goal_obj::goal_set_id(goal, 3);
    let (container_id, container_h) = sim_world.units_mut().insert(
        {
            let mut u = Box::new(Unit::new(true));
            u.rts.mObjectKind.mValue = 2;
            u.physical_model.location.m[0][3] = 4.0;
            u.physical_model.location.m[1][3] = 6.0;
            u
        },
        false,
    );
    {
        let t = token();
        let cv = UnitView::of_id_in(&t, &sim_world, container_id).expect("arena container view");
        assert_eq!(cv.location_in(&sim_world), [4.0, 6.0, 0.0]);
    }
    let (_, dead_h) = sim_world.units_mut().insert(
        {
            let mut u = Box::new(Unit::new(false));
            u.rts.mObjectKind.mValue = 1;
            u.rts.mUnitID = 88;
            u
        },
        false,
    );
    let action = Box::new(5u32);
    {
        let citizen = sim_world.units_mut().get_mut(citizen_id).unwrap();
        citizen.rts.mNext = dead_h as usize as *mut _;
        citizen.rts.mTile = 0x40 as *mut _;
        citizen.complex.mGoalState = goal as usize as *mut _;
        citizen.complex.mCommand = addr(&*action) as *mut _;
        citizen.complex.mContainer = container_h as usize as *mut _;
        citizen.complex.mIsCommandable = true;
        citizen.rts.mTileX = -10000;
    }
    stats.fields.mMaxVelocity = 2.5;
    me.head.objects.mFirstUnit = citizen_h as usize as *mut _;
    let mut keep = Vec::new();
    let units = hot_key_units(true, [1.0, 2.0], &mut keep);
    assert_eq!(keep, vec![c as u64, 0]);
    assert_eq!(units.len(), 2);
    let u = units[0];
    let want = EE_SCREENS_HK_F_COMPLEX
        | EE_SCREENS_HK_F_ALIVE
        | EE_SCREENS_HK_F_ON_TILE
        | EE_SCREENS_HK_F_SELECTED
        | EE_SCREENS_HK_F_C_COMMANDABLE
        | EE_SCREENS_HK_F_C_CONTAINER
        | EE_SCREENS_HK_F_C_GOAL;
    assert_eq!((u.unit_id, u.complex_id, u.flags, u.unit_type, u.category), (77, 77, want, 7, 6));
    assert_eq!((u.max_velocity, u.c_goal_kind, u.c_max_hit_points, u.command), (2.5f32.to_bits(), 7, 40, 5));
    assert_eq!(u.distance, (9.0f32 + 16.0).to_bits());
    assert_eq!(units[1], EeScreensHotKeyUnit { unit_id: 88, ..Default::default() });
    assert_eq!(hot_key_units(false, [0.0; 2], &mut keep)[0].distance, 0);

    // the sends' reads: the current player's index, a unit's id
    assert_eq!((current_player_index(), unit_id(c), unit_id(0)), (1, 77, 0));

    // no current player, no group
    world.fields.mCurrentPlayer = 3;
    assert_eq!(main_form(EE_SCREENS_MF_OP_HAS_PLAYER, 0), Some(0));
    assert_eq!(icon_bar(EE_SCREENS_IB_OP_GROUP_COUNT, 0, 0), Some(-1));
    assert_eq!(upgrade(EE_SCREENS_UP_OP_HAS_GROUP), Some(0));
    assert!(hot_key_units(false, [0.0; 2], &mut keep).is_empty());
    // SAFETY: the test's group
    ee_sim::units::group_obj::free_detached(group);
    drop((selection, cargo_list, queue));
}
