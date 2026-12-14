//! `EEComplexUnit`'s bodies over its C++ members (the units' lane, round 6; were EEComplexUnit.cpp): `Kill`,
//! `Invalidate`, `StartProduction`, `SetBuilt`, `SetAnimation`, `PayInsurance`, `FindContacts`, `StartAction`. Every
//! service call runs in the original order. Record reads and changes release the world before any callback.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]
use crate::units::cu_records::{Change, ClassField, Field, Link, Query};

// ---- the statements (`op`; `a` an object, `b`, `c` values; the answer)

/// `gWorldClearing`
pub const EE_UNITS_CU_WORLD_CLEARING: i32 = 3;
/// `gUnitSetManager.GetSet(b)`
pub const EE_UNITS_CU_UNIT_SET: i32 = 4;
/// set `a`'s `Contains(GetUnitClass()->GetUnitType())`
pub const EE_UNITS_CU_SET_HAS_TYPE: i32 = 5;
/// `gWorld.mNumPlayers`
pub const EE_UNITS_CU_NUM_PLAYERS: i32 = 6;
/// `gWorld.mPlayers[(unsigned short)b]`
pub const EE_UNITS_CU_PLAYER_AT: i32 = 7;

/// `gUnitSetManager.Contains(GetUnitClass()->GetUnitType(), b)` (the power's `mUnitSet`)
pub const EE_UNITS_CU_INSURANCE_COVERS: i32 = 23;

/// `PayInsurance(float of the bits b)`
pub const EE_UNITS_CU_PAY_INSURANCE: i32 = 26;

/// `UpdateJITManufacturing()`
pub const EE_UNITS_CU_UPDATE_JIT: i32 = 32;
/// `KillCargo()`
pub const EE_UNITS_CU_KILL_CARGO: i32 = 34;

/// `mHolder->ReleaseHeld(this)`
pub const EE_UNITS_CU_HOLDER_RELEASE: i32 = 37;

/// `StartAction(b)`
pub const EE_UNITS_CU_START_ACTION: i32 = 47;
/// `GetUnitClass()->ActionChanged(this)`
pub const EE_UNITS_CU_ACTION_CHANGED: i32 = 48;

/// complex unit `a`'s `Kill(b != 0, false, false)`
pub const EE_UNITS_CU_KILL_PART: i32 = 50;

/// `GetUnitClass()->CreateDeathUnit(this)`
pub const EE_UNITS_CU_CREATE_DEATH_UNIT: i32 = 53;

/// `GetUnitClass()->CreateRemainsUnit(this)`
pub const EE_UNITS_CU_CREATE_REMAINS_UNIT: i32 = 56;

/// `mContainer->ReleaseCargo(this)`
pub const EE_UNITS_CU_CONTAINER_RELEASE: i32 = 58;
/// `SetGatheredResource(NULL)`
pub const EE_UNITS_CU_CLEAR_GATHERED: i32 = 59;
/// `CancelQueuedProduction()`
pub const EE_UNITS_CU_CANCEL_QUEUED_PRODUCTION: i32 = 62;
/// `mGoalQueues.size()`
pub const EE_UNITS_CU_GOAL_QUEUE_COUNT: i32 = 63;
/// `ClearGoalQueue(b)`
pub const EE_UNITS_CU_CLEAR_GOAL_QUEUE: i32 = 64;
/// `mAffectingAreaEffects.KeepStrongest()`
pub const EE_UNITS_CU_AFFECTING_KEEP_STRONGEST: i32 = 65;
/// `mAffectingAreaEffects.Clear()`
pub const EE_UNITS_CU_AFFECTING_CLEAR: i32 = 66;
/// `mAffectingAreaEffects.mItems.clear()`
pub const EE_UNITS_CU_AFFECTING_ITEMS_CLEAR: i32 = 67;
/// `mAreaEffects.Clear()`
pub const EE_UNITS_CU_AREA_EFFECTS_CLEAR: i32 = 68;
/// `mAreaEffects.mItems.clear()`
pub const EE_UNITS_CU_AREA_EFFECTS_ITEMS_CLEAR: i32 = 69;
/// `ReleaseConversionEffect()`
pub const EE_UNITS_CU_RELEASE_CONVERSION_EFFECT: i32 = 70;
/// `ReleaseHealEffect()`
pub const EE_UNITS_CU_RELEASE_HEAL_EFFECT: i32 = 71;

/// `ReleaseFireEffect()`
pub const EE_UNITS_CU_RELEASE_FIRE_EFFECT: i32 = 73;

/// `EEUnit::Kill(b & 1, b & 2, b & 4)`
pub const EE_UNITS_CU_UNIT_KILL: i32 = 76;

/// `PlayEffect(b)`
pub const EE_UNITS_CU_PLAY_EFFECT: i32 = 78;
/// `gSoundManager->Stop(mSound, false)`
pub const EE_UNITS_CU_SOUND_STOP: i32 = 79;

/// `mSound->Dereference()`
pub const EE_UNITS_CU_SOUND_DEREFERENCE: i32 = 81;

/// `mCitizenBuildQueue[b]->Dereference()`
pub const EE_UNITS_CU_BUILD_TARGET_DEREFERENCE: i32 = 84;

/// `ee_units_pg_remove(mPatrolGroup, this)`
pub const EE_UNITS_CU_PATROL_REMOVE: i32 = 87;
/// `ee_units_pg_dereference(mPatrolGroup)`
pub const EE_UNITS_CU_PATROL_DEREFERENCE: i32 = 88;

/// `ClearHolder()`
pub const EE_UNITS_CU_CLEAR_HOLDER: i32 = 97;

/// `ReleaseSound()`
pub const EE_UNITS_CU_RELEASE_SOUND: i32 = 99;
/// `EEUnit::Remove(mIsFoundation)`
pub const EE_UNITS_CU_UNIT_REMOVE: i32 = 100;

/// `mPlayer->UnloadUnitClassButtons(GetUnitClass()->GetUnitType())`
pub const EE_UNITS_CU_UNLOAD_BUTTONS: i32 = 103;

/// class `a`'s `IsAircraft()`
pub const EE_UNITS_CU_CLASS_IS_AIRCRAFT: i32 = 114;

/// `GetPlayer()->RefundTechnology(node a, GetUnitClass()->GetUnitType(), float of the bits b)`
pub const EE_UNITS_CU_REFUND_TECHNOLOGY: i32 = 125;

/// `ee_units_atc_add_airport(player b's mAirTraffic[c - 1], unit a)`
pub const EE_UNITS_CU_PART_ATC_ADD_AIRPORT: i32 = 134;
/// player `b`'s `UnitCompleted(unit a)`
pub const EE_UNITS_CU_PART_UNIT_COMPLETED: i32 = 135;

/// unit `a`'s `mPlayer->LoadUnitClassButtons(its type)`
pub const EE_UNITS_CU_PART_LOAD_BUTTONS: i32 = 138;

/// `GetCommandType()`
pub const EE_UNITS_CU_COMMAND_TYPE: i32 = 142;
/// `UpdateCamouflage(b)`
pub const EE_UNITS_CU_UPDATE_CAMOUFLAGE: i32 = 143;
/// `mCommand = GetUnitClass()->FindAction(b)`
pub const EE_UNITS_CU_SET_COMMAND: i32 = 144;

/// model `a`'s `mStartFrames[b]`
pub const EE_UNITS_CU_MODEL_START_FRAME: i32 = 146;
/// model `a`'s `mLastFrames[b]`
pub const EE_UNITS_CU_MODEL_LAST_FRAME: i32 = 147;

/// `mPhysicalModel.SetModel(model a's mModels[b])`
pub const EE_UNITS_CU_PM_SET_MODEL: i32 = 150;
/// `mPhysicalModel.SetFrame(b)`
pub const EE_UNITS_CU_PM_SET_FRAME: i32 = 151;

/// `SetNextFrame(b)`
pub const EE_UNITS_CU_SET_NEXT_FRAME: i32 = 154;
/// `gSoundManager->Stop(mSound, !gSoundManager->GetIsLooping(mSound))`
pub const EE_UNITS_CU_SOUND_STOP_UNLESS_LOOPING: i32 = 155;

/// model `a`'s `mSound1Frames[b]`
pub const EE_UNITS_CU_MODEL_SOUND1_FRAME: i32 = 157;
/// model `a`'s `mSound2Frames[b]`
pub const EE_UNITS_CU_MODEL_SOUND2_FRAME: i32 = 158;
/// model `a`'s `mSounds1[b]`
pub const EE_UNITS_CU_MODEL_SOUND1: i32 = 159;
/// model `a`'s `mSounds2[b]`
pub const EE_UNITS_CU_MODEL_SOUND2: i32 = 160;
/// `GetUnitClass()->GetSoundParameters(this, sound a, &f[0], &f[1], &f[2])`
pub const EE_UNITS_CU_SOUND_PARAMETERS: i32 = 161;
/// `SetSound(gSoundManager->PlayAndReturnReferencedNode(sound a, f[0], f[1], f[2], its looping, the class name))`
pub const EE_UNITS_CU_PLAY_FRAME_SOUND: i32 = 162;

