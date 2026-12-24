//! Portable subset of a complex unit. The production complex save
//! also walks orders and linked objects and defers repairs to FinishLoad.
//! Keep only independent idle state here, in the simulation's native units.
use super::{ambient::Ambient, flight::Flight, orders::Orders, worker::Worker};
use crate::ids::{ActionHandle, BehaviorId, SavedUnitId};
use crate::world::unit_fields::EeUnitsComplexUnitFields;
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer, Result};

#[path = "offline_units/scalars.rs"]
mod scalars;
use scalars::Scalars;

// Aircraft store growth with their flight state. The initialization flag
// implies one for workers. Other idle records begin with positive zero.
fn growth_base(initial_angle: Option<f32>, flight: Option<&Flight>) -> Option<u32> {
    flight.is_none().then_some(if initial_angle.is_some() { 1f32.to_bits() } else { 0 })
}

// Both a zero-initialized record and the explicitly cleared research slot
// occur in running sessions. Preserve the distinction without admitting a job.
pub(super) const TECH_NONE: i32 = crate::tech_tree_ids::EETechTreeTechID::kTechNone as i32;

/// The spell deadline, the two camouflage timers and the visual flags
/// advance independently. Restoring a generated aura must not restart them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Concealment {
    cloak: u32,
    camouflage: u32,
    end: u32,
    can_hide: bool,
    cloakable: bool,
    cloaked: bool,
}

impl Concealment {
    fn write(self, file: &mut MemoryBuffer) -> Result<()> {
        file.write_u32(self.cloak)?;
        file.write_u32(self.camouflage)?;
        file.write_u32(self.end)?;
        file.write_u8(u8::from(self.can_hide) | u8::from(self.cloakable) << 1 | u8::from(self.cloaked) << 2)
    }

    fn read(file: &mut MemoryBuffer) -> Result<Self> {
        let cloak = file.read_u32()?;
        let camouflage = file.read_u32()?;
        let end = file.read_u32()?;
        let flags = file.read_u8()?;
        let saved = Self {
            cloak,
            camouflage,
            end,
            can_hide: flags & 1 != 0,
            cloakable: flags & 2 != 0,
            cloaked: flags & 4 != 0,
        };
        if flags > 7 || saved == Self::default() {
            return Err(Error::Failed);
        }
        Ok(saved)
    }
}

/// A unit can override its class behavior. Keep the table slot and all
/// seven gameplay flags so a different world may supply its own handles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Behavior {
    id: BehaviorId,
    flags: u8,
}

impl Behavior {
    fn capture(world: &crate::World, id: BehaviorId) -> std::result::Result<Self, &'static str> {
        use crate::world::unit_fields::{behavior_fields, behavior_id_from_index};
        let fields =
            behavior_fields(world, behavior_id_from_index(world, id.index())).ok_or("missing unit behavior")?;
        let flags = u8::from(fields.can_move_freely)
            | u8::from(fields.melee_can_move_freely) << 1
            | u8::from(fields.ranged_can_move_freely) << 2
            | u8::from(fields.can_pursue_past_initial_contact_los) << 3
            | u8::from(fields.can_target_enemies) << 4
            | u8::from(fields.returns_to_initial_contact_location) << 5
            | u8::from(fields.can_flee) << 6;
        Ok(Self { id, flags })
    }
}

/// Gate animation and disable state can outlast the action that set them.
/// Keep the signed zero of the opening fraction for bitwise comparisons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Status {
    opening: u32,
    direction: u32,
    disabled: bool,
    reason: u32,
    tinted: bool,
    experience: u16,
    // Counts include both the active casts and any unrelated bonuses.
    // Restored orders retain their applied flags and must not grant them again.
    morale: [i32; 2],
    calamity: u32,
    concealment: Concealment,
    scalars: Scalars,
    behavior: Option<Behavior>,
    // Native target repair can create a dead complex unit outside every
    // player list. It survives only while an attack or victim retains it.
    pub(super) ghost: bool,
}

