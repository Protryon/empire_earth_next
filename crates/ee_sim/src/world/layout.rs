//! Where the C++ compiler put the world's records and pointer members ([`EeWorldLayout`]): registered once at
//! start-up by `EEWorldLayout.cpp` (`EEWorldLayoutRegister`, called by the world's constructor), from `offsetof` and
//! the base casts of the build's own classes, so nothing here is hard-coded per ABI. The views (view.rs) read the
//! objects through it.
//!
//! It replaced the unit store's slots (`EeUnitsStoreSlots`, rounds 27 and 28): the store reads the units' pointer
//! members and the stats record through it too.

use std::sync::OnceLock;

/// The byte offsets of the records and members the views read, from the start of their object (an `RTSUnit*`,
/// `EEUnitClass*`, `EEUnitClassUpgrade*`, `RTSPlayer*` (= `EEPlayer*`), `RTSWorld*` (= `EEWorld*`), `EEMap*`,
/// `RTSTile*` (= `EETile*`), `RTSTUnitList*`, `EEUnitGoal*` or `EEUnitAction*` address).
///
/// Phase 3 family ownership of offsets (keep `#[repr(C)]` field order unchanged while `EEWorldLayout.cpp` exists):
/// - **WP-A (Classes & Stats):** `unit_class_fields`, `stats_fields`, `unit_class_table`, `stats_unit_class`,
///   `stats_button`, `stats_links`, `class_projectile_class`, `class_effects`, `class_links`, `upgrade_levels`.
/// - **WP-B (Players & CP):** `town_fields`, `herd_fields`, `tech_host` (player/CP heads live in `player_objects.rs`).
/// - **WP-C (Map, Tiles & Areas):** `map_tiles`, `map_tile_array`, `map_visibility_words`, `map_unit_regions`,
///   `tile_stride`, `tile_terrain_type`, `tile_units`, `tile_visibility`, `tile_height`, `tile_ai_value`,
///   `unit_node_unit`, `unit_node_next`.
/// - **WP-D (Goals & Groups):** `action_type`, `active_group_fields`, `active_group_goal`.
/// - **WP-E (Units):** `unit_class`, `unit_complex_unit`, `unit_stats`, `complex_*`, `build_entry_*`,
///   `contact_node_*`, `world_units_first`, plus `rts_members!` below.
/// - **Shared / World / Media:** `size`, `rts_world_fields`, `world_fields`, `world_game_options`,
///   `world_lobby_options`, `world_voting`, `scenario_last_chat`, `world_address`, `physics_*`, `effect_detail`,
///   `graphic_effect_fields`, `graphic_object_fields`, `music_fields`, `sound_sample_id`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeWorldLayout {
    /// `sizeof(EeWorldLayout)` as the C++ compiled it (a stale header is refused)
    pub size: u64,
    // ---- [WP-A] Unit classes and stats / [Shared] World records
    /// `EeUnitsUnitClassFields` in `EEUnitClass`
    pub unit_class_fields: u64,
    /// `EeUnitsUnitClassUpgradeFields` in `EEUnitClassUpgrade` (the stats)
    pub stats_fields: u64,
    /// `EeRtsWorldFields` and `EeWorldFields` in `EEWorld` (ee_sim records.rs)
    pub rts_world_fields: u64,
    pub world_fields: u64,
    // ---- [WP-E] EEUnit / EEComplexUnit
    /// `mUnitClass`, `mComplexUnit`, `mStats`
    pub unit_class: u64,
    pub unit_complex_unit: u64,
    pub unit_stats: u64,
    // ---- EEComplexUnit
    /// `mPhysicalModel`'s location: a `GETransformation` (row-major 4 x 4 floats; x, y, z the last column's)
    pub complex_location: u64,
    /// `mActiveGroup`, `mContainer`, `mCommand`, `mGoalState`, `mActiveGoal`, `mHerd`
    pub complex_active_group: u64,
    pub complex_container: u64,
    pub complex_command: u64,
    pub complex_goal_state: u64,
    /// `mGoalQueues` (a vector of `EEUnitVectorItem`s, each its Rust queue's pointer)
    pub complex_goal_queues: u64,
    pub complex_active_goal: u64,
    pub complex_herd: u64,
    /// `mPreviousPart`, `mNextPart` (a linked group's parts)
    pub complex_previous_part: u64,
    pub complex_next_part: u64,
    /// `mBuildQueue`'s entry's size and its `mTechnology` (a `long`; the queue is the record's array)
    pub build_entry_stride: u64,
    pub build_entry_technology: u64,
    // ---- [WP-D] Goals and actions
    /// `EEUnitAction::mType` (a `uint32_t`; a goal's `mKind` and `mID` are its `EeUnitsGoalBase`'s: goal_obj.rs
    /// `goal_kind_at`)
    pub action_type: u64,
    // ---- [WP-B] RTSPlayer / EEPlayer
    // The player's records (its plain members, pointer members and colours) are read through `EePlayerHead` (units
    // player_objects.rs), not here (the records pilot, player/tech rounds 5 and 6)
    // ---- [Shared] RTSWorld / EEWorld (+ [WP-A] unit_class_table)
    /// `EEWorld::mGameOptions` (its address: an `EEGameOptions`) and `EEWorld::mLobbyOptions` (`gGameOptions`: the
    /// lobby's; player/tech round 8)
    pub world_game_options: u64,
    /// `EEWorld::mLobbyOptions` (its address: an `EEGameOptions`, the lobby's)
    pub world_lobby_options: u64,
    /// `EEWorld::mVoting` (its address: the record `EeAppVoting`) and `EEScenarioManager::mLastChatText` (a
    /// `UWideString`; game core round 24)
    pub world_voting: u64,
    pub scenario_last_chat: u64,
    /// `&gWorld` (an address, not an offset: the one world's handle) and `&gUnitClassTable` (the address of the
    /// `std::vector<EEUnitClass*>`; its begin and end are its first two words)
    pub world_address: u64,
    pub unit_class_table: u64,
    // ---- [WP-C] Map, tiles and tile unit lists (RTSMap / EEMap / EETile / EETUnitList)
    /// `mTiles` (the `EETile*` array, row-major, `mSize` x `mSize`)
    pub map_tiles: u64,
    /// lane P: `EEMap::mTileArray` (the `EETile` array), `mVisibilityWords` (the tiles' visibility words)
    pub map_tile_array: u64,
    pub map_visibility_words: u64,
    /// the unit utilities lane: `EEMap::mUnitRegions` (the `EeCombatUnitRegions*`)
    pub map_unit_regions: u64,
    // ---- EETile (RTSTile folded in)
    /// `sizeof(EETile)` (`EEMap::mTileArray`'s element)
    pub tile_stride: u64,
    /// `mTerrainType` (a `long`), `mUnits` (the first node), `mVisibility` (`uint32_t*`), `mHeight`, `mAIValue` (a
    /// `signed char`)
    pub tile_terrain_type: u64,
    pub tile_units: u64,
    pub tile_visibility: u64,
    pub tile_height: u64,
    pub tile_ai_value: u64,
    // ---- EETUnitList (a tile's unit node)
    /// `mUnit` (an `EEUnit*`), `mNext`
    pub unit_node_unit: u64,
    pub unit_node_next: u64,
    // ---- the tech tree and the computer player (lane A round 2: the Lua AI's bindings; tech_view.rs)
    /// `&EETechHost` (an address: the tree walks' host, whose lookups the tree view makes)
    pub tech_host: u64,
    // ---- the HUD's reads (the UI thread lane, round 1)
    /// `EEUnitClassUpgrade::mUnitClass` (an `EEUnitClass*`: the stats' own class) and `mButton` (an
    /// `EEButtonObject*`)
    pub stats_unit_class: u64,
    pub stats_button: u64,
    /// `EeUnitsUnitClassUpgradeLinks` in `EEUnitClassUpgrade` (units round 11: the two above are derived from it)
    pub stats_links: u64,
    // ---- the physics (the units' round 1: the game time and tick of the views)
    /// `&gPhysics` (the pointer variable's address) and `EeUnitsPhysicsSaved`'s base in `EEPhysics`
    pub physics_pointer: u64,
    pub physics_saved: u64,
    /// `EEPhysics::mRandom` (an `EeURandom`; units round 14: the class hosts' draws), `&gEffectDetail` (an
    /// `unsigned long`) and `EeDataGraphicEffectFields` in `EEGraphicEffect` (the ripple and trail detail tests)
    pub physics_random: u64,
    /// `EEPhysics::mInputMessagesProcessed` (a `long`: the next engine's sim hash; player/tech round 8)
    pub physics_inputs: u64,
    pub effect_detail: u64,
    pub graphic_effect_fields: u64,
    // ---- the units' saves (the units' state lane, round 1: unit_save_views.rs)
    /// `EEComplexUnit`'s pointer members `mLauncherClass` (an `EEUnitClass*`), `mHomeBase`, `mGatheredResource`, `mLastAttacker`, `mOwner`, `mMine`, `mHolder`,
    /// `mBehavior` (an `EEUnitBehavior*`), `mLastResource` (units: `RTSUnit*` addresses)
    pub complex_launcher_class: u64,
    pub complex_home_base: u64,
    pub complex_gathered_resource: u64,
    pub complex_last_attacker: u64,
    pub complex_owner: u64,
    pub complex_mine: u64,
    pub complex_holder: u64,
    pub complex_behavior: u64,
    pub complex_last_resource: u64,
    /// `mWaypoints` (an `EEWaypointList`: its first word the Rust list's handle, ee_sim::units waypoints.rs)
    pub complex_waypoints: u64,
    /// `mContacts` (a `UList<EEComplexUnit*>`): its `mHead` and `mCount` (an `unsigned long`); a node's `mData` and
    /// `mNext`
    pub complex_contacts_head: u64,
    pub complex_contacts_count: u64,
    pub contact_node_data: u64,
    pub contact_node_next: u64,
    /// `mCollisionTile` (two `long`s)
    pub complex_collision_tile: u64,
    /// `mPhysicalModel`'s scale (a float) and frame (an `unsigned long`)
    pub complex_scale: u64,
    pub complex_frame: u64,
    /// the effect handles `mConversionEffect`, `mHealEffect` (`uint32_t` values)
    pub complex_conversion_effect: u64,
    pub complex_heal_effect: u64,
    /// `EEProductionEntry::mFlag` (a `long`)
    pub build_entry_flag: u64,
    /// `EEUnitClass::mProjectileClass` (an `EEUnitClass*`) and `mAttachedEffect` (the first of the class's 29
    /// `EEGraphicEffect*` members, `GetEffects()`)
    pub class_projectile_class: u64,
    pub class_effects: u64,
    /// `EeUnitsUnitClassLinks` in `EEUnitClass` (units round 11: the two above are derived from it)
    pub class_links: u64,
    /// `EeUnitsActiveGroupFields` in `EEActiveGroup` (its second base) and `EEActiveGroup::mGoal` (an
    /// `EEUnitGoal*`)
    pub active_group_fields: u64,
    pub active_group_goal: u64,
    /// `EeTownFields` in a town (cp town.rs `TOWN_FIELDS`, filled here; player_native.rs: the towns' save's counters)
    pub town_fields: u64,
    // ---- units round 14: the world's unit chain and the store flag (cu_view.rs us_view, ck_view)
    /// `RTSWorld::mUnits.mFirst` (the chain's first unit; a unit's next is its `mTileNode->mNext`)
    pub world_units_first: u64,
    // ---- units round 16: the graphic object's record (cu_view.rs: the frames of a model's states)
    /// `EeDataGraphicObjectFields` in `EEGraphicObject` (an `EEModel`)
    pub graphic_object_fields: u64,
    // ---- the player/tech lane, round 4
    /// `EEPlayer::mUnitClassUpgrades` (a `std::vector<EEUnitClassUpgrade*>`: its begin and end pointers first)
    /// `EeHerdFields` in a herd (cp herd.rs `HERD_FIELDS`, filled here; player_native.rs, player_rest.rs)
    pub herd_fields: u64,
    // ---- game core round 24 (fork E)
    /// `EeDataMusicFields` in `EEMusicObject` (a song's reverb) and `EEUnitClassUpgrade::mImprovement.mLevels` (the
    /// upgrade's sixteen `int32_t` improvement levels)
    pub music_fields: u64,
    pub upgrade_levels: u64,
    /// `EESoundObject::mSampleID` (an `unsigned long`: the ambient sounds' plays)
    pub sound_sample_id: u64,
}

