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

use super::lists::ScenarioElementKind;
use super::world_views::ScenarioContext;
use crate::scenario::entry::ScenarioGame;
use std::marker::PhantomData;

enum Physics {
    LastChecksum,
    Checksum(u32),
    RestoreChecksum(u32),
}
trait CaptureRead {
    fn camera_progress() -> (u32, u32);
    fn physics(query: Physics) -> i64;
}
struct Snapshot;
impl CaptureRead for Snapshot {
    fn camera_progress() -> (u32, u32) {
        (0, 0)
    }
    fn physics(_: Physics) -> i64 {
        unreachable!("serialized manager records do not sample live physics")
    }
}
struct Live<G>(PhantomData<G>);
impl<G: ScenarioGame> CaptureRead for Live<G> {
    fn camera_progress() -> (u32, u32) {
        G::camera().map_or((0, 0), |camera| (camera.path_progress)(&camera.session.camera))
    }
    fn physics(query: Physics) -> i64 {
        i64::from(match query {
            Physics::LastChecksum => G::last_checksum(),
            Physics::Checksum(flags) => G::checksum(flags),
            Physics::RestoreChecksum(saved) => G::restore_checksum(saved),
        })
    }
}
/// A record may sample the live world repeatedly, including after checksum
/// callbacks. Carry the view, never cached fields or a player reference.
struct Game<'w, T> {
    scene: ScenarioContext<'w>,
    source: PhantomData<T>,
}
impl<'w, T> Game<'w, T> {
    fn new(scene: ScenarioContext<'w>) -> Self {
        Self { scene, source: PhantomData }
    }
}
impl<T: CaptureRead> CaptureWorld for Game<'_, T> {
    fn owner(&self) -> &dyn crate::world::game_hooks::GameWorld {
        self.scene.owner()
    }
    fn commit(&mut self, record: crate::app::capture_record::Record) {
        if let Some(owner) = self.scene.recording {
            owner.commit(record.tag, &record.data);
        }
    }

    fn session<R>(&mut self, f: impl FnOnce(&mut sm_capture::CaptureSession) -> R) -> R {
        self.scene.owner().update(|world| f(world.scenario_mut().capture_mut()))
    }

    fn save_file(
        &mut self,
        kind: sm_capture::CaptureSave,
        object: u64,
        file: &mut ee_base::fs::spec::MemoryFile,
        version: EeScenarioCapVersion,
    ) -> i64 {
        use sm_capture::CaptureSave;
        let version = ((version >> 32) as u32, version as u32);
        i64::from(self.scene.owner().update(|world| {
            let kind = match kind {
                CaptureSave::Trigger => ScenarioElementKind::Triggers,
                CaptureSave::Condition => ScenarioElementKind::Conditions,
                CaptureSave::Effect => ScenarioElementKind::Effects,
                CaptureSave::Object => ScenarioElementKind::Objects,
                CaptureSave::Area => ScenarioElementKind::Areas,
                CaptureSave::Manager => {
                    let mid = crate::ids::ScenarioManagerId::from_raw(object).expect("live captured manager");
                    let mut memory = ee_base::fs::spec::FsFileMut::Mem(file);
                    let mut file = ee_base::fs::CppFile::of_spec(memory.as_spec_mut());
                    return super::stream::manager_save_in(world.scenario_mut(), mid, &mut file, version);
                }
                CaptureSave::Groups => {
                    return world.player_by_handle_mut(object).map_or(0, |pl| {
                        crate::units::player_save_members::ee_units_statistics_file(
                            &mut pl.statistics,
                            &mut pl.stats_store,
                            crate::units::player_save::SaveCtx(core::ptr::from_mut(file).expose_provenance()),
                            true,
                        )
                    })
                }
            };
            let id = crate::ids::ScenarioElementId::from_raw(object).expect("live captured element");
            let mut memory = ee_base::fs::spec::FsFileMut::Mem(file);
            let mut file = ee_base::fs::CppFile::of_spec(memory.as_spec_mut());
            super::stream::record_io_in(world.scenario_mut(), kind, id, &mut file, version, true)
        }))
    }

    fn seed(&mut self) -> u32 {
        self.scene.seed()
    }
    fn scene(&mut self) -> sm_capture::CaptureScene {
        sm_capture::CaptureScene {
            manager: self.scene.manager().map_or(0, |id| id.to_raw()),
            cinematic: self.scene.cinematic(),
            players: self.scene.players(),
        }
    }
    fn player(&mut self, index: usize) -> u64 {
        self.scene.player(index).unwrap_or(0)
    }
    fn last_checksum(&mut self) -> u32 {
        T::physics(Physics::LastChecksum) as u32
    }
    fn checksum(&mut self, flags: u32) -> u32 {
        T::physics(Physics::Checksum(flags)) as u32
    }
    fn restore_checksum(&mut self, sum: u32) {
        T::physics(Physics::RestoreChecksum(sum));
    }
    fn placed_after(&mut self, previous: Option<u64>) -> std::ops::ControlFlow<u32, u64> {
        // Only effect_world walks placements, after resolving the live manager.
        self.scene.owner().inspect(|world| super::world_views::capture_placed_after(world, previous))
    }
    fn unit_checksum(&mut self, unit: u64) -> u32 {
        crate::units::unit_calls::game::checksum(self.scene.owner(), unit, 3) as u32
    }
    fn find_unit(&mut self, id: u32) -> u64 {
        self.scene.saved_unit(id as i32, |_, unit| unit)
    }
    fn clock(&mut self) -> sm_capture::CaptureClock {
        super::world_views::capture_clock(self.scene.view, T::camera_progress)
    }
    fn upgrade_fields(
        &mut self,
        upgrade: crate::ids::StatsHandle,
    ) -> crate::world::stats_fields::EeUnitsUnitClassUpgradeFields {
        self.scene.owner().inspect(|w| w.upgrade(upgrade.raw_u64()).map(|u| u.fields)).unwrap_or_default()
    }
}

