//! The people's unit bodies over their C++ statements (the units' lane, round 7; were EEUnitClassPeople.cpp):
//! `EEPlayUnitEffect`, `UpdateCitizen`, the priest's `BasicPriestUpdateConversion`, `BasicPriestConvertTarget`,
//! `EECanConvert` (the decision ee_combat's can_convert, its CBCN record a C++ statement),
//! `BasicPriestShowConversionEffects`/`BasicPriestHideConversionEffects`, and the unit's step timers
//! (`UpdateReloadTimer`, `UpdateTargetSearchTimer`, `UpdateHealSearchTimer`, `UpdateRottingAwayTime`,
//! `UpdateResourcesRotting`: the countdowns step.rs's over the store, their USTM notes notes.rs's, as the C++ called
//! them). Each C++ statement one `EE_UNITS_UCP_*` case of `ee_units_uc_host` (EEUnitClass.cpp; the class
//! host's statements, `EE_UNITS_UC_*`, reach EEUnitClass.cpp's through it), in the original's order.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::combat::decide::{can_convert as decide_can_convert, EeCombatCanConvertIn, EeCombatCanConvertOut};
use crate::combat::EeCombatConversionIn;
use crate::units::uc_anim::*;
use crate::units::uc_body::*;
use crate::units::uc_create::*;
use crate::units::uc_produce::*;

