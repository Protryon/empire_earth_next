//! Simple and complex units forward member calls directly to the Rust implementation.
//! The unit's object kind selects the implementation of virtual calls. This module also
//! manages arena holder counts and writes unit values to the out-of-sync dump.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use std::os::raw::c_void;
use std::ptr::null_mut;

use crate::units::cls_dispatch::*;
use crate::units::cu_small::*;
use crate::units::eu_body::*;
use crate::units::eu_more::{self, game::Game as Simple};
use crate::units::host_fwd::graphic_effect;
use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
use crate::units::rec::{with_unit, with_units, with_units_mut};
use crate::units::uc_body::UnitEdit;
use crate::units::uck_kinds::EE_UNITS_UCK_DO_ACTION_CHANGED;
use crate::units::uu_cloak::EE_UNITS_CK_DO_REMOVE_CLOAK_EFFECT;

pub(crate) fn p(h: u64) -> *mut c_void {
    h as usize as *mut c_void
}

/// Resolves `unit` to its [`crate::ids::UnitId`] once and runs `f` with mutable unit-table access.
fn with_unit_id_mut<R>(
    unit: u64,
    f: impl FnOnce(&mut crate::world::unit::Units, crate::ids::UnitId) -> R,
) -> Option<R> {
    with_units_mut(|units| {
        let id = units.id_of_handle(unit)?;
        Some(f(units, id))
    })
}

/// `mReferenceCount` of a unit (arena holder count).
pub(crate) fn reference_count(unit: u64) -> u32 {
    with_units(|units| units.id_of_handle(unit).and_then(|id| units.holders(id))).unwrap_or(0)
}

/// `UReferenceCounter::Reference()` on a unit (increments arena holder count).
pub(crate) fn add_unit_ref(unit: u64) {
    with_unit_id_mut(unit, |units, id| units.add_holder(id));
}

/// `UReferenceCounter::Reference()` on a unit (increments arena holder count).
pub fn unit_reference(unit: u64) {
    add_unit_ref(unit);
}

/// `RTSUnit::Dereference()` on a unit: decrements the arena holder count, or at the last holder invokes the virtual
/// `LastDereference` of its class (H6: dying units remain readable until the last holder releases).
pub(crate) fn release_unit_ref(unit: u64) {
    let (remaining, complex) = with_unit_id_mut(unit, |units, id| {
        let remaining = units.release_holder(id);
        let complex = units.get(id).is_some_and(|u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT);
        (remaining, complex)
    })
    .unwrap_or((None, false));
    if remaining.is_none_or(|n| n > 0) {
        return;
    }
    if complex {
        crate::units::cu_small::game::run_small(EE_UNITS_CU_S_DO_LAST_DEREFERENCE, unit, (0, 0));
    } else {
        eu_more::last_dereference(&mut Simple, unit);
    }
}

/// `RTSUnit::Dereference()` on a unit: decrements the arena holder count, or at the last holder invokes the virtual
/// `LastDereference` of its class (H6: dying units remain readable until the last holder releases).
pub fn unit_dereference(unit: u64) {
    release_unit_ref(unit);
}

/// Sets the arena holder count of `unit` to `value`, returning `true` if `unit` is in the arena.
fn set_arena_holders(unit: u64, value: u32) -> bool {
    with_unit_id_mut(unit, |units, id| units.set_holders(id, value)).unwrap_or(false)
}

pub(crate) fn is_complex(unit: u64) -> bool {
    with_unit(unit, |u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT).unwrap_or(false)
}

/// `mUnitClass`
pub(crate) fn class(unit: u64) -> u64 {
    crate::units::rec::unit_class_handle(unit)
}

/// `mUnitClass->FindAction(key)` (`ee_units_script_find` over the class's script)
fn find_action(unit: u64, key: i32) -> u64 {
    let script =
        crate::units::host_fwd::with_unit_and_class(unit, |_, _, cls| cls.map(|c| c.links.mAIScript.raw() as u64))
            .flatten()
            .unwrap_or(0);
    crate::units::script::ee_units_script_find(script, key)
}

/// Marks `unit` dying in the arena and returns whether it is a complex unit.
pub(super) fn mark_dying_is_complex(unit: u64) -> bool {
    with_unit_id_mut(unit, |units, id| {
        units.mark_dying(id);
        units.get(id).is_some_and(|u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT)
    })
    .unwrap_or(false)
}

/// The virtual `SightOn(x, y)` / `SightOff(x, y)` (an `EEUnit`'s are empty).
fn sight(unit: u64, x: i64, y: i64, on: bool) -> i64 {
    if is_complex(unit) {
        crate::units::sight_host::ee_units_sight(unit, x as u32, y as u32, u8::from(on));
    }
    0
}

/// `SightOn`/`SightOff` at the unit's own tile.
fn sight_here(unit: u64, on: bool) -> i64 {
    let Some((x, y)) = with_unit(unit, |u| (u.rts.mTileX as i64, u.rts.mTileY as i64)) else {
        return 0;
    };
    sight(unit, x, y, on)
}

