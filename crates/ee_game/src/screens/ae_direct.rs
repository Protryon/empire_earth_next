//! The area effects' objects and containers owned by Rust, and the world calls EEAEManager.cpp's shims made
//! (player/tech round 8; the unit is gone). An effect (`EEAreaEffect`) and a template (`EEAreaEffectTemplate`) are
//! Rust-made objects (ee_sim world heads.rs `AreaEffectHead`, `AreaEffectTemplateHead`: their reference count, then
//! their records; no vtable), freed by their last dereference; the lists (a unit's own and affecting effects, the
//! manager's active list) and the manager's templates are `Vec` parts in their records (`EeAreaEffectList`,
//! `EeAreaEffectTemplateList`). Each function below answers one call of `game_cpp.rs`'s shim list (`= ae_direct::x`)
//! as its C++ shim did: the containers and records directly, the other C++ objects through the game host's
//! operations (`gamecpp::h`), the units through ee_sim's views.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::gamecpp::records::{read_unit_in, UnitKey};
use crate::screens::area_effect_obj;
use crate::screens::game_cpp::AreaFfi;
use crate::sim_world::WorldCell;
use ee_sim::ids::{AreaEffectHandle, AreaTemplateHandle};
use ee_sim::tech::area_effect::{EeAreaEffectList, EeAreaEffectManagerFields, UnitEffectList};
use ee_sim::tech::area_records::AreaRecords;

// ---- the objects

/// An effect's `Dereference()`: at the last one, its destructor's body, then the object freed.
fn effect_dereference(owner: Option<&WorldCell>, records: &AreaRecords, effect: AreaEffectHandle) {
    records.release(owner.expect("area effect release requires world owner"), effect);
}

/// `t->Dereference()`: at the last one, its destructor's body, then the object freed.
pub(crate) fn ae_template_dereference(records: &AreaRecords, t: usize) {
    records.release_template(AreaTemplateHandle::from_raw(t).expect("live template"));
}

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

fn edit_list<R>(
    owner: Option<&WorldCell>,
    EffectList(unit, kind): EffectList,
    edit: impl FnOnce(&mut EeAreaEffectList) -> R,
) -> R {
    let owner = owner.expect("area effect unit edit requires world owner");
    crate::gamecpp::records::with_unit_mut_in(owner, unit, |u| edit(kind.get_mut(&mut u.complex)))
}

fn ael_count(owner: Option<&WorldCell>, list: EffectList) -> usize {
    read_list(owner, list, EeAreaEffectList::len)
}

fn ael_at(owner: Option<&WorldCell>, list: EffectList, index: usize) -> usize {
    read_list(owner, list, |list| list.items[index].raw())
}

fn ael_add(owner: Option<&WorldCell>, records: &AreaRecords, list: EffectList, effect: AreaEffectHandle) {
    records.effects.retain(effect.raw());
    edit_list(owner, list, |list| list.items.push(effect));
}

fn clear(owner: Option<&WorldCell>, records: &AreaRecords, list: EffectList) {
    let items = read_list(owner, list, |list| list.items.clone());
    for e in items {
        effect_dereference(owner, records, e);
    }
    edit_list(owner, list, EeAreaEffectList::clear);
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

pub(crate) fn aes_affecting_clear(owner: Option<&WorldCell>, records: &AreaRecords, unit: usize) {
    clear(owner, records, EffectList(unit, UnitEffectList::Affecting));
}

pub(crate) fn aem_affecting_add(owner: Option<&WorldCell>, records: &AreaRecords, unit: usize, effect: usize) {
    let effect = AreaEffectHandle::from_raw(effect).expect("live area effect");
    ael_add(owner, records, EffectList(unit, UnitEffectList::Affecting), effect);
}

/// Stable identity used by the remaining template and media passes.
pub(crate) fn aem_manager(records: &AreaRecords) -> usize {
    std::ptr::from_ref(records) as usize
}

fn with_manager<R>(records: &AreaRecords, m: usize, f: impl FnOnce(&mut EeAreaEffectManagerFields) -> R) -> R {
    assert_eq!(m, std::ptr::from_ref(records) as usize);
    let mut manager = records.manager.lock().unwrap();
    f(&mut manager)
}

pub(crate) fn aem_effects_count(records: &AreaRecords, m: usize) -> usize {
    with_manager(records, m, |manager| manager.mEffects.len())
}

pub(crate) fn aem_effects_at(records: &AreaRecords, m: usize, index: usize) -> usize {
    with_manager(records, m, |manager| manager.mEffects.items[index].raw())
}

pub(crate) fn aem_effects_release(owner: Option<&WorldCell>, records: &AreaRecords, m: usize) {
    for effect in with_manager(records, m, |manager| manager.mEffects.items.clone()) {
        effect_dereference(owner, records, effect);
    }
    aem_effects_erase(records, m);
}

/// `mEffects.mItems.clear()` (after the release: already empty).
pub(crate) fn aem_effects_erase(records: &AreaRecords, m: usize) {
    with_manager(records, m, |manager| manager.mEffects.clear());
}

pub(crate) fn aem_effects_add(records: &AreaRecords, m: usize, effect: usize) {
    records.effects.retain(effect);
    with_manager(records, m, |manager| {
        manager.mEffects.items.push(AreaEffectHandle::from_raw(effect).expect("live area effect"))
    });
}

pub(crate) fn aem_templates_count(records: &AreaRecords, m: usize) -> usize {
    with_manager(records, m, |manager| manager.mTemplates.len())
}

pub(crate) fn aem_template_at(records: &AreaRecords, m: usize, index: usize) -> usize {
    with_manager(records, m, |manager| AreaTemplateHandle::opt_raw(manager.mTemplates[index]))
}

/// `mTemplates.clear()` (each was dereferenced first).
pub(crate) fn aem_templates_clear(records: &AreaRecords, m: usize) {
    with_manager(records, m, |manager| manager.mTemplates.clear());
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

pub(crate) fn aes_world_unit(id: u64) -> usize {
    crate::gamecpp::gameops_direct::world_unit(0, &[id as u32 as i64], &[]) as usize
}

pub(crate) fn aeh_continent(owner: Option<&WorldCell>, x: i32, y: i32) -> i32 {
    owner.map_or(0, |session| {
        session.inspect(std::panic::Location::caller(), |w| ee_sim::astar::cm_inline::non_space_region(w, x, y))
    })
}

pub(crate) fn aes_debug_lost(count: u64) {
    ee_base::error::debug_out_str(&format!(
        "EEAEManager: {} saved area effects are not the loaded ones\n",
        count as u32
    ));
}

// ---- the capture's (TEST ONLY)

pub(crate) fn aec_media_count() -> u64 {
    crate::preload_media::media_count()
}

pub(crate) fn aec_media_at(index: u64) -> usize {
    crate::preload_media::media_get(index as u32 as u64)
}