/// the handle's reset (`theHandle = {0}`)
pub const EE_UNITS_UCP_RESET_HANDLE: i32 = 1412;
/// `unit->GetPower()`
pub const EE_UNITS_UCP_POWER: i32 = 1423;
/// `EEGetConversionCost(complex unit a)`
pub const EE_UNITS_UCP_CONVERSION_COST: i32 = 1424;
/// `static_cast<EEComplexUnit*>(EEAttackUnitCast(unit->GetGoal())->GetAttackTarget())`
pub const EE_UNITS_UCP_CONVERSION_TARGET: i32 = 1425;
/// complex unit `a`'s `mPlayer == unit->mPlayer`
pub const EE_UNITS_UCP_SAME_PLAYER: i32 = 1426;
/// `unit->mPlayer->mEnemies[complex unit a->mPlayer->GetPlayerID()]`
pub const EE_UNITS_UCP_ENEMY_STATE: i32 = 1427;
/// `unit->ReleaseConversionEffect()`
pub const EE_UNITS_UCP_RELEASE_CONVERSION: i32 = 1428;
/// `unit->ClearGoals(0)`
pub const EE_UNITS_UCP_CLEAR_GOALS: i32 = 1429;
/// `UIsNone32(unit->mConversionEffect.mValue)`
pub const EE_UNITS_UCP_NO_CONVERSION_EFFECT: i32 = 1430;
/// `gWorld.GetEffectManager()->CreateUnitEffect(complex unit a,
/// EEGraphicEffect::Get(kGraphicEffectPriestConversionIndiator), &the handle, 0, 0, 0)`
pub const EE_UNITS_UCP_CREATE_INDICATOR: i32 = 1431;
/// `unit->mConversionEffect != the handle`
pub const EE_UNITS_UCP_HANDLE_DIFFERS: i32 = 1432;
/// `unit->mConversionEffect = the handle`
pub const EE_UNITS_UCP_KEEP_HANDLE: i32 = 1433;
/// complex unit `a`'s `mPlayer->mEvents.AddPlayerEvent(a's tile, unit's tile, 1, a->GetPlayer(), -1, false)`
pub const EE_UNITS_UCP_CONVERSION_EVENT: i32 = 1434;
/// `gPhysics->mGameTime - unit->mConversionStartTime < (unsigned long)class->mMinConversionTime`
pub const EE_UNITS_UCP_TOO_SOON: i32 = 1435;
/// `unit->mWorkTimer` (an int)
pub const EE_UNITS_UCP_WORK_TIMER_INT: i32 = 1436;
/// `f[0] = ` complex unit `a`'s `mStats->mConversionResistance`
pub const EE_UNITS_UCP_RESISTANCE: i32 = 1437;
/// `gCivPowersManager.HasPower(unit->GetPlayer(), kCivPowerAdaptation)`
pub const EE_UNITS_UCP_HAS_ADAPTATION: i32 = 1438;
/// `unit->mUnitClass->IsCrusader()`
pub const EE_UNITS_UCP_IS_CRUSADER: i32 = 1439;
/// `unit->mUnitClass->mCategory`
pub const EE_UNITS_UCP_UNIT_CATEGORY: i32 = 1440;
/// complex unit `a`'s `mUnitClass->mUnitType`
pub const EE_UNITS_UCP_TYPE_OF: i32 = 1441;
/// `f[0] = unit->mStats->mConversionRate`
pub const EE_UNITS_UCP_CONVERSION_RATE: i32 = 1442;
/// `f[0] = ` complex unit `a`'s `mPlayer->mConversionFactor`
pub const EE_UNITS_UCP_CONVERSION_FACTOR: i32 = 1443;
/// `f[0] = gPhysics->mRandom.Generate()`
pub const EE_UNITS_UCP_RANDOM: i32 = 1445;
/// complex unit `a`'s `GetComplexUnit()->mIsDisabled`
pub const EE_UNITS_UCP_DISABLED_OF: i32 = 1446;
/// complex unit `a`'s `GetComplexUnit()->IsProtected()`
pub const EE_UNITS_UCP_PROTECTED_OF: i32 = 1447;
/// complex unit `a`'s `mPlayer`
pub const EE_UNITS_UCP_PLAYER_OF: i32 = 1448;
/// complex unit `a`'s `mStats`
pub const EE_UNITS_UCP_STATS_OF: i32 = 1450;
/// `unit->mPlayer->mAreaConversion == true`
pub const EE_UNITS_UCP_AREA_CONVERSION: i32 = 1451;
/// `ee_units_uu_units_near(f[0..3], gWorldTable.GetFloatValue(kWorldAreaConversionRadius), &the units list)`
pub const EE_UNITS_UCP_UNITS_NEAR: i32 = 1452;
/// the units list's `[b]`
pub const EE_UNITS_UCP_UNITS_AT: i32 = 1453;
/// `((EEMapTile*)unit a->mTile)->IsSeenBy(unit->GetPlayer()) == true`
pub const EE_UNITS_UCP_TILE_SEEN: i32 = 1454;
/// `unit->mConversionStartTime`
pub const EE_UNITS_UCP_CONVERSION_START: i32 = 1456;
/// `unit->mConversionStartTime = 0`
pub const EE_UNITS_UCP_CLEAR_CONVERSION_START: i32 = 1457;
/// stats `a`'s `mCreationSound`
pub const EE_UNITS_UCP_STATS_CREATION_SOUND: i32 = 1458;
/// `unit->mPlayer == gWorld.mPlayers[gWorld.mCurrentPlayer]`
pub const EE_UNITS_UCP_UNIT_PLAYER_CURRENT: i32 = 1459;
/// player `a == gWorld.mPlayers[gWorld.mCurrentPlayer]`
pub const EE_UNITS_UCP_PLAYER_CURRENT: i32 = 1460;
/// `gSoundManager->Play(sound a->mSampleID, 1.0f, 0.0f, 1.0f, false, NULL)`
pub const EE_UNITS_UCP_PLAY_FULL: i32 = 1461;
/// `class->mCategory`
pub const EE_UNITS_UCP_CLASS_CATEGORY: i32 = 1462;
/// `unit->mCloaked`
pub const EE_UNITS_UCP_CLOAKED: i32 = 1463;
/// `gWorld.GetEffectManager()->CreateUnitEffect(unit, EEGraphicEffect::Get(b), &the handle, 0, 0, 0)`
pub const EE_UNITS_UCP_CREATE_EFFECT: i32 = 1464;
/// `unit->mCloaked = the handle.mValue`
pub const EE_UNITS_UCP_CLOAKED_HANDLE: i32 = 1465;
/// `unit->SetGrowTime(the handle.mValue)`
pub const EE_UNITS_UCP_GROW_HANDLE: i32 = 1466;
/// `EEComputeSoundParameters(EESoundObject::Get(kSoundPriestTowerConvert)->mVolume, GE3DPoint(f[0..3]), f[0], f[1],
/// f[2], kBasicPriestSoundFactor)`
pub const EE_UNITS_UCP_TOWER_SOUND_AT: i32 = 1467;
/// `gSoundManager->Play(EESoundObject::Get(kSoundPriestTowerConvert)->mSampleID, f[0], f[1], f[2], false, NULL)`
pub const EE_UNITS_UCP_PLAY_TOWER_SOUND: i32 = 1468;
/// `(long)unit->mCloaked > 0`
pub const EE_UNITS_UCP_HAS_CLOAKED_EFFECT: i32 = 1469;
/// `gWorld.GetEffectManager()->DestroyEffect(EEUcpHandle(unit->mCloaked))`
pub const EE_UNITS_UCP_DESTROY_CLOAKED_EFFECT: i32 = 1470;
/// `unit->mCloaked = 0`
pub const EE_UNITS_UCP_CLEAR_CLOAKED: i32 = 1471;
/// `unit->mGrowTime > 0`
pub const EE_UNITS_UCP_HAS_GROW_EFFECT: i32 = 1472;
/// `gWorld.GetEffectManager()->DestroyEffect(EEUcpHandle(unit->mGrowTime))`
pub const EE_UNITS_UCP_DESTROY_GROW_EFFECT: i32 = 1473;
/// `unit->SetGrowTime(0)`
pub const EE_UNITS_UCP_CLEAR_GROW_TIME: i32 = 1474;
/// the units list's `clear()`
pub const EE_UNITS_UCP_UNITS_CLEAR: i32 = 1481;
/// the units list's `size()`
pub const EE_UNITS_UCP_UNITS_LEN: i32 = 1482;

