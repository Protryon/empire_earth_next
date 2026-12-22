//! The scenario editor's live build tools, quick actions and unit status.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::input::mouse_modes::{EeScreensBuildGateFields, EeScreensBuildWallFields, EeScreensSeUnitParts, Placement};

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
                crate::editor::editor_actions::prepare_quick_save(owner);
            }
        },
    )
}

pub(crate) fn new_editor_quick_load() -> usize {
    editor_quick_action(true)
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