impl Status {
    pub(super) fn set_prior_attackers(&mut self, count: u32) {
        self.scalars.prior_attackers = count;
    }

    pub(super) fn write(self, file: &mut MemoryBuffer) -> Result<()> {
        file.write_u32(self.opening)?;
        file.write_u32(self.direction)?;
        file.write_u32(self.reason)?;
        file.write_u16(self.experience)?;
        let has_scalars = self.scalars != Scalars::default();
        let has_morale = self.morale != [0; 2];
        let has_concealment = self.concealment != Concealment::default();
        file.write_u8(
            u8::from(self.disabled)
                | u8::from(self.tinted) << 1
                | u8::from(has_morale) << 2
                | u8::from(self.calamity != 0) << 3
                | u8::from(has_concealment) << 4
                | u8::from(self.ghost) << 5
                | u8::from(self.behavior.is_some()) << 6
                | u8::from(has_scalars) << 7,
        )?;
        if has_morale {
            file.write_i32(self.morale[0])?;
            file.write_i32(self.morale[1])?;
        }
        if self.calamity != 0 {
            file.write_u32(self.calamity)?;
        }
        if has_concealment {
            self.concealment.write(file)?;
        }
        if let Some(behavior) = self.behavior {
            file.write_u8(behavior.id.raw())?;
            file.write_u8(behavior.flags)?;
        }
        if has_scalars {
            self.scalars.write(file)?;
        }
        Ok(())
    }