/// player `a`'s `mInsuranceRefunds[b]`
pub const EE_UNITS_CU_REFUND_TOTAL: i32 = 165;
/// player `a`'s `mResourceCaps[b]`
pub const EE_UNITS_CU_RESOURCE: i32 = 166;
/// `mPlayer->RefundTechnology(node a, GetUnitClass()->GetUnitType(), float of the bits b)`
pub const EE_UNITS_CU_PLAYER_REFUND_TECHNOLOGY: i32 = 167;
/// player `a`'s `mInsuranceRefunds[b] = c`
pub const EE_UNITS_CU_SET_REFUND_TOTAL: i32 = 168;

/// class `a`'s `FliesOver()` (0: the unit's class)
pub const EE_UNITS_CU_FLIES_OVER: i32 = 175;

/// `gWorld.mMap->GetTile(b, c)`
pub const EE_UNITS_CU_MAP_TILE: i32 = 179;

/// complex unit `a`'s `AddContact(complex unit b)`
pub const EE_UNITS_CU_ADD_CONTACT: i32 = 189;

// ---- the bodies (`ee_units_cu_body`'s `what`)
pub const EE_UNITS_CU_DO_KILL: i32 = 1;
pub const EE_UNITS_CU_DO_INVALIDATE: i32 = 2;
pub const EE_UNITS_CU_DO_START_PRODUCTION: i32 = 3;
pub const EE_UNITS_CU_DO_START_ACTION: i32 = 5;
pub const EE_UNITS_CU_DO_SET_ANIMATION: i32 = 6;
pub const EE_UNITS_CU_DO_PAY_INSURANCE: i32 = 7;
pub const EE_UNITS_CU_DO_FIND_CONTACTS: i32 = 8;

/// `kUnitTypePathPoint`, `kUnitTypeFarm`, `kUnitTypeCitizen`, `kUnitTypeFemaleCitizen`, the granaries
const UNIT_TYPE_PATH_POINT: i64 = 0xdf;
const UNIT_TYPE_FARM: i64 = 0x2a;
const UNIT_TYPE_CITIZEN: i64 = 0x20;
const UNIT_TYPE_FEMALE_CITIZEN: i64 = 0x1e0;
const UNIT_TYPE_GRANARY: i64 = 0x34;
const UNIT_TYPE_GRANARY_IMPROVED: i64 = 0x2ba;
/// the building categories of the dead-unit statistics (building, building 19, gate, mining building, fortress)
const BUILDING_CATEGORIES: [i64; 5] = [2, 0x13, 0x19, 0x18, 0x1d];
/// `kUnitCategoryPlanetSpaceship`
const CATEGORY_PLANET_SPACESHIP: i64 = 0x22;
/// `kMovementSpace`
const MOVEMENT_SPACE: i64 = 8;
/// `kTechNone`
const TECH_NONE: i64 = 100000;
/// `kActionDying`, `kActionKill` (the dying actions' range)
const ACTION_DYING: u32 = 6000;
const ACTION_KILL: u32 = 6005;
/// `kResourceRefundThresholds` (PayInsurance's notices)
const REFUND_THRESHOLDS: [i32; 11] = [100, 200, 300, 400, 500, 1000, 2000, 3000, 4000, 5000, 10000];
/// `kMinimumFootprint` (FindContacts)
const MINIMUM_FOOTPRINT: f32 = 1.0;

pub trait UnitProperties {
    fn atc_remove_airport(&mut self, unit: u64, traffic_type: i64);
    fn atc_remove_cargo(&mut self, unit: u64, traffic_type: i64);
    fn atc_add_airport(&mut self, unit: u64, traffic_type: i64);
    fn atc_clear_airport_queue(&mut self, unit: u64, queue: i64);
    fn approach_attach(&mut self, unit: u64);
    fn model_frame(&mut self, unit: u64) -> i64;
    fn unit_player(&mut self, unit: u64) -> u64;
    fn has_player(&mut self, unit: u64) -> bool;
    fn location_x(&mut self, unit: u64) -> f32;
    fn location_y(&mut self, unit: u64) -> f32;
    fn goal_kind_of(&mut self, unit: u64, goal: u64) -> i64;
    fn goal_is_build(&mut self, unit: u64) -> bool;
    fn goal_kind(&mut self, unit: u64) -> i64;
    fn behavior(&mut self, unit: u64) -> i64;
    fn set_behavior(&mut self, unit: u64, behavior: u64);
    fn in_reach(&mut self, unit: u64, target: u64) -> bool;
    fn patrol_reference(&mut self, unit: u64, group: u64);
    fn cloaked_enemy(&mut self, unit: u64) -> bool;
    fn not_current_player(&mut self, unit: u64) -> bool;
    fn current_player_handle(&mut self, unit: u64) -> u64;
    fn drop_path(&mut self, unit: u64);
    fn drop_finished_goals(&mut self, unit: u64);
    fn unit_disabled_unprotected(&mut self, unit: u64, carrier: u64) -> bool;
    fn is_transport(&mut self, unit: u64) -> bool;
    fn is_air_base(&mut self, unit: u64) -> bool;
    fn held_sort(&mut self, unit: u64);
    fn tile_terrain(&mut self, unit: u64, tile: u64) -> i64;
    fn tile_level(&mut self, unit: u64, tile: u64) -> i64;
    fn complex_unit(&mut self, unit: u64, other: u64) -> u64;
    fn game_time(&mut self, unit: u64) -> i64;
    fn unit_goal_queue_count(&mut self, unit: u64, other: u64) -> i64;
    fn queued_goal(&mut self, unit: u64, index: i64) -> i64;
    fn refresh_goals(&mut self, unit: u64);
    fn refresh_active_goal(&mut self, unit: u64);
}

pub trait UnitServices {
    fn unit_taken(&mut self, unit: u64, suppress: bool);
    fn update_free_unit_power(&mut self, unit: u64, player: u64);
    fn can_produce(&mut self, unit: u64, technology: i64) -> bool;
    fn pay(&mut self, unit: u64, node: u64);
    fn can_afford(&mut self, unit: u64, node: u64) -> bool;
    fn hero_count(&mut self, unit: u64) -> i64;
    fn part_owner(&mut self, unit: u64, part: u64) -> i64;
    fn off_map_info(&mut self, unit: u64, cargo: u64) -> i64;
    fn active_group_has(&mut self, unit: u64, other: u64) -> bool;
    fn deselect(&mut self, unit: u64, part: u64);
    fn is_land_building(&mut self, unit: u64) -> bool;
    fn part_is_land_building(&mut self, unit: u64, part: u64) -> bool;
    fn affecting_count(&mut self, unit: u64) -> i64;
    fn scenario_game(&mut self, unit: u64) -> bool;
    fn random(&mut self, unit: u64) -> f32;
    fn transport_class(&mut self, unit: u64) -> i64;
    fn transport_has_room(&mut self, unit: u64, cargo: u64) -> bool;
    fn disband_effect(&mut self, unit: u64);
    fn teleport_in_effect(&mut self, unit: u64, cargo: u64);
    fn reference_unit(&mut self, unit: u64);
    fn unit_reference_count(&mut self, unit: u64, cargo: u64) -> i64;
    fn sight_on_here(&mut self, unit: u64) -> i64;
    fn part_sight_off(&mut self, unit: u64, part: u64) -> i64;
    fn part_sight_on(&mut self, unit: u64, part: u64) -> i64;
    fn other_is_foundation(&mut self, unit: u64, other: u64) -> bool;
    fn is_foundation_now(&mut self, unit: u64) -> bool;
    fn add_dead_statistic(&mut self, unit: u64) -> i64;
    fn unit_dead_statistic(&mut self, unit: u64, cargo: u64) -> i64;
    fn dereference(&mut self, unit: u64, other: u64);
    fn unit_free_node(&mut self, unit: u64);
    fn shutting_down(&mut self, unit: u64) -> bool;
    fn floor_coordinate(&mut self, unit: u64, value: f32) -> i64;
    fn float_to_long(&mut self, unit: u64, value: f32) -> i64;
}

