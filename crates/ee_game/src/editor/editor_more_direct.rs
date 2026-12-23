//! The scenario editor's live build tools, quick actions and unit status.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::gamecpp::game_actions_cpp_host::GameAction;

/// Quick loads read the scenario from disk. Keep the save's in-memory file
/// and the load's mode independent even when both requests are queued.
pub(crate) fn editor_quick_action(load: bool) -> GameAction {
    let mut extension = Vec::new();
    crate::ui_host::str_direct::scenario_extension(crate::ui_host::game_cpp::EeScreensShimOut::of(&mut extension));
    named_editor_quick_action(load, &extension)
}

pub(crate) fn named_editor_quick_action(load: bool, name: &[u8]) -> GameAction {
    GameAction::new_with(crate::commands::game_actions::ActionKind::EditorQuick, |owner| {
        owner.data.name = name.to_vec();
        if load {
            owner.mIsLoad = true;
        } else {
            crate::editor::editor_actions::prepare_quick_save(owner);
        }
    })
}

pub(crate) fn post_editor_quick_load() {
    crate::commands::runtime::post_owned(editor_quick_action(true));
}

/// Read one selection into a private status model. The call record lives only through Fill.
pub(crate) fn unit_status(
    unit: Option<ee_sim::ids::UnitHandle>,
    sim_world: &ee_sim::World,
) -> crate::editor::editor_unit::status::UnitStatus {
    let mut model = crate::iced_ui::hud_model::HudModel::default();
    let mut call = crate::hud::hud_direct::BoxCallHead {
        o: crate::hud::hud_fields::EeScreensStatusBoxCallObjects {
            mBox: Default::default(),
            mUnit: unit.and_then(|unit| sim_world.units().id_of_handle(unit.raw_u64())),
            mComplex: None,
        },
        text: Default::default(),
    };
    crate::hud::status_box_ffi::fill_editor(&mut call, unit.is_some(), &mut model, sim_world);
    crate::editor::editor_unit::status::UnitStatus::read(&model)
}