fn h(p: *const c_void) -> u64 {
    p as usize as u64
}

// SAFETY (every function below): the C++ hooks pass live objects of the documented classes, on the simulation
// thread, while the capture records.

/// SMCE for the condition selected before evaluation.
pub(crate) fn ee_scenario_cap_condition<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    condition: crate::ids::ScenarioElementId,
    result: bool,
    seed: u32,
) {
    sm_capture::condition(&mut Game::<Live<G>>::new(scene), condition.to_raw(), result, seed);
}

pub(crate) fn trigger_before_in(
    scene: ScenarioContext<'_>,
    trigger: crate::ids::ScenarioElementId,
) -> EeScenarioCapTriggerBefore {
    sm_capture::trigger_before_in(scene.owner(), trigger.to_raw())
}

/// SMTE.
pub(crate) fn ee_scenario_cap_trigger<G: ScenarioGame>(
    trigger: *const c_void,
    before: &EeScenarioCapTriggerBefore,
    scene: ScenarioContext<'_>,
    time: f32,
    seed: u32,
) {
    sm_capture::trigger(&mut Game::<Live<G>>::new(scene), h(trigger), before, time, seed);
}

/// SMOB's state before (`object` an `EESMObject*`).
pub(crate) fn ee_scenario_cap_object_begin<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    object: *const c_void,
) -> EeScenarioCapObjectBefore {
    sm_capture::object_begin(&mut Game::<Live<G>>::new(scene), h(object))
}

/// SMOB.
pub(crate) fn ee_scenario_cap_object_end<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    object: *const c_void,
    include_dead: bool,
    result: bool,
    before: &EeScenarioCapObjectBefore,
) {
    sm_capture::object_end(&mut Game::<Live<G>>::new(scene), h(object), include_dead, result, before);
}

/// SMCP. The caller owns the optional list throughout capture.
pub(crate) fn ee_scenario_cap_players<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    kind: i32,
    single: bool,
    result: i32,
    players: Option<&[i32]>,
    seed: u32,
) {
    sm_capture::players(&mut Game::<Live<G>>::new(scene), kind, single, result, players, seed);
}

/// SMAR (`area` an `EESMArea*`).
pub(crate) fn ee_scenario_cap_area<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    area: *const c_void,
    kind: i32,
    a: i32,
    b: i32,
    [x, y]: [i32; 2],
    hash: u64,
) {
    sm_capture::area(
        &mut Game::<Live<G>>::new(scene),
        h(area),
        kind as i32,
        a as i32,
        b as i32,
        x as i32,
        y as i32,
        hash,
    );
}

/// SMEX and SMEW record the original scheduled effect after execution.
pub(crate) fn ee_scenario_cap_effect<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    effect: crate::ids::ScenarioElementId,
    cinematic: bool,
    seed: u32,
    version: EeScenarioCapVersion,
) {
    sm_capture::effect(&mut Game::<Live<G>>::new(scene), effect.to_raw(), cinematic, seed, version);
}

/// SMSV for a freshly loaded manager.
pub fn ee_scenario_cap_saved(
    owner: &dyn crate::world::game_hooks::GameWorld,
    recording: &crate::app::capture::Recording,
    manager: crate::ids::ScenarioManagerId,
    kind: i32,
    result: i32,
    version: EeScenarioCapVersion,
) {
    sm_capture::saved(
        &mut Game::<Snapshot>::new(ScenarioContext {
            owner: Some(owner),
            recording: Some(recording),
            ..Default::default()
        }),
        manager.to_raw(),
        kind as i32,
        result as i32,
        version,
    );
}

/// SMUP (and every 120th round SMSV).
pub(crate) fn ee_scenario_cap_update<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    manager: crate::ids::ScenarioManagerId,
    human: bool,
    version: EeScenarioCapVersion,
) {
    sm_capture::update(&mut Game::<Live<G>>::new(scene), manager.to_raw(), human, version);
}

/// SMPA.
pub(crate) fn ee_scenario_cap_player_attribute<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    player: i32,
    attribute: u32,
    mode: i32,
    amount: i32,
    seed: u32,
    version: EeScenarioCapVersion,
) {
    sm_capture::player_attribute(&mut Game::<Live<G>>::new(scene), player, attribute, mode, amount, seed, version);
}

/// SMTK (the texts as byte slices).
pub(crate) fn ee_scenario_cap_tokens<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    text: &[u8],
    result: &[u8],
    seed: u32,
) {
    sm_capture::tokens(&mut Game::<Live<G>>::new(scene), text, result, seed);
}

/// SMFP (`object` an `EESMObject*`).
pub(crate) fn ee_scenario_cap_placement<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    object: *const c_void,
    unit_type: u32,
    random: bool,
    result: bool,
    [x, y]: [f32; 2],
    seed: u32,
) {
    sm_capture::placement(&mut Game::<Live<G>>::new(scene), h(object), unit_type, random, result, x, y, seed);
}

/// Capture against the same published scenario as the operation itself.
pub(crate) fn ee_scenario_cap_unit_change<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    target: sm_capture::ChangeTarget,
    args: &[i32; 7],
    seed: u32,
    version: EeScenarioCapVersion,
) {
    sm_capture::unit_change(&mut Game::<Live<G>>::new(scene), target, args, seed, version);
}
