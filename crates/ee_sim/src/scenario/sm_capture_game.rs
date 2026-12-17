//! TEST ONLY: the scenario capture records' entry points (the hooks of ee/EEScenarioCapture.h forward here from
//! EEScenarioCapture.cpp) over the scenario records and game-specific capture queries. Absent from a
//! test binary (sm_capture.rs's tests use a table world).

#![cfg(not(test))]
// c_long is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::scenario::sm_capture::{self, CaptureWorld, EeScenarioCapObjectBefore, EeScenarioCapVersion};

use super::world_views::ScenarioContext;
use crate::scenario::entry::ScenarioGame;
use std::marker::PhantomData;

/// A record may sample the live world repeatedly, including after
/// scenario callbacks. Carry the view, never cached fields or a player reference.
struct Game<'w, T> {
    scene: ScenarioContext<'w>,
    source: PhantomData<T>,
    files: Files,
}
impl<'w, T> Game<'w, T> {
    fn new(scene: ScenarioContext<'w>) -> Self {
        Self { scene, source: PhantomData, files: Files }
    }
}
pub(super) struct Files;
impl sm_capture::CaptureFiles for Files {
    fn save_file(
        &mut self,
        world: &mut crate::World,
        target: sm_capture::CaptureSave,
        file: &mut ee_base::fs::spec::MemoryFile,
        version: EeScenarioCapVersion,
    ) -> i64 {
        use sm_capture::CaptureSave;
        i64::from(ee_base::fs::FileHandle::lend_memory(file, |mut file| match target {
            CaptureSave::Element(kind, id) => {
                super::stream::record_io_in(world.scenario_mut(), kind, id, &mut file, version, true)
            }
            CaptureSave::Manager(id) => super::stream::manager_save_in(world.scenario_mut(), id, &mut file, version),
            CaptureSave::Groups(player) => world.player_by_handle_mut(player).map_or(0, |pl| {
                crate::units::player_save_members::ee_units_statistics_file(
                    &mut pl.statistics,
                    &mut pl.stats_store,
                    crate::units::player_save::SaveCtx::of(file),
                    true,
                )
            }),
        }))
    }
}

impl<G: ScenarioGame> CaptureWorld for Game<'_, G> {
    fn commit(&mut self, record: crate::app::capture_record::Record) {
        if let Some(owner) = self.scene.recording {
            owner.commit(record.tag, &record.data);
        }
    }

    type Files = Files;
    fn source(&mut self) -> (ScenarioContext<'_>, &mut Files) {
        (self.scene, &mut self.files)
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
    fn clock(&mut self) -> sm_capture::CaptureClock {
        super::world_views::capture_clock(self.scene)
    }
    fn commit_effect(&mut self, mut record: crate::app::capture_record::Record) {
        use crate::world::{game_hooks::Access, outputs::Output};
        // Sample the two presentation-only words at the original commit
        // point, after any camera command from the effect has completed.
        let owner = self.scene.owner();
        if self.scene.view.is_some() && matches!(owner.access(std::panic::Location::caller()), Access::Connected { .. })
        {
            owner.deliver_immediate(Output::ScenarioEffectTrace(record.data));
        } else {
            record.u32(0);
            record.u32(0);
            self.commit(record);
        }
    }
}

/// SMCE for the condition selected before evaluation.
pub(crate) fn ee_scenario_cap_condition<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    condition: crate::ids::ScenarioElementId,
    result: bool,
    seed: u32,
) {
    sm_capture::condition(&mut Game::<G>::new(scene), condition.to_raw(), result, seed);
}

/// SMOB.
pub(crate) fn ee_scenario_cap_object_end<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    object: crate::ids::ScenarioElementId,
    include_dead: bool,
    result: bool,
    before: &EeScenarioCapObjectBefore,
) {
    sm_capture::object_end(&mut Game::<G>::new(scene), object, include_dead, result, before);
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
    sm_capture::players(&mut Game::<G>::new(scene), scene.capture_scope, kind, single, result, players, seed);
}

/// SMEX and SMEW record the original scheduled effect after execution.
pub(crate) fn ee_scenario_cap_effect<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    effect: crate::ids::ScenarioElementId,
    cinematic: bool,
    seed: u32,
    version: EeScenarioCapVersion,
) {
    sm_capture::effect(&mut Game::<G>::new(scene), effect.to_raw(), cinematic, seed, version);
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
    sm_capture::player_attribute(&mut Game::<G>::new(scene), player, attribute, mode, amount, seed, version);
}

/// SMTK (the texts as byte slices).
pub(crate) fn ee_scenario_cap_tokens<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    text: &[u8],
    result: &[u8],
    seed: u32,
) {
    sm_capture::tokens(&mut Game::<G>::new(scene), text, result, seed);
}

/// SMFP.
pub(crate) fn ee_scenario_cap_placement<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    object: crate::ids::ScenarioElementId,
    unit_type: u32,
    random: bool,
    result: bool,
    position: [f32; 2],
    seed: u32,
) {
    sm_capture::placement(&mut Game::<G>::new(scene), object, unit_type, random, result, position, seed);
}

/// Capture against the same published scenario as the operation itself.
pub(crate) fn ee_scenario_cap_unit_change<G: ScenarioGame>(
    scene: ScenarioContext<'_>,
    target: sm_capture::ChangeTarget<'_>,
    args: &[i32; 7],
    seed: u32,
    version: EeScenarioCapVersion,
) {
    sm_capture::unit_change(&mut Game::<G>::new(scene), target, args, seed, version);
}
