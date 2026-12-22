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

/// Direct world updates from the Players page.
pub(crate) fn sepl(op: u32, _i: &mut [i32; 4], sim_world: &ee_sim::World) -> Option<i32> {
    use crate::editor::editor_players::*;
    match op {
        EE_SCREENS_SEPL_OP_MINIMAP_RECOLOR => crate::gamecpp::minimap::ee_gamecpp_minimap_recolor(sim_world),
        _ => return None,
    }
    Some(0)
}

/// Player color, civilization and technology updates.
pub(crate) fn sepx(op: u32, i: &[i32; 4], sim_world: &mut ee_sim::World) -> Option<i32> {
    use crate::editor::editor_sepl::*;
    match op {
        EE_SCREENS_SEPX_SET_PLAYER_COLOR => {
            let rgb = ee_data::tables::player_color(i[1] as usize, 0);
            let player = crate::gamecpp::records::player_at(&sim_world.shared, i[0] as usize);
            if player == 0 {
                return Some(0);
            }
            let changed = crate::gamecpp::records::with_player_mut(
                player,
                |p| {
                    let pl = &mut p.objects;
                    let changed = [pl.mColor.red, pl.mColor.green, pl.mColor.blue] != rgb;
                    ee_sim::units::player_rest::set_player_color(&mut pl.mColor, &mut pl.mShadeColor, rgb);
                    changed
                },
                sim_world,
            );
            return Some(i32::from(changed));
        }
        EE_SCREENS_SEPX_POST_406 | EE_SCREENS_SEPX_POST_407 => {
            let pl = crate::gamecpp::records::player_at(&sim_world.shared, i[0] as usize);
            let epoch = crate::tech_tree::objects::with_tree(
                crate::tech_tree::objects::player_tree(pl, sim_world),
                |t| t.mStartEpoch as isize as usize,
                sim_world,
            );
            let msg = if op == EE_SCREENS_SEPX_POST_406 { 0x406 } else { 0x407 };
            crate::editor::editor_selt_direct::post_editor(msg, i[0] as isize as usize, epoch, sim_world);
        }
        // `GetLoadThread()->Post403((void*)(uintptr_t)i0, i1 != 0)`: a player's tech tree to reload
        EE_SCREENS_SEPX_POST_403 => crate::editor::editor_selt_direct::post_editor(
            0x403,
            i[0] as isize as usize,
            (i[1] != 0) as usize,
            sim_world,
        ),
        EE_SCREENS_SEPX_TT_LAND_BUILDING => {
            let check = |class: ee_sim::world::view::ClassView<'_>| {
                i32::from(crate::editor::editor_selt::is_land_building(class.category() as u32))
            };
            let res = crate::gamecpp::records::with_class_at_in(sim_world, i[0] as usize, check);
            return Some(res.unwrap_or(0));
        }
        _ => return None,
    }
    Some(0)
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

/// The unit tab's statements answered in Rust (were `ee_screenscpp_seunx` cases).
pub(crate) fn seunx(
    _owner: &crate::sim_world::WorldCell,
    op: u32,
    p: [usize; 3],
    i: &mut [i32; 4],
    f: &mut [f32; 4],
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    use crate::editor::editor_seunx::*;
    match op {
        EE_SCREENS_SEUNX_POST_402 => {
            crate::editor::editor_selt_direct::post_editor(
                0x402,
                i[0] as isize as usize,
                i[1] as isize as usize,
                sim_world,
            );
        }
        EE_SCREENS_SEUNX_MOUSE_TILE => {
            let pos = crate::gamecpp::msg_direct::mouse_position();
            let point = crate::gamecpp::utilities::point_unit_or_tile(pos, true, sim_world).position;
            *f = [point.x, point.y, point.z, 0.0];
        }
        EE_SCREENS_SEUNX_GATE_WALL_OF_UNIT => {
            let Some(tech) = crate::gamecpp::records::try_with_unit_class_in(p[2], |c| c.fields.mTechnology, sim_world)
            else {
                return Some(0);
            };
            let pl = crate::gamecpp::records::unit_player_in(p[2], sim_world);
            if pl == 0 {
                return Some(0);
            }
            let node =
                crate::tech_tree::objects::get(crate::tech_tree::objects::player_tree(pl, sim_world), tech, sim_world);
            let wt = crate::tech_tree::objects::unit_class(node.expect("the tree's tech node"), 0, sim_world);
            unit_gate(p[1]).set(|g| g.wall_type = wt as i32);
        }
        EE_SCREENS_SEUNX_GATE_UPDATE | EE_SCREENS_SEUNX_WALL_UPDATE => {
            crate::ui_host::ui14a_direct::with_form_call(
                crate::sim_world::WorldScope::outputs(sim_world),
                crate::ui_runtime::ui_objects::main_game_word(),
                |call| {
                    if op == EE_SCREENS_SEUNX_GATE_UPDATE {
                        call.o.mGate = Some(unit_gate(p[1]));
                        crate::hud::main_form_ffi::ee_screens_gate_update(call, f[0], f[1], sim_world);
                    } else {
                        call.o.mWall = Some(unit_wall(p[1]));
                        crate::hud::main_form_ffi::ee_screens_wall_update(call, f[0], f[1], sim_world);
                    }
                },
            );
        }
        _ => return None,
    }
    Some(0)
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
