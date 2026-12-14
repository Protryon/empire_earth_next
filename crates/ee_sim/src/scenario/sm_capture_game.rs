//! TEST ONLY: the scenario capture records' entry points (the hooks of ee/EEScenarioCapture.h forward here from
//! EEScenarioCapture.cpp) over the scenario records and game-specific capture queries. Absent from a
//! test binary (sm_capture.rs's tests use a table world).

#![cfg(not(test))]
// c_long is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use std::ffi::c_void;

use crate::scenario::sm_capture::{
    self, CaptureWorld, EeScenarioCapObjectBefore, EeScenarioCapTriggerBefore, EeScenarioCapVersion,
};

use crate::scenario::entry::ScenarioGame;
use std::marker::PhantomData;

enum Physics {
    Seed,
    LastChecksum,
    Checksum(u32),
    RestoreChecksum(u32),
}
trait CaptureRead {
    fn physics(query: Physics) -> i64;
}
struct Snapshot;
impl CaptureRead for Snapshot {
    fn physics(_: Physics) -> i64 {
        unreachable!("serialized manager records do not sample live physics")
    }
}
struct Live<G>(PhantomData<G>);
impl<G: ScenarioGame> CaptureRead for Live<G> {
    fn physics(query: Physics) -> i64 {
        i64::from(match query {
            Physics::Seed => G::seed(),
            Physics::LastChecksum => G::last_checksum(),
            Physics::Checksum(flags) => G::checksum(flags),
            Physics::RestoreChecksum(saved) => G::restore_checksum(saved),
        })
    }
}
struct Game<T>(PhantomData<T>);
impl<T: CaptureRead> CaptureWorld for Game<T> {
    fn session<R>(&mut self, f: impl FnOnce(&mut sm_capture::CaptureSession) -> R) -> R {
        crate::scenario::store::with_mut(|s| f(s.capture_mut()))
    }

    fn save_file(
        &mut self,
        kind: sm_capture::CaptureSave,
        object: u64,
        file: &mut ee_base::fs::spec::EeFsMemFileObj,
        version: EeScenarioCapVersion,
    ) -> i64 {
        use crate::scenario::entry::*;
        use sm_capture::CaptureSave;
        let e = core::ptr::with_exposed_provenance_mut(object as usize);
        let file = core::ptr::from_mut(file).cast();
        let (major, minor) = ((version >> 32) as u32, version as u32);
        use super::stream::{record_io, ScenarioElementKind};
        let save = |kind| {
            record_io(
                kind,
                crate::ids::ScenarioElementId::from_raw(object).expect("live captured element"),
                ee_base::fs::CppFile(file),
                major,
                minor,
                true,
            )
        };
        i64::from(match kind {
            CaptureSave::Trigger => save(ScenarioElementKind::Triggers),
            CaptureSave::Condition => save(ScenarioElementKind::Conditions),
            CaptureSave::Effect => save(ScenarioElementKind::Effects),
            CaptureSave::Object => save(ScenarioElementKind::Objects),
            CaptureSave::Area => save(ScenarioElementKind::Areas),
            CaptureSave::Manager => ee_scenario_en_manager_save(e, file, major, minor),
            CaptureSave::Groups => crate::scenario::world_views::write_world(|w| {
                w.player_by_handle_mut(object).map_or(0, |pl| {
                    crate::units::player_save_members::ee_units_statistics_file(
                        &mut pl.statistics,
                        &mut pl.stats_store,
                        crate::units::player_save::SaveCtx(file.expose_provenance()),
                        true,
                    )
                })
            }),
        })
    }