const GOAL_ATTACK_UNIT: i64 = 2;
const GOAL_LOAD_TRANSPORT: i64 = 7;
const GOAL_EXPLORE: i64 = 10;
const ACTION_IDLE: i64 = 5000;
const ACTION_REPAIR_BUILDING: i64 = 4002;
const ACTION_GATHER_RESOURCE: i64 = 4004;
const TECH_NONE: i64 = 100000;
const CATEGORY_BUILDING_PRIEST: i64 = 0x1e;
#[cfg(not(test))]
const CATEGORY_LAND_PRIEST: i64 = 0xd;
const UNIT_TYPE_TOWN_CENTER: i64 = 0x23;
#[cfg(not(test))]
const UNIT_TYPE_SETTLEMENT: i64 = 0x2b;
#[cfg(not(test))]
const TECH_EPOCH_COPPER: i64 = 2;
/// the temple's swirl and smoke effects (`kGraphicEffectPriestTowerSwirlEffect`, `...SmokeGenerator`)
const PRIEST_TOWER_EFFECTS: [i64; 2] = [0xd9, 0xda];
/// the step notes' kinds (`kUnitStep*`, ee/EEUnitStore.h)
const STEP_KIND_RELOAD: u32 = 1;
const STEP_KIND_TARGET_SEARCH: u32 = 2;
const STEP_KIND_HEAL_SEARCH: u32 = 3;
const STEP_KIND_ROTTING: u32 = 5;
const STEP_KIND_RESOURCES_ROTTING: u32 = 6;
/// The caller holds the unit and its goals in the same read. A stale goal
/// has kind zero, so the caller stops the unit as it would for a null goal.
pub(super) fn queued_kind(world: &crate::World, unit: &crate::world::Unit, index: usize) -> u8 {
    let Some(&goal) = unit.owned_goal_queue(0).and_then(|q| q.goals.get(index)) else {
        return 0;
    };
    crate::units::goal_obj::goal_kind_at_in(world, goal as usize)
}

trait CitizenHost: UcHost {
    fn queue_requires_idle(&self, unit: u64) -> bool;
    fn research(&mut self, unit: u64, technology: i64);
    fn removal_media(&mut self, unit: u64) -> ee_data::generated::rules_gen::EpochMedia;
    fn epoch_sound(&self, unit: u64, thunder: bool) -> u64;
    fn place_effect(&mut self, id: u32, at: [f32; 3]);
    fn sound_at(&self, at: [f32; 3]) -> [f32; 3];
    fn play_sound(&mut self, sound: u64, params: [f32; 3]);
    fn work_timer(&self, unit: u64) -> i32;
    fn work(&mut self, goal: u64, unit: u64);
    fn fanaticism(&mut self, unit: u64);
    fn current_research(&self, unit: u64) -> i64;
    fn due_research(&mut self, unit: u64) -> Option<(i64, bool)>;
}

fn idle_for_goal(kind: u8) -> bool {
    let kind = i64::from(kind);
    kind == 0 || (kind > GOAL_ATTACK_UNIT && kind != GOAL_LOAD_TRANSPORT && kind != GOAL_EXPLORE)
}

/// `EEPlayUnitEffect(unit, technology)`: the technology researched on the unit (idling it unless only attack, load
/// or explore goals are queued); if that kills it, the epoch's removal effects and thunder where it stood.
fn play_unit_effect<H: CitizenHost + ?Sized>(h: &mut H, class: u64, unit: u64, technology: i64) {
    let mut s = S { h, class, unit };
    if s.s(EE_UNITS_UC_HIT_POINTS) <= 0 {
        return;
    }
    let stop = s.h.queue_requires_idle(unit);
    s.h.edit_unit(unit, UnitEdit::ClearResourceAmount);
    if stop {
        s.b(EE_UNITS_UC_START_ACTION_SELF, ACTION_IDLE);
        s.s(EE_UNITS_UC_ACTION_CHANGED_SELF);
    }
    s.s(EE_UNITS_UC_PLAY_NO_EFFECT);
    s.h.edit_unit(s.unit, UnitEdit::ProductionTime(0));
    s.h.research(unit, technology);
    if s.s(EE_UNITS_UC_HIT_POINTS) > 0 {
        return;
    }
    let mut position = [0.0f32; 3];
    s.point(EE_UNITS_UC_POSITION, unit, 0, 0, &mut position);
    let sound = s.h.epoch_sound(unit, false);
    let media = s.h.removal_media(unit);
    for effect in media.removal_effects {
        s.h.place_effect(effect as u32, position);
    }
    if sound == 0 {
        return;
    }
    let mut params = s.h.sound_at(position);
    if media.removal_pitch_offset != 0.0 {
        let pitch = params[2] + media.removal_pitch_offset;
        params[2] = if -1.0 < pitch { pitch } else { -1.0 };
    }
    s.h.play_sound(sound, params);
    let every = media.removal_thunder_every as u32;
    if every == 0 || !(s.s(EE_UNITS_UC_UNIT_ID) as u32).is_multiple_of(every) {
        return;
    }
    let thunder = s.h.epoch_sound(unit, true);
    if thunder != 0 {
        let params = s.h.sound_at(position);
        s.h.play_sound(thunder, params);
    }
}