pub trait UnitActions {
    fn insurance_sound(&mut self, unit: u64) -> i64;
    fn play_at_volume(&mut self, unit: u64, sound: u64);
    fn model(&mut self, unit: u64) -> u64;
    fn effect_dereference(&mut self, unit: u64, effect: u64);
    fn activate(&mut self, unit: u64);
    fn activate_unit(&mut self, unit: u64, cargo: u64);
    fn deactivate_unit(&mut self, unit: u64, cargo: u64);
    fn deactivate_this(&mut self, unit: u64);
    fn swap_kind(&mut self, unit: u64) -> i64;
    fn has_insurance(&mut self, unit: u64) -> bool;
    fn has_paratroopers(&mut self, unit: u64) -> bool;
    fn camouflage_timing2(&mut self, unit: u64) -> i64;
    fn camouflage_timing(&mut self, unit: u64) -> i64;
    fn reset_statistics(&mut self, unit: u64, series: i64);
    fn lower_statistics(&mut self, unit: u64, series: i64);
    fn post_production_update(&mut self, unit: u64) -> i64;
    fn post_unload_technology(&mut self, unit: u64);
    fn post_load_technology(&mut self, unit: u64, technology: i64);
    fn continent_category(&mut self, unit: u64, continent: u64) -> i64;
    fn behavior_is(&mut self, unit: u64, behavior: i64) -> bool;
    fn behavior_table(&mut self, unit: u64, behavior: i64) -> i64;
    fn continent_by_id(&mut self, unit: u64, continent: i64) -> i64;
    fn fanaticism_cost(&mut self, unit: u64) -> f32;
    fn reload_range(&mut self, unit: u64, endpoint: i64) -> i64;
    fn unload_failed_text(&mut self, unit: u64) -> i64;
    fn capture_ignore(&mut self, unit: u64, target: u64);
    fn continent_non_space(&mut self, unit: u64) -> i64;
    fn continent_at(&mut self, unit: u64, other: u64) -> i64;
    fn map_size(&mut self, unit: u64, axis: i64) -> i64;
    fn is_space_map(&mut self, unit: u64) -> bool;
    fn add_event(&mut self, unit: u64, event: i64) -> i64;
    fn goal_queue_clear(&mut self, unit: u64, index: i64);
    fn queue_pop_front_goal(&mut self, unit: u64, index: i64);
    fn waypoint_count(&mut self, unit: u64) -> i64;
    fn copy_waypoints(&mut self, unit: u64, other: u64);
    fn attack_goal_of(&mut self, unit: u64, other: u64) -> i64;
    fn attack_target_is_this(&mut self, unit: u64, attack: u64) -> bool;
    fn ground_goal_of(&mut self, unit: u64, other: u64) -> i64;
    fn build_goal_target(&mut self, unit: u64) -> i64;
    fn cast_calamity_type(&mut self, unit: u64) -> i64;
    fn gather_goal(&mut self, unit: u64) -> i64;
    fn find_gather_spot(&mut self, unit: u64, goal: u64) -> bool;
    fn set_unload_transport(&mut self, unit: u64, goal: u64);
    fn goal_clone(&mut self, unit: u64, goal: u64) -> i64;
    fn goal_suits(&mut self, unit: u64, goal: u64) -> bool;
    fn goal_start(&mut self, unit: u64, goal: u64);
    fn abandon_goal(&mut self, unit: u64, index: i64);
    fn queue_abandon_front(&mut self, unit: u64, index: i64);
    fn sight_ready(&mut self, unit: u64) -> bool;
    fn gate_is_side_part(&mut self, unit: u64) -> bool;
    fn free_camera(&mut self, unit: u64) -> bool;
    fn create_area_effect(&mut self, unit: u64, template: i64) -> i64;
    fn unit_model_parts(&mut self, unit: u64, other: u64) -> i64;
    fn graphic_num_parts(&mut self, unit: u64, other: u64) -> i64;
}

pub trait CuHost: UnitProperties + UnitServices + UnitActions + crate::units::tech_cases::ResearchHost {
    fn post_jit(&mut self) {
        if let Some(ui) = crate::world::game_hooks::shared().ui.current() {
            ui.update_jit();
        }
    }

    fn affecting_template(
        &mut self,
        effect: crate::ids::AreaEffectHandle,
    ) -> (i32, Option<crate::ids::AreaGraphicHandle>) {
        crate::world::game_hooks::area_records().affecting_template(effect)
    }

    #[cfg(not(test))]
    fn cancel_paths(&mut self, unit: u64) {
        crate::units::waypoints::cancel_paths(unit);
    }

    #[cfg(test)]
    fn cancel_paths(&mut self, _unit: u64) {}

    #[cfg(not(test))]
    fn affecting_effects(&mut self, unit: u64) -> Vec<crate::ids::AreaEffectHandle> {
        crate::units::rec::with_unit(unit, |u| u.complex.mAffectingAreaEffects.items().to_vec()).unwrap_or_default()
    }

    #[cfg(test)]
    fn affecting_effects(&mut self, _unit: u64) -> Vec<crate::ids::AreaEffectHandle> {
        Vec::new()
    }

    #[cfg(not(test))]
    fn effect_origin(&mut self, unit: u64) -> Option<[f32; 2]> {
        crate::units::rec::with_unit(unit, |u| {
            let loc = &u.physical_model.location;
            [loc.m[0][3], loc.m[1][3]]
        })
    }

    #[cfg(test)]
    fn effect_origin(&mut self, _unit: u64) -> Option<[f32; 2]> {
        None
    }

    /// Finish the local edit before invoking any goal destructor. If an earlier
    /// callback populated excess queues, remove them last-first, one at a time.
    #[cfg(not(test))]
    fn update_life(&mut self, unit: u64, change: crate::units::cu_life::LifeUpdate) {
        use crate::units::cu_life::QueueCleanup;
        let mut first = Some(change);
        let mut remaining = 0;
        loop {
            let Some(removed) = crate::units::rec::with_unit_mut(unit, |u| match first.take() {
                Some(change) => change.apply_to_unit(u),
                None => QueueCleanup::pop(u, remaining),
            }) else {
                return;
            };
            match removed {
                QueueCleanup::Done => return,
                QueueCleanup::Removed(queues) => {
                    for mut queue in queues {
                        queue.clear_owned(&mut crate::units::goals::Goals);
                    }
                    return;
                }
                QueueCleanup::Excess(mut queue, count) => {
                    queue.clear_owned(&mut crate::units::goals::Goals);
                    if count == 0 {
                        return;
                    }
                    remaining = count;
                }
            }
        }
    }

    #[cfg(test)]
    fn update_life(&mut self, _unit: u64, _change: crate::units::cu_life::LifeUpdate) {}

    #[cfg(not(test))]
    fn copy_step(&mut self, handles: [u64; 2], step: crate::units::cu_life::CopyStep) {
        if handles[0] == handles[1] || handles.contains(&0) {
            return;
        }
        crate::units::rec::with_units_mut(|units| {
            if let Some((dst, src)) = units.get2_by_handle_mut(handles) {
                step.apply(&mut dst.complex, &src.complex);
            }
        });
    }

    #[cfg(test)]
    fn copy_step(&mut self, _handles: [u64; 2], _step: crate::units::cu_life::CopyStep) {}

    #[cfg(not(test))]
    fn upgrade_limits(&mut self, handle: u64) -> crate::units::cu_life::UpgradeLimits {
        crate::world::unit_class_upgrade::with_upgrade(handle, |u| crate::units::cu_life::UpgradeLimits {
            hit_points: u.fields.mMaxHitPoints,
            power: u.fields.mPower,
            flight_time: u.fields.mFlightTime,
            reload_time: u.fields.mReloadTime,
        })
        .unwrap_or_default()
    }

    #[cfg(test)]
    fn upgrade_limits(&mut self, _handle: u64) -> crate::units::cu_life::UpgradeLimits {
        Default::default()
    }

    /// The random draw has completed. Borrow the class and upgrade together,
    /// then release the world before calling the land-building predicate.
    #[cfg(not(test))]
    fn reset_defaults(&mut self, unit: u64, has_stats: bool) -> crate::units::unit_bulk::EeUnitsComplexResetIn {
        crate::units::host_fwd::with_unit_and_class(unit, |world, record, class| {
            let stats =
                if has_stats { world.upgrade(crate::ids::StatsHandle::opt_u64(record.unit.mStats)) } else { None };
            crate::units::unit_bulk::EeUnitsComplexResetIn {
                reload_time: stats.map_or(0, |s| s.fields.mReloadTime),
                power_regeneration: stats.map_or(0, |s| s.fields.mPowerRegeneration),
                garrison_count: class.map_or(0, |c| c.fields.mInitialGarrisonCount),
                cloakable: class.is_some_and(|c| c.fields.mIsCloakable),
                ..Default::default()
            }
        })
        .unwrap_or_default()
    }

    #[cfg(test)]
    fn reset_defaults(&mut self, _unit: u64, _has_stats: bool) -> crate::units::unit_bulk::EeUnitsComplexResetIn {
        Default::default()
    }

    #[cfg(not(test))]
    fn initial_properties(&mut self, unit: u64, class: u64) -> crate::units::cu_life::InitialProperties {
        let read = |class: &crate::world::UnitClass| crate::units::cu_life::InitialProperties {
            cargo_room: class.fields.mTransportCapacity,
            collision_radius: class.fields.mInnerCollisionSphere,
            category: class.fields.mCategory,
            deletable: class.fields.mIsDeletable,
        };
        if class == 0 {
            crate::units::rec::with_unit_class(unit, |_, cls| read(cls))
        } else {
            crate::units::rec::with_class_ref(class, read)
        }
        .unwrap_or_default()
    }

    #[cfg(test)]
    fn initial_properties(&mut self, _unit: u64, _class: u64) -> crate::units::cu_life::InitialProperties {
        Default::default()
    }

    #[cfg(not(test))]
    fn graphic_components(&mut self, graphic: u64) -> crate::units::cu_life::GraphicComponents {
        crate::world::game_hooks::shared().graphics.components(graphic)
    }

    #[cfg(test)]
    fn graphic_components(&mut self, _graphic: u64) -> crate::units::cu_life::GraphicComponents {
        Default::default()
    }

    /// The tile list in traversal order, detached before the first unit callback.
    fn snapshot_units(&mut self, _tile: u64) -> Vec<u64> {
        Vec::new()
    }

    #[cfg(test)]
    fn record(
        &mut self,
        op: crate::units::cu_records::Trace,
        unit: u64,
        a: u64,
        b: i64,
        c: i64,
        f: &mut [f32; 4],
    ) -> i64;
    #[cfg(test)]
    fn cu(&mut self, op: i32, unit: u64, a: u64, b: i64, c: i64, f: &mut [f32; 4]) -> i64 {
        self.record(crate::units::cu_records::Trace::Other(op), unit, a, b, c, f)
    }
    #[cfg(not(test))]
    fn cu(&mut self, op: i32, unit: u64, a: u64, b: i64, c: i64, f: &mut [f32; 4]) -> i64;

