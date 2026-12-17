//! Read-only area effect and unit queries for the game. The simulation owns
//! the indexed catalog, active list and their reference lifetimes.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::gamecpp::records::{read_unit_in, UnitKey};
use crate::sim_world::WorldCell;
use ee_sim::tech::area_effect::{EeAreaEffectList, UnitEffectList};

// ---- the lists (`UReferenceContainer<EEAreaEffect*>`'s members)

#[derive(Clone, Copy)]
struct EffectList(usize, UnitEffectList);

/// No unit or scratch-list borrow crosses an effect callback.
fn read_list<R>(
    owner: Option<&WorldCell>,
    EffectList(unit, kind): EffectList,
    read: impl FnOnce(&EeAreaEffectList) -> R,
) -> R {
    let owner = owner.expect("area effect unit read requires world owner");
    crate::gamecpp::records::with_unit_in(owner, unit, |u| read(kind.get(&u.complex)))
}

fn ael_count(owner: Option<&WorldCell>, list: EffectList) -> usize {
    read_list(owner, list, EeAreaEffectList::len)
}

fn ael_at(owner: Option<&WorldCell>, list: EffectList, index: usize) -> usize {
    read_list(owner, list, |list| list.items[index].raw())
}

pub(crate) fn aes_own_count(owner: Option<&WorldCell>, unit: usize) -> usize {
    ael_count(owner, EffectList(unit, UnitEffectList::Generated))
}

pub(crate) fn aes_own_at(owner: Option<&WorldCell>, unit: usize, index: usize) -> usize {
    ael_at(owner, EffectList(unit, UnitEffectList::Generated), index)
}

pub(crate) fn aes_affecting_count(owner: Option<&WorldCell>, unit: usize) -> usize {
    ael_count(owner, EffectList(unit, UnitEffectList::Affecting))
}

pub(crate) fn aes_affecting_at(owner: Option<&WorldCell>, unit: usize, index: usize) -> usize {
    ael_at(owner, EffectList(unit, UnitEffectList::Affecting), index)
}

// ---- the units through ee_sim's views

/// `t->IsRepairable()`: alive, below its maximum hit points, built.
pub(crate) fn aeh_repairable(owner: Option<&WorldCell>, t: usize) -> bool {
    let owner = owner.expect("area effect repair check requires world owner");
    read_unit_in(owner, UnitKey::Handle(t), |world, unit| {
        let hp = unit.unit.mHitPoints as i32;
        let stats = world.upgrade(unit.unit.mStats?.raw_u64())?;
        Some(hp > 0 && hp < stats.fields.mMaxHitPoints as i32 && unit.complex.mIsBuilt)
    })
    .unwrap_or(false)
}

pub(crate) fn aeh_continent(owner: Option<&WorldCell>, x: i32, y: i32) -> i32 {
    owner.map_or(0, |session| {
        session.inspect(std::panic::Location::caller(), |w| ee_sim::astar::cm_inline::non_space_region(w, x, y))
    })
}

// ---- the capture's (TEST ONLY)

pub(crate) fn aec_media_count() -> u64 {
    crate::preload_media::media_count()
}

pub(crate) fn aec_media_at(index: u64) -> usize {
    crate::preload_media::media_get(index as u32 as u64)
}
