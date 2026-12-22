//! The captured calls of the combat formulas (`include/ee/EECombatFormulas.h`): the formula, then, with
//! `EE_SIM_CAPTURE` set, one record of the tag, the input record's bytes and the output's (every field 4 bytes, no
//! padding). These were the header's inline wrappers; the C++ callers now make one call.

use crate::app::capture;
use crate::combat::geometry::EeCombatWeaponIn;
use crate::combat::*;
use crate::ids::{PlayerHandle, UnitHandle};

/// Safe little-endian byte serialization for capture records (no raw-memory reinterpretation).
pub trait CaptureBytes {
    fn write_capture_bytes(&self, out: &mut Vec<u8>);
}

impl CaptureBytes for f32 {
    fn write_capture_bytes(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.to_bits().to_le_bytes());
    }
}

impl CaptureBytes for i32 {
    fn write_capture_bytes(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.to_le_bytes());
    }
}

impl CaptureBytes for u32 {
    fn write_capture_bytes(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.to_le_bytes());
    }
}

impl CaptureBytes for bool {
    fn write_capture_bytes(&self, out: &mut Vec<u8>) {
        out.push(u8::from(*self));
    }
}

impl<T: CaptureBytes, const N: usize> CaptureBytes for [T; N] {
    fn write_capture_bytes(&self, out: &mut Vec<u8>) {
        for item in self {
            item.write_capture_bytes(out);
        }
    }
}

