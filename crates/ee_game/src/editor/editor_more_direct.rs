//! More of the scenario editor's single statements answered in Rust (UI round 14; were cases of
//! `ee_screenscpp_seet`/`_sect`, `_sepl`, `_sepx`, `_sefmx`, `_seltx` and `_seunx` in Scenario
//! Editor/EEUIFScenarioEditor.cpp): the toolkit's calls on its Rust objects, the tables' reads, the file specs.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::input::mouse_modes::{EeScreensBuildGateFields, EeScreensBuildWallFields, EeScreensSeUnitParts, Placement};
use ee_base::fs::ResultCode as _;

pub(crate) fn unit_gate(tab: usize) -> Placement<EeScreensBuildGateFields> {
    EeScreensSeUnitParts::lookup(tab).expect("live unit tab").gate
}

pub(crate) fn unit_wall(tab: usize) -> Placement<EeScreensBuildWallFields> {
    EeScreensSeUnitParts::lookup(tab).expect("live unit tab").wall
}

/// Quick loads read the scenario from disk. Keep the save's in-memory file
/// and the load's mode independent even when both requests are queued.
pub(crate) fn editor_quick_action(load: bool) -> usize {
    let mut extension = Vec::new();
    crate::ui_host::str_direct::scenario_extension(crate::ui_host::game_cpp::EeScreensShimOut::of(&mut extension));
    named_editor_quick_action(load, &extension)
}

pub(crate) fn named_editor_quick_action(load: bool, name: &[u8]) -> usize {
    crate::gamecpp::game_actions_cpp_host::ga_new_with(
        crate::commands::game_actions::ActionKind::EditorQuick,
        |owner| {
            owner.data.name = name.to_vec();
            if load {
                owner.mIsLoad = true;
            } else {
                crate::editor::editor_seax::prepare_quick_save(owner);
            }
        },
    )
}

pub(crate) fn new_editor_quick_load() -> usize {
    editor_quick_action(true)
}

/// The load thread and localization file operations.
pub(crate) fn seltx(
    op: u32,
    _p: [usize; 2],
    a: [i64; 2],
    transfer: crate::editor::editor_selt::Transfer<'_>,
    sim_world: &mut ee_sim::World,
) -> Option<i64> {
    use crate::editor::editor_selt::*;
    let file = transfer.file();
    if op == EE_SCREENS_SELTX_POST_TEXT {
        let Transfer::Text(text) = transfer else { return None };
        // Each queued notification owns its text until the UI consumes it.
        let action = crate::gamecpp::game_actions_cpp_host::ga_new_with(
            crate::commands::game_actions::ActionKind::LoadText,
            |owner| {
                owner.data.text = text.to_vec();
            },
        );
        crate::editor::es_direct::post_action(action, sim_world);
        crate::gamecpp::game_actions_cpp_host::release(action, sim_world);
        return Some(0);
    }
    Some(match op {
        EE_SCREENS_SELTX_FGETS => {
            let Transfer::FileLine(_, line) = transfer else { return None };
            i64::from(file.with(|f| f.spec_mut().read_stream_line(line)))
        }
        EE_SCREENS_SELTX_WRITE_HEADER => {
            let header = format!("{{Version_{}}}\n\n", a[0] as i32);
            let written = file.with(|f| f.spec_mut().write_stream(header.as_bytes()));
            i64::from(written == header.len())
        }
        EE_SCREENS_SELTX_MESSAGE | EE_SCREENS_SELTX_FORM_MESSAGE => {
            let Transfer::Text(bytes) = transfer else { return None };
            crate::gamecpp::server_direct::error_display(bytes, None, true);
            0
        }
        EE_SCREENS_SELTX_FOPEN_W | EE_SCREENS_SELTX_FOPEN_R => {
            let mode = if op == EE_SCREENS_SELTX_FOPEN_W { c"w" } else { c"r" };
            file.with(|f| f.as_file_mut().fopen(mode)).code() as i64
        }
        EE_SCREENS_SELTX_CLOSE => {
            let _ = file.close();
            0
        }
        // a new spec, its volume the startup volume, its directory the scenarios', its file
        EE_SCREENS_SELTX_SPEC_NEW => {
            let Transfer::NewFile(out) = transfer else { return None };
            *out = crate::ui_host::fs_direct::spec_new();
            0
        }
        EE_SCREENS_SELTX_SPEC_VOLUME => {
            crate::ui_host::fs_direct::set_volume_startup(file);
            0
        }
        EE_SCREENS_SELTX_SPEC_DIRECTORY => {
            crate::ui_host::fs_direct::set_directory_startup(file, b"data\\Scenarios\\");
            0
        }
        EE_SCREENS_SELTX_SPEC_FILE => {
            let Transfer::FileName(_, bytes) = transfer else { return None };
            let t = crate::ui_host::game_cpp::EeScreensShimText::of(bytes);
            crate::ui_host::fs_direct::spec_set_file(file, t);
            0
        }
        EE_SCREENS_SELTX_SPEC_DELETE => {
            crate::ui_host::fs_direct::spec_delete(file);
            0
        }
        _ => return None,
    })
}

/// Read one selection into a private status model. The call record lives only through Fill.
pub(crate) fn unit_status(unit: usize, sim_world: &ee_sim::World) -> crate::editor::editor_unit::status::UnitStatus {
    let mut model = crate::iced_ui::hud_model::HudModel::default();
    let mut call = crate::hud::hud_direct::BoxCallHead {
        o: crate::hud::hud_fields::EeScreensStatusBoxCallObjects {
            mBox: Default::default(),
            mUnit: crate::gamecpp::records::arena_unit_id_in(unit as u64, sim_world),
            mComplex: None,
        },
        text: Default::default(),
    };
    crate::hud::status_box_ffi::fill_editor(&mut call, unit != 0, &mut model, sim_world);
    crate::editor::editor_unit::status::UnitStatus::read(&model)
}