    #[cfg(not(test))]
    fn read_record(&mut self, unit: u64, query: Query) -> i64 {
        query.live(unit)
    }
    #[cfg(test)]
    fn read_record(&mut self, unit: u64, query: Query) -> i64 {
        let (key, a, b) = query.trace(None);
        self.record(key, unit, a, b, 0, &mut [0.0; 4])
    }

    #[cfg(not(test))]
    fn read_peer(&mut self, _unit: u64, peer: u64, query: Query) -> i64 {
        query.live(peer)
    }
    #[cfg(test)]
    fn read_peer(&mut self, unit: u64, peer: u64, query: Query) -> i64 {
        let (key, a, b) = query.trace(Some(peer));
        self.record(key, unit, a, b, 0, &mut [0.0; 4])
    }

    #[cfg(not(test))]
    fn write_record(&mut self, unit: u64, change: Change) -> i64 {
        change.commit(unit)
    }
    #[cfg(test)]
    fn write_record(&mut self, unit: u64, change: Change) -> i64 {
        let (key, a, b, c) = change.trace(None);
        self.record(key, unit, a, b, c, &mut [0.0; 4])
    }

    #[cfg(not(test))]
    fn write_peer(&mut self, _unit: u64, peer: u64, change: Change) -> i64 {
        change.commit(peer)
    }
    #[cfg(test)]
    fn write_peer(&mut self, unit: u64, peer: u64, change: Change) -> i64 {
        let (key, a, b, c) = change.trace(Some(peer));
        self.record(key, unit, a, b, c, &mut [0.0; 4])
    }

    /// Detach the entire list before calling into a peer or releasing a reference.
    #[cfg(not(test))]
    fn take_contacts(&mut self, unit: u64) -> Vec<u64>;

    #[cfg(test)]
    fn take_contacts(&mut self, _unit: u64) -> Vec<u64> {
        Vec::new()
    }

    /// Test recorders only need the length. The game shuffles the borrowed slice directly.
    #[cfg(not(test))]
    fn shuffle_tiles(&mut self, unit: u64, tiles: &mut [[i32; 2]]);
    #[cfg(test)]
    fn shuffle_tiles(&mut self, unit: u64, tiles: &mut [[i32; 2]]) {
        self.record(
            crate::units::cu_records::Trace::ScratchTilesShuffle,
            unit,
            0,
            tiles.len() as i64,
            0,
            &mut [0.0; 4],
        );
    }

    #[cfg(not(test))]
    fn insurance_notice(&mut self, unit: u64, player: u64, _text: &[u8]);
    #[cfg(test)]
    fn insurance_notice(&mut self, unit: u64, player: u64, _text: &[u8]) {
        self.record(crate::units::cu_records::Trace::SInsuranceChatLine, unit, player, 0, 0, &mut [0.0; 4]);
    }

    /// `unit->mPhysicalModel.SetLocation(*m)`.
    #[cfg(not(test))]
    fn pm_set_location(&mut self, unit: u64, m: &[[f32; 4]; 4]);
    #[cfg(test)]
    fn pm_set_location(&mut self, unit: u64, m: &[[f32; 4]; 4]) {
        self.record(
            crate::units::cu_records::Trace::TPmSetLocation,
            unit,
            std::ptr::from_ref(m) as usize as u64,
            0,
            0,
            &mut [0.0; 4],
        );
    }

    /// `target->SetTransformation(*m, true)`.
    #[cfg(not(test))]
    fn set_unit_transformation(&mut self, unit: u64, target: u64, m: &[[f32; 4]; 4]);
    #[cfg(test)]
    fn set_unit_transformation(&mut self, unit: u64, target: u64, m: &[[f32; 4]; 4]) {
        self.record(
            crate::units::cu_records::Trace::UnitSetTransformation,
            unit,
            target,
            std::ptr::from_ref(m) as usize as i64,
            0,
            &mut [0.0; 4],
        );
    }

    /// `EEGetBallisticPitch(unit, unit->mStats, from, to, &pitch) != 0`.
    #[cfg(not(test))]
    fn ballistic_pitch(&mut self, unit: u64, from: [f32; 3], to: [f32; 3]) -> bool;
    #[cfg(test)]
    fn ballistic_pitch(&mut self, unit: u64, from: [f32; 3], to: [f32; 3]) -> bool {
        let points = [from, to];
        self.record(
            crate::units::cu_records::Trace::BallisticPitch,
            unit,
            0,
            0,
            points.as_ptr() as usize as i64,
            &mut [0.0; 4],
        ) != 0
    }

    /// `EELineBlockedAt(unit->mTileX, unit->mTileY, x, y, ...)`.
    #[cfg(not(test))]
    fn line_blocked(&mut self, unit: u64, x: i64, y: i64) -> bool;
    #[cfg(test)]
    fn line_blocked(&mut self, unit: u64, x: i64, y: i64) -> bool {
        let mut out = [0u64; 2];
        self.record(
            crate::units::cu_records::Trace::LineBlocked,
            unit,
            out.as_mut_ptr() as usize as u64,
            x,
            y,
            &mut [0.0; 4],
        ) != 0
    }

    /// `unit->UnloadCargoAt(index, *location)`.
    #[cfg(not(test))]
    fn unload_cargo_at(&mut self, unit: u64, index: i64, location: &[[f32; 4]; 4]) -> i64;
    #[cfg(test)]
    fn unload_cargo_at(&mut self, unit: u64, index: i64, location: &[[f32; 4]; 4]) -> i64 {
        self.record(
            crate::units::cu_records::Trace::UnloadCargoAt,
            unit,
            std::ptr::from_ref(location) as usize as u64,
            index,
            0,
            &mut [0.0; 4],
        )
    }

    /// `unit->UnloadCargoAt(index, *location)` from `UnloadCargoByID`.
    #[cfg(not(test))]
    fn unload_cargo_at_index(&mut self, unit: u64, index: i64, location: &[[f32; 4]; 4]) -> i64;
    #[cfg(test)]
    fn unload_cargo_at_index(&mut self, unit: u64, index: i64, location: &[[f32; 4]; 4]) -> i64 {
        self.record(
            crate::units::cu_records::Trace::UnloadCargoAtIndex,
            unit,
            std::ptr::from_ref(location) as usize as u64,
            index,
            0,
            &mut [0.0; 4],
        )
    }

    /// `EEIsLineToUnitBlocked(units[1], units[0], ...)`.
    #[cfg(not(test))]
    fn line_from_blocked(&mut self, units: [u64; 2]) -> bool;
    #[cfg(test)]
    fn line_from_blocked(&mut self, units: [u64; 2]) -> bool {
        let mut out = [0u64; 2];
        self.record(
            crate::units::cu_records::Trace::LineFromBlocked,
            units[0],
            units[1],
            out.as_mut_ptr() as usize as i64,
            0,
            &mut [0.0; 4],
        ) != 0
    }

    /// `square_ring` or `ring_corners` around `unit`'s footprint.
    #[cfg(not(test))]
    fn scratch_ring(&mut self, unit: u64, corners: bool, out: &mut Vec<crate::units::uu_tiles::Tile>);
    #[cfg(test)]
    fn scratch_ring(&mut self, unit: u64, corners: bool, out: &mut Vec<crate::units::uu_tiles::Tile>) {
        let op = if corners {
            crate::units::cu_records::Trace::ScratchRingCorners
        } else {
            crate::units::cu_records::Trace::ScratchSquareRing
        };
        self.record(op, unit, 0, std::ptr::from_mut(out) as usize as i64, 0, &mut [0.0; 4]);
    }

    /// `gCivPowersManager.GetPower(kCivPowerInsurance, *out)`.
    #[cfg(not(test))]
    fn get_insurance(&mut self, unit: u64, out: &mut crate::tech::civ::EeTechCivPower) -> bool;
    #[cfg(test)]
    fn get_insurance(&mut self, unit: u64, out: &mut crate::tech::civ::EeTechCivPower) -> bool {
        self.record(
            crate::units::cu_records::Trace::GetInsurance,
            unit,
            0,
            std::ptr::from_mut(out) as usize as i64,
            0,
            &mut [0.0; 4],
        ) != 0
    }
}

fn s<H: CuHost + ?Sized>(h: &mut H, op: i32, unit: u64) -> i64 {
    h.cu(op, unit, 0, 0, 0, &mut [0.0; 4])
}

fn sa<H: CuHost + ?Sized>(h: &mut H, op: i32, unit: u64, a: u64) -> i64 {
    h.cu(op, unit, a, 0, 0, &mut [0.0; 4])
}

fn sb<H: CuHost + ?Sized>(h: &mut H, op: i32, unit: u64, b: i64) -> i64 {
    h.cu(op, unit, 0, b, 0, &mut [0.0; 4])
}

fn sab<H: CuHost + ?Sized>(h: &mut H, op: i32, unit: u64, a: u64, b: i64) -> i64 {
    h.cu(op, unit, a, b, 0, &mut [0.0; 4])
}

fn float(bits: i64) -> f32 {
    f32::from_bits(bits as u32)
}

