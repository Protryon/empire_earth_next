//! Standalone checkpoints resume a live controller between turns. Keep
//! deadlines absolute and retain initialized rules which native load takes
//! from the current database. The roster owns the seat and population data.
use super::{EeCpFields, Prim, SaveFile, FAILED, OK};
use crate::units::save_prim::{NativeFields, Primitive, SaveIo};

// Reuse the native field order, with the remaining live scalars appended.
// Keep center membership, danger zones and kill-list ownership separate.
macro_rules! fields {
    ($visit:ident, $($args:tt)*) => {
        seg_a!($visit, $($args)*);
        seg_b!($visit, $($args)*);
        seg_c!($visit, $($args)*);
        seg_d!($visit, $($args)*);
        seg_e!($visit, $($args)*);
        seg_f!($visit, $($args)*);
        seg_g!($visit, $($args)*);
        seg_h!($visit, $($args)*);
        seg_i!($visit, $($args)*);
        $visit!($($args)*;
            mNextAttackTime, mNextExpansionTime, mLastDamagedTime, mIsEnableTimeSet, mRegroupPending,
            mEpochCatchUpEasy, mEpochCatchUpHard, mEpochCatchUpDeathmatch, mTowerSpacing,
            mDMAttackFrequencyModifierEasy, mDMAttackFrequencyModifierMedium, mDMAttackFrequencyModifierHard,
            mDMInitialAttackModifierEasy, mDMInitialAttackModifierMedium, mDMInitialAttackModifierHard,
            mLCC4, mLCC8, mLCCC, mLCD0, mLCD4, mSeed, mLD48, mLD4C, mLD50, mLD54,
            mEpochCatchUpMin, mEpochCatchUpMax, mAntiAirMax, mTowerMax, mExtraResources,
            mTownCenterUpgradeTimer, mUnitsPerAntiAirBuilding, mUnitsPerTower, mCapitolUpgradeTimer,
            mIslandExpansionTimerEasy, mIslandExpansionTimerMedium, mIslandExpansionTimerHard, mLF24,
            mReplaceOnLoad,
        );
    };
}

macro_rules! copy {
    ($to:ident, $from:ident; $($name:ident,)*) => {
        $($to.$name = $from.$name;)*
    };
}

#[derive(Default)]
struct Bytes(Vec<u8>);

impl SaveIo for Bytes {
    fn transfer(&mut self, field: Primitive<'_>) -> i32 {
        match field {
            Primitive::WriteU32(v) => self.0.extend(v.to_le_bytes()),
            Primitive::WriteI32(v) => self.0.extend(v.to_le_bytes()),
            Primitive::WriteF32(v) if v.is_finite() => self.0.extend(v.to_le_bytes()),
            Primitive::WriteBool(v) => self.0.push(v.into()),
            _ => return FAILED,
        }
        OK
    }
}

pub(crate) fn encode(live: &EeCpFields) -> Result<Vec<u8>, &'static str> {
    if live.mLists.as_ref().is_some_and(|l| !l.kill.is_empty()) {
        return Err("pending AI unit removals");
    }
    // Three roster fields also occur in the native stream. Reserve their
    // positions as zero, so there is only one source of each value.
    let mut snapshot = EeCpFields::default();
    fields!(copy, snapshot, live);
    snapshot.mDifficulty = 0;
    snapshot.mIsStarted = false;
    snapshot.mActive = false;
    let mut bytes = Bytes::default();
    let file = &mut SaveFile::new(&mut bytes);
    let mut status = OK;
    fields!(save_fields, file, status, snapshot);
    if status != OK {
        return Err("invalid AI controller fields");
    }
    let history = live.mLists.as_deref().map_or(&[][..], |l| l.history.as_slice());
    if history.is_empty() && bytes.0.iter().all(|&v| v == 0) {
        return Ok(Vec::new());
    }
    for &(unit, epoch) in history {
        bytes.0.extend(unit.to_le_bytes());
        bytes.0.extend(epoch.to_le_bytes());
    }
    Ok(bytes.0)
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Box<EeCpFields>, &'static str> {
    let mut input = NativeFields(bytes);
    let file = &mut SaveFile::new(&mut input);
    let mut status = OK;
    let mut snapshot = Box::new(EeCpFields { mLists: Some(Default::default()), ..Default::default() });
    fields!(load_fields, file, status, snapshot);
    if status != OK {
        return Err("invalid AI controller fields");
    }
    while !input.0.is_empty() {
        snapshot.lists_mut().history.push((input.number()?, input.number()? as i32));
    }
    // Also checks finite floats, the reserved positions and empty blocks.
    if encode(&snapshot)? != bytes {
        return Err("noncanonical AI controller fields");
    }
    Ok(snapshot)
}

pub(crate) fn apply(live: &mut EeCpFields, saved: &EeCpFields) {
    let (difficulty, started, active) = (live.mDifficulty, live.mIsStarted, live.mActive);
    fields!(copy, live, saved);
    (live.mDifficulty, live.mIsStarted, live.mActive) = (difficulty, started, active);
    live.lists_mut().history.clone_from(&saved.lists().history);
}