/// The virtual `IsFoundation()` (an `EEUnit`'s is false).
pub(crate) fn is_foundation(unit: u64) -> i64 {
    i64::from(
        with_unit(unit, |u| u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT && u.complex.mIsFoundation)
            .unwrap_or(false),
    )
}

/// The complex unit's location's x, y, z (its transformation's last column)
fn location(unit: u64) -> [f32; 3] {
    with_unit(unit, |u| {
        let m = &u.physical_model.location.m;
        [m[0][3], m[1][3], m[2][3]]
    })
    .unwrap_or([0.0; 3])
}

// ---- units round 20 (fork C): the owner's and the class's members whose bodies are Rust (player_kind.rs,
// player_econ.rs, uck_dispatch.rs) and the plain reads of the player records, called here (the hosts' cases went)

/// `mPlayer` (an `EEPlayer*`)
pub(crate) fn owner(unit: u64) -> u64 {
    crate::units::rec::unit_player_handle(unit)
}

/// Resolve the owner and producing type together. Player callbacks must
/// run after the unit and class borrows end.
fn owner_and_type(unit: u64) -> (u64, i32) {
    crate::units::host_fwd::with_unit_and_class(unit, |w, u, cls| {
        let player = u.rts.mPlayer.map_or(0, |id| w.player_handle(id));
        (player, cls.map_or(0, |c| c.fields.mUnitType as i32))
    })
    .unwrap_or_default()
}

pub(super) fn unit_type(unit: u64) -> i32 {
    owner_and_type(unit).1
}

/// `IsHuman()` (the player's kind tag; false for none)
pub(crate) fn human(player: u64) -> i64 {
    i64::from(crate::units::player_kind::kind_of(player) == crate::units::player_kind::EeUnitsPlayerKindTag::Human)
}

/// A class member without arguments (`IsLandBuilding`, `FliesOver`: `ee_units_uck_dispatch(row, class, ...)`)
pub(crate) fn class_test(row: usize, class: u64) -> i64 {
    i64::from(crate::units::uck_dispatch::game::run_dispatch(row, (class, 0), (0, 0, 0), None) != 0)
}

fn is_land_building_category(cat: u32) -> bool {
    use crate::units::cls_dispatch::EE_UNIT_CLASS_BODIES;
    let body =
        if (cat as usize) < 256 { EE_UNIT_CLASS_BODIES[EE_UNITS_BODY_IS_LAND_BUILDING][cat as usize] } else { 0 };
    body == 1 || body == 3
}

/// `IsLandBuilding()` of the class `class` (pure table lookup via `EE_UNIT_CLASS_BODIES`).
pub(crate) fn is_land_building_class(class: u64) -> bool {
    crate::units::host_fwd::with_class(class, |c| is_land_building_category(c.fields.mCategory)).unwrap_or(false)
}

/// `IsAircraft()` of the class `class`
pub(crate) fn is_aircraft(class: u64) -> i64 {
    use crate::unit_ids::EEUnitCategory::{kUnitCategoryNavalBuilding, kUnitCategorySpaceBuilding};
    crate::units::host_fwd::with_class(class, |c| {
        let (air_type, category) = (c.fields.mAirTrafficType, c.fields.mCategory);
        if air_type == 0
            || category == kUnitCategoryNavalBuilding as u32
            || category == kUnitCategorySpaceBuilding as u32
        {
            0
        } else {
            i64::from(!is_land_building_category(category))
        }
    })
    .unwrap_or(0)
}

/// Runs `f` on `player`'s owned [`EeUnitsPlayerObjects`] in `World`.
fn with_player_objects<R>(
    player: u64,
    f: impl FnOnce(&crate::units::player_objects::EeUnitsPlayerObjects) -> R,
) -> Option<R> {
    crate::units::rec::with_player_ref(player, |p| f(&p.objects))
}

/// `EEGetAttackFrameSet(unit)` over the records (cu_wheel.rs)
pub(crate) fn attack_frame_set(unit: u64) -> i32 {
    crate::units::host_fwd::with_world_read(|t| {
        let Some(u) = crate::units::rec::unit_view(t, unit) else { return 0 };
        let Some(class) = u.class() else { return 0 };
        let Some(stats) = u.stats() else { return 0 };
        let cx = u.complex_fields();
        crate::units::cu_wheel::ee_units_cu_attack_frame_set(
            cx.mIsSpecialAttack,
            class.unit_type() as u32,
            stats.upgrade().fields.mCanFireOverWalls,
            cx.mIsFiringHigh,
        )
    })
}

/// `gWorld.mEffectManager->CreateUnitEffect(unit, effect, NULL, keeps_unit, 0, 0)` (world effects.rs: the game's
/// registered effects)
pub(crate) fn unit_effect(unit: u64, graphic_effect: u64, keeps_unit: bool) {
    use crate::world::effects::{effects, EffectPlace, EffectRequest};
    effects().create(&EffectRequest {
        graphic_effect,
        place: EffectPlace::Unit { unit, keeps_unit, tag_point: 0, goal_index: 0 },
    });
}