/// `UpdateCitizen(unit)`: the work timer (the gather or repair goal worked when it runs out), then a due unit
/// research finished (at once under instant build); a Bundeswehr technology goes through `EEPlayUnitEffect`.
fn update_citizen<H: CitizenHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h: &mut *h, class, unit };
    let timer = s.h.work_timer(unit);
    let mut step: i32 = 0;
    if timer > 0 {
        step = s.s(EE_UNITS_UC_TICK_MS) as i32;
        if step == 0 {
            step = 1;
        }
        step = timer.wrapping_sub(step);
        s.h.edit_unit(unit, UnitEdit::WorkTimer(step.max(0)));
    }
    if timer == 0 || (timer > 0 && step <= 0) {
        let action = s.s(EE_UNITS_UC_COMMAND_KIND);
        if action == ACTION_REPAIR_BUILDING || action == ACTION_GATHER_RESOURCE {
            let goal = s.s(EE_UNITS_UC_GOAL_STATE_SELF) as u64;
            if goal != 0 {
                s.h.work(goal, unit);
            }
            // Goal work may have restarted the timer.
            let work = s.h.work_timer(unit);
            if work > 0 {
                let value = if work > step.wrapping_neg() { work.wrapping_add(step) } else { 1 };
                s.h.edit_unit(unit, UnitEdit::WorkTimer(value));
            }
        }
    }
    s.h.fanaticism(unit);
    if s.h.current_research(unit) == TECH_NONE {
        return;
    }
    let mut frame = s.s(EE_UNITS_UC_TICK_MS) as i32;
    if frame == 0 {
        frame = 1;
    }
    let left = (s.s(EE_UNITS_UC_PRODUCTION_TIME) as i32).wrapping_sub(frame);
    // under instant build a due research finishes at once (the original's goto)
    if s.s(EE_UNITS_UC_INSTANT_BUILD) == 0 && left > 0 {
        return;
    }
    s.h.edit_unit(s.unit, UnitEdit::ProductionTime(0));
    if let Some((technology, bundeswehr)) = s.h.due_research(unit) {
        if bundeswehr {
            play_unit_effect(s.h, class, unit, technology);
        }
        s.s(EE_UNITS_UC_PLAY_NO_EFFECT);
        s.h.edit_unit(s.unit, UnitEdit::ProductionTime(0));
        if !bundeswehr {
            s.h.research(unit, technology);
        }
    }
}

/// `BasicPriestUpdateConversion(unit)`: a conversion worked with enough faith (stopped at an ally or own unit; the
/// effects shown and the owner warned; after the minimum time a try a second, converting on success).
fn update_conversion<H: ConversionHost + ?Sized>(
    h: &mut H,
    class: u64,
    unit: u64,
    convert: impl FnMut(&mut H, u64) -> u64,
) {
    let mut s = S { h: &mut *h, class, unit };
    if s.s(EE_UNITS_UCP_POWER) < s.a(EE_UNITS_UCP_CONVERSION_COST, unit) {
        return;
    }
    let target = s.s(EE_UNITS_UCP_CONVERSION_TARGET) as u64;
    if s.a(EE_UNITS_UCP_SAME_PLAYER, target) != 0 || s.a(EE_UNITS_UCP_ENEMY_STATE, target) == 0 {
        s.s(EE_UNITS_UCP_RELEASE_CONVERSION);
        s.s(EE_UNITS_UCP_CLEAR_GOALS);
        hide_conversion(s.h, class, unit);
        if s.s(EE_UNITS_UC_GOAL_STATE_SELF) == 0 {
            s.b(EE_UNITS_UC_START_ACTION_SELF, ACTION_IDLE);
        }
        s.s(EE_UNITS_UC_CLASS_ACTION_CHANGED);
        return;
    }
    if s.s(EE_UNITS_UCP_NO_CONVERSION_EFFECT) != 0 {
        s.s(EE_UNITS_UCP_RESET_HANDLE);
        if s.a(EE_UNITS_UCP_CREATE_INDICATOR, target) == 0 && s.s(EE_UNITS_UCP_HANDLE_DIFFERS) != 0 {
            s.s(EE_UNITS_UCP_KEEP_HANDLE);
        }
        show_conversion(s.h, class, unit);
        s.a(EE_UNITS_UCP_CONVERSION_EVENT, target);
    }
    if s.s(EE_UNITS_UC_WORLD_IN_CINEMATIC) != 0 {
        return;
    }
    if s.s(EE_UNITS_UCP_TOO_SOON) != 0 {
        return;
    }
    let mut i = EeCombatConversionIn {
        work_timer: s.s(EE_UNITS_UCP_WORK_TIMER_INT) as i32,
        tick_seconds: s.float(EE_UNITS_UC_TICK_SECONDS, 0, 0),
        resistance: s.float(EE_UNITS_UCP_RESISTANCE, target, 0),
        ..Default::default()
    };
    i.adaptation = i32::from(
        i.resistance == 1.0
            && s.s(EE_UNITS_UCP_HAS_ADAPTATION) != 0
            && s.s(EE_UNITS_UCP_IS_CRUSADER) == 0
            && s.s(EE_UNITS_UCP_UNIT_CATEGORY) != CATEGORY_BUILDING_PRIEST
            && s.a(EE_UNITS_UCP_TYPE_OF, target) == UNIT_TYPE_TOWN_CENTER,
    );
    i.rate = s.float(EE_UNITS_UCP_CONVERSION_RATE, 0, 0);
    i.factor = s.float(EE_UNITS_UCP_CONVERSION_FACTOR, target, 0);
    let o = crate::combat::captured::ee_combat_conversion_captured(&i);
    let time = o.timer;
    if o.due != 0 {
        if s.float(EE_UNITS_UCP_RANDOM, 0, 0) <= o.threshold
            && (s.a(EE_UNITS_UC_TILE_NODE, target) == 0
                || s.a(EE_UNITS_UCP_DISABLED_OF, target) == 0
                || s.a(EE_UNITS_UCP_PROTECTED_OF, target) != 0)
        {
            convert_target(s.h, class, unit, target, convert);
        } else {
            s.h.edit_unit(unit, UnitEdit::WorkTimer(o.miss_timer as i32));
        }
    } else {
        s.h.edit_unit(unit, UnitEdit::WorkTimer(time as i32));
    }
}