impl CaptureBytes for crate::cp::fields::EeCpFields {
    fn write_capture_bytes(&self, out: &mut Vec<u8>) {
        macro_rules! put {
            ($($f:ident),+ $(,)?) => {
                $(self.$f.write_capture_bytes(out);)+
            };
        }
        put!(
            mLBD4,
            mDifficulty,
            mFavoriteLandType,
            mFavoriteSeaType,
            mFavoriteAirType,
            mFavoriteSpaceType,
            mUnitCostMedium,
            mComputerAggression,
            mCarrierChance,
            mCarrierPopPercentage,
            mAttackFrequencyPerEpoch,
            mSpecializedUnitPercentage,
            mRPSSelectionNonIslands,
            mRPSSelectionIslands,
            mSpecializedUnitChance,
            mTownGuardPercentage,
            mCitizenPercentage,
            mDMEarlyAttackScale,
            mEpochCatchUpEasy,
            mEpochCatchUpHard,
            mEpochCatchUpDeathmatch,
            mGuardContinentPercentage,
            mGuardChokepointAirPercentage,
            mGuardChokepointPercentage,
            mGuardHighGroundPercentage,
            mFC38,
            mFC3C,
            mFC40,
            mFC44,
            mFC48,
            mFC4C,
            mFC50,
            mFC54,
            mFC58,
            mGuardTownPercentage,
            mGuardTownLandPercentage,
            mGuardWaterwayPercentage,
            mHeroChance,
            mHeroPopPercentage,
            mDefensiveUnitCap,
            mSiegeWeaponPercentage,
            mMaxAttackResponseRange,
            mMilitaryPopPercentage,
            mAidThreatThreshold,
            mPriestPopPercentage,
            mPriestChance,
            mProphetPopPercentage,
            mProphetChance,
            mEnableInterval,
            mWorkerCountWeight,
            mMilitaryCountWeight,
            mNavalUnitWeight,
            mAirUnitWeight,
            mTowerSpacing,
            mDMAttackFrequencyModifierEasy,
            mDMAttackFrequencyModifierMedium,
            mDMAttackFrequencyModifierHard,
            mDMInitialAttackModifierEasy,
            mDMInitialAttackModifierMedium,
            mDMInitialAttackModifierHard,
            mLCC4,
            mLCC8,
            mLCCC,
            mLCD0,
            mLCD4,
            mSeed,
            mShipsToMaintainDMEasy,
            mShipsToMaintainDMMedium,
            mShipsToMaintainDMHard,
            mShipsToMaintainEasy,
            mShipsToMaintainMedium,
            mShipsToMaintainHard,
            mShipMaintenanceTimer,
            mAssistAlliesDelayEasy,
            mAssistAlliesDelayMedium,
            mAssistAlliesDelayHard,
            mPopulationCap,
            mCarrierMaxPerGroup,
            mNumAirExplorers,
            mAttackEnemyChance,
            mAttackToClaimResourceChance,
            mAttackForRevengeChance,
            mAttackGroupSizeMax,
            mAttackGroupSizeMin,
            mAttackFrequencyModifierEasy,
            mAttackFrequencyModifierHard,
            mAttackFrequencyCeiling,
            mAttackFrequencyFloor,
            mAttackFrequencyMax,
            mAttackFrequencyMin,
            mInitialAttackDelayPerEpoch,
            mAttackDelayModifierEasy,
            mAttackDelayModifierHard,
            mLD48,
            mLD4C,
            mLD50,
            mLD54,
            mAttackDelayCeiling,
            mAttackDelayFloor,
            mInitialAttackDelayMax,
            mInitialAttackDelayMin,
            mAttackGroupModifierEasy,
            mAttackGroupModifierMedium,
            mAttackGroupModifierHard,
            mBonzaiAttackLevel,
            mLD78,
            mLD7C,
            mUnitCostReductionEasy,
            mUnitCostReductionHard,
            mDefenseGroupSizeMax,
            mDefenseGroupSizeMin,
            mEpochFrequencyMax,
            mEpochFrequencyMin,
            mEpochFrequencyModifierEasy,
            mEpochFrequencyModifierHard,
            mEpochCatchUpMin,
            mEpochCatchUpMax,
            mExpansionTimerEasy,
            mExpansionTimerMedium,
            mExpansionTimerHard,
            mHeroMaxPerGroup,
            mNumImprovedAttributes,
            mNumImprovedUnitTypes,
            mReplenishDelayMax,
            mReplenishDelayMin,
            mNumLandExplorers,
            mNumChokePointsToGuard,
            mAntiAirMax,
            mAirportMax,
            mArcheryRangeMax,
            mBarracksMax,
            mDockMax,
            mGranaryMax,
            mHospitalMax,
            mCyberFactoryMax,
            mCyberLabMax,
            mNavalYardMax,
            mSiegeFactoryMax,
            mSpaceDockMax,
            mStableMax,
            mTankFactoryMax,
            mTempleMax,
            mTowerMax,
            mUniversityMax,
            mMinMilitaryBuildingsEasy,
            mMinMilitaryBuildingsEasyDM,
            mMinMilitaryBuildingsMedium,
            mMinMilitaryBuildingsMediumDM,
            mMinMilitaryBuildingsHard,
            mMinMilitaryBuildingsHardDM,
            mPopLimitAdjustmentEasy,
            mPopLimitAdjustmentMedium,
            mPopLimitAdjustmentHard,
            mPriestMaxPerGroup,
            mProphetMaxPerGroup,
            mResearchFrequency,
            mResearchFrequencyModifierEasy,
            mResearchFrequencyModifierHard,
            mDropOffDistance,
            mExtraResources,
            mNumSeaExplorers,
            mTownCenterUpgradeTimer,
            mMaxEnabledManagers,
            mManagerAttackWait,
            mManagerEpochAdvanceWait,
            mEnableStockProduction,
            mEnableStockResource,
            mEnableStockCivilization,
            mEnableStockExploration,
            mEnableStockDefense,
            mEnableStockBuild,
            mLE80,
            mEnableStockResearch,
            mEnableStockCombat,
            mUnitsPerAntiAirBuilding,
            mUnitsPerAirport,
            mUnitsPerArcheryRange,
            mUnitsPerBarracks,
            mUnitsPerDock,
            mUnitsPerGranary,
            mUnitsPerHospital,
            mUnitsPerCyberFactory,
            mUnitsPerCyberLab,
            mUnitsPerNavalYard,
            mUnitsPerSiegeFactory,
            mUnitsPerSpaceDock,
            mUnitsPerStable,
            mUnitsPerTankFactory,
            mUnitsPerTemple,
            mUnitsPerTower,
            mUnitsPerUniversity,
            mCapitolUpgradeTimer,
            mMaxFlameThrowers,
            mTownGuardUpdateEasy,
            mTownGuardUpdateMedium,
            mTownGuardUpdateHard,
            mDMTownGuardUpdateEasy,
            mDMTownGuardUpdateMedium,
            mDMTownGuardUpdateHard,
            mDefensiveUnitUpdateEasy,
            mDefensiveUnitUpdateMedium,
            mDefensiveUnitUpdateHard,
            mDMDefensiveUnitUpdateEasy,
            mDMDefensiveUnitUpdateMedium,
            mDMDefensiveUnitUpdateHard,
            mIslandExpansionTimerEasy,
            mIslandExpansionTimerMedium,
            mIslandExpansionTimerHard,
            mLF14,
            mLF18,
            mLF1C,
            mLF20,
            mLF24,
            mNextAttackTime,
            mNextEnableTime,
            mLastDamagedTime,
            mNextPopulationTime,
            mNextExpansionTime,
            mDMEarlyAttackTime,
            mNextIslandExpansionTime,
            mCanAttack,
            mIsStarted,
            mIsEnableTimeSet,
            mCitizenDamaged,
            mBuildingDamaged,
            mActive,
            mUsesFishing,
            mIsCheating,
            mCanBuild,
            mCanExplore,
            mBF4E,
            mCanGather,
            mCanDefend,
            mIsCitizenPercentageSet,
            mIgnoreOthers,
            mReplaceOnLoad,
            mRegroupPending,
            mAttackStarted,
        );
    }
}