/// `EEUnitClassOfKind<EE_CLASS_KIND_TRANSPORT>(GetUnitClass())`: the unit's class when it is a transport, else 0
pub(crate) fn transport_class(unit: u64) -> u64 {
    crate::units::rec::with_unit_class(unit, |_, cls| transport_handle(cls)).unwrap_or(0)
}

fn transport_handle(cls: &crate::world::UnitClass) -> u64 {
    let category = cls.fields.mCategory;
    let kinds = if category < 256 { crate::units::kinds::EE_UNIT_CLASS_KINDS[category as usize] } else { 0 };
    if kinds & crate::units::kinds::EE_CLASS_KIND_TRANSPORT != 0 {
        cls.as_handle()
    } else {
        0
    }
}

/// `gWorld.mGameOptions.mIsScenarioGame`
fn scenario_game() -> i64 {
    i64::from(crate::world::view::world_options(false).mIsScenarioGame)
}

impl crate::units::cu_body::UnitServices for crate::units::cu_body::game::Game {
    fn edit_unit(&mut self, unit: u64, edit: UnitEdit) {
        crate::units::uc_body::apply_unit_edit(unit, edit);
    }
    fn resolve_action(&mut self, unit: u64, action: i32) -> Option<crate::ids::ActionHandle> {
        crate::ids::ActionHandle::from_u64(find_action(unit, action))
    }
    fn land_continent(&mut self, unit: u64) -> u16 {
        crate::units::uu_cloak::land_continent_of(&mut crate::units::uu_cloak::game::Game::default(), unit)
    }
    fn refund_technology(&mut self, unit: u64, node: u64, fraction: f32) {
        let (player, kind) = owner_and_type(unit);
        if let Some(refs) = crate::units::player::refs_of(player) {
            crate::units::player_econ::game::ee_units_player_econ(
                &refs,
                crate::units::player_econ::EE_UNITS_ECON_REFUND_TECHNOLOGY,
                p(node),
                i64::from(kind),
                0,
                0,
                0,
                0,
                fraction,
                null_mut(),
            );
        }
    }
    fn part_unit_completed(&mut self, part: u64, player: i64) {
        crate::units::player_kind::unit_completed(player as u64, part);
    }
    fn player_views(&mut self, part: u64, player: i64) -> i64 {
        i64::from(with_player_objects(player as u64, |o| o.mViewedUnit.raw() as u64 == part).unwrap_or(false))
    }
    fn player_selected_views(&mut self, part: u64, player: i64) -> i64 {
        i64::from(with_player_objects(player as u64, |o| o.mSelectedViewedUnit.raw() as u64 == part).unwrap_or(false))
    }
    fn player_update_selection(&mut self, _part: u64, player: i64) {
        crate::units::group_host::selection_call(player as u64, 0, (0, 0), &[], (true, false));
    }
    fn player_clear_selected_viewed(&mut self, _part: u64, player: i64) {
        crate::units::player_body::set_selected_viewed_unit(
            &mut crate::units::group_host::GameGroups,
            player as u64,
            0,
        );
    }
    fn set_off_map_reason(&mut self, other: u64, reason: i64) {
        let _ = crate::units::player_lists::with_player_lists_mut(owner(other), |l| {
            if let Some(info) = l.off_map_find(other) {
                info.mReason = reason as i32;
            }
        });
    }
    fn flies_over(&mut self, unit: u64, selected: Option<std::num::NonZeroU64>) -> bool {
        class_test(EE_UNITS_BODY_FLIES_OVER, selected.map_or_else(|| class(unit), std::num::NonZeroU64::get)) != 0
    }
    fn class_is_aircraft(&mut self, unit: u64, selected: Option<std::num::NonZeroU64>) -> bool {
        is_aircraft(selected.map_or_else(|| class(unit), std::num::NonZeroU64::get)) != 0
    }
    fn transport_domains(&mut self, unit: u64) -> i64 {
        crate::units::rec::with_unit_class(unit, |_, c| i64::from(c.fields.mDomains)).unwrap_or(0)
    }
    fn transport_unload_range(&mut self, unit: u64) -> i64 {
        crate::units::rec::with_unit_class(unit, |_, c| i64::from(c.fields.mUnloadRange.to_bits())).unwrap_or(0)
    }
    fn capture_in_reach(&mut self, unit: u64, target: u64, result: (bool, i64)) {
        let (reach, before) = result;
        let tag = with_unit(unit, |u| u.complex.mWeaponTagPoint as u64 as u32).unwrap_or(0);
        crate::combat::cg_query::ee_combat_capture_read_of(
            0,
            crate::combat::cg_query::EE_COMBAT_HR_IN_REACH,
            unit,
            target,
            i32::from(reach),
            before as u32,
            tag,
            0,
        );
    }
    fn capture_can_reach(&mut self, unit: u64, target: u64, result: bool) {
        crate::combat::cg_query::ee_combat_capture_read_of(
            1,
            crate::combat::cg_query::EE_COMBAT_XR_CAN_REACH_UNIT,
            unit,
            target,
            i32::from(result),
            0,
            0,
            0,
        );
    }
    fn capture_bordering(&mut self, unit: u64, target: u64, result: bool) {
        crate::combat::cg_query::ee_combat_capture_read_of(
            1,
            crate::combat::cg_query::EE_COMBAT_XR_BORDERING,
            unit,
            target,
            i32::from(result),
            0,
            0,
            0,
        );
    }
    fn sight_on(&mut self, unit: u64, tile: (i64, i64)) {
        let (x, y) = tile;
        sight(unit, x, y, true);
    }
    fn sight_off(&mut self, unit: u64, tile: (i64, i64)) {
        let (x, y) = tile;
        sight(unit, x, y, false);
    }
    fn kill_part(&mut self, part: u64, killed: bool) {
        if mark_dying_is_complex(part) {
            crate::units::cu_body::kill(&mut crate::units::cu_body::game::Game::default(), part, killed, false, false);
        } else {
            crate::units::eu_body::game::kill(part, killed, false, false);
        }
    }
    fn kill_unit(&mut self, other: u64) {
        if mark_dying_is_complex(other) {
            crate::units::cu_body::kill(&mut crate::units::cu_body::game::Game::default(), other, false, false, false);
        } else {
            crate::units::eu_body::game::kill(other, false, false, false);
        }
    }
    fn unit_kill(&mut self, unit: u64, flags: i64) {
        crate::units::eu_body::game::kill(unit, flags & 1 != 0, flags & 2 != 0, flags & 4 != 0);
    }
    fn unit_remove(&mut self, unit: u64) {
        let foundation = with_unit(unit, |u| u.complex.mIsFoundation).unwrap_or(false);
        eu_more::remove(&mut Simple, unit, foundation);
    }
    fn unit_load_media(&mut self, unit: u64, foundation: bool) {
        eu_more::load_media(&mut Simple, unit, foundation);
    }
    fn remove_cloak_effect(&mut self, unit: u64) {
        crate::units::uu_cloak::game::ee_units_ck_body(EE_UNITS_CK_DO_REMOVE_CLOAK_EFFECT, unit, 0, 0, 0);
    }
    fn random_point_ahead(&mut self, unit: u64, point: &mut [f32; 4]) -> i64 {
        let mut out = [0.0f32; 2];
        let r = crate::units::landing::ee_units_random_point_ahead(unit, &mut out);
        point[0] = out[0];
        point[1] = out[1];
        i64::from(r)
    }
    fn part_set_away(&mut self, part: u64) {
        let z = location(part)[2];
        crate::units::u12a_small::game::cu_set_location(part, -10000.0, -10000.0, z, true);
    }
    fn in_reach_of(&mut self, unit: u64, other: u64) -> bool {
        crate::units::u12a_small::is_in_reach(
            Default::default(),
            &mut crate::units::cu_body::game::Game::default(),
            other,
            unit,
        )
    }
    fn get_position(&mut self, unit: u64, position: &mut [f32; 4]) {
        let l = location(unit);
        position[..3].copy_from_slice(&l);
    }
    fn distance_squared_to_tile(&mut self, unit: u64, tile: (i64, i64)) -> i64 {
        let (x, y) = tile;
        let m = with_unit(unit, |u| u.physical_model.location.m).unwrap_or([[0.0; 4]; 4]);
        let d = crate::units::u12a_small::game::cu_distance_squared_to_tile(&m, x as i32, y as i32);
        i64::from(d.to_bits())
    }
    fn unit_container_dereference(&mut self, other: u64) {
        let link = crate::units::cu_records::Query::Container.live(other) as u64;
        unit_dereference(link);
    }
    fn holder_release(&mut self, unit: u64) {
        let holder = crate::units::cu_records::Query::Holder.live(unit) as u64;
        crate::units::cu_world::release_held(&mut crate::units::cu_body::game::Game::default(), holder, unit);
    }
    fn unit_init(&mut self, unit: u64, identity: (u64, i64)) {
        let (kind, player) = identity;
        let class = if kind != 0 { kind } else { class(unit) };
        eu_more::init_complex(&mut Simple, unit, class, player as u64);
    }
    // The base EEUnit contributes zero for all checksum flags.
    fn unit_checksum(&mut self, _flags: i64) -> i64 {
        0
    }
    fn sound_parameters(&mut self, unit: u64, sound: u64, parameters: &mut [f32; 4]) {
        let [v, pa, pi, ..] = parameters;
        crate::units::uck_dispatch::game::ee_units_uck_sound(p(class(unit)), p(unit), p(sound), v, pa, pi);
    }
    fn has_swim_animation(&mut self, unit: u64) -> bool {
        crate::units::pm_host::has_swim_animation(unit)
    }
    fn is_swimming(&mut self, unit: u64) -> bool {
        crate::units::pm_host::is_swimming(unit)
    }
    fn fanaticism_period(&mut self) -> i64 {
        let e = crate::world::game_hooks::shared()
            .graphic_effects
            .fields(crate::game_ids::EEGraphicEffectID::kGraphicEffectFanaticismEffect as u32)
            .unwrap_or_default();
        i64::from(e.mIntParam1)
    }
    fn fanaticism_param(&mut self, index: i64) -> f32 {
        let e = crate::world::game_hooks::shared()
            .graphic_effects
            .fields(crate::game_ids::EEGraphicEffectID::kGraphicEffectFanaticismEffect as u32)
            .unwrap_or_default();
        match index {
            1 => e.mParam1,
            2 => e.mParam2,
            3 => e.mParam3,
            4 => e.mParam4,
            5 => e.mParam5,
            _ => e.mParam6,
        }
    }