/// `BasicPriestConvertTarget(unit, target)`: the target converted to the priest's player (with area conversion,
/// every convertible seen unit nearby too), the faith spent, the creation sound for the two players involved.
fn convert_target<H: ConversionHost + ?Sized>(
    h: &mut H,
    class: u64,
    unit: u64,
    target: u64,
    mut convert: impl FnMut(&mut H, u64) -> u64,
) {
    let mut s = S { h: &mut *h, class, unit };
    let old_player = s.a(EE_UNITS_UCP_PLAYER_OF, target) as u64;
    s.s(EE_UNITS_UCP_RELEASE_CONVERSION);
    hide_conversion(s.h, class, unit);
    let converted = convert(s.h, target);
    let stats = s.a(EE_UNITS_UCP_STATS_OF, converted) as u64;
    if s.s(EE_UNITS_UCP_AREA_CONVERSION) != 0 {
        let mut location = [0.0f32; 3];
        s.point(EE_UNITS_UC_LOCATION, converted, 0, 0, &mut location);
        s.s(EE_UNITS_UCP_UNITS_CLEAR);
        s.point(EE_UNITS_UCP_UNITS_NEAR, 0, 0, 0, &mut location);
        let count = s.s(EE_UNITS_UCP_UNITS_LEN);
        let near: Vec<u64> = (0..count).map(|k| s.b(EE_UNITS_UCP_UNITS_AT, k) as u64).collect();
        for &other in near.iter().rev() {
            if s.a(EE_UNITS_UC_COMPLEX_OF, other) != 0 && s.a(EE_UNITS_UCP_TILE_SEEN, other) != 0 {
                let complex = s.a(EE_UNITS_UC_COMPLEX_OF, other) as u64;
                if can_convert(s.h, unit, complex).0 {
                    convert(s.h, other);
                }
            }
        }
    }
    let cost = s.a(EE_UNITS_UCP_CONVERSION_COST, unit);
    s.h.edit_unit(unit, UnitEdit::SpendFaith(cost));
    if s.s(EE_UNITS_UCP_CONVERSION_START) != 0 {
        s.s(EE_UNITS_UCP_CLEAR_CONVERSION_START);
    }
    let sound = s.a(EE_UNITS_UCP_STATS_CREATION_SOUND, stats) as u64;
    if sound == 0 {
        return;
    }
    if s.s(EE_UNITS_UCP_UNIT_PLAYER_CURRENT) != 0 || s.a(EE_UNITS_UCP_PLAYER_CURRENT, old_player) != 0 {
        s.a(EE_UNITS_UCP_PLAY_FULL, sound);
    }
}

trait ConversionHost: UcHost {
    fn conversion_input(&mut self, priest: u64, target: u64) -> EeCombatCanConvertIn;
}

/// Missing ammunition skips the damage table, including its world access.
fn conversion_damage(ammo: i32, lookup: impl FnOnce(i32) -> f32) -> f32 {
    if ammo < 0 {
        0.
    } else {
        lookup(ammo)
    }
}

/// Record the same inputs that determined the answer, including when no flag is written.
fn can_convert<H: ConversionHost + ?Sized>(h: &mut H, priest: u64, target: u64) -> (bool, Option<bool>) {
    let i = h.conversion_input(priest, target);
    let o: EeCombatCanConvertOut = decide_can_convert(&i);
    let flag = (o.flag_written != 0).then_some(o.flag != 0);
    h.capture_formula(crate::combat::captured::UnitCapture::CanConvert { input: &i, output: &o });
    (o.result != 0, flag)
}

/// `BasicPriestShowConversionEffects(unit)`: a temple not already showing them starts the tower swirl and smoke
/// effects and plays the tower convert sound.
pub fn show_conversion<H: UcHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h, class, unit };
    if s.s(EE_UNITS_UCP_CLASS_CATEGORY) != CATEGORY_BUILDING_PRIEST || s.s(EE_UNITS_UCP_CLOAKED) != 0 {
        return;
    }
    s.s(EE_UNITS_UCP_RESET_HANDLE);
    if s.b(EE_UNITS_UCP_CREATE_EFFECT, PRIEST_TOWER_EFFECTS[0]) == 0 {
        s.s(EE_UNITS_UCP_CLOAKED_HANDLE);
    }
    if s.b(EE_UNITS_UCP_CREATE_EFFECT, PRIEST_TOWER_EFFECTS[1]) == 0 {
        s.s(EE_UNITS_UCP_GROW_HANDLE);
    }
    let mut position = [0.0f32; 3];
    s.point(EE_UNITS_UC_POSITION, unit, 0, 0, &mut position);
    let mut f = [position[0], position[1], position[2], 0.0];
    s.f(EE_UNITS_UCP_TOWER_SOUND_AT, 0, 0, 0, &mut f);
    s.f(EE_UNITS_UCP_PLAY_TOWER_SOUND, 0, 0, 0, &mut f);
}

/// `BasicPriestHideConversionEffects(unit)`: a temple's tower swirl and smoke effects destroyed.
pub fn hide_conversion<H: UcHost + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = S { h, class, unit };
    if s.s(EE_UNITS_UCP_CLASS_CATEGORY) != CATEGORY_BUILDING_PRIEST {
        return;
    }
    if s.s(EE_UNITS_UCP_HAS_CLOAKED_EFFECT) != 0 {
        s.s(EE_UNITS_UCP_DESTROY_CLOAKED_EFFECT);
        s.s(EE_UNITS_UCP_CLEAR_CLOAKED);
    }
    if s.s(EE_UNITS_UCP_HAS_GROW_EFFECT) == 0 {
        return;
    }
    s.s(EE_UNITS_UCP_DESTROY_GROW_EFFECT);
    s.s(EE_UNITS_UCP_CLEAR_GROW_TIME);
}