fn bits(value: f32) -> i64 {
    i64::from(value.to_bits())
}

/// `UMFloor`: the nearest integer (`lrintf`), one lower when that is above `value` (compared as a float)
fn floor(value: f32) -> i32 {
    let rounded = ee_base::math::um::lrintf(value);
    if rounded as f32 > value {
        rounded.wrapping_sub(1)
    } else {
        rounded
    }
}

/// `Kill(killed, keep_research, other)`: the dying unit's world released (the statistics, the insurance, its
/// references, cargo, holder, paths, air traffic, parts, death and remains units, goals and effects), then
/// `EEUnit::Kill`.
pub fn kill<H: CuHost + ?Sized>(h: &mut H, unit: u64, killed: bool, keep_research: bool, other: bool) {
    let suppress = keep_research || other;
    if h.read_record(unit, Query::HitPoints) == 0 {
        return;
    }
    h.unit_taken(unit, suppress);
    if killed && s(h, EE_UNITS_CU_WORLD_CLEARING, unit) == 0 {
        let set = sb(h, EE_UNITS_CU_UNIT_SET, unit, 0x92) as u64;
        if set != 0 && sa(h, EE_UNITS_CU_SET_HAS_TYPE, unit, set) != 0 {
            let mut i: u32 = 0;
            while i64::from(i as u16) < s(h, EE_UNITS_CU_NUM_PLAYERS, unit) {
                let player = sb(h, EE_UNITS_CU_PLAYER_AT, unit, i64::from(i)) as u64;
                if player != 0 && h.read_record(unit, Query::EnemyState(player)) == 1 {
                    h.update_free_unit_power(unit, player);
                }
                i = i.wrapping_add(1);
            }
        }
    }
    if h.read_record(unit, Query::Class(ClassField::Inactive)) != 0 {
        h.activate(unit);
    }
    let mut refund = true;
    if h.read_record(unit, Query::PreviousPart) == 0 && !h.shutting_down(unit) {
        let state = h.swap_kind(unit) as i32;
        let special = (5..=8).contains(&state);
        if state != 1 {
            if killed || special {
                if h.read_record(unit, Query::Class(ClassField::UnitType)) != UNIT_TYPE_PATH_POINT && !special {
                    let category = h.read_record(unit, Query::Class(ClassField::Category));
                    let series = if BUILDING_CATEGORIES.contains(&category) { 1 } else { 4 };
                    h.reset_statistics(unit, series);
                }
                let series = h.add_dead_statistic(unit);
                if series != 0 {
                    h.lower_statistics(unit, series);
                }
            } else {
                refund = false;
            }
        }
    }
    // the insurance power's record (units round 14: the body's, was a C++ scratch static)
    let mut power = crate::tech::civ::EeTechCivPower::default();
    if refund
        && killed
        && !suppress
        && h.has_insurance(unit)
        && h.get_insurance(unit, &mut power)
        && sb(h, EE_UNITS_CU_INSURANCE_COVERS, unit, i64::from(power.mUnitSet)) != 0
        && (h.read_record(unit, Query::Class(ClassField::UnitType)) != UNIT_TYPE_FARM
            || h.read_record(unit, Query::Built) != 0)
    {
        sb(h, EE_UNITS_CU_PAY_INSURANCE, unit, i64::from(power.mAmount.to_bits()));
    }
    let attacker = h.read_record(unit, Query::LastAttacker) as u64;
    if attacker != 0 {
        h.dereference(unit, attacker);
    }
    h.write_record(unit, Change::Link(Link::LastAttacker, 0));
    let owner = h.read_record(unit, Query::Owner) as u64;
    if owner != 0 {
        h.dereference(unit, owner);
    }
    h.write_record(unit, Change::Link(Link::Owner, 0));
    s(h, EE_UNITS_CU_UPDATE_JIT, unit);
    crate::units::cu_world::clear_contacts(h, unit);
    s(h, EE_UNITS_CU_KILL_CARGO, unit);
    h.write_record(unit, Change::Field(Field::ClearGarrison));
    if h.read_record(unit, Query::Holder) != 0 {
        s(h, EE_UNITS_CU_HOLDER_RELEASE, unit);
        let holder = h.read_record(unit, Query::Holder) as u64;
        if holder != 0 {
            h.dereference(unit, holder);
        }
        h.write_record(unit, Change::Link(Link::Holder, 0));
    } else {
        crate::units::cu_world::release_held_units(h, unit);
    }
    h.cancel_paths(unit);
    h.drop_path(unit);
    let traffic = h.read_record(unit, Query::Class(ClassField::AirTrafficType));
    if traffic != 0 {
        if h.is_air_base(unit) {
            h.atc_remove_airport(unit, traffic);
        } else {
            h.atc_remove_cargo(unit, traffic);
        }
    }
    h.write_record(unit, Change::Field(Field::ClearCollision));
    sb(h, EE_UNITS_CU_START_ACTION, unit, if killed { 6000 } else { 6003 });
    s(h, EE_UNITS_CU_ACTION_CHANGED, unit);
    let next = h.read_record(unit, Query::NextPart) as u64;
    if next != 0 {
        sab(h, EE_UNITS_CU_KILL_PART, unit, next, i64::from(killed));
    }
    if !suppress {
        if h.read_record(unit, Query::Class(ClassField::HasDeathSpawn)) != 0
            && s(h, EE_UNITS_CU_WORLD_CLEARING, unit) == 0
            && !h.free_camera(unit)
        {
            s(h, EE_UNITS_CU_CREATE_DEATH_UNIT, unit);
        }
        if h.read_record(unit, Query::Class(ClassField::HasRemains)) != 0
            && h.read_record(unit, Query::Class(ClassField::IsProjectile)) == 0
            && s(h, EE_UNITS_CU_WORLD_CLEARING, unit) == 0
            && !h.free_camera(unit)
        {
            s(h, EE_UNITS_CU_CREATE_REMAINS_UNIT, unit);
        }
    }
    if h.read_record(unit, Query::Container) != 0 {
        s(h, EE_UNITS_CU_CONTAINER_RELEASE, unit);
    }
    s(h, EE_UNITS_CU_CLEAR_GATHERED, unit);
    crate::units::cu_world::set_blocking_unit(h, unit, 0);
    crate::units::cu_world::set_last_resource(h, unit, 0);
    if !keep_research {
        s(h, EE_UNITS_CU_CANCEL_QUEUED_PRODUCTION, unit);
    }
    clear_goal_queues(h, unit);
    s(h, EE_UNITS_CU_AFFECTING_KEEP_STRONGEST, unit);
    s(h, EE_UNITS_CU_AFFECTING_CLEAR, unit);
    s(h, EE_UNITS_CU_AFFECTING_ITEMS_CLEAR, unit);
    s(h, EE_UNITS_CU_AREA_EFFECTS_CLEAR, unit);
    s(h, EE_UNITS_CU_AREA_EFFECTS_ITEMS_CLEAR, unit);
    s(h, EE_UNITS_CU_RELEASE_CONVERSION_EFFECT, unit);
    s(h, EE_UNITS_CU_RELEASE_HEAL_EFFECT, unit);
    h.write_record(unit, Change::Field(Field::Tinted(false)));
    s(h, EE_UNITS_CU_RELEASE_FIRE_EFFECT, unit);
    h.write_record(unit, Change::Field(Field::ClearGoal));
    h.write_record(unit, Change::Field(Field::ClearActiveGoal));
    let flags = i64::from(killed) | i64::from(keep_research) << 1 | i64::from(other) << 2;
    sb(h, EE_UNITS_CU_UNIT_KILL, unit, flags);
}

/// `for (i = 0; i < mGoalQueues.size(); i++) ClearGoalQueue(i)` (the size asked each pass)
fn clear_goal_queues<H: CuHost + ?Sized>(h: &mut H, unit: u64) {
    let mut i: i64 = 0;
    while i < s(h, EE_UNITS_CU_GOAL_QUEUE_COUNT, unit) {
        sb(h, EE_UNITS_CU_CLEAR_GOAL_QUEUE, unit, i);
        i += 1;
    }
}

/// A pointer member's `if (m) m->Dereference(); m = NULL;`.
fn release<H: CuHost + ?Sized>(h: &mut H, unit: u64, get: Query, clear: Link) {
    let object = h.read_record(unit, get) as u64;
    if object != 0 {
        h.dereference(unit, object);
    }
    h.write_record(unit, Change::Link(clear, 0));
}

/// A pointer member's `if (m) { m->Dereference(); m = NULL; }`.
fn release_set<H: CuHost + ?Sized>(h: &mut H, unit: u64, get: Query, clear: Link) {
    let object = h.read_record(unit, get) as u64;
    if object != 0 {
        h.dereference(unit, object);
        h.write_record(unit, Change::Link(clear, 0));
    }
}