/// The little-endian bytes of a plain-data slice.
fn slice_bytes<T: CaptureBytes>(values: &[T]) -> Vec<u8> {
    let mut out = Vec::with_capacity(std::mem::size_of_val(values));
    for v in values {
        v.write_capture_bytes(&mut out);
    }
    out
}

pub(crate) fn bytes_of<T: CaptureBytes>(value: &T) -> Vec<u8> {
    let mut out = Vec::with_capacity(std::mem::size_of_val(value));
    value.write_capture_bytes(&mut out);
    out
}

/// A record's payload: the input's bytes, the chain's (may be empty), the output's.
pub fn payload(input: &[u8], chain: &[u8], output: &[u8]) -> Vec<u8> {
    let mut p = Vec::with_capacity(input.len() + chain.len() + output.len());
    p.extend_from_slice(input);
    p.extend_from_slice(chain);
    p.extend_from_slice(output);
    p
}

/// Retain only the stream belonging to the source of a combat formula.
/// The world can be released before rule lookup and reentrant callbacks.
#[derive(Default, Debug)]
pub struct FormulaTrace(Option<std::sync::Arc<capture::Recording>>);

impl FormulaTrace {
    pub(crate) fn for_session(session: &crate::world::game_hooks::SharedWorld) -> Self {
        Self(session.recording.active().then(|| session.recording.clone()))
    }

    pub(super) fn recording(&self) -> Option<std::sync::Arc<capture::Recording>> {
        self.0.clone()
    }

    pub(super) fn record_bytes(&self, tag: u32, input: &[u8], output: &[u8]) {
        if let Some(owner) = &self.0 {
            owner.commit(tag, &payload(input, &[], output));
        }
    }

    pub(super) fn record<I: CaptureBytes, O: CaptureBytes>(&self, name: &[u8; 4], input: &I, output: &O) {
        if let Some(owner) = &self.0 {
            let (i, o) = (bytes_of(input), bytes_of(output));
            owner.commit(u32::from_le_bytes(*name), &payload(&i, &[], &o));
        }
    }
}

/// The unit formulas keep their native inputs alive until capture completes.
/// Recording is optional, so no byte buffers are built in normal gameplay.
pub enum UnitCapture<'a> {
    Launch {
        tag: u32,
        input: &'a launch::EeCombatLaunchIn,
        chain: &'a [[f32; 16]],
        output: &'a launch::EeCombatLaunchOut,
    },
    Impact {
        water: bool,
        input: &'a impact::EeCombatImpactIn,
        output: &'a impact::EeCombatImpactOut,
    },
    CanConvert {
        input: &'a decide::EeCombatCanConvertIn,
        output: &'a decide::EeCombatCanConvertOut,
    },
}