/// Tick values are fetched from the host before borrowing the World. Both
/// the store mirror and the USTM digest belong to that same World.
#[derive(Clone, Copy)]
pub(super) enum TimerStep {
    Combat(i32),
    HealSearch(f32),
    Rotting(i32),
    ResourcesRotting(i32),
}

impl TimerStep {
    fn apply_in(self, w: &mut crate::World, handle: u64, capture: bool) -> Option<i32> {
        use crate::units::step;
        let key = w.units().id_of_handle(handle)?;
        let unit = w.units().get(key)?;
        let id = unit.rts.mUnitID;
        match self {
            Self::Combat(tick) => {
                // Both timers use the same physics tick. Resolve the unit once, then preserve
                // the individual store checks, conditional writes and USTM records in order.
                let timers = [
                    (step::EE_UNITS_STEP_RELOAD, STEP_KIND_RELOAD, unit.complex.mReloadTimer),
                    (step::EE_UNITS_STEP_TARGET_SEARCH, STEP_KIND_TARGET_SEARCH, unit.complex.mTargetSearchTimer),
                ];
                for (which, kind, before) in timers {
                    let written = w.with_unit_store_ctx(|s, d| {
                        step::step_countdown(s, &mut d.reads, id, handle, which, i64::from(before), i64::from(tick))
                    });
                    if let Some(time) = written {
                        let c = &mut w.units_mut().get_mut(key)?.complex;
                        if which == step::EE_UNITS_STEP_RELOAD {
                            c.mReloadTimer = time as i32;
                        } else {
                            c.mTargetSearchTimer = time as i32;
                        }
                    }
                    if capture {
                        let after = written.map_or(before, |n| n as i32);
                        w.unit_diagnostics.notes.step(
                            kind,
                            id,
                            &[before as u32, tick as u32, u32::from(written.is_some()), after as u32],
                        );
                    }
                }
            }
            Self::HealSearch(tick) => {
                let before = unit.complex.mHealSearchTimer;
                let written = w.with_unit_store_ctx(|s, d| step::step_heal(s, &mut d.reads, id, handle, before, tick));
                if let Some(time) = written {
                    w.units_mut().get_mut(key)?.complex.mHealSearchTimer = time;
                }
                if capture {
                    w.unit_diagnostics.notes.step(
                        STEP_KIND_HEAL_SEARCH,
                        id,
                        &[
                            before.to_bits(),
                            tick.to_bits(),
                            u32::from(written.is_some()),
                            written.unwrap_or(before).to_bits(),
                        ],
                    );
                }
            }
            Self::Rotting(tick) => {
                let before = unit.complex.mRottingAwayTime;
                let time = w.with_unit_store_ctx(|s, d| {
                    step::step_rotting(s, &mut d.reads, id, handle, i64::from(before), i64::from(tick))
                }) as i32;
                w.units_mut().get_mut(key)?.complex.mRottingAwayTime = time;
                if capture {
                    w.unit_diagnostics.notes.step(STEP_KIND_ROTTING, id, &[before as u32, tick as u32, time as u32]);
                }
                return Some(time);
            }
            Self::ResourcesRotting(tick) => {
                let before = unit.complex.mRottingAwayTime;
                let amount_before = unit.unit.mResourceAmount;
                let (time, amount) = w.with_unit_store_ctx(|s, d| {
                    step::step_resources_rotting(
                        s,
                        &mut d.reads,
                        id,
                        handle,
                        i64::from(before),
                        i64::from(amount_before),
                        i64::from(tick),
                    )
                });
                let dest = w.units_mut().get_mut(key)?;
                if let Some(amount) = amount {
                    dest.unit.mResourceAmount = amount as i32;
                }
                dest.complex.mRottingAwayTime = time as i32;
                if capture {
                    let after = dest.unit.mResourceAmount;
                    w.unit_diagnostics.notes.step(
                        STEP_KIND_RESOURCES_ROTTING,
                        id,
                        &[before as u32, amount_before as u32, tick as u32, time as u32, after as u32],
                    );
                }
            }
        }
        Some(0)
    }