    fn reference_other(&mut self, _unit: u64, other: u64) {
        unit_reference(other);
    }
    fn clear_references(&mut self, unit: u64) {
        set_arena_holders(unit, 0);
    }
    fn reset_complex(&mut self, unit: u64) {
        crate::units::cu_life::reset(&mut crate::units::cu_body::game::Game::default(), unit, 1, false);
    }
    fn free_node(&mut self, unit: u64) {
        crate::units::cu_life::free_node(&mut crate::units::cu_body::game::Game::default(), unit);
    }
    fn reset_rts(&mut self, unit: u64) {
        crate::world::game_hooks::rts_reset(unit);
    }
    fn generated_count(&mut self, unit: u64) -> i64 {
        with_unit(unit, |u| u.complex.mAreaEffects.len() as i64).unwrap_or(0)
    }
    fn reset_unit(&mut self, unit: u64) {
        eu_more::reset(&mut Simple, unit);
    }
    fn action_changed(&mut self, unit: u64) {
        crate::units::uck_kinds::game::ee_units_uck_call(
            EE_UNITS_UCK_DO_ACTION_CHANGED,
            p(class(unit)),
            p(unit),
            0,
            0,
            0,
            0.0,
        );
    }
    fn unit_action_changed(&mut self, _unit: u64, other: u64) {
        crate::units::uck_kinds::game::ee_units_uck_call(
            EE_UNITS_UCK_DO_ACTION_CHANGED,
            p(class(other)),
            p(other),
            0,
            0,
            0,
            0.0,
        );
    }
    fn unit_copy_from(&mut self, unit: u64, other: u64) {
        eu_more::copy_from(&mut Simple, unit, other);
    }