/// `Invalidate()`: the unit removed from play (its path, goals, queues, sound and every unit reference it holds),
/// then `EEUnit::Remove` and the class's buttons.
pub fn invalidate<H: CuHost + ?Sized>(h: &mut H, unit: u64) {
    if h.read_record(unit, Query::Research) != TECH_NONE {
        sb(h, EE_UNITS_CU_PLAY_EFFECT, unit, 100000);
    }
    h.drop_path(unit);
    s(h, EE_UNITS_CU_SOUND_STOP, unit);
    if h.read_record(unit, Query::Sound) != 0 {
        s(h, EE_UNITS_CU_SOUND_DEREFERENCE, unit);
    }
    h.write_record(unit, Change::Field(Field::Sound(None)));
    clear_goal_queues(h, unit);
    let mut j: i64 = 0;
    while j < h.read_record(unit, Query::TargetCount) {
        sb(h, EE_UNITS_CU_BUILD_TARGET_DEREFERENCE, unit, j);
        j += 1;
    }
    h.write_record(unit, Change::Field(Field::ClearBuildTargets));
    release(h, unit, Query::Owner, Link::Owner);
    release(h, unit, Query::LastAttacker, Link::LastAttacker);
    if h.read_record(unit, Query::PatrolGroup) != 0 {
        s(h, EE_UNITS_CU_PATROL_REMOVE, unit);
        if h.read_record(unit, Query::PatrolGroup) != 0 {
            s(h, EE_UNITS_CU_PATROL_DEREFERENCE, unit);
            h.write_record(unit, Change::Field(Field::PatrolGroup(None)));
        }
    }
    release_set(h, unit, Query::PreviousPart, Link::PreviousPart);
    release_set(h, unit, Query::NextPart, Link::NextPart);
    release_set(h, unit, Query::HomeBase, Link::HomeBase);
    release_set(h, unit, Query::Container, Link::Container);
    release_set(h, unit, Query::Mine, Link::Mine);
    release(h, unit, Query::Owner, Link::Owner);
    release(h, unit, Query::LastAttacker, Link::LastAttacker);
    crate::units::cu_world::clear_contacts(h, unit);
    h.write_record(unit, Change::Field(Field::ClearActiveGoal));
    h.write_record(unit, Change::Field(Field::ClearGoal));
    if h.read_record(unit, Query::Holder) != 0 {
        s(h, EE_UNITS_CU_HOLDER_RELEASE, unit);
        s(h, EE_UNITS_CU_CLEAR_HOLDER, unit);
    } else {
        crate::units::cu_world::release_held_units(h, unit);
    }
    h.write_record(unit, Change::Field(Field::ClearIgnored));
    if h.read_record(unit, Query::Sound) != 0 {
        s(h, EE_UNITS_CU_SOUND_STOP, unit);
        s(h, EE_UNITS_CU_RELEASE_SOUND, unit);
    }
    s(h, EE_UNITS_CU_UNIT_REMOVE, unit);
    if !h.is_land_building(unit)
        || h.read_record(unit, Query::Built) != 0
        || ((s(h, EE_UNITS_CU_WORLD_CLEARING, unit) != 0 || h.shutting_down(unit))
            && h.read_record(unit, Query::Foundation) != 0)
    {
        s(h, EE_UNITS_CU_UNLOAD_BUTTONS, unit);
    }
    h.write_record(unit, Change::Field(Field::Foundation(false)));
}

/// `StartProduction()`: the build queue's first available entry started (its effect, the production time, the
/// JIT notice); unavailable entries are dropped and refunded.
pub fn start_production<H: CuHost + ?Sized>(h: &mut H, unit: u64) {
    let mut time_scale: f32 = 1.0;
    loop {
        if h.read_record(unit, Query::Built) == 0 {
            return;
        }
        let mut technology = h.read_record(unit, Query::Technology(0));
        let flags = h.read_record(unit, Query::FrontFlag);
        let mut node = h.research_node(unit, technology);
        if h.node_available(unit, node) {
            let mut allowed = h.can_produce(unit, technology);
            if !allowed {
                return;
            }
            if h.node_makes_unit(unit, node) {
                let kind = h.node_unit_class(unit, node);
                let class = h.read_record(unit, Query::LookupClass(kind as i32)) as u64;
                time_scale = h.build_time_scale(unit, kind);
                if sa(h, EE_UNITS_CU_CLASS_IS_AIRCRAFT, unit, class) != 0 {
                    let weight = h.read_record(unit, Query::SelectedClass(class, ClassField::Weight)) as i32;
                    let capacity = h.read_record(unit, Query::AtcCargo(class, 0)) as i32;
                    let used = h.read_record(unit, Query::AtcCargo(class, 1)) as i32;
                    allowed = weight <= capacity.wrapping_sub(used);
                }
            }
            if !allowed {
                return;
            }
            if h.node_makes_unit(unit, node) {
                let kind = h.node_unit_class(unit, node);
                let class = h.read_record(unit, Query::LookupClass(kind as i32)) as u64;
                if h.read_record(unit, Query::SelectedClass(class, ClassField::UnsignedType)) == UNIT_TYPE_CITIZEN
                    && h.random(unit) >= 0.5
                {
                    let other = h.read_record(unit, Query::LookupClass(UNIT_TYPE_FEMALE_CITIZEN as i32)) as u64;
                    if other != 0 {
                        let female = h.read_record(unit, Query::SelectedClass(other, ClassField::Technology));
                        if h.research_node(unit, female) != 0 {
                            let female = h.read_record(unit, Query::SelectedClass(other, ClassField::Technology));
                            let available = h.research_node(unit, female);
                            if h.node_available(unit, available) {
                                technology = h.read_record(unit, Query::SelectedClass(other, ClassField::Technology));
                            }
                        }
                    }
                }
            }
            sb(h, EE_UNITS_CU_PLAY_EFFECT, unit, technology);
            let time = if h.read_record(unit, Query::InstantBuild) == 0 {
                if flags & 1 == 0 || !h.node_makes_unit(unit, node) {
                    let build = h.node_build_time(unit, node);
                    ee_base::math::um::lrintf(build as f32 * time_scale)
                } else {
                    2
                }
            } else {
                1
            };
            h.write_record(unit, Change::Field(Field::ProductionTime(time)));
            if h.node_unit_class(unit, node) as i32 <= 0 {
                h.post_jit();
            }
            h.write_record(unit, Change::Field(Field::RemoveProduction(0)));
            return;
        }
        while !h.node_available(unit, node) {
            // every dropped entry is refunded, the last one too
            h.write_record(unit, Change::Field(Field::RemoveProduction(0)));
            if h.node_unit_class(unit, node) as i32 <= 0 {
                h.post_jit();
            }
            sab(h, EE_UNITS_CU_REFUND_TECHNOLOGY, unit, node, bits(1.0));
            if h.read_record(unit, Query::QueueEmpty) != 0 {
                break;
            }
            let front = h.read_record(unit, Query::Technology(0));
            node = h.research_node(unit, front);
        }
        if h.read_record(unit, Query::QueueEmpty) != 0 {
            return;
        }
    }
}

// Clearing a foundation does not need a command stream. Walk the same part
// chain and retain the original player read and flag write for each part.
fn clear_built_parts<H: CuHost + ?Sized>(h: &mut H, unit: u64) {
    let mut part = unit;
    loop {
        h.part_owner(unit, part);
        h.write_peer(unit, part, Change::Field(Field::Built(false)));
        part = h.read_peer(unit, part, Query::NextPart) as u64;
        if part == 0 {
            return;
        }
    }
}

// A fresh completion can send local input before the next part is visited.
// Do not defer submission until the loop returns.
fn set_built_with<H: CuHost + ?Sized>(
    h: &mut H,
    unit: u64,
    update_sight: bool,
    load_buttons: bool,
    mut replant: impl FnMut(&mut H, u32),
) {
    let mut part = unit;
    loop {
        let player = h.part_owner(unit, part);
        if h.read_peer(unit, part, Query::Built) == 0 {
            if h.part_is_land_building(unit, part) && update_sight {
                h.part_sight_off(unit, part);
            }
            h.write_peer(unit, part, Change::Field(Field::Built(true)));
            if update_sight {
                h.part_sight_on(unit, part);
            }
            if player != 0 {
                let traffic = h.read_peer(unit, part, Query::Class(ClassField::AirTrafficType));
                if traffic != 0 {
                    h.cu(EE_UNITS_CU_PART_ATC_ADD_AIRPORT, unit, part, player, traffic, &mut [0.0; 4]);
                }
                sab(h, EE_UNITS_CU_PART_UNIT_COMPLETED, unit, part, player);
                let kind = h.read_peer(unit, part, Query::Class(ClassField::UnitType));
                if kind == UNIT_TYPE_GRANARY_IMPROVED || kind == UNIT_TYPE_GRANARY {
                    let unit_id = h.read_record(part, Query::UnitId) as u32;
                    replant(h, unit_id);
                }
            }
            if load_buttons {
                sa(h, EE_UNITS_CU_PART_LOAD_BUTTONS, unit, part);
            }
        } else {
            h.write_peer(unit, part, Change::Field(Field::Built(true)));
        }
        h.write_peer(unit, part, Change::Field(Field::Paid));
        part = h.read_peer(unit, part, Query::NextPart) as u64;
        if part == 0 {
            return;
        }
    }
}

/// `StartAction(action)`: a dying unit (not a land building) refuses any non-dying action; else the camouflage
/// and the class's action.
pub fn start_action<H: CuHost + ?Sized>(h: &mut H, unit: u64, action: i64) {
    if h.read_record(unit, Query::HasCommand) != 0 && !h.is_land_building(unit) {
        let current = s(h, EE_UNITS_CU_COMMAND_TYPE, unit) as u32;
        let wanted = action as u32;
        if (ACTION_DYING..=ACTION_KILL).contains(&current) && !(ACTION_DYING..=ACTION_KILL).contains(&wanted) {
            return;
        }
    }
    sb(h, EE_UNITS_CU_UPDATE_CAMOUFLAGE, unit, action);
    sb(h, EE_UNITS_CU_SET_COMMAND, unit, action);
}