    #[cfg(not(test))]
    fn apply(self, handle: u64) -> i32 {
        crate::world::game_hooks::with_world_mut(|w| {
            let capture = w.recording.active();
            self.apply_in(w, handle, capture).unwrap_or(0)
        })
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use std::os::raw::c_void;

    use crate::units::uc_body::game::uc_host;

    /// The people's host (`ee_units_uc_host`, EEUnitClass.cpp's since units round 14; the plain statements are the views').
    #[derive(Default)]
    struct GameP {
        pub(crate) scratch: crate::units::uc_scratch_view::Scratch,
    }

    impl UcHost for GameP {
        #[allow(clippy::too_many_arguments)]
        fn uc(&mut self, op: i32, class: u64, unit: u64, a: u64, b: i64, c: i64, f: &mut [f32; 4]) -> i64 {
            if let Some(v) = crate::units::tech_cases::uc(op, unit, a) {
                return v;
            }
            if let Some(v) = crate::units::uc_view::uc_view(
                &mut self.scratch,
                crate::units::uc_view::Kind::People,
                op,
                class,
                unit,
                a,
                b,
                c,
                f,
            ) {
                return v;
            }
            // SAFETY: the body runs inside the C++ member that handed over its live class and unit
            uc_host(op, [class, unit, a], [b, c], f)
        }
    }

    impl CitizenHost for GameP {
        fn queue_requires_idle(&self, unit: u64) -> bool {
            crate::units::rec::with_world_unit(unit, |world, u| {
                u.owned_goal_queue(0)
                    .is_some_and(|q| (0..q.goals.len()).rev().any(|index| idle_for_goal(queued_kind(world, u, index))))
            })
            .unwrap_or(false)
        }
        fn research(&mut self, unit: u64, technology: i64) {
            crate::units::tech_cases::research_unit(unit, technology);
        }
        fn removal_media(&mut self, unit: u64) -> ee_data::generated::rules_gen::EpochMedia {
            let epoch = crate::units::rec::with_read(|t| {
                Some(crate::units::rec::unit_view(t, unit)?.player()?.tech_tree()?.current_epoch())
            });
            let Some(epoch) = epoch else { return Default::default() };
            let epochs = &crate::tech::civ::rules().epochs;
            epochs.get((epoch.max(0) as usize).min(epochs.len().saturating_sub(1))).cloned().unwrap_or_default()
        }
        fn epoch_sound(&self, unit: u64, thunder: bool) -> u64 {
            let epoch = crate::units::host_fwd::player_epoch(crate::units::rec::unit_player_handle(unit));
            crate::units::host_fwd::epoch_sound(epoch, thunder)
        }
        fn place_effect(&mut self, id: u32, [x, y, z]: [f32; 3]) {
            use crate::world::effects::{effects, EffectPlace, EffectRequest};
            effects().create(&EffectRequest {
                graphic_effect: crate::units::host_fwd::graphic_effect(id),
                place: EffectPlace::Placed { at: ee_base::math::types::Ge3DPoint { x, y, z } },
            });
        }
        fn sound_at(&self, at: [f32; 3]) -> [f32; 3] {
            crate::units::uu_ffi::compute_sound(1., at)
        }
        fn play_sound(&mut self, sound: u64, params: [f32; 3]) {
            crate::units::audio::one_shot(sound as usize, params);
        }
        fn work_timer(&self, unit: u64) -> i32 {
            crate::units::rec::with_unit(unit, |u| u.complex.mWorkTimer).unwrap_or_default()
        }
        fn work(&mut self, goal: u64, unit: u64) {
            crate::units::goal_obj::invoke(goal, crate::units::rust_goal::EE_UNITS_GOAL_WORK, (unit, 0));
        }
        fn fanaticism(&mut self, unit: u64) {
            use crate::units::{cu_body::game::ee_units_cu_body, cu_life::EE_UNITS_CU_DO_UPDATE_FANATICISM_COLOR};
            ee_units_cu_body(EE_UNITS_CU_DO_UPDATE_FANATICISM_COLOR, crate::units::host_fwd::p(unit), 0, 0, 0);
        }
        fn current_research(&self, unit: u64) -> i64 {
            crate::units::rec::with_unit(unit, |u| i64::from(u.complex.mCurrentResearch)).unwrap_or_default()
        }
        fn due_research(&mut self, unit: u64) -> Option<(i64, bool)> {
            crate::units::tech_cases::due_research(unit)
        }
    }

    impl ConversionHost for GameP {
        fn conversion_input(&mut self, priest: u64, target: u64) -> EeCombatCanConvertIn {
            use crate::units::{host_fwd, rec, uc_host_fwd, uc_is};
            let cost = uc_host_fwd::conversion_cost(priest) as i32;
            let mut i = EeCombatCanConvertIn { cost, same_category: 1, ..Default::default() };
            // The class and player queries may call other simulation bodies. Keep
            // their order and never hold a mutable world borrow across them.
            rec::with_read(|t| {
                let p = rec::unit_view(t, priest);
                let u = rec::unit_view(t, target);
                if let Some(p) = &p {
                    [i.priest_x, i.priest_y, i.priest_z] = p.location();
                }
                if let Some(u) = &u {
                    [i.target_x, i.target_y, i.target_z] = u.location();
                }
                let (Some(p), Some(u)) = (p, u) else { return };
                let pc = p.class();
                let tc = u.class();
                let category = pc.as_ref().map_or(0, |c| c.category() as i64);
                i.crusader = i32::from(
                    pc.as_ref().is_some_and(|c| uc_is::ee_units_uc_is(c.handle(), uc_is::EE_UNITS_UC_IS_CRUSADER)),
                );
                i.building_priest = i32::from(category == CATEGORY_BUILDING_PRIEST);
                i.adaptation =
                    host_fwd::has_power(priest, crate::tech_consts::EECivPowerID::kCivPowerAdaptation as i32) as i32;
                let (owner, other) = (p.player(), u.player());
                i.same_player =
                    i32::from(owner.as_ref().map_or(0, |x| x.handle()) == other.as_ref().map_or(0, |x| x.handle()));
                if let (Some(owner), Some(other)) = (&owner, &other) {
                    i.enemy = i32::from(owner.enemy(other.id() as usize) != 0);
                }
                if let Some(stats) = p.stats() {
                    let fields = &stats.upgrade().fields;
                    i.conversion_rate = fields.mConversionRate;
                    i.converts_priests = i32::from(fields.mConvertsPriests);
                    i.converts_buildings = i32::from(fields.mConvertsBuildings);
                    i.range = stats.range();
                }
                let fields = u.complex_fields();
                i.target_disabled = i32::from(fields.mIsDisabled);
                i.target_protected = i32::from(fields.mIsDisabled && matches!(fields.mDisabledReason, 0x1a | 0x1c));
                i.resistance = u.stats().map_or(0., |stats| stats.upgrade().fields.mConversionResistance);
                i.target_hit_points = u.hit_points() as i32;
                if let Some(c) = &tc {
                    let ty = c.unit_type() as i64;
                    i.target_town_center = i32::from(ty == UNIT_TYPE_TOWN_CENTER);
                    i.target_settlement = i32::from(ty == UNIT_TYPE_SETTLEMENT);
                    i.attackable = i32::from(!c.unit_class().fields.mIsFlare);
                    i.target_cyber = i32::from(c.unit_class().fields.mIsCyber);
                    let cat = c.category();
                    i.target_land_priest = i32::from(cat as i64 == CATEGORY_LAND_PRIEST);
                    i.target_land_building = i32::from(
                        cat < 256
                            && matches!(
                                crate::units::cls_dispatch::EE_UNIT_CLASS_BODIES
                                    [crate::units::cls_dispatch::EE_UNITS_BODY_IS_LAND_BUILDING]
                                    [cat as usize],
                                1 | 3
                            ),
                    );
                    if let Some(pc) = &pc {
                        i.damage = conversion_damage(pc.unit_class().fields.mAmmoType, |ammo| {
                            crate::combat::damage_table::ee_combat_damage_factor(c.family() as i32, ammo)
                        });
                    }
                }
                i.same_category = i32::from(category == tc.as_ref().map_or(0, |c| c.category() as i64));
                i.power = p.power() as i32;
                i.at_copper = i32::from(
                    owner.and_then(|x| x.tech_tree()).is_some_and(|tree| tree.current_epoch() >= TECH_EPOCH_COPPER),
                );
                i.priest_cyber = i32::from(pc.is_some_and(|c| c.unit_class().fields.mIsCyber));
                i.shielded = i32::from(
                    crate::units::u12a_small::game::call(
                        crate::units::u12a_small::EE_UNITS_CU_T_DO_HAS_EFFECT,
                        [target, 0],
                        [4, 0],
                        [0.; 3],
                    ) != 0,
                );
            });
            i
        }
    }

    pub fn play_effect(unit: u64, technology: i32) {
        play_unit_effect(&mut GameP::default(), 0, unit, i64::from(technology));
    }

    pub(crate) fn citizen(class: u64, unit: u64) {
        update_citizen(&mut GameP::default(), class, unit);
    }

    pub(crate) fn hide_effects(class: u64, unit: u64) {
        hide_conversion(&mut GameP::default(), class, unit);
    }

    pub(crate) fn heal_search(unit: u64) {
        let tick =
            crate::units::rec::with_read(|t| crate::world::WorldView::global(t)?.physics().map(|p| p.get().mTickTime));
        TimerStep::HealSearch(tick.unwrap_or_default()).apply(unit);
    }

    fn tick_ms() -> i32 {
        crate::units::rec::with_read(|t| crate::world::WorldView::global(t).map_or(0, |w| w.tick_ms() as i32))
    }

    pub(crate) fn rotting_time(unit: u64) -> i32 {
        TimerStep::Rotting(tick_ms()).apply(unit)
    }

    pub(crate) fn resources_rotting(unit: u64) {
        TimerStep::ResourcesRotting(tick_ms()).apply(unit);
    }

    /// Both temple and basic priest updates end with this action. Each target
    /// observes the current owner after any effects from earlier conversions.
    pub(crate) fn convert_due(class: u64, unit: u64, mut commands: impl FnMut(crate::units::uu_body::UnitAction)) {
        update_conversion(&mut GameP::default(), class, unit, |h, target| {
            // Resolve the same live or staged owner as creation and use the
            // player's actual ID, which can differ from its staging slot.
            let id = S { h, class, unit }.s(EE_UNITS_UC_UNIT_PLAYER_ID);
            crate::units::uu_body::game::convert(target, id, true, &mut commands)
        });
    }

    /// The clock is sampled before the mutable borrow. No host statement can
    /// intervene between a unit's reload and target-search countdowns.
    pub(crate) fn combat_timers(unit: u64) {
        TimerStep::Combat(tick_ms()).apply(unit);
    }

    /// The shield status belongs to this query. Cyber units skip the shield check.
    pub(crate) fn conversion(priest: u64, target: u64) -> (bool, Option<bool>) {
        can_convert(&mut GameP::default(), priest, target)
    }

    /// `EECanConvert(priest, target, flag)`: whether the priest can convert the target now; `flag` written when the
    /// decision writes it.
    pub fn ee_units_ucp_can_convert(priest: *mut c_void, target: *mut c_void, flag: &mut bool) -> bool {
        let (result, written) = conversion(priest as usize as u64, target as usize as u64);
        if let Some(value) = written {
            *flag = value;
        }
        result
    }
}

#[cfg(test)]
#[path = "ucp_people_tests.rs"]
mod tests;