    fn read(&mut self, op: u32, p: u64, a: i64, b: i64) -> i64 {
        use crate::scenario::{entry, world_views};
        use sm_capture::*;
        match op {
            EE_SCENARIO_CAP_SEED => return T::physics(Physics::Seed),
            EE_SCENARIO_CAP_LAST_SUM => return T::physics(Physics::LastChecksum),
            EE_SCENARIO_CAP_SET_LAST_SUM => return T::physics(Physics::RestoreChecksum(a as u32)),
            EE_SCENARIO_CAP_SUM => return T::physics(Physics::Checksum(a as u32)),
            EE_SCENARIO_CAP_UNIT => return entry::unit_by_id(a) as i64,
            EE_SCENARIO_CAP_FIRST_UNIT => return crate::world::game_hooks::world_units_first() as i64,
            EE_SCENARIO_CAP_BEHAVIORS => {
                return ee_data::tables::ee_data_list_count(ee_data::tables::EeDataList::UnitBehaviors) as i64
            }
            EE_SCENARIO_CAP_BEHAVIOR_AT => {
                return ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::UnitBehaviors, a as usize)
                    as usize as i64
            }
            _ => {}
        }
        // the manager's lists (Rust's): EE_SCENARIO_CAP_TRIGGERS .. _PENDING_AT, a count and an element a list
        if (EE_SCENARIO_CAP_TRIGGERS..=EE_SCENARIO_CAP_PENDING_AT).contains(&op) {
            let Some(mid) = crate::ids::ScenarioManagerId::from_raw(p) else { return 0 };
            let list_kind = super::lists::ScenarioElementKind::from_slot((op - EE_SCENARIO_CAP_TRIGGERS) / 2);
            return crate::scenario::store::with_manager(mid, |mgr| {
                let list = mgr.lists.list(list_kind);
                if (op - EE_SCENARIO_CAP_TRIGGERS).is_multiple_of(2) {
                    list.len() as i64
                } else {
                    list.get(a as usize).map_or(0, |e| e.to_raw() as i64)
                }
            })
            .unwrap_or(0);
        }
        if let Some(v) = entry::record_capture(op, p, a) {
            return v;
        }
        if let Some(v) = crate::scenario::host_native::capture(op, p) {
            return v;
        }
        world_views::capture(op, p, [a, b]).unwrap_or_default()
    }
    fn readf(&mut self, op: u32, p: u64) -> f32 {
        crate::scenario::world_views::capture_f(op, p).unwrap_or_default()
    }
    fn text_bytes(&mut self, query: sm_capture::CaptureText) -> Option<Vec<u8>> {
        use crate::ids::{ScenarioElementId, ScenarioManagerId};
        use crate::scenario::sm_capture::CaptureText;
        use crate::scenario::store;
        match query {
            CaptureText::ConditionChat(p) => {
                ScenarioElementId::from_raw(p).and_then(|id| store::with_condition(id, |c| c.mChatText.bytes_vec()))
            }
            CaptureText::LastChat(p) => ScenarioManagerId::from_raw(p)
                .and_then(|mid| store::with_manager(mid, |m| m.data.mLastChatText.bytes_vec())),
            CaptureText::MediaSection(p, a) => ScenarioManagerId::from_raw(p)
                .and_then(|mid| store::with_manager_mut(mid, |m| m.media_strings.section(a as usize).bytes_vec())),
            CaptureText::UnitName(p) => Some(crate::scenario::world_views::read_world(|world| {
                let unit = world.units().id_of_handle(p).and_then(|id| world.units().get(id));
                let stats = crate::ids::StatsHandle::opt_u64(unit.and_then(|u| u.unit.mStats));
                world.upgrade(stats).map(|u| u.name().bytes_vec()).unwrap_or_default()
            })),
        }
    }
    fn location(&mut self, complex: u64) -> [f32; 16] {
        crate::scenario::world_views::read_unit(complex, |u| {
            let m = u.physical_model.location.m;
            [
                m[0][0], m[0][1], m[0][2], m[0][3], m[1][0], m[1][1], m[1][2], m[1][3], m[2][0], m[2][1], m[2][2],
                m[2][3], m[3][0], m[3][1], m[3][2], m[3][3],
            ]
        })
        .unwrap_or([0.0; 16])
    }
    fn upgrade_fields(&mut self, upgrade: u64) -> crate::world::stats_fields::EeUnitsUnitClassUpgradeFields {
        crate::scenario::world_views::with_read(|t| crate::world::StatsView::of(t, upgrade).map(|s| *s.fields().get()))
            .unwrap_or_default()
    }
}

fn h(p: *const c_void) -> u64 {
    p as usize as u64
}

// SAFETY (every function below): the C++ hooks pass live objects of the documented classes, on the simulation
// thread, while the capture records.

/// SMCE (`condition` an `EESMCondition*`).
pub fn ee_scenario_cap_condition<G: ScenarioGame>(condition: *const c_void, result: bool, seed: u32) {
    sm_capture::condition(&mut Game::<Live<G>>(PhantomData), h(condition), result, seed);
}

/// The trigger's state before its Evaluate (`trigger` an `EESMTrigger*`).
pub fn ee_scenario_cap_trigger_before(trigger: *const c_void) -> EeScenarioCapTriggerBefore {
    sm_capture::trigger_before(h(trigger))
}