/// `SetAnimation(part, frame, paused)`: the animation and frame switched (not twice the same death or idle), the
/// sound stopped, the new frame's sound played.
pub fn set_animation<H: CuHost + ?Sized>(h: &mut H, unit: u64, part: i64, frame: i64, paused: bool) {
    let model = h.model(unit);
    let frame = if frame == -1 { sab(h, EE_UNITS_CU_MODEL_START_FRAME, unit, model, part) } else { frame };
    let animation = h.read_record(unit, Query::Animation);
    if animation == 0xd && part == animation {
        return;
    }
    if animation == 2 && part == 2 {
        return;
    }
    h.write_record(unit, Change::Field(Field::Animation(part as u32)));
    if h.read_record(unit, Query::Foundation) == 0 {
        sab(h, EE_UNITS_CU_PM_SET_MODEL, unit, model, part);
        sb(h, EE_UNITS_CU_PM_SET_FRAME, unit, frame);
    }
    h.write_record(unit, Change::Field(Field::ClearAnimationTime));
    h.write_record(unit, Change::Field(Field::PauseAnimation(paused)));
    let next = if frame == sab(h, EE_UNITS_CU_MODEL_LAST_FRAME, unit, model, part) {
        sab(h, EE_UNITS_CU_MODEL_START_FRAME, unit, model, part)
    } else {
        frame.wrapping_add(1)
    };
    sb(h, EE_UNITS_CU_SET_NEXT_FRAME, unit, next);
    if h.read_record(unit, Query::Sound) != 0 {
        s(h, EE_UNITS_CU_SOUND_STOP_UNLESS_LOOPING, unit);
        s(h, EE_UNITS_CU_RELEASE_SOUND, unit);
    }
    if paused {
        return;
    }
    let current = h.model_frame(unit);
    let sound = if current == sab(h, EE_UNITS_CU_MODEL_SOUND1_FRAME, unit, model, part) {
        sab(h, EE_UNITS_CU_MODEL_SOUND1, unit, model, part)
    } else if current == sab(h, EE_UNITS_CU_MODEL_SOUND2_FRAME, unit, model, part) {
        sab(h, EE_UNITS_CU_MODEL_SOUND2, unit, model, part)
    } else {
        return;
    } as u64;
    if sound == 0 {
        return;
    }
    let mut f = [0.0; 4];
    h.cu(EE_UNITS_CU_SOUND_PARAMETERS, unit, sound, 0, 0, &mut f);
    h.cu(EE_UNITS_CU_PLAY_FRAME_SOUND, unit, sound, 0, 0, &mut f);
    if h.read_record(unit, Query::Sound) != 0 {
        s(h, EE_UNITS_CU_SOUND_DEREFERENCE, unit);
    }
}

/// `PayInsurance(fraction)`: the class's technology refunded to the player by `fraction`, its five resources'
/// insurance totals raised by what came back; the current player sees the emitter and a notice per resource
/// whose total grew (past 20, only when it passes one of the thresholds, the highest passed shown).
#[allow(clippy::needless_range_loop)] // the original's index loops over its two copies
pub fn pay_insurance<H: CuHost + ?Sized>(h: &mut H, unit: u64, fraction: f32) {
    let player = h.unit_player(unit);
    let node = h.class_tech_node(unit, player);
    if node == 0 {
        return;
    }
    let mut old_totals = [0i32; 5];
    let mut old_resources = [0i32; 5];
    for i in 0..5 {
        old_totals[i] = sab(h, EE_UNITS_CU_REFUND_TOTAL, unit, player, i as i64) as i32;
    }
    for i in 0..5 {
        old_resources[i] = sab(h, EE_UNITS_CU_RESOURCE, unit, player, i as i64 + 2) as i32;
    }
    sab(h, EE_UNITS_CU_PLAYER_REFUND_TECHNOLOGY, unit, node, bits(fraction));
    for i in 0..5 {
        let total = sab(h, EE_UNITS_CU_REFUND_TOTAL, unit, player, i as i64) as i32;
        let resource = sab(h, EE_UNITS_CU_RESOURCE, unit, player, i as i64 + 2) as i32;
        let value = total.wrapping_add(resource.wrapping_sub(old_resources[i]));
        h.cu(EE_UNITS_CU_SET_REFUND_TOTAL, unit, player, i as i64, i64::from(value), &mut [0.0; 4]);
    }
    let player = h.unit_player(unit);
    if player != h.current_player_handle(unit) {
        return;
    }
    h.disband_effect(unit);
    for resource in 2..7i64 {
        let k = (resource - 2) as usize;
        let value = sab(h, EE_UNITS_CU_REFUND_TOTAL, unit, player, resource - 2) as i32;
        if value == old_totals[k] {
            continue;
        }
        let mut shown = value;
        if value >= 20 {
            let mut notify = false;
            for threshold in REFUND_THRESHOLDS {
                if old_totals[k] < threshold && threshold <= value {
                    notify = true;
                    shown = threshold;
                }
            }
            if !notify {
                continue;
            }
        }
        crate::units::cu_small::insurance_chat(h, unit, player, resource, i64::from(shown));
        let sound = h.insurance_sound(unit) as u64;
        if sound != 0 {
            h.play_at_volume(unit, sound);
        }
    }
}

/// `FindContacts()`: the living collidable units under the unit's footprint in the same layer (fliers with
/// fliers, the air category with itself, the same sea and space domains, no planet spaceship in space) become
/// mutual contacts.
pub fn find_contacts<H: CuHost + ?Sized>(h: &mut H, unit: u64) {
    let size = float(h.read_record(unit, Query::Class(ClassField::InnerSphere)));
    let mut radius = size;
    let flies = sa(h, EE_UNITS_CU_FLIES_OVER, unit, 0) != 0;
    let air = h.read_record(unit, Query::SelectedClass(0, ClassField::AirCategory)) != 0;
    let x = h.location_x(unit);
    let y = h.location_y(unit);
    if size >= MINIMUM_FOOTPRINT {
        radius = size + size;
    }
    // `theRadius * 0.5` and `theRadius < 0.5` in double, stored back to the float
    radius = (f64::from(radius) * 0.5) as f32;
    if f64::from(radius) < 0.5 {
        radius = 0.5;
    }
    let (min_x, max_x) = (floor(x - radius), floor(x + radius));
    let (min_y, max_y) = (floor(y - radius), floor(y + radius));
    let domains = h.read_record(unit, Query::SelectedClass(0, ClassField::Domains));
    let category = h.read_record(unit, Query::SelectedClass(0, ClassField::Category));
    for tx in min_x..=max_x {
        for ty in min_y..=max_y {
            let tile = h.cu(EE_UNITS_CU_MAP_TILE, unit, 0, i64::from(tx), i64::from(ty), &mut [0.0; 4]) as u64;
            if tile == 0 {
                continue;
            }
            for handle in h.snapshot_units(tile) {
                let other = h.complex_unit(unit, handle);
                if other == 0
                    || other == unit
                    || h.read_peer(unit, other, Query::CollisionFlag) == 0
                    || h.read_peer(unit, other, Query::HitPoints) <= 0
                    || h.other_is_foundation(unit, other)
                {
                    continue;
                }
                let class = h.read_peer(unit, other, Query::Class(ClassField::Handle)) as u64;
                let same_layer = flies == (sa(h, EE_UNITS_CU_FLIES_OVER, unit, class) != 0)
                    && air == (h.read_record(unit, Query::SelectedClass(class, ClassField::AirCategory)) != 0)
                    && ((domains ^ h.read_record(unit, Query::SelectedClass(class, ClassField::Domains))) & 0xc) == 0
                    && !((domains & MOVEMENT_SPACE) != 0
                        && (category == CATEGORY_PLANET_SPACESHIP
                            || h.read_record(unit, Query::SelectedClass(class, ClassField::Category))
                                == CATEGORY_PLANET_SPACESHIP));
                if same_layer {
                    sab(h, EE_UNITS_CU_ADD_CONTACT, unit, unit, other as i64);
                    sab(h, EE_UNITS_CU_ADD_CONTACT, unit, other, unit as i64);
                }
            }
        }
    }
}