impl UnitCapture<'_> {
    fn encode(self) -> (u32, Vec<u8>) {
        match self {
            Self::Launch { tag, input, chain, output } => {
                (tag, payload(&bytes_of(input), &slice_bytes(chain), &bytes_of(output)))
            }
            Self::Impact { water, input, output } => {
                let tag = if water { *b"CBWI" } else { *b"CBGI" };
                (u32::from_le_bytes(tag), payload(&bytes_of(input), &[], &bytes_of(output)))
            }
            Self::CanConvert { input, output } => {
                (u32::from_le_bytes(*b"CBCN"), payload(&bytes_of(input), &[], &bytes_of(output)))
            }
        }
    }

    pub(crate) fn commit(self, trace: FormulaTrace) {
        if let Some(owner) = trace.0 {
            let (tag, bytes) = self.encode();
            owner.commit(tag, &bytes);
        }
    }
}

/// `EECombatEffectWeaponPoint`'s end: the weapon point of `input` over `chain` into `out` (three floats), and its
/// CBEW record (the site, the input, the chain, the point).
pub fn effect_weapon_point(
    owner: &capture::Recording,
    site: i32,
    input: &EeCombatWeaponIn,
    chain: &[[f32; 16]],
    out: &mut [f32; 3],
) {
    let n = if input.chain <= 0 { 0 } else { (input.chain as usize).min(chain.len()) };
    let chain_slice = &chain[..n];
    crate::combat::geometry::ee_combat_weapon_point(input, chain_slice, out);
    if !owner.active() {
        return;
    }
    let (i, c, o) = (bytes_of(input), slice_bytes(chain_slice), slice_bytes(out));
    owner.commit(u32::from_le_bytes(*b"CBEW"), &payload(&site.to_le_bytes(), &payload(&i, &c, &[]), &o));
}

impl FormulaTrace {
    /// EEUnitClass::GetElevationFactor, with its CBEL record.
    pub fn elevation(&self, input: &EeCombatElevationIn) -> f32 {
        let output = elevation(input);
        self.record(b"CBEL", input, &output);
        output
    }

    /// EEComplexUnit::ApplyMorale, with its CBMO record.
    pub fn morale(&self, input: &EeCombatMoraleIn) -> i32 {
        let output = morale(input);
        self.record(b"CBMO", input, &output);
        output
    }

    /// EEUnit::TakeHit's hit points, with its CBTH record.
    pub fn hit_points(&self, input: &EeCombatHitPointsIn) -> EeCombatHitPointsOut {
        let output = hit_points(input);
        self.record(b"CBTH", input, &output);
        output
    }

    /// EEUnit::TakeHit's damage effect test, with its CBDE record.
    pub fn damage_effect(&self, input: &EeCombatDamageEffectIn) -> i32 {
        let output = damage_effect(input);
        self.record(b"CBDE", input, &output);
        output
    }

    /// EEUnitClass::Regenerate, with its CBRG record.
    pub fn regenerate(&self, input: &EeCombatRegenerateIn) -> EeCombatRegenerateOut {
        let output = regenerate(input);
        self.record(b"CBRG", input, &output);
        output
    }

    /// EEUnitClass::HealGarrison's timer, with its CBTM record.
    pub fn timer(&self, input: &EeCombatTimerIn) -> EeCombatTimerOut {
        let output = timer(input);
        self.record(b"CBTM", input, &output);
        output
    }

    /// a heal, with its CBHL record.
    pub fn heal(&self, input: &EeCombatHealIn) -> EeCombatHealOut {
        let output = heal(input);
        self.record(b"CBHL", input, &output);
        output
    }

    /// EEGetConversionCost, with its CBCC record.
    pub fn conversion_cost(&self, input: &EeCombatConversionCostIn) -> i32 {
        let output = conversion_cost(input);
        self.record(b"CBCC", input, &output);
        output
    }

