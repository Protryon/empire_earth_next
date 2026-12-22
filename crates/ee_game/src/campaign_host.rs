//! The campaign host (sim round 2; was `Campaign/EECampaignProgress.cpp`, now deleted): answers every
//! [`crate::campaign::EeCampaignCpp`] operation involving a file or a game service.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use ee_base::fs::FileHandle;
use ee_base::ustring::{startup_path, UString};

use crate::campaign::{path_find_file, EeCampaignCpp as O};
use crate::gamecpp::global_objects as gobj;
use crate::gamecpp::startup::{startup_strtoul, with_data_path};
use crate::gamecpp::wstr;

/// The string resources that name the built-in campaigns' checksums, in `BuiltInName`'s order.
const BUILT_IN_CHECKSUM_IDS: [u16; 5] = [0x32, 0x33, 0x34, 0x37, 0x36];

/// The checksum a built-in campaign's file must have (EELoadNetworkSettings); 1 when the string is missing. The
/// catalog is fixed for the process, so there is nothing to keep.
fn built_in_checksum(index: usize) -> i32 {
    ee_base::util::strings::resource_string(BUILT_IN_CHECKSUM_IDS[index])
        .map_or(1, |text| startup_strtoul(text.as_bytes()) as i32)
}

/// The editor keeps one selection across screen transitions and scenario saves.
pub(crate) fn editor_campaign() -> usize {
    static EDITOR: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *EDITOR.get_or_init(crate::campaign::campaign_new)
}

const IDS_FILE_COULDNT_BE_OPENED: i64 = 7152;
const IDS_THERE_WAS_ERROR_READING_TAG: i64 = 7164;

/// `sprintf(out, format, first, second)` where `format` has at most two `%s` specifiers.
fn format_two_s(format: &[u8], first: &[u8], second: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(format.len() + first.len() + second.len());
    let mut i = 0;
    let mut arg = 0u8;
    while i < format.len() {
        if format[i] == b'%' && i + 1 < format.len() {
            match format[i + 1] {
                b's' => {
                    match arg {
                        0 => out.extend_from_slice(first),
                        1 => out.extend_from_slice(second),
                        _ => {}
                    }
                    arg += 1;
                    i += 2;
                    continue;
                }
                b'%' => {
                    out.push(b'%');
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        out.push(format[i]);
        i += 1;
    }
    out
}

/// Answers one [`crate::campaign::EeCampaignCpp`] operation.
pub(crate) fn answer(op: O<'_>, p: usize, output: &mut Vec<u8>, sim_world: &mut ee_sim::World) -> i64 {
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
            let pl = crate::gamecpp::map::local_player(sim_world);
            i64::from(crate::civilization::profile::points(pl as u64, sim_world).0)
        }
        O::AddPoints(points) => {
            let pl = crate::gamecpp::map::local_player(sim_world);
            crate::civilization::ee_gamecpp_civ_add_points(pl as u64, points as i32, sim_world);
            0
        }
        O::CivBuilderEdit => {
            crate::civilization::civ_whole_ffi::ee_screens_cb_edit_current(sim_world);
            0
        }
        O::CivBuilderSave(value) => {
            let bytes = value.to_bytes();
            crate::civilization::civ_whole_ffi::ee_screens_cb_save_civilization(bytes, true, sim_world) as i64
        }
        O::ApplyCivilization(owner, value) => {
            let text = value.to_bytes();
            let pl = crate::gamecpp::map::local_player(sim_world);
            crate::civilization::civ_whole_ffi::apply_civilization_file(owner, text, pl, sim_world) as i64
        }
        O::DataPathFindFile(name, out) => {
            match with_data_path(|path| path_find_file(path, name)).unwrap_or(Err(ee_base::fs::Error::NotFound)) {
                Ok(found) => {
                    *out = found;
                    0
                }
                Err(e) => {
                    *out = FileHandle::NULL;
                    i64::from(e.code())
                }
            }
        }
        O::DataPathExists(value) => {
            i64::from(with_data_path(|path| path.has_file_bytes(value.to_bytes())) == Some(true))
        }
        O::ErrorReadingTag => {
            wstr::resource(p, IDS_THERE_WAS_ERROR_READING_TAG);
            0
        }
        O::ErrorCouldntOpen => {
            wstr::resource(p, IDS_FILE_COULDNT_BE_OPENED);
            0
        }
        O::WideAppend(value) => {
            wstr::append(p, value.to_bytes());
            0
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
        O::ResourceString(id) => {
            wstr::resource(p, id as i32 as i64);
            0
        }
        O::Sprintf(format, first, second) => {
            let fmt = wstr::bytes(format);
            let out = format_two_s(&fmt, first.to_bytes(), second.to_bytes());
            wstr::assign(p, &out);
            0
        }
        O::ArchiveStatus(name, archived) => {
            let name = UString::from_bytes(name.to_bytes());
            with_data_path(|path| path.archive_status(&name, archived));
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
        O::BuiltInChecksum(index) => i64::from(built_in_checksum(index)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_checksums_come_from_their_strings() {
        let sums: Vec<u32> = (0..5).map(|index| built_in_checksum(index) as u32).collect();
        assert_eq!(sums, [3681773574, 2426336588, 3616364484, 3229516276, 4065261160]);
    }
}