    pub(super) fn read(file: &mut MemoryBuffer, idle: &Idle) -> Result<Self> {
        let opening = file.read_u32()?;
        let direction = file.read_u32()?;
        let reason = file.read_u32()?;
        let experience = file.read_u16()?;
        let flags = file.read_u8()?;
        if !f32::from_bits(opening).is_finite() {
            return Err(Error::Failed);
        }
        let morale = if flags & 4 != 0 {
            let counts = [file.read_i32()?, file.read_i32()?];
            if counts == [0; 2] {
                return Err(Error::Failed);
            }
            counts
        } else {
            [0; 2]
        };
        let calamity = if flags & 8 != 0 {
            let mask = file.read_u32()?;
            if mask == 0 {
                return Err(Error::Failed);
            }
            mask
        } else {
            0
        };
        Ok(Self {
            opening,
            direction,
            reason,
            experience,
            disabled: flags & 1 != 0,
            tinted: flags & 2 != 0,
            morale,
            calamity,
            ghost: flags & 32 != 0,
            concealment: if flags & 16 != 0 { Concealment::read(file)? } else { Concealment::default() },
            behavior: if flags & 64 != 0 {
                let id = BehaviorId::new(file.read_u8()?);
                let flags = file.read_u8()?;
                if flags > 127 {
                    return Err(Error::Failed);
                }
                Some(Behavior { id, flags })
            } else {
                None
            },
            scalars: if flags & 128 != 0 {
                Scalars::read(file, growth_base(idle.initial_angle, idle.flight.as_ref()))?
            } else {
                Scalars::default()
            },
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Idle {
    pub(super) status: Status,
    pub(super) orders: Orders,
    pub(super) flight: Option<Flight>,
    pub(super) worker: Option<Box<Worker>>,
    pub(super) ambient: Option<Ambient>,
    pub(super) last_attacker: Option<SavedUnitId>,
    // Creation initializes growth, color and the empty exit slot together.
    // Store the sampled angle without consuming another physics draw.
    initial_angle: Option<f32>,
    last_hp: i32,
    power: i32,
    regeneration: i32,
    power_regen: i32,
    reload: i32,
    search: i32,
    heal_search: f32,
    wake: i32,
    work: i32,
    next_trigger: u32,
    updates: u32,
    built: bool,
    commandable: bool,
    pub(super) detached: bool,
    deletable: bool,
    paid: bool,
    research_cleared: bool,
    pub(super) roll_bits: u32,
    // Independent of active area links. One surviving icon consumes
    // one positive pending count when it steps on the owning unit.
    pending_icons: u32,
    pub(super) jobs: Option<Box<super::production::Production>>,
    // Script detachment can target a producer or a unit without a
    // movement model. Workers already store their own AI state.
    ai_state: i32,
    paused: bool,
    production: i32,
    foundation: bool,
    shift: bool,
}

impl Idle {
    pub(super) fn check_behavior(&self, world: &crate::World) -> std::result::Result<(), &'static str> {
        if let Some(saved) = self.status.behavior {
            if Behavior::capture(world, saved.id)? != saved {
                return Err("unit behavior mismatch");
            }
        }
        Ok(())
    }

    pub(super) fn capture(
        world: &crate::World,
        unit: &crate::world::Unit,
        last_attacker: Option<SavedUnitId>,
        complete_turn: bool,
    ) -> std::result::Result<Self, &'static str> {
        let cx = &unit.complex;
        let worker = Worker::capture(world, unit)?;
        let flight = Flight::capture(world, unit)?;
        if !cx.mOpenFraction.is_finite() {
            return Err("invalid gate fraction");
        }
        let initial_angle = (worker.is_some() && cx.mExitingUnitID == -1 && cx.mF220.is_finite() && flight.is_none())
            .then_some(cx.mF220);
        let idle = Self {
            status: Status {
                ghost: false,
                scalars: Scalars::capture(cx, growth_base(initial_angle, flight.as_ref()))?,
                behavior: cx.mBehavior.map(|id| Behavior::capture(world, id)).transpose()?,
                opening: cx.mOpenFraction.to_bits(),
                direction: cx.mGateDirection,
                disabled: cx.mIsDisabled,
                reason: cx.mDisabledReason,
                tinted: cx.mIsTinted,
                experience: cx.mExperience,
                morale: [cx.mPositiveMorale, cx.mNegativeMorale],
                calamity: cx.mCalamityFlags,
                concealment: Concealment {
                    cloak: cx.mCloaked,
                    camouflage: cx.mCamouflageTimer,
                    end: cx.mU32C,
                    can_hide: cx.mCanBeHidden,
                    cloakable: cx.mIsCloakable,
                    cloaked: cx.mIsCloaked,
                },
            },
            orders: Orders::capture(unit)?,
            ambient: if worker.is_none() { Ambient::capture(world, unit)? } else { None },

            paused: worker.is_none() && cx.mIsAnimationPaused,
            ai_state: if worker.is_none() { cx.mAIState } else { 0 },
            initial_angle,
            flight,
            worker,
            last_attacker,
            last_hp: cx.mLastHitPoints,
            power: cx.mPower,
            regeneration: cx.mRegenerationTimer,
            power_regen: cx.mPowerRegenTimer,
            reload: cx.mReloadTimer,
            search: cx.mTargetSearchTimer,
            heal_search: cx.mHealSearchTimer,
            wake: cx.mWakeTimer,
            work: cx.mWorkTimer,
            next_trigger: cx.mNextTriggerTime,
            updates: cx.mTimesUpdated,
            built: cx.mIsBuilt,
            commandable: cx.mIsCommandable,
            detached: cx.mIsDetachedFromAI,
            deletable: cx.mIsDeletable,
            paid: cx.mIsPaidFor,
            research_cleared: cx.mCurrentResearch == TECH_NONE,
            roll_bits: cx.mRoll.to_bits(),
            pending_icons: cx.mNumAreaEffects,
            jobs: super::production::Production::capture(world, unit)?,
            production: cx.mProductionTime,
            foundation: cx.mIsFoundation,
            shift: cx.mHasShiftQueuedBuild,
        };
        // Reconstruct before accepting. New fields, outstanding paths, goals,
        // and untracked links all have to be in their pristine state.
        // Validate the two aliases against their owned queues once all owners are known.
        let mut restored = idle.fields(cx.mCommand);
        // Each counted attacker must match a retained target in the complete goal archive.
        restored.mLastAttacker = cx.mLastAttacker;
        restored.mNumAttackers = cx.mNumAttackers;
        // Counted construction goals restore this field once per participating worker.
        restored.mNumBuilders = cx.mNumBuilders;
        // Cargo validates both directions and all player-list holds separately.
        restored.mCargo.clone_from(&cx.mCargo);
        restored.mContainer = cx.mContainer;
        restored.mCargoRoom = cx.mCargoRoom;
        restored.mGarrisonCount = cx.mGarrisonCount;
        restored.mGarrisonPopulation = cx.mGarrisonPopulation;
        // Resource links and their capacity claims use saved IDs on the unit row.
        restored.mGatheredResource = cx.mGatheredResource;
        restored.mLastResource = cx.mLastResource;
        restored.mGoalState = cx.mGoalState;
        restored.mActiveGoal = cx.mActiveGoal;
        restored.mActiveGroup = cx.mActiveGroup;
        // The route catalog validates each point and rebinds its route after installation.
        restored.mPatrolGroup = cx.mPatrolGroup;
        // The herd archive checks membership in both directions and binds
        // fresh handles after unit installation. Never serialize the alias.
        restored.mHerd = cx.mHerd;
        // Launches binds the owner after allocating every projectile and launcher.
        if cx.mLauncherClass.is_some() {
            restored.mLauncherClass = cx.mLauncherClass;
            restored.mOwner = cx.mOwner;
            restored.mProjectileStart = cx.mProjectileStart;
            restored.mFlightTime = cx.mFlightTime;
        }
        // Each occupied construction slot is validated and retained by Citizens.
        restored.mCitizenBuildQueue.clone_from(&cx.mCitizenBuildQueue);
        // Growth links and their separate references are checked by Held.
        restored.mHolder = cx.mHolder;
        restored.mHeldUnits.clone_from(&cx.mHeldUnits);
        // Parts checks reciprocal IDs and the independent holder on each side.
        restored.mPreviousPart = cx.mPreviousPart;
        restored.mNextPart = cx.mNextPart;
        // The matching AreaCheckpoint validates every list alias and restores
        // the new handles only after unit installation. No address is encoded.
        if complete_turn {
            restored.mAreaEffects.clone_from(&cx.mAreaEffects);
            restored.mAffectingAreaEffects.clone_from(&cx.mAffectingAreaEffects);
        }
        if !idle.heal_search.is_finite() || !cx.mRoll.is_finite() || &restored != cx {
            return Err("unsupported complex unit state");
        }
        Ok(idle)
    }

    pub(super) fn fields(&self, command: Option<ActionHandle>) -> EeUnitsComplexUnitFields {
        let mut fields = EeUnitsComplexUnitFields {
            mOpenFraction: f32::from_bits(self.status.opening),
            mGateDirection: self.status.direction,
            mIsDisabled: self.status.disabled,
            mDisabledReason: self.status.reason,
            mIsTinted: self.status.tinted,
            mExperience: self.status.experience,
            mPositiveMorale: self.status.morale[0],
            mNegativeMorale: self.status.morale[1],
            mCalamityFlags: self.status.calamity,
            mCloaked: self.status.concealment.cloak,
            mCamouflageTimer: self.status.concealment.camouflage,
            mU32C: self.status.concealment.end,
            mCanBeHidden: self.status.concealment.can_hide,
            mIsCloakable: self.status.concealment.cloakable,
            mIsCloaked: self.status.concealment.cloaked,
            mBehavior: self.status.behavior.map(|behavior| behavior.id),
            mCommand: command,
            mAIState: self.ai_state,
            mIsAnimationPaused: self.paused,
            mRoll: f32::from_bits(self.roll_bits),
            mNumAreaEffects: self.pending_icons,
            mProductionTime: self.production,
            mIsFoundation: self.foundation,
            mHasShiftQueuedBuild: self.shift,
            mRottingAwayTime: self.ambient.as_ref().map_or(0, |cmd| cmd.remaining),
            mIsPathDone: self.orders.path_done,
            mHasArrived: self.orders.arrived,
            mLastHitPoints: self.last_hp,
            mPower: self.power,
            mRegenerationTimer: self.regeneration,
            mPowerRegenTimer: self.power_regen,
            mReloadTimer: self.reload,
            mTargetSearchTimer: self.search,
            mHealSearchTimer: self.heal_search,
            mWakeTimer: self.wake,
            mWorkTimer: self.work,
            mNextTriggerTime: self.next_trigger,
            mTimesUpdated: self.updates,
            mIsBuilt: self.built,
            mIsCommandable: self.commandable,
            mIsDetachedFromAI: self.detached,
            mIsDeletable: self.deletable,
            mIsPaidFor: self.paid,
            mCurrentResearch: if self.research_cleared { TECH_NONE } else { 0 },
            ..Default::default()
        };
        if let Some(angle) = self.initial_angle {
            fields.mF220 = angle;
            fields.mGrowth = 1.;
            fields.mExitingUnitID = -1;
            fields.mColor = ee_base::math::types::GeColor { red: 1., green: 1., blue: 1. };
        }
        if let Some(jobs) = &self.jobs {
            jobs.apply(&mut fields);
        }
        if let Some(worker) = &self.worker {
            worker.apply(&mut fields);
        }
        if let Some(flight) = &self.flight {
            flight.apply(&mut fields);
        }
        self.status.scalars.apply(&mut fields);
        fields
    }

    pub(super) fn write(&self, file: &mut MemoryBuffer) -> Result<()> {
        file.write_i32(self.last_hp)?;
        file.write_i32(self.power)?;
        file.write_i32(self.regeneration)?;
        file.write_i32(self.power_regen)?;
        file.write_i32(self.reload)?;
        file.write_i32(self.search)?;
        file.write_f32(self.heal_search)?;
        file.write_i32(self.wake)?;
        file.write_i32(self.work)?;
        file.write_u32(self.next_trigger)?;
        file.write_u32(self.updates)?;
        let has_orders = self.orders != Orders::default();
        file.write_u8(
            u8::from(self.built)
                | u8::from(self.commandable) << 1
                | u8::from(self.deletable) << 2
                | u8::from(self.paid) << 3
                | u8::from(has_orders) << 4
                | u8::from(self.ambient.is_some()) << 5
                | u8::from(self.worker.is_some()) << 6
                | u8::from(self.research_cleared) << 7,
        )?;
        if has_orders {
            self.orders.write(file)?;
        }
        if let Some(cmd) = &self.ambient {
            cmd.write(file)?;
        }
        if let Some(worker) = &self.worker {
            worker.write(file)?;
        }
        if let Some(flight) = &self.flight {
            flight.write(file)?;
        }
        if self.roll_bits != 0 {
            file.write_u32(self.roll_bits)?;
        }
        if self.has_extension() {
            file.write_i32(self.production)?;
            file.write_u8(
                u8::from(self.foundation)
                    | u8::from(self.shift) << 1
                    | u8::from(self.jobs.is_some()) << 2
                    | u8::from(self.ai_state != 0) << 3
                    | u8::from(self.paused) << 4
                    | u8::from(self.last_attacker.is_some()) << 5
                    | u8::from(self.initial_angle.is_some()) << 6
                    | u8::from(self.pending_icons != 0) << 7,
            )?;
            if let Some(jobs) = &self.jobs {
                jobs.write(file)?;
            }
            if self.ai_state != 0 {
                file.write_i32(self.ai_state)?;
            }
            if let Some(id) = self.last_attacker {
                file.write_u32(id.raw())?;
            }
            if let Some(angle) = self.initial_angle {
                // The initialization flag still restores growth, color and
                // exit state. A ship already stores this phase with movement.
                if self.worker.as_deref().and_then(Worker::bob_phase).is_none() {
                    file.write_f32(angle)?;
                }
            }
            if self.pending_icons != 0 {
                file.write_u32(self.pending_icons)?;
            }
        }
        Ok(())
    }

    pub(super) fn has_extension(&self) -> bool {
        self.production != 0
            || self.foundation
            || self.shift
            || self.jobs.is_some()
            || self.ai_state != 0
            || self.paused
            || self.last_attacker.is_some()
            || self.initial_angle.is_some()
            || self.pending_icons != 0
    }
    pub(super) fn read(file: &mut MemoryBuffer, kind: u8) -> Result<Self> {
        let has_roll = kind & super::WITH_ROLL != 0;
        let has_extension = kind & super::WITH_EXTENSION != 0;
        let detached = kind & super::DETACHED_FROM_AI != 0;
        let last_hp = file.read_i32()?;
        let power = file.read_i32()?;
        let regeneration = file.read_i32()?;
        let power_regen = file.read_i32()?;
        let reload = file.read_i32()?;
        let search = file.read_i32()?;
        let heal_search = file.read_f32()?;
        let wake = file.read_i32()?;
        let work = file.read_i32()?;
        let next_trigger = file.read_u32()?;
        let updates = file.read_u32()?;
        let flags = file.read_u8()?;
        if flags & 0x60 == 0x60 || !heal_search.is_finite() {
            return Err(Error::Failed);
        }
        let mut state = Self {
            status: Status::default(),
            initial_angle: None,
            pending_icons: 0,
            last_attacker: None,
            jobs: None,
            ai_state: 0,
            paused: false,
            production: 0,
            foundation: false,
            shift: false,
            orders: if flags & 16 != 0 { Orders::read(file)? } else { Orders::default() },
            ambient: if flags & 32 != 0 { Some(Ambient::read(file)?) } else { None },
            worker: if flags & 64 != 0 { Some(Box::new(Worker::read(file)?)) } else { None },
            flight: if kind & super::WITH_FLIGHT != 0 { Some(Flight::read(file)?) } else { None },
            last_hp,
            power,
            regeneration,
            power_regen,
            reload,
            search,
            heal_search,
            wake,
            work,
            next_trigger,
            updates,
            built: flags & 1 != 0,
            commandable: flags & 2 != 0,
            detached,
            deletable: flags & 4 != 0,
            paid: flags & 8 != 0,
            research_cleared: flags & 128 != 0,
            roll_bits: if has_roll {
                let bits = file.read_u32()?;
                if bits == 0 || !f32::from_bits(bits).is_finite() {
                    return Err(Error::Failed);
                }
                bits
            } else {
                0
            },
        };
        if has_extension {
            state.production = file.read_i32()?;
            let bits = file.read_u8()?;
            state.foundation = bits & 1 != 0;
            state.shift = bits & 2 != 0;
            if bits & 4 != 0 {
                state.jobs = Some(Box::new(super::production::Production::read(file, state.research_cleared)?));
            }
            if bits & 8 != 0 {
                state.ai_state = file.read_i32()?;
                if state.worker.is_some() || state.ai_state == 0 {
                    return Err(Error::Failed);
                }
            }
            state.paused = bits & 16 != 0;
            if bits & 32 != 0 {
                state.last_attacker = Some(SavedUnitId::new(file.read_u32()?));
            }
            if bits & 64 != 0 {
                let angle = match state.worker.as_deref().and_then(Worker::bob_phase) {
                    Some(phase) => phase,
                    None => file.read_f32()?,
                };
                if !angle.is_finite() || state.worker.is_none() || state.flight.is_some() {
                    return Err(Error::Failed);
                }
                state.initial_angle = Some(angle);
            }
            if bits & 128 != 0 {
                state.pending_icons = file.read_u32()?;
                if state.pending_icons == 0 {
                    return Err(Error::Failed);
                }
            }
            if (state.paused && state.worker.is_some()) || !state.has_extension() {
                return Err(Error::Failed);
            }
        }
        Ok(state)
    }
}