    fn unit_taken(&mut self, unit: u64, suppress: bool) {
        crate::units::player_kind::unit_taken(owner(unit), unit, suppress);
    }
    fn update_free_unit_power(&mut self, _unit: u64, player: u64) {
        // `UpdateFreeUnitPower()`: EEPlayerUnits(player, 12)
        if let Some(refs) = crate::units::player::refs_of(player) {
            crate::units::player_units::ee_units_player_units(&refs, 12, null_mut(), false, false);
        }
    }
    fn can_produce(&mut self, unit: u64, technology: i64) -> bool {
        let (player, kind) = owner_and_type(unit);
        crate::units::player_kind::ee_units_player_can_produce(
            p(player),
            technology as i32,
            kind,
            1,
            false,
            2,
            null_mut(),
        )
    }
    fn pay(&mut self, unit: u64, node: u64) {
        let (player, kind) = owner_and_type(unit);
        crate::units::player_kind::ee_units_player_pay(p(player), p(node), kind, 1.0);
    }
    fn can_afford(&mut self, unit: u64, node: u64) -> bool {
        let (player, kind) = owner_and_type(unit);
        crate::units::player::refs_of(player).is_some_and(|r| r.can_afford(node, kind, 1))
    }
    fn hero_count(&mut self, unit: u64) -> i64 {
        crate::units::player::refs_of(owner(unit)).map_or(0, |r| i64::from(r.hero_count(true, true)))
    }
    fn part_owner(&mut self, _unit: u64, part: u64) -> i64 {
        owner(part) as i64
    }
    fn off_map_info(&mut self, _unit: u64, cargo: u64) -> i64 {
        let found = cargo != 0
            && crate::units::player_lists::with_player_lists(owner(cargo), |l| {
                l.off_map.iter().rev().any(|r| r.mUnit.raw() as u64 == cargo)
            })
            .unwrap_or(false);
        if found {
            cargo as i64
        } else {
            0
        }
    }
    fn active_group_has(&mut self, unit: u64, other: u64) -> bool {
        let group = with_player_objects(owner(unit), |o| o.mActiveGroup.cast()).unwrap_or(null_mut());
        crate::units::group_host::ee_units_group_contains(group, p(other))
    }
    fn deselect(&mut self, unit: u64, part: u64) {
        crate::units::group_host::selection_call(owner(unit), 7, (part, 0), &[], (false, false));
    }
    fn is_land_building(&mut self, unit: u64) -> bool {
        class_test(EE_UNITS_BODY_IS_LAND_BUILDING, class(unit)) != 0
    }
    fn part_is_land_building(&mut self, _unit: u64, part: u64) -> bool {
        class_test(EE_UNITS_BODY_IS_LAND_BUILDING, class(part)) != 0
    }
    fn affecting_count(&mut self, unit: u64) -> i64 {
        with_unit(unit, |u| u.complex.mAffectingAreaEffects.len() as i64).unwrap_or(0)
    }
    fn scenario_game(&mut self, _unit: u64) -> bool {
        scenario_game() != 0
    }
    fn random(&mut self, _unit: u64) -> f32 {
        crate::units::uc_view::physics_generate()
    }
    fn transport_class(&mut self, unit: u64) -> i64 {
        transport_class(unit) as i64
    }
    fn transport_has_room(&mut self, unit: u64, cargo: u64) -> bool {
        let (transport, complex_a) = crate::world::game_hooks::with_world(|w| {
            let units = w.units();
            let transport = units
                .get_by_handle(unit)
                .and_then(|u| u.unit.mUnitClass)
                .and_then(|id| w.class(id))
                .map_or(0, transport_handle);
            let complex = units.get_by_handle(cargo).and_then(|u| u.unit.mComplexUnit);
            (transport, units.handle_of_opt(complex))
        });
        crate::units::ucn_noted::ee_units_ucn_has_room(transport, unit, complex_a)
    }
    fn disband_effect(&mut self, unit: u64) {
        // kGraphicEffectDisbandUnitEmitter, kept by its unit
        unit_effect(unit, graphic_effect(188), true);
    }
    fn teleport_in_effect(&mut self, _unit: u64, cargo: u64) {
        // kGraphicEffectCalamityTeleportIn
        unit_effect(cargo, graphic_effect(180), false);
    }
    fn reference_unit(&mut self, unit: u64) {
        unit_reference(unit);
    }
    fn unit_reference_count(&mut self, _unit: u64, cargo: u64) -> i64 {
        reference_count(cargo) as u64 as i64
    }
    fn sight_on_here(&mut self, unit: u64) -> i64 {
        sight_here(unit, true)
    }
    fn part_sight_off(&mut self, _unit: u64, part: u64) -> i64 {
        sight_here(part, false)
    }
    fn part_sight_on(&mut self, _unit: u64, part: u64) -> i64 {
        sight_here(part, true)
    }
    fn other_is_foundation(&mut self, _unit: u64, other: u64) -> bool {
        is_foundation(other) != 0
    }
    fn is_foundation_now(&mut self, unit: u64) -> bool {
        is_foundation(unit) != 0
    }
    fn add_dead_statistic(&mut self, unit: u64) -> i64 {
        crate::units::player_rest::game::ee_units_dead_unit_statistic(unit) as i64
    }
    fn unit_dead_statistic(&mut self, _unit: u64, cargo: u64) -> i64 {
        crate::units::player_rest::game::ee_units_dead_unit_statistic(cargo) as i64
    }
    fn dereference(&mut self, _unit: u64, other: u64) {
        unit_dereference(other);
    }
    fn unit_free_node(&mut self, unit: u64) {
        crate::world::game_hooks::rts_free_node(unit);
    }
    fn shutting_down(&mut self, _unit: u64) -> bool {
        ee_base::util::system::ee_util_shutdown_in_progress()
    }
    fn floor_coordinate(&mut self, _unit: u64, value: f32) -> i64 {
        i64::from(ee_base::math::um::floor(value))
    }
    fn float_to_long(&mut self, _unit: u64, value: f32) -> i64 {
        i64::from(ee_base::math::um::lrintf(value))
    }
}

