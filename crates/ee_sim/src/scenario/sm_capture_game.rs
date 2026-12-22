//! TEST ONLY: the scenario capture records' entry points (the hooks of ee/EEScenarioCapture.h forward here from
//! EEScenarioCapture.cpp) over the scenario records and game-specific capture queries. Absent from a
//! test binary (sm_capture.rs's tests use a table world).

#![cfg(not(test))]
// c_long is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::scenario::sm_capture::{self, CaptureWorld, EeScenarioCapObjectBefore, EeScenarioCapVersion};

use super::world_views::ScenarioContext;

/// A record may sample the live world repeatedly, including after
/// scenario callbacks. Carry the view, never cached fields or a player reference.
struct Game<'w> {
    scene: ScenarioContext<'w>,
    files: Files,
}
impl<'w> Game<'w> {
    fn new(scene: ScenarioContext<'w>) -> Self {
        Self { scene, files: Files }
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

impl CaptureWorld for Game<'_> {
    fn commit(&mut self, record: crate::app::capture_record::Record) {
        if let Some(owner) = self.scene.recording {
            owner.commit(record.tag, &record.data);
        }
    }

    type Files = Files;
    fn source(&mut self) -> (ScenarioContext<'_>, &mut Files) {
        (self.scene, &mut self.files)
    }

    fn seed(&mut self, sim_world: &crate::World) -> u32 {
        self.scene.seed(sim_world)
    }
    fn scene(&mut self, sim_world: &crate::World) -> sm_capture::CaptureScene {
        sm_capture::CaptureScene {
            manager: self.scene.manager(sim_world).map_or(0, |id| id.to_raw()),
            cinematic: self.scene.cinematic(sim_world),
        }
    }
    fn player_count(&mut self, sim_world: &crate::World) -> usize {
        self.scene.players(sim_world)
    }
    fn commit_effect(&mut self, mut record: crate::app::capture_record::Record, sim_world: &mut crate::World) {
        use crate::world::{game_hooks::Access, outputs::Output};
        // Sample the two presentation-only words at the original commit
        // point, after any camera command from the effect has completed.
        let owner = self.scene.owner();
        if self.scene.header.is_some()
            && matches!(owner.access(std::panic::Location::caller()), Access::Connected { .. })
        {
            owner.deliver_immediate(Output::ScenarioEffectTrace(record.data), sim_world);
        } else {
            record.u32(0);
            record.u32(0);
            self.commit(record);
        }
    }
}

/// SMCE for the condition selected before evaluation.
pub(crate) fn ee_scenario_cap_condition(
    scene: ScenarioContext<'_>,
    condition: crate::ids::ScenarioElementId,
    result: bool,
    seed: u32,
    sim_world: &crate::World,
) {
    sm_capture::condition(&mut Game::new(scene), condition.to_raw(), result, seed, sim_world);
}

/// SMOB.
pub(crate) fn ee_scenario_cap_object_end(
    scene: ScenarioContext<'_>,
    object: crate::ids::ScenarioElementId,
    include_dead: bool,
    result: bool,
    before: &EeScenarioCapObjectBefore,
    sim_world: &crate::World,
) {
    sm_capture::object_end(&mut Game::new(scene), object, include_dead, result, before, sim_world);
}

/// SMCP. The caller owns the optional list throughout capture.
pub(crate) fn ee_scenario_cap_players(
    scene: ScenarioContext<'_>,
    kind: i32,
    single: bool,
    result: i32,
    players: Option<&[i32]>,
    seed: u32,
    sim_world: &crate::World,
) {
    sm_capture::players(&mut Game::new(scene), scene.capture_scope, kind, single, result, players, seed, sim_world);
}

/// SMEX and SMEW record the original scheduled effect after execution.
pub(crate) fn ee_scenario_cap_effect(
    scene: ScenarioContext<'_>,
    effect: crate::ids::ScenarioElementId,
    cinematic: bool,
    seed: u32,
    version: EeScenarioCapVersion,
    sim_world: &mut crate::World,
) {
    sm_capture::effect(&mut Game::new(scene), effect.to_raw(), cinematic, seed, version, sim_world);
}

/// SMPA.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ee_scenario_cap_player_attribute(
    scene: ScenarioContext<'_>,
    player: i32,
    attribute: u32,
    mode: i32,
    amount: i32,
    seed: u32,
    version: EeScenarioCapVersion,
    sim_world: &mut crate::World,
) {
    sm_capture::player_attribute(&mut Game::new(scene), player, attribute, mode, amount, seed, version, sim_world);
}

/// SMTK (the texts as byte slices).
pub(crate) fn ee_scenario_cap_tokens(
    scene: ScenarioContext<'_>,
    text: &[u8],
    result: &[u8],
    seed: u32,
    sim_world: &crate::World,
) {
    sm_capture::tokens(&mut Game::new(scene), text, result, seed, sim_world);
}

/// SMFP.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ee_scenario_cap_placement(
    scene: ScenarioContext<'_>,
    object: crate::ids::ScenarioElementId,
    unit_type: u32,
    random: bool,
    result: bool,
    position: [f32; 2],
    seed: u32,
    sim_world: &crate::World,
) {
    sm_capture::placement(&mut Game::new(scene), object, unit_type, random, result, position, seed, sim_world);
}

/// Capture against the same published scenario as the operation itself.
pub(crate) fn ee_scenario_cap_unit_change(
    scene: ScenarioContext<'_>,
    target: sm_capture::ChangeTarget<'_>,
    args: &[i32; 7],
    seed: u32,
    version: EeScenarioCapVersion,
    sim_world: &mut crate::World,
) {
    sm_capture::unit_change(&mut Game::new(scene), target, args, seed, version, sim_world);
}