/// SMTE.
pub fn ee_scenario_cap_trigger<G: ScenarioGame>(
    trigger: *const c_void,
    before: &EeScenarioCapTriggerBefore,
    time: f32,
    seed: u32,
) {
    sm_capture::trigger(&mut Game::<Live<G>>(PhantomData), h(trigger), before, time, seed);
}

/// SMOB's state before (`object` an `EESMObject*`).
pub fn ee_scenario_cap_object_begin<G: ScenarioGame>(object: *const c_void) -> EeScenarioCapObjectBefore {
    sm_capture::object_begin(&mut Game::<Live<G>>(PhantomData), h(object))
}

/// SMOB.
pub fn ee_scenario_cap_object_end<G: ScenarioGame>(
    object: *const c_void,
    include_dead: bool,
    result: bool,
    before: &EeScenarioCapObjectBefore,
) {
    sm_capture::object_end(&mut Game::<Live<G>>(PhantomData), h(object), include_dead, result, before);
}

/// SMCP. The caller owns the optional list throughout capture.
pub fn ee_scenario_cap_players<G: ScenarioGame>(
    kind: i32,
    single: bool,
    result: i32,
    players: Option<&[i32]>,
    seed: u32,
) {
    sm_capture::players(&mut Game::<Live<G>>(PhantomData), kind, single, result, players, seed);
}

/// SMAR (`area` an `EESMArea*`).
pub fn ee_scenario_cap_area<G: ScenarioGame>(
    area: *const c_void,
    kind: i32,
    a: i32,
    b: i32,
    x: i32,
    y: i32,
    hash: u64,
) {
    sm_capture::area(
        &mut Game::<Live<G>>(PhantomData),
        h(area),
        kind as i32,
        a as i32,
        b as i32,
        x as i32,
        y as i32,
        hash,
    );
}

/// SMEX and SMEW (`effect` an `EESMEffect*`; `version` the save version, major in the high 32 bits).
pub fn ee_scenario_cap_effect<G: ScenarioGame>(
    effect: *const c_void,
    cinematic: bool,
    seed: u32,
    version: EeScenarioCapVersion,
) {
    sm_capture::effect(&mut Game::<Live<G>>(PhantomData), h(effect), cinematic, seed, version);
}

/// SMSV (`manager` the `EEScenarioManager*`).
pub fn ee_scenario_cap_saved(manager: *const c_void, kind: i32, result: i32, version: EeScenarioCapVersion) {
    sm_capture::saved(&mut Game::<Snapshot>(PhantomData), h(manager), kind as i32, result as i32, version);
}

/// SMUP (and every 120th round SMSV).
pub fn ee_scenario_cap_update<G: ScenarioGame>(manager: *const c_void, human: bool, version: EeScenarioCapVersion) {
    sm_capture::update(&mut Game::<Live<G>>(PhantomData), h(manager), human, version);
}

/// SMPA.
pub fn ee_scenario_cap_player_attribute<G: ScenarioGame>(
    player: i32,
    attribute: u32,
    mode: i32,
    amount: i32,
    seed: u32,
    version: EeScenarioCapVersion,
) {
    sm_capture::player_attribute(&mut Game::<Live<G>>(PhantomData), player, attribute, mode, amount, seed, version);
}

/// SMTK (the texts as byte slices).
pub fn ee_scenario_cap_tokens<G: ScenarioGame>(text: &[u8], result: &[u8], seed: u32) {
    sm_capture::tokens(&mut Game::<Live<G>>(PhantomData), text, result, seed);
}

/// SMFP (`object` an `EESMObject*`).
pub fn ee_scenario_cap_placement<G: ScenarioGame>(
    object: *const c_void,
    unit_type: u32,
    random: bool,
    result: bool,
    x: f32,
    y: f32,
    seed: u32,
) {
    sm_capture::placement(&mut Game::<Live<G>>(PhantomData), h(object), unit_type, random, result, x, y, seed);
}

/// SMCU (`args` seven `long`s; `unit` an `EEUnit*`, `player` an `EEPlayer*`, `upgrade` an `EEUnitClassUpgrade*`,
/// each null for none).
#[allow(clippy::too_many_arguments)]
pub fn ee_scenario_cap_unit_change<G: ScenarioGame>(
    kind: i32,
    args: &[i32; 7],
    unit: *const c_void,
    player: *const c_void,
    upgrade: *const c_void,
    seed: u32,
    version: EeScenarioCapVersion,
) {
    sm_capture::unit_change(
        &mut Game::<Live<G>>(PhantomData),
        kind,
        args,
        h(unit),
        h(player),
        h(upgrade),
        seed,
        version,
    );
}