/// The unit remains a handle across visibility, placement and combat callbacks.
pub(super) struct LiveUnit(pub(super) u64);
impl Relocation for LiveUnit {
    fn prepare(&mut self, origin: &MoveOrigin, (x, y): (i64, i64)) {
        use crate::app::minimap::live::{move_unit, Movement};
        use crate::units::{cu_view, host_fwd, player_lists, rec};
        let unit = self.0;
        let (tx, ty) = origin.coords;
        if x == crate::units::eu_body::OFF_MAP {
            let player = rec::unit_player_handle(unit);
            let time = if host_fwd::physics() != 0 { cu_view::game_time() as u32 } else { 0 };
            player_lists::player_off_map(
                player,
                player_lists::OffMapOp::Add { unit, x: tx as i32, y: ty as i32, time },
            );
        } else if tx == crate::units::eu_body::OFF_MAP {
            player_lists::player_off_map(owner(unit), player_lists::OffMapOp::Remove { unit });
        }
        if origin.complex {
            cu_view::UnitEdit::FinishCollisionPass.apply(unit);
        }
        if with_unit(unit, |u| u.unit.mHitPoints != 0).unwrap_or(false)
            && !self.cloaked_enemy()
            && (self.current() || is_foundation(unit) == 0)
        {
            move_unit(unit, Movement::MoveTo([x as i32, y as i32]));
        }
        if let Some((true, tx, ty)) =
            with_unit(unit, |u| (u.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT, u.rts.mTileX, u.rts.mTileY))
        {
            crate::units::cu_world::game::ee_units_cu_sight_moved(p(unit), i64::from(tx), i64::from(ty), x, y);
        }
    }
    fn leave(&mut self, origin: &MoveOrigin, to: (i64, i64)) -> bool {
        use crate::units::{rec, uck_dispatch::game::run_dispatch};
        let unit = self.0;
        let Some(same_region) = rec::with_unit_and_class(unit, |w, u, c| {
            let map = w.map()?;
            map.tile_at_pos(u.rts.mTile?)?;
            if c.is_some_and(|c| c.fields.mTileSize > 1) {
                return Some(false);
            }
            let size = map
                .unit_regions_ref()
                .filter(|_| map.unit_regions_handle() == origin.regions as usize)
                .map_or(0, |r| r.size() as i32);
            Some(
                within_region(origin.coords, to, size)
                    && crate::world::WorldView::from_world(w).is_some_and(|v| !v.rts().get().mMap.is_null())
                    && map.tile(i64::from(to.0 as u32), i64::from(to.1 as u32)).is_some(),
            )
        })
        .flatten() else {
            return false;
        };
        if !same_region {
            run_dispatch(EE_UNITS_BODY_REMOVE_FROM_REGION, (class(unit), 0), (unit, 0, 0), None);
            if rec::with_unit_class(unit, |_, c| c.fields.mInfluence != 0).unwrap_or(false) {
                crate::units::host_fwd::update_influence(unit, None);
            }
        }
        run_dispatch(EE_UNITS_BODY_REMOVE_FROM_TILE, (class(unit), 0), (unit, 0, 0), None);
        same_region
    }
    fn relocate(&mut self, to: (i64, i64)) -> Option<bool> {
        use crate::units::{cu_view, rec};
        const AIR: u8 = 1;
        let unit = self.0;
        rec::with_unit_mut(unit, |u| set_moved_coordinates(u, to));
        if to.0 != crate::units::eu_body::OFF_MAP
            && rec::with_unit_class(unit, |_, c| {
                let k = &c.fields;
                k.mIsObstacle && k.mDomains & AIR == 0 && !k.mIsProjectile && k.mMaxVelocity == 0.0
            })
            .unwrap_or(false)
        {
            crate::units::hidden::ee_units_update_hidden(unit);
        }
        let has_map = rec::with_unit_and_class(unit, |w, _, _| {
            crate::world::WorldView::from_world(w).is_some_and(|v| !v.rts().get().mMap.is_null())
        })
        .unwrap_or(false);
        if !has_map {
            return None;
        }
        cu_view::UnitEdit::Tile(to.0 as u32, to.1 as u32).apply(unit);
        Some(with_unit(unit, |u| u.rts.mTile.is_some()).unwrap_or(false))
    }
    fn enter(&mut self, origin: &MoveOrigin, to: (i64, i64), same_region: bool) {
        use crate::units::{rec, uck_dispatch::game::run_dispatch};
        let unit = self.0;
        run_dispatch(EE_UNITS_BODY_ADD_TO_TILE, (class(unit), 0), (unit, 0, 0), None);
        if !same_region {
            run_dispatch(EE_UNITS_BODY_ADD_TO_REGION, (class(unit), 0), (unit, 0, 0), None);
            if rec::with_unit_class(unit, |_, c| c.fields.mInfluence != 0).unwrap_or(false) {
                crate::units::host_fwd::update_influence(unit, Some((to.0 as i32, to.1 as i32)));
            }
        }
        if !origin.on_tile
            && origin.complex
            && rec::with_unit_and_class(unit, |w, u, c| {
                u.unit.mComplexUnit.and_then(|id| w.units().get(id)).is_none_or(|cx| cx.complex.mPreviousPart.is_none())
                    && (c.is_none_or(|c| !c.fields.mIsInactive) || u.unit.mHitPoints <= 0)
            })
            .unwrap_or(false)
        {
            crate::app::active_ffi::queue_unit(rec::complex_handle(unit), true);
        }
    }
    fn resort(&mut self) {
        super::placement::resort(self.0)
    }
}