    /// UpdateConversion's clock and chance, with its CBCV record.
    pub fn conversion(&self, input: &EeCombatConversionIn) -> EeCombatConversionOut {
        let output = conversion(input);
        self.record(b"CBCV", input, &output);
        output
    }
}

/// Search uses the attacker's class ammunition. Damage already has a
/// weapon-specific choice and can run while player slots are still staged.
fn attack_pair<'w>(
    world: &'w crate::World,
    source: Option<UnitHandle>,
    target: &crate::world::Unit,
    ammo: Option<i32>,
) -> Option<(i32, &'w crate::world::UnitClass, [u32; 2])> {
    use crate::world::view::UnitView;
    let source = world.units().get_by_handle(source);
    let class = world.class(target.unit.mUnitClass?)?;
    let kind =
        ammo.unwrap_or_else(|| source.and_then(|u| world.class(u.unit.mUnitClass?)).map_or(0, |c| c.fields.mAmmoType));
    let owner = |unit: &crate::world::Unit| {
        if ammo.is_some() {
            UnitView::from_world_handle(world, unit.key()).and_then(|u| u.player_in(world)).map_or(0, |p| p.id())
        } else {
            let player = unit.rts.mPlayer.and_then(|id| world.player_key(id));
            world.player_by_handle(player).map_or(0, |p| p.raw_id())
        }
    };
    Some((kind, class, [source.map_or(0, owner), owner(target)]))
}

/// Sample the attack factor and weapon column from the same target class.
pub(super) fn attack_factor_in(
    w: &crate::World,
    source: Option<UnitHandle>,
    target: &crate::world::Unit,
    ammo: Option<i32>,
) -> Option<(EeCombatAttackFactorIn, i32)> {
    let (kind, class, players) = attack_pair(w, source, target, ammo)?;
    let mut input = EeCombatAttackFactorIn { attackable: i32::from(!class.fields.mIsFlare), ..Default::default() };
    if input.attackable != 0 {
        // Never fill a missing published seat with a staged player. An
        // installed match has its own roster and optional difficulty rules.
        let view = crate::world::WorldView::from_world(w);
        let [p, q] = if let Some(view) = &view {
            players.map(|id| view.player(id as usize).map(|p| p.key()))
        } else if w.standalone_match() {
            players.map(|id| {
                crate::ids::PlayerId::from_index(id as usize).and_then(|seat| w.player(seat)).map(|p| p.handle())
            })
        } else {
            [None; 2]
        };
        if let (Some(p), Some(q)) = (p, q) {
            let human = |handle: PlayerHandle, id| {
                id != 0
                    && w.player_by_handle(handle)
                        .is_some_and(|p| p.kind.mKind == crate::units::player_kind::EeUnitsPlayerKindTag::Human)
            };
            let game = match view {
                Some(view) => Some(view.game_options().get().mDifficulty),
                None => w.standalone_options.as_ref().map(|options| options.mDifficulty),
            };
            // port: a hit between a human and a computer scales by the computer's own difficulty
            let own = |handle: PlayerHandle| w.player_by_handle(handle).and_then(crate::cp::difficulty::own);
            let difficulty = game.map(|game| {
                crate::cp::difficulty::of_hit(
                    game as usize,
                    (human(p, players[0]), own(p)),
                    (human(q, players[1]), own(q)),
                )
            });
            if let Some(rule) = difficulty.and_then(|d| w.data.rules.game_options.difficulties.get(d)) {
                input.has_rule = 1;
                input.scale_human_target = w.data.rule_float(&rule.scale_human_target);
                input.scale_human_attacker = w.data.rule_float(&rule.scale_human_attacker);
            }
            input.players_present = 1;
            input.attacker_human = i32::from(human(p, players[0]));
            input.target_human = i32::from(human(q, players[1]));
            input.factor = w.unit_classes().damage_factor(class.fields.mFamily as i32, kind);
        }
    }
    Some((input, class.fields.mWeapon))
}

