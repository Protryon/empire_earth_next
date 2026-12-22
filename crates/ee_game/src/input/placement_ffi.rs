//! The wall and gate placements' start and end (`EEUIBuildWall::Initialize` 0x256456, `Terminate` 0x2564a2;
//! `EEUIBuildGate::ClearGhostUnits` 0x2561c9, `Initialize` 0x2561ff, `Terminate` 0x256245) over their records
//! (`EeScreensBuildWallFields`, `EeScreensBuildGateFields`: the members from `mState` / `mUnitClass` on) and the
//! world's one-statement shims (EEUIBuildWall.cpp, EEUIBuildGate.cpp).

use crate::editor::editor_unit_ffi::{send_unit_event, UnitEvent};
use crate::hud::hud_ctl::EeScreensPoint;
use crate::input::mouse_modes::Placement;
use crate::input::mouse_modes::{EeScreensBuildGateFields, EeScreensBuildWallFields};

fn pl_wall_media(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    player: i32,
    technology: i32,
    load: bool,
    sim_world: &mut ee_sim::World,
) {
    let p = crate::gamecpp::records::player_at(&sim_world.shared, player as usize);
    let tree = crate::tech_tree::objects::player_tree(p, sim_world);
    let unit_class = crate::tech_tree::objects::tree_data(tree, technology, sim_world).mUnitClass as i64;
    if load {
        crate::preload::set_unit_class_media(owner, p, unit_class, sim_world);
    } else {
        crate::gamecpp::player_class_media(
            owner,
            p,
            unit_class as i32,
            ee_sim::units::upgrade_media::Request::Unload,
            sim_world,
        );
    }
}

fn pl_gate_media(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    player: i32,
    unit_class: usize,
    load: bool,
    sim_world: &mut ee_sim::World,
) {
    let p = crate::gamecpp::records::player_at(&sim_world.shared, player as usize);
    let unit_type = crate::gamecpp::records::with_class(unit_class, |rec| rec.fields.mUnitType, sim_world) as i64;
    if load {
        crate::preload::set_unit_class_media(owner, p, unit_type, sim_world);
    } else {
        crate::gamecpp::player_class_media(
            owner,
            p,
            unit_type as i32,
            ee_sim::units::upgrade_media::Request::Unload,
            sim_world,
        );
    }
}

/// A nested callback may have replaced the editor. A retained placement
/// can still finish its own update but cannot dispatch to a different tab.
fn se_unit_call(owner: usize, event: UnitEvent, sim_world: &mut ee_sim::World) {
    use crate::editor::editor_form::EE_SCREENS_SEFM_GROUP;
    use crate::editor::editor_ids::EE_SCREENS_SE_EDITOR_TAB_UNITS;
    let group =
        crate::editor::editor_form_ffi::active_handle(EE_SCREENS_SEFM_GROUP + EE_SCREENS_SE_EDITOR_TAB_UNITS as u32);
    if crate::editor::editor_groups_ffi::unit_parts(group) == owner {
        send_unit_event(group, event, sim_world);
    }
}

pub fn ee_screens_wall_cancel(wall: &Placement<EeScreensBuildWallFields>, sim_world: &mut ee_sim::World) {
    if let Some(target) = wall.editor_tab() {
        se_unit_call(target, UnitEvent::CancelWall(target), sim_world);
    } else {
        crate::ui_host::ui14a_direct::pl_main_cancel(sim_world);
    }
}

pub fn ee_screens_wall_build(
    owner: &'static crate::sim_world::WorldCell,
    wall: &Placement<EeScreensBuildWallFields>,
    sim_world: &mut ee_sim::World,
) {
    if let Some(owner) = wall.editor_tab() {
        se_unit_call(owner, UnitEvent::PlaceWall, sim_world);
    } else {
        let (start, end) = wall.get(|w| (w.start, w.end));
        crate::ui_host::ui14a_direct::pl_main_build_wall(owner, start.x, start.y, end.x, end.y, sim_world);
    }
}

pub fn ee_screens_gate_cancel(gate: &Placement<EeScreensBuildGateFields>, sim_world: &mut ee_sim::World) {
    if let Some(target) = gate.editor_tab() {
        se_unit_call(target, UnitEvent::CancelGate(target), sim_world);
    } else {
        crate::ui_host::ui14a_direct::pl_main_cancel(sim_world);
    }
}

pub fn ee_screens_gate_build(
    owner: &'static crate::sim_world::WorldCell,
    gate: &Placement<EeScreensBuildGateFields>,
    x: f32,
    y: f32,
    direction: i32,
    sim_world: &mut ee_sim::World,
) {
    if let Some(owner) = gate.editor_tab() {
        se_unit_call(owner, UnitEvent::PlaceGate, sim_world);
    } else {
        crate::ui_host::ui14a_direct::pl_main_build_gate(owner, x, y, direction, sim_world);
    }
}

/// No point yet (-99, -99).
const NO_POINT: EeScreensPoint = EeScreensPoint { x: -99.0, y: -99.0 };

pub fn ee_screens_wall_initialize(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    wall: &Placement<EeScreensBuildWallFields>,
    player: i32,
    sim_world: &mut ee_sim::World,
) {
    wall.set(|w| {
        w.start = NO_POINT;
        w.end = NO_POINT;
        w.state = 0;
    });
    pl_wall_media(owner, player, wall.get(|w| w.technology), true, sim_world);
    wall.set(|w| w.player = player);
}

pub fn ee_screens_wall_terminate(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    wall: &Placement<EeScreensBuildWallFields>,
    sim_world: &mut ee_sim::World,
) {
    crate::ui_host::ui14a_direct::pl_unlock_cursor();
    let (player, technology) = wall.get(|w| (w.player, w.technology));
    pl_wall_media(owner, player, technology, false, sim_world);
}

pub fn ee_screens_gate_clear_ghosts(
    gate: &Placement<EeScreensBuildGateFields>,
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    let (player, wall_type) = gate.get(|g| (g.player, g.wall_type));
    crate::ui_host::ui14a_direct::pl_gate_unhighlight(owner, player, wall_type, sim_world);
    let _ghosts = session.ghost_units.section.lock();
    crate::gamecpp::world::clear_ghosts(owner, sim_world);
}

pub fn ee_screens_gate_initialize(
    owner: &crate::sim_world::WorldCell,
    gate: &Placement<EeScreensBuildGateFields>,
    player: i32,
    sim_world: &mut ee_sim::World,
) {
    crate::ui_host::ui14a_direct::pl_gate_highlight(owner, player, gate.get(|g| g.wall_type), sim_world);
    gate.set(|g| {
        g.tile_x = -99;
        g.tile_y = -99;
        g.direction = 2;
        g.player = player;
    });
    pl_gate_media(owner, player, gate.get(|g| g.unit_class), true, sim_world);
}

pub fn ee_screens_gate_terminate(
    gate: &Placement<EeScreensBuildGateFields>,
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    ee_screens_gate_clear_ghosts(gate, owner, session, sim_world);
    crate::ui_host::ui14a_direct::pl_unlock_cursor();
    let (player, unit_class) = gate.get(|g| (g.player, g.unit_class));
    pl_gate_media(owner, player, unit_class, false, sim_world);
}