/// Runs body `what` on the complex unit `unit` (`a`, `b`, `c` its arguments as its C++ member takes them; a float
/// as its bits).
pub fn run<H: crate::units::cu_cargo::CuCargoHost + ?Sized>(
    h: &mut H,
    what: i32,
    unit: u64,
    a: i64,
    b: i64,
    c: i64,
) -> i64 {
    match what {
        EE_UNITS_CU_DO_KILL => kill(h, unit, a & 1 != 0, a & 2 != 0, a & 4 != 0),
        EE_UNITS_CU_DO_INVALIDATE => invalidate(h, unit),
        EE_UNITS_CU_DO_START_PRODUCTION => start_production(h, unit),
        EE_UNITS_CU_DO_START_ACTION => start_action(h, unit, a),
        EE_UNITS_CU_DO_SET_ANIMATION => set_animation(h, unit, a, b, c != 0),
        EE_UNITS_CU_DO_PAY_INSURANCE => pay_insurance(h, unit, float(a)),
        EE_UNITS_CU_DO_FIND_CONTACTS => find_contacts(h, unit),
        _ => {
            return crate::units::cu_cargo::run(h, what, unit, a, b, c)
                .or_else(|| crate::units::cu_life::run(h, what, unit, a, b, c))
                .unwrap_or(0)
        }
    }
    0
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use std::os::raw::c_void;

    /// the game's host (the other cu_* modules' extern functions use it too)
    #[derive(Default)]
    pub(crate) struct Game {
        geometry: crate::units::cu_more::Geometry,
    }

    impl crate::units::cu_cargo::CuCargoHost for Game {
        fn find_placement(&mut self, p: &crate::units::cu_cargo::Placement, m: &mut [[f32; 4]; 4]) -> bool {
            let origin = [0.0f32; 3];
            crate::units::uu_ffi::ee_units_uu_find_placement(
                origin,
                p.unit,
                0,
                p.x,
                p.y,
                p.size,
                p.rings,
                u8::from(p.corners),
                u8::from(p.include_center),
                u8::from(p.face_point),
                u8::from(p.linked),
                m,
                0,
            ) != 0
        }
    }

    use crate::units::cu_life::{EE_UNITS_CU_FANATICISM_PARAM, EE_UNITS_CU_FANATICISM_PERIOD};

    impl CuHost for Game {
        fn snapshot_units(&mut self, tile: u64) -> Vec<u64> {
            crate::units::host_fwd::with_tile(tile, crate::world::Tile::unit_snapshot).unwrap_or_default()
        }

        fn take_contacts(&mut self, unit: u64) -> Vec<u64> {
            crate::units::rec::with_unit_mut(unit, crate::world::unit::Unit::take_contacts).unwrap_or_default()
        }

        fn shuffle_tiles(&mut self, _unit: u64, tiles: &mut [[i32; 2]]) {
            crate::units::uu_direct::ai_random_shuffle(tiles, crate::units::uc_view::physics_random_range);
        }

        fn insurance_notice(&mut self, _unit: u64, player: u64, text: &[u8]) {
            if let Some(colour) = crate::units::rec::with_player(player, |p| p.color()) {
                crate::world::game_hooks::shared()
                    .ui
                    .post_chat(crate::world::ui_posts::ChatMessage::insurance(colour, text));
            }
        }

        fn cu(&mut self, op: i32, unit: u64, a: u64, b: i64, c: i64, f: &mut [f32; 4]) -> i64 {
            match op {
                // the fanaticism effect's period and colour parameters 1..6 (was EECuFanaticismParam)
                EE_UNITS_CU_FANATICISM_PERIOD | EE_UNITS_CU_FANATICISM_PARAM => {
                    let e = crate::world::game_hooks::shared()
                        .graphic_effects
                        .fields(crate::game_ids::EEGraphicEffectID::kGraphicEffectFanaticismEffect as u32)
                        .unwrap_or_default();
                    if op == EE_UNITS_CU_FANATICISM_PERIOD {
                        return e.mIntParam1 as i64;
                    }
                    let p = match b {
                        1 => e.mParam1,
                        2 => e.mParam2,
                        3 => e.mParam3,
                        4 => e.mParam4,
                        5 => e.mParam5,
                        _ => e.mParam6,
                    };
                    return i64::from(p.to_bits());
                }
                // HasSwimAnimation(), IsSwimming() (pm_host.rs; were EEPhysics.cpp's members)
                crate::units::cu_world::EE_UNITS_CU_HAS_SWIM_ANIMATION => {
                    return i64::from(crate::units::pm_host::has_swim_animation(unit))
                }
                crate::units::cu_world::EE_UNITS_CU_IS_SWIMMING => {
                    return i64::from(crate::units::pm_host::is_swimming(unit))
                }
                _ => {}
            }
            if let Some(v) = crate::units::cu_fwd_view::cu_fwd(&mut self.geometry, op, unit, a, b, c, f) {
                return v;
            }
            // SAFETY: the statement on the objects its body passed (unverified: census-laundering.md)
            if let Some(v) = unsafe { crate::units::cu_view::cu_view(op, unit, a, b, c, f) } {
                return v;
            }
            // Unhandled statements were no-ops in the legacy dispatcher.
            0
        }

        fn pm_set_location(&mut self, unit: u64, m: &[[f32; 4]; 4]) {
            crate::units::host_fwd::set_unit_transform(unit, *m);
        }

        fn set_unit_transformation(&mut self, _unit: u64, target: u64, m: &[[f32; 4]; 4]) {
            crate::units::u12a_small::game::set_transformation_of(target, m, true);
        }

        fn ballistic_pitch(&mut self, unit: u64, from: [f32; 3], to: [f32; 3]) -> bool {
            let stats =
                crate::units::rec::with_unit(unit, |u| crate::ids::StatsHandle::opt_u64(u.unit.mStats)).unwrap_or(0);
            let mut pitch = 0.0f32;
            crate::units::uu_fill::game::ee_units_lf_ballistic_pitch(unit, stats, from, to, &mut pitch) != 0
        }

        fn line_blocked(&mut self, unit: u64, x: i64, y: i64) -> bool {
            let (tx, ty) = crate::units::rec::with_unit(unit, |u| (u.rts.mTileX, u.rts.mTileY)).unwrap_or((0, 0));
            let (mut wall, mut bx, mut by) = (0u64, 0i32, 0i32);
            crate::units::uu_adapt::ee_units_uu_line_blocked_at(tx, ty, x as i32, y as i32, &mut wall, &mut bx, &mut by)
        }

        fn unload_cargo_at(&mut self, unit: u64, index: i64, location: &[[f32; 4]; 4]) -> i64 {
            crate::units::cu_cargo::unload_cargo_at(self, unit, index as u32 as i64, location)
        }

        fn unload_cargo_at_index(&mut self, unit: u64, index: i64, location: &[[f32; 4]; 4]) -> i64 {
            crate::units::cu_cargo::unload_cargo_at(self, unit, index as u32 as i64, location)
        }

        fn line_from_blocked(&mut self, units: [u64; 2]) -> bool {
            let (mut blocker, mut bx, mut by) = (0u64, 0i32, 0i32);
            crate::units::uu_line::game::ee_units_lf_line_blocked(units[1], units[0], &mut blocker, &mut bx, &mut by)
                != 0
        }

        fn scratch_ring(&mut self, unit: u64, corners: bool, out: &mut Vec<crate::units::uu_tiles::Tile>) {
            let (x, y, size) =
                crate::units::rec::with_unit_class(unit, |u, cls| (u.rts.mTileX, u.rts.mTileY, cls.fields.mTileSize))
                    .unwrap_or((0, 0, 0));
            *out = if corners {
                crate::units::uu_ffi::ring_corners(0, x, y, size, size, true)
            } else {
                crate::units::uu_ffi::square_ring(x, y, size, size, true)
            };
        }

        fn get_insurance(&mut self, _unit: u64, out: &mut crate::tech::civ::EeTechCivPower) -> bool {
            const KCIV_POWER_INSURANCE: i32 = 45;
            let found = crate::tech::civ::with_tables(|t| t.power(KCIV_POWER_INSURANCE).copied());
            *out = found.unwrap_or_default();
            found.is_some()
        }
    }

    /// Safe typed `UnloadCargoAt(index, location)` entry point.
    pub fn unload_cargo_at_matrix(unit: u64, index: i64, location: &[[f32; 4]; 4]) -> i64 {
        crate::units::cu_cargo::unload_cargo_at(&mut Game::default(), unit, index as u32 as i64, location)
    }

    /// Safe typed `UnloadCargoByID(id, location)` entry point.
    pub fn unload_cargo_by_id_matrix(unit: u64, id: i64, location: &[[f32; 4]; 4]) -> u64 {
        crate::units::cu_world::unload_cargo_by_id(&mut Game::default(), unit, id, location)
    }

    /// Removing the built flag does not update sight, load buttons or send local input.
    pub fn clear_built(unit: u64) {
        clear_built_parts(&mut Game::default(), unit);
    }

    /// Complete the unit using the initiating command's synchronous local input.
    pub fn set_built_with_input(
        unit: u64,
        built: bool,
        update_sight: bool,
        load_buttons: bool,
        mut input: impl FnMut(u32),
    ) {
        if built {
            set_built_with(&mut Game::default(), unit, update_sight, load_buttons, |_, id| input(id));
        } else {
            clear_built(unit);
        }
    }

    /// Safe internal entry for `EE_UNITS_CU_DO_*` bodies on `unit`.
    pub(crate) fn run_body(action: i32, unit: u64, args: (i64, i64, i64)) -> i64 {
        run(&mut Game::default(), action, unit, args.0, args.1, args.2)
    }

    /// `EEComplexUnit`'s body `what` (`EE_UNITS_CU_DO_*`) on `unit`.
    ///
    /// # Safety
    /// `unit` is a live `EEComplexUnit`, on the simulation thread.
    pub fn ee_units_cu_body(what: i32, unit: *mut c_void, a: i64, b: i64, c: i64) -> i64 {
        run(&mut Game::default(), what, unit as usize as u64, a, b, c)
    }
}

#[cfg(test)]
#[path = "cu_recorder.rs"]
mod recorder;

#[cfg(test)]
#[path = "cu_body_tests.rs"]
mod tests;
