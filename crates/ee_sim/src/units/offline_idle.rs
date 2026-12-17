//! Portable subset of a complex unit. The production complex save
//! also walks orders and linked objects and defers repairs to FinishLoad.
//! Keep only independent idle state here, in the simulation's native units.
use super::{ambient::Ambient, flight::Flight, orders::Orders, worker::Worker};
use crate::ids::ActionHandle;
use crate::world::unit_fields::EeUnitsComplexUnitFields;
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer, Result};

// Both a zero-initialized record and the explicitly cleared research slot
// occur in running sessions. Preserve the distinction without admitting a job.
pub(super) const TECH_NONE: i32 = crate::tech_tree_ids::EETechTreeTechID::kTechNone as i32;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Idle {
    pub(super) orders: Orders,
    pub(super) flight: Option<Flight>,
    pub(super) worker: Option<Box<Worker>>,
    pub(super) ambient: Option<Ambient>,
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
    pub(super) jobs: Option<Box<super::production::Production>>,
    production: i32,
    foundation: bool,
    shift: bool,
}

impl Idle {
    pub(super) fn capture(world: &crate::World, unit: &crate::world::Unit) -> std::result::Result<Self, &'static str> {
        let cx = &unit.complex;
        let worker = Worker::capture(world, unit)?;
        let idle = Self {
            orders: Orders::capture(unit)?,
            ambient: if worker.is_none() { Ambient::capture(world, unit)? } else { None },
            flight: Flight::capture(world, unit)?,
            worker,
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
        if !idle.heal_search.is_finite() || !cx.mRoll.is_finite() || &restored != cx {
            return Err("unsupported complex unit state");
        }
        Ok(idle)
    }

    pub(super) fn fields(&self, command: Option<ActionHandle>) -> EeUnitsComplexUnitFields {
        let mut fields = EeUnitsComplexUnitFields {
            mCommand: command,
            mRoll: f32::from_bits(self.roll_bits),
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
        if let Some(jobs) = &self.jobs {
            jobs.apply(&mut fields);
        }
        if let Some(worker) = &self.worker {
            worker.apply(&mut fields);
        }
        if let Some(flight) = &self.flight {
            flight.apply(&mut fields);
        }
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
        if self.has_construction() {
            file.write_i32(self.production)?;
            file.write_u8(u8::from(self.foundation) | u8::from(self.shift) << 1 | u8::from(self.jobs.is_some()) << 2)?;
            if let Some(jobs) = &self.jobs {
                jobs.write(file)?;
            }
        }
        Ok(())
    }

    pub(super) fn has_construction(&self) -> bool {
        self.production != 0 || self.foundation || self.shift || self.jobs.is_some()
    }
    pub(super) fn read(file: &mut MemoryBuffer, kind: u8) -> Result<Self> {
        let has_roll = kind & super::WITH_ROLL != 0;
        let has_construction = kind & super::WITH_CONSTRUCTION != 0;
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
            jobs: None,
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
        if has_construction {
            state.production = file.read_i32()?;
            let bits = file.read_u8()?;
            state.foundation = bits & 1 != 0;
            state.shift = bits & 2 != 0;
            if bits & 4 != 0 {
                state.jobs = Some(Box::new(super::production::Production::read(file, state.research_cleared)?));
            }
            if bits > 7 || !state.has_construction() {
                return Err(Error::Failed);
            }
        }
        Ok(state)
    }
}