/// Search records the factor immediately. Damage reads the factor alongside
/// the remaining hit inputs and commits its records after releasing the arena.
#[cfg(not(test))]
pub(crate) fn attack_factor_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    source: Option<UnitHandle>,
    target: Option<UnitHandle>,
    ammo: Option<i32>,
    sim_world: &crate::World,
) -> f32 {
    let Some((input, trace)) = crate::units::rec::with_world_unit_in(
        owner,
        target,
        |w, _, row| {
            let (input, _) = attack_factor_in(w, source, row, ammo)?;
            Some((input, FormulaTrace::for_session(&w.shared)))
        },
        sim_world,
    )
    .flatten() else {
        return 0.0;
    };
    let output = attack_factor(&input);
    trace.record(b"CBAF", &input, &output);
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_keep_the_source_session_across_a_nested_capture() {
        use crate::app::capture::tests::recorded_as;
        use crate::combat::capture::{records, replay, tag};
        use crate::world::game_hooks::SharedWorld;

        let timer = EeCombatTimerIn { timer: 4, tick_ms: 17, interval: 20 };
        let heal = EeCombatHealIn { hit_points: 3, healing: 2, max_hit_points: 8 };
        let outer = recorded_as("combat-source", |owner| {
            let trace = FormulaTrace::for_session(&SharedWorld::with_recording(owner.clone()));
            let inner = recorded_as("combat-nested", |nested| {
                let other = FormulaTrace::for_session(&SharedWorld::with_recording(nested.clone()));
                assert_eq!(trace.timer(&timer).due, 1);
                assert_eq!(other.heal(&heal).hit_points, 5);
            });
            let records = records(&inner).unwrap();
            assert_eq!(records.len(), 1);
            assert_eq!(records[0].tag, tag(b"CBHL"));
            assert_eq!(replay(&records[0]), Some(Ok(true)));
        });
        let records = records(&outer).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].tag, tag(b"CBTM"));
        assert_eq!(replay(&records[0]), Some(Ok(true)));
    }

    #[test]
    fn attack_factor_uses_installed_roster_only_after_standalone_startup() {
        use crate::{
            combat::{damage_table::DamageTables, DAMAGE_COLUMNS},
            ids::{ClassId, PlayerId},
            world::{game_hooks::GameSession, view_tests::FakeWorld, Player, Unit, UnitClass, WorldView},
        };
        let header = FakeWorld::default();
        let mut world = crate::World::new();
        let class = ClassId::new(17);
        let mut row = UnitClass::new();
        row.fields.mFamily = 0;
        world.unit_classes_mut().insert(class, row);
        DamageTables::build(&[[75; DAMAGE_COLUMNS]], 0.01, 1., 1.).apply_in(&mut world);
        let [source, target] = [1, 2].map(|seat| {
            let id = PlayerId::new(seat).unwrap();
            let mut player = Box::new(Player::new());
            player.rts.mPlayerID = u32::from(seat);
            world.set_player(id, player);
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mPlayer = Some(id);
            unit.unit.mUnitClass = Some(class);
            world.units_mut().insert(unit, false).1
        });
        let factor = |w: &crate::World, ammo| {
            let row = w.units().get_by_handle(target).unwrap();
            attack_factor(&attack_factor_in(w, UnitHandle::from_u64(source), row, ammo).unwrap().0)
        };
        assert_eq!(factor(&world, Some(0)), 0.);
        world.set_standalone_rate(1, 1.);
        assert_eq!(factor(&world, Some(0)), 0.75);
        assert_eq!(factor(&world, None), 0.75);
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        assert_eq!(factor(&world, Some(0)), 0.);
    }

    #[test]
    fn attack_pair_preserves_ammunition_and_owner_ids() {
        use crate::ids::{ClassId, PlayerId};
        use crate::world::{player::Player, Unit, UnitClass};
        let mut world = crate::World::new();
        let slot = PlayerId::new(2).unwrap();
        let mut p = Box::new(Player::new());
        p.rts.mPlayerID = 5;
        world.set_player(slot, p);
        let id = ClassId::new(6);
        let mut class = UnitClass::new();
        class.fields.mAmmoType = 7;
        class.fields.mFamily = 9;
        world.unit_classes_mut().insert(id, class);
        let mut unit = Box::new(Unit::new(true));
        unit.unit.mUnitClass = Some(id);
        unit.rts.mPlayer = Some(slot);
        let (_, handle) = world.units_mut().insert(unit, true);
        let row = world.units().get_by_handle(handle).unwrap();
        let (kind, class, players) = attack_pair(&world, UnitHandle::from_u64(handle), row, None).unwrap();
        assert_eq!((kind, class.fields.mFamily, players), (7, 9, [5, 5]));
        let (kind, _, players) = attack_pair(&world, None, row, Some(-1)).unwrap();
        assert_eq!((kind, players), (-1, [0, 5]));
        assert_eq!(attack_pair(&world, None, row, None).unwrap().0, 0);
        assert!(attack_pair(&world, UnitHandle::from_u64(handle), &Unit::new(true), None).is_none());
    }

    #[test]
    fn unit_records_preserve_tag_and_inline_chain_position() {
        let input = launch::EeCombatLaunchIn { chain: 1, ..Default::default() };
        let output = launch::EeCombatLaunchOut { index: -1, ..Default::default() };
        let chain = [[-1.25; 16]];
        let (tag, bytes) =
            UnitCapture::Launch { tag: u32::from_le_bytes(*b"CBLS"), input: &input, chain: &chain, output: &output }
                .encode();
        assert_eq!(tag.to_le_bytes(), *b"CBLS");
        let offset = <launch::EeCombatLaunchIn as crate::combat::capture::Plain>::WIRE_SIZE;
        assert_eq!(&bytes[offset - 4..offset], &1_i32.to_le_bytes());
        assert_eq!(&bytes[offset..offset + 64], (-1.25_f32).to_le_bytes().repeat(16));
        assert_eq!(&bytes[offset + 64..offset + 68], &(-1_i32).to_le_bytes());
        for (water, name) in [(true, b"CBWI"), (false, b"CBGI")] {
            let i = impact::EeCombatImpactIn::default();
            let o = impact::EeCombatImpactOut::default();
            let (tag, bytes) = UnitCapture::Impact { water, input: &i, output: &o }.encode();
            assert_eq!(tag.to_le_bytes(), *name);
            assert_eq!(bytes, crate::combat::capture::encode(name, &i, &o)[8..]);
        }
        let i = decide::EeCombatCanConvertIn::default();
        let o = decide::EeCombatCanConvertOut::default();
        let (tag, bytes) = UnitCapture::CanConvert { input: &i, output: &o }.encode();
        assert_eq!(tag.to_le_bytes(), *b"CBCN");
        assert_eq!(bytes, crate::combat::capture::encode(b"CBCN", &i, &o)[8..]);
    }

    #[test]
    fn the_payload_is_input_chain_output() {
        assert_eq!(payload(&[1, 2], &[], &[3]), vec![1, 2, 3]);
        assert_eq!(payload(&[1], &[7, 8], &[3, 4]), vec![1, 7, 8, 3, 4]);
        assert!(payload(&[], &[], &[]).is_empty());
    }

    #[test]
    fn bytes_of_nothing_are_empty() {
        assert!(slice_bytes::<u32>(&[]).is_empty());
        let v = 0x0403_0201u32;
        assert_eq!(bytes_of(&v), &[1, 2, 3, 4]);
    }

    #[test]
    fn cpev_encodes_220_words_then_18_flags_without_the_lists() {
        let cp = crate::cp::fields::EeCpFields {
            mLBD4: 0x0403_0201,
            mAttackStarted: true,
            mLists: Some(Box::default()),
            ..Default::default()
        };
        let mut expected = vec![0; 220 * 4 + 18];
        expected[..4].copy_from_slice(&[1, 2, 3, 4]);
        *expected.last_mut().unwrap() = 1;
        assert_eq!(bytes_of(&cp), expected);
    }
}