/// `RTSUnit`'s members in a unit object: the record's base (its head's) plus the member's place in
/// `EeUnitsRtsUnitFields` (units round 15: the members joined the record).
macro_rules! rts_members {
    ($($(#[$m:meta])* $name:ident => $member:ident;)*) => {
        impl EeWorldLayout {
            $(
                $(#[$m])*
                pub fn $name(&self) -> u64 {
                    (crate::world::heads::RTS_UNIT_FIELDS
                        + std::mem::offset_of!(crate::world::unit_fields::EeUnitsRtsUnitFields, $member)) as u64
                }
            )*
        }
    };
}

rts_members! {
    /// `mObjectKind` (a byte: ee_sim::units::kinds' `EE_OBJECT_*`)
    unit_object_kind => mObjectKind;
    /// `mTileNode` (the world's unit chain), `mNext` (the owner's list), `mTile`, `mPlayer`
    unit_tile_node => mTileNode;
    unit_next => mNext;
    unit_tile => mTile;
    unit_player => mPlayer;
    /// `mInUnitStore`
    unit_in_store => mInUnitStore;
}

static LAYOUT: OnceLock<EeWorldLayout> = OnceLock::new();

#[cfg(any(test, feature = "test_layout"))]
thread_local! {
    /// a test's layout for its thread (tests run in parallel and the registered layout is the process's)
    static TEST_LAYOUT: std::cell::Cell<Option<&'static EeWorldLayout>> = const { std::cell::Cell::new(None) };
}

/// Registers the build's layout: the first call wins (the layout is the build's); false for a record of another
/// size or a second, different layout.
pub fn set(mut layout: EeWorldLayout) -> bool {
    derive_record_members(&mut layout);
    if layout.size != std::mem::size_of::<EeWorldLayout>() as u64 {
        return false;
    }
    *LAYOUT.get_or_init(|| layout) == layout
}

/// The offsets of the members the unit records hold (ee_sim world unit_fields.rs): the record's base plus the
/// member's place in it (the C++ registers only the bases; an offset already set is kept).
pub fn derive_record_members(l: &mut EeWorldLayout) {
    use crate::world::heads::{COMPLEX_UNIT_FIELDS, UNIT_FIELDS};
    use crate::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsUnitFields};
    use std::mem::offset_of;
    let (unit_fields, complex_unit_fields) = (UNIT_FIELDS as u64, COMPLEX_UNIT_FIELDS as u64);
    // a layout that names a member itself (a test's made-up objects) keeps its own offset
    fn fill(at: &mut u64, base: u64, offset: usize) {
        if *at == 0 {
            *at = base + offset as u64;
        }
    }
    fill(&mut l.unit_class, unit_fields, offset_of!(EeUnitsUnitFields, mUnitClass));
    fill(&mut l.unit_complex_unit, unit_fields, offset_of!(EeUnitsUnitFields, mComplexUnit));
    fill(&mut l.unit_stats, unit_fields, offset_of!(EeUnitsUnitFields, mStats));
    fill(&mut l.complex_launcher_class, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mLauncherClass));
    fill(&mut l.complex_active_group, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mActiveGroup));
    fill(&mut l.complex_previous_part, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mPreviousPart));
    fill(&mut l.complex_next_part, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mNextPart));
    fill(&mut l.complex_home_base, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mHomeBase));
    fill(&mut l.complex_container, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mContainer));
    fill(&mut l.complex_last_attacker, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mLastAttacker));
    fill(&mut l.complex_owner, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mOwner));
    fill(&mut l.complex_holder, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mHolder));
    fill(&mut l.complex_command, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mCommand));
    fill(&mut l.complex_active_goal, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mActiveGoal));
    fill(&mut l.complex_goal_state, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mGoalState));
    fill(&mut l.complex_last_resource, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mLastResource));
    l.complex_gathered_resource = complex_unit_fields + offset_of!(EeUnitsComplexUnitFields, mGatheredResource) as u64;
    fill(&mut l.complex_mine, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mMine));
    fill(&mut l.complex_herd, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mHerd));
    fill(&mut l.complex_behavior, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mBehavior));
    // units round 12: the collision tile and two effect handles are record fields
    fill(&mut l.complex_collision_tile, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mCollisionTile));
    fill(
        &mut l.complex_conversion_effect,
        complex_unit_fields,
        offset_of!(EeUnitsComplexUnitFields, mConversionEffect),
    );
    fill(&mut l.complex_heal_effect, complex_unit_fields, offset_of!(EeUnitsComplexUnitFields, mHealEffect));
    {
        use crate::world::stats_fields::EeUnitsUnitClassUpgradeLinks as S;
        use crate::world::unit_class_fields::EeUnitsUnitClassLinks as C;
        fill(&mut l.class_projectile_class, l.class_links, offset_of!(C, mProjectileClass));
        fill(&mut l.class_effects, l.class_links, offset_of!(C, mAttachedEffect));
        fill(&mut l.stats_unit_class, l.stats_links, offset_of!(S, mUnitClass));
        fill(&mut l.stats_button, l.stats_links, offset_of!(S, mButton));
    }
    // a herd is a Rust object, its area first (cp herd.rs EeCpHerdObj; player/tech round 11)
    fill(&mut l.herd_fields, 0, crate::cp::herd::HERD_FIELDS);
    // a town is a Rust object, its area first (cp town.rs EeCpTownObj; player/tech round 12)
    fill(&mut l.town_fields, 0, crate::cp::town::TOWN_FIELDS);
    // a build queue entry is the record EeUnitsProductionEntry (units round 11)
    use crate::world::unit_fields::EeUnitsProductionEntry;
    fill(&mut l.build_entry_stride, 0, std::mem::size_of::<EeUnitsProductionEntry>());
    fill(&mut l.build_entry_technology, 0, offset_of!(EeUnitsProductionEntry, mTechnology));
    fill(&mut l.build_entry_flag, 0, offset_of!(EeUnitsProductionEntry, mFlag));
    // an active group is a Rust object headed by EeUnitsGroup (sim round 11)
    use crate::units::group_obj::EeUnitsGroup;
    fill(&mut l.active_group_fields, 0, offset_of!(EeUnitsGroup, mFields));
    fill(&mut l.active_group_goal, 0, offset_of!(EeUnitsGroup, mGoal));
}

/// The registered layout (None before the C++ registered it, as in the unit tests).
pub fn get() -> Option<&'static EeWorldLayout> {
    #[cfg(any(test, feature = "test_layout"))]
    if let Some(l) = TEST_LAYOUT.with(|t| t.get()) {
        return Some(l);
    }
    LAYOUT.get()
}

/// The registered layout. Panics before it is registered: a view of a C++ object needs it.
pub fn layout() -> &'static EeWorldLayout {
    get().expect("ee_sim::world: no layout registered (EEWorldLayoutRegister)")
}

/// TEST ONLY: `layout` for this thread until the guard drops.
#[cfg(any(test, feature = "test_layout"))]
pub fn with_test_layout(layout: EeWorldLayout) -> TestLayout {
    let l: &'static EeWorldLayout = Box::leak(Box::new(layout));
    TEST_LAYOUT.with(|t| t.set(Some(l)));
    TestLayout(())
}

#[cfg(any(test, feature = "test_layout"))]
pub struct TestLayout(());

#[cfg(any(test, feature = "test_layout"))]
impl Drop for TestLayout {
    fn drop(&mut self) {
        TEST_LAYOUT.with(|t| t.set(None));
    }
}
