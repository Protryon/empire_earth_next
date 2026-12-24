//! The campaign host (sim round 2; was `Campaign/EECampaignProgress.cpp`, now deleted): answers every
//! [`crate::campaign::EeCampaignCpp`] operation involving a file or a game service.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use ee_base::ustring::startup_path;

use crate::campaign::EeCampaignCpp as O;
use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::startup::with_data_path;

/// Answers one [`crate::campaign::EeCampaignCpp`] operation.
pub(crate) fn answer(op: O<'_>, output: &mut Vec<u8>, sim_world: &mut ee_sim::World) -> i64 {
    match op {
        O::StartupVolume => {
            output.extend_from_slice(startup_path(false).bytes());
            0
        }
        O::StartupDirectory => {
            output.extend_from_slice(startup_path(true).bytes());
            0
        }
        O::ArchiveExtension => {
            output.extend_from_slice(gobj::gU530B88);
            0
        }
        O::AvailablePoints => {
            let pl = crate::gamecpp::map::local(sim_world);
            i64::from(crate::civilization::profile::points(pl, sim_world).0)
        }
        O::AddPoints(points) => {
            let pl = crate::gamecpp::map::local(sim_world);
            crate::civilization::ee_gamecpp_civ_add_points(pl, points as i32, sim_world);
            0
        }
        O::SaveCivilization(name) => {
            crate::civilization::civ_whole_ffi::save_player_civilization(name.to_bytes(), sim_world);
            0
        }
        O::ApplyCivilization(owner, value) => {
            let text = value.to_bytes();
            let pl = crate::gamecpp::map::local(sim_world);
            crate::civilization::civ_whole_ffi::apply_civilization_file(owner, text, pl, sim_world) as i64
        }
        O::DataPathExists(value) => {
            i64::from(with_data_path(|path| path.has_file_bytes(value.to_bytes())) == Some(true))
        }
        O::ScenarioExtension => {
            output.extend_from_slice(gobj::gScenarioExtension);
            0
        }
        O::CampaignExtension => {
            output.extend_from_slice(gobj::gCampaignExtension);
            0
        }
        O::ScenarioPrefix => {
            output.extend_from_slice(gobj::gU52A280);
            0
        }
        O::ArchiveStatus(name, archived) => {
            if let Some(found) = with_data_path(|path| path.is_archived(name.to_bytes())).flatten() {
                *archived = found;
            }
            0
        }
        O::BuiltInName(index) => {
            let ptrs: [&[u8]; 5] = [
                gobj::gCampaignAOCRoman,
                gobj::gCampaignAOCPacific,
                gobj::gCampaignAOCAsian,
                gobj::gCampaignEEDemo,
                gobj::gCampaignEELearning,
            ];
            output.extend_from_slice(ptrs[index]);
            0
        }
        O::BuiltInChecksum(index) => i64::from(crate::campaign::built_in_checksum(index)),
    }
}