impl LiveUnit {
    pub(super) fn selected(&self) -> bool {
        let (complex, selected_group) = crate::units::host_fwd::with_world_unit(self.0, |w, u| {
            let complex = w.units().handle_of_opt(u.unit.mComplexUnit);
            let group =
                u.rts.mPlayer.and_then(|pid| w.player(pid)).map_or(null_mut(), |p| p.objects.mSelectedGroup.cast());
            (complex, group)
        })
        .unwrap_or((0, null_mut()));
        crate::units::group_host::ee_units_group_contains(selected_group, p(complex))
    }
    fn cloaked_enemy(&self) -> bool {
        crate::units::cu_view::current_player()
            .is_some_and(|p| crate::units::uu_ffi::ee_units_uu_cloaked_enemy(self.0, p) != 0)
    }
    pub(super) fn current(&self) -> bool {
        crate::units::cu_view::current_player() == Some(crate::units::rec::unit_player_handle(self.0))
    }
}

impl UnitLife for LiveUnit {
    fn points(&self) -> i64 {
        with_unit(self.0, |u| i64::from(u.unit.mHitPoints)).unwrap_or_default()
    }
    fn write_points(&mut self, value: i32) {
        crate::units::cu_view::UnitEdit::HitPoints(value).apply(self.0)
    }
    fn refresh(&mut self) {
        use crate::units::rec;
        let unit = self.0;
        let activate = rec::with_unit_and_class(unit, |w, u, c| {
            if c.is_some_and(|c| c.fields.mIsInactive) && u.unit.mHitPoints <= 0 {
                w.units().handle_of_opt(u.unit.mComplexUnit)
            } else {
                0
            }
        })
        .unwrap_or_default();
        if activate != 0 {
            crate::app::active_ffi::queue_unit(activate, true)
        }
        if with_unit(unit, |u| u.rts.mTileNode.is_some()).unwrap_or(false) && self.current() && self.selected() {
            crate::units::host_fwd::post_424();
        }
    }
    fn begin_death(&mut self) {
        use crate::units::{dm_body, rec};
        let unit = self.0;
        let (tile, off_map) = rec::with_unit_and_class(unit, |w, u, _| {
            (
                u.rts.mTile.and_then(|t| w.map()?.tile_at_pos(t)).map_or(0, |t| t.as_handle() as u64),
                i64::from(u.rts.mTileX) == crate::units::eu_body::OFF_MAP,
            )
        })
        .unwrap_or_default();
        if off_map {
            crate::units::player_lists::player_off_map(
                owner(unit),
                crate::units::player_lists::OffMapOp::Remove { unit },
            );
        }
        sight_here(unit, false);
        if is_foundation(unit) != 0 {
            let id = crate::units::unit_geom::with_unit(unit, |u| u.player().map_or(0, |p| p.id() as i32)).unwrap_or(0);
            if dm_body::game::ee_units_dm_body(dm_body::EE_UNITS_DM_DO_GET, p(tile), unit as i64, i64::from(id), 0) != 0
            {
                let (x, y) = with_unit(unit, |u| (u.rts.mTileX, u.rts.mTileY)).unwrap_or_default();
                dm_body::game::ee_units_dm_body(
                    dm_body::EE_UNITS_DM_DO_TILE_SHOWN,
                    p(tile),
                    i64::from(x),
                    i64::from(y),
                    rec::unit_player_handle(unit) as i64,
                );
            }
        }
    }
    fn complex(&self) -> bool {
        crate::units::rec::complex_handle(self.0) != 0
    }
    fn death_effects(&mut self) {
        use crate::units::{
            audio::{self, Playback},
            rec,
        };
        let unit = self.0;
        let effect = rec::with_unit_class(unit, |_, c| c.links.mDeathEffect.raw() as u64).unwrap_or(0);
        if effect != 0 {
            unit_effect(unit, effect, false)
        }
        let sound = || {
            rec::with_read(|t| rec::unit_view(t, unit).and_then(|u| u.stats()).map(|s| s.links().mDeathSound))
                .unwrap_or_default()
        };
        let link = sound();
        if !link.is_null() {
            let (mut volume, mut pan, mut pitch) = (0.0, 0.0, 0.0);
            crate::units::uck_dispatch::game::ee_units_uck_sound(
                p(class(unit)),
                p(unit),
                link.as_ptr().cast(),
                &mut volume,
                &mut pan,
                &mut pitch,
            );
            // Parameter lookup can invoke class behavior, so read the sound again.
            audio::play(sound().raw() as u64, Playback::Spatial([volume, pan, pitch]));
        }
    }
    fn class(&self) -> (i64, i64) {
        crate::units::rec::with_unit_class(self.0, |_, c| {
            (i64::from(c.fields.mCategory), i64::from(c.fields.mUnitType))
        })
        .unwrap_or_default()
    }
    fn clear_resource(&mut self) {
        crate::units::cu_view::UnitEdit::ResourceAmount(0).apply(self.0)
    }
    fn take(&mut self, amount: i32) -> i32 {
        crate::units::cu_view::UnitEdit::TakeResource(amount).apply(self.0);
        with_unit(self.0, |u| u.unit.mResourceAmount).unwrap_or_default()
    }
    fn restore_sight(&mut self) {
        sight_here(self.0, true);
    }
    fn leave_minimap(&mut self) {
        use crate::app::minimap::live::{move_unit, Movement};
        if !self.cloaked_enemy() {
            move_unit(self.0, Movement::MoveTo([crate::units::eu_body::OFF_MAP as i32; 2]));
        }
    }
    fn release_camera(&mut self) {
        for slot in 0..2 {
            let camera = &crate::world::game_hooks::shared().camera;
            if crate::units::ffi::ee_units_resolve(camera.unit(slot)) as u64 == self.0 {
                camera.release(slot, |id| {
                    let held = crate::units::ffi::ee_units_resolve(id);
                    if !held.is_null() {
                        unit_dereference(held as u64);
                    }
                });
            }
        }
    }
    fn taken(&mut self, keep: bool) {
        crate::units::player_kind::unit_taken(owner(self.0), self.0, keep);
    }
    fn remove(&mut self) {
        crate::units::player_units::kill_unit(crate::units::rec::unit_player_handle(self.0), self.0, false);
    }
}
