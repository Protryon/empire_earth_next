//! The statements' host for `editor_seax.rs`: `ee_screenscpp_seax` (`Scenario Editor Actions/EESEARust.cpp`).
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use core::ffi::c_void;
use ee_base::math::types::GeTransformation;

use crate::gamecpp::records::{
    complex_of_in, try_with_class_in, try_with_unit_in, unit_handle_opt_in, with_unit_mut_in,
};
use crate::screens::editor_actions::{EE_SCREENS_SEU_CONTAINER, EE_SCREENS_SEU_IS_SELECTED, EE_SCREENS_SEU_NEXT_PART};
use crate::screens::editor_seax::*;
use crate::screens::editor_whole::{
    EE_SCREENS_SEW_OP_IN_EDITOR, EE_SCREENS_SEW_OP_MAP_SIZE, EE_SCREENS_SEW_OP_MAX_PLAYERS,
    EE_SCREENS_SEW_OP_SET_MAX_PLAYERS,
};

/// cbindgen:ignore
mod sys {

    pub(crate) use crate::gamecpp::editor_actions_host::seax as ee_screenscpp_seax;
}

/// An op of the C++'s merged hosts in `ee_screenscpp_seax` (`EE_SCREENS_SEAX_SEA` + an `EE_SCREENS_SEA_*` op, `_SEW` +
/// `EE_SCREENS_SEW_OP_*`, `_SEP` + `EE_SCREENS_SEP_*`, `_SEU` + `EE_SCREENS_SEU_*`).
pub(crate) fn host(
    owner: Option<&crate::sim_world::WorldCell>,
    op: u32,
    p: usize,
    q: usize,
    mut t: Option<&mut GeTransformation>,
    i: &[i32],
    f: &mut [f32],
    sim_world: &mut ee_sim::World,
) -> isize {
    #[cfg(not(test))]
    let owner = owner.or_else(|| crate::screens::editor_form_ffi::editor_owner(0));
    if let Some(r) = record(owner, op, p, i[0], sim_world) {
        return r;
    }
    #[cfg(not(test))]
    if let Some(r) = crate::screens::editor_seax_native::native(owner, op, p, q, t.as_deref_mut(), i, f, sim_world) {
        return r;
    }
    if let Some(r) = crate::screens::editor_tech::seax(owner, op, p, sim_world) {
        return r;
    }
    sys::ee_screenscpp_seax(owner, op, p as *mut c_void, q as *mut c_void, t, i, f, sim_world)
}

/// Resolve class handles through the registered class table. An expired ghost
/// or class has no attributes.
fn class_value(sim_world: &ee_sim::World, op: u32, handle: u64) -> isize {
    let read = |class: &ee_sim::world::UnitClass| class_member(op, class);
    try_with_class_in(sim_world, handle as usize, read).flatten().unwrap_or(0)
}

/// Record statements use unit handles and do not keep borrows across callbacks.
fn record(
    owner: Option<&crate::sim_world::WorldCell>,
    op: u32,
    p: usize,
    i0: i32,
    sim_world: &mut ee_sim::World,
) -> Option<isize> {
    const IN_EDITOR: u32 = EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_IN_EDITOR;
    const MAP_SIZE: u32 = EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_MAP_SIZE;
    const MAX_PLAYERS: u32 = EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_MAX_PLAYERS;
    const SET_MAX_PLAYERS: u32 = EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_SET_MAX_PLAYERS;
    const IS_SELECTED: u32 = EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_IS_SELECTED;
    const NEXT_PART: u32 = EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_NEXT_PART;
    const CONTAINER: u32 = EE_SCREENS_SEAX_SEU + EE_SCREENS_SEU_CONTAINER;
    #[cfg(not(test))]
    const REFERENCE: u32 = EE_SCREENS_SEAX_SEW + crate::screens::editor_whole::EE_SCREENS_SEW_OP_REFERENCE;
    #[cfg(not(test))]
    const DEREFERENCE: u32 = EE_SCREENS_SEAX_SEW + crate::screens::editor_whole::EE_SCREENS_SEW_OP_DEREFERENCE;

    let linked = |part, sim_world: &mut ee_sim::World| unit_handle_opt_in(part, sim_world) as isize;
    let read_u = |u: usize, f: fn(&ee_sim::world::unit::Unit) -> Option<isize>, sim_world: &mut ee_sim::World| {
        try_with_unit_in(u, f, sim_world).flatten()
    };
    let read_part = |u: usize,
                     f: fn(&ee_sim::world::unit::Unit) -> Option<ee_sim::ids::UnitId>,
                     sim_world: &mut ee_sim::World| { try_with_unit_in(u, f, sim_world).flatten() };
    let complex_handle = |u: usize, sim_world: &mut ee_sim::World| complex_of_in(u, sim_world);
    Some(match op {
        // the actions' and events' references (UReferenceCounter's: Rust's)
        #[cfg(not(test))]
        REFERENCE => {
            crate::gamecpp::game_actions_cpp_host::retain(p);
            0
        }
        #[cfg(not(test))]
        EE_SCREENS_SEAX_EVENT_DEREFERENCE => {
            crate::screens::game_event::release(p);
            0
        }
        #[cfg(not(test))]
        DEREFERENCE | EE_SCREENS_SEAX_DEREFERENCE_ACTION => {
            crate::gamecpp::game_actions_cpp_host::release(p, sim_world);
            0
        }
        IN_EDITOR => crate::screens::ui_objects::in_scenario_editor() as isize,
        MAP_SIZE => crate::screens::uit_direct::map_dimensions(sim_world).size as isize,
        MAX_PLAYERS => crate::gamecpp::records::world_fields(&sim_world.shared).mMaxPlayers as i32 as isize,
        SET_MAX_PLAYERS => {
            crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mMaxPlayers = i0 as i32);
            0
        }
        IS_SELECTED | EE_SCREENS_SEAX_COMPLEX_EDITOR_SELECTED => {
            read_u(p, |u| Some(u.rts.mIsEditorSelected as isize), sim_world).unwrap_or(0)
        }
        NEXT_PART | EE_SCREENS_SEAX_COMPLEX_NEXT => linked(read_part(p, |u| u.complex.mNextPart, sim_world), sim_world),
        CONTAINER => linked(read_part(p, |u| u.complex.mContainer, sim_world), sim_world),
        EE_SCREENS_SEAX_UNIT_PREVIOUS_PART => {
            let complex = complex_handle(p, sim_world);
            linked(read_part(complex, |u| u.complex.mPreviousPart, sim_world), sim_world)
        }
        #[cfg(not(test))]
        EE_SCREENS_SEAX_GRAPHICS_PAUSED => crate::rts::graphics::is_paused() as isize,
        EE_SCREENS_SEAX_PLAYER_OBSERVER => crate::screens::uit_direct::mg_player_observer(p, sim_world) as isize,
        EE_SCREENS_SEAX_RTS_UNIT_PLAYER_ID => crate::screens::editor_tech::owner_id(p, sim_world) as isize,
        EE_SCREENS_SEAX_ATC_REMOVE => {
            let atc = crate::screens::hud_views::unit_owner(
                crate::gamecpp::records::UnitKey::Handle(p),
                |world, unit, player| {
                    let kind = world.class(unit.unit.mUnitClass?)?.fields.mAirTrafficType as usize;
                    player.objects().get().mAirTraffic.get(kind.checked_sub(1)?).copied().flatten()
                },
                sim_world,
            );
            if let Some(atc) = atc {
                ee_sim::units::atc::ee_units_atc_remove_airport(owner?, atc, p as *mut c_void, sim_world);
            }
            0
        }
        EE_SCREENS_SEAX_UNIT_COMPLEX => complex_handle(p, sim_world) as isize,
        EE_SCREENS_SEAX_COMPLEX_ID | EE_SCREENS_SEAX_UNIT_ID | EE_SCREENS_SEAX_FACING => {
            try_with_unit_in(p, |u| unit_member(op, u), sim_world).flatten().unwrap_or(0)
        }
        EE_SCREENS_SEAX_CLASS_TYPE | EE_SCREENS_SEAX_CLASS_PITCHES => class_value(sim_world, op, p as u64),
        EE_SCREENS_SEAX_SET_FACING => {
            with_unit_mut_in(p, |u| set_facing(u, i0), sim_world);
            0
        }
        _ => return None,
    })
}

/// The C++ statements.
pub(crate) struct Seax<'a>(pub Option<&'a crate::sim_world::WorldCell>);

impl SeaxHost for Seax<'_> {
    fn pending_unit(&mut self, player: usize, index: usize, sim_world: &ee_sim::World) -> Option<usize> {
        ({
            let world = &*sim_world;
            ee_sim::units::player_units::pending_unit(world, player as u64, index)
        })
        .map(|unit| unit as usize)
    }
    fn queue_pending(&mut self, player: usize, index: usize, sim_world: &mut ee_sim::World) {
        ({
            let world = &mut *sim_world;
            ee_sim::units::player_units::EditorPending { player: player as u64, index }.queue_in(world)
        });
    }
    fn place_camera(&mut self, unit: usize, t: &GeTransformation, sim_world: &mut ee_sim::World) {
        let point = ee_base::math::types::Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] };
        let map = crate::gamecpp::records::world_rts(&sim_world.shared).mMap as u64;
        ({
            let world = &mut *sim_world;
            ee_sim::units::player_units::place_editor_camera(world, unit as u64, map, point)
        });
    }

    fn snapshot_units(&mut self, x: i32, y: i32) -> Vec<u64> {
        #[cfg(not(test))]
        {
            crate::gamecpp::map::editor_tile_at(
                crate::gamecpp::records::world_rts(&self.0.expect("editor session").shared()).mMap as usize,
                x,
                y,
                |tile| tile.unit_snapshot(),
            )
            .unwrap_or_default()
        }
        #[cfg(test)]
        {
            unreachable!("no live editor map in tests at ({x}, {y})")
        }
    }

    fn elevation_tool(&self) -> crate::screens::editor_elevation::ElevationTool {
        crate::screens::editor_form_ffi::editor_snapshot().elevation.tool
    }

    fn new_spec(&mut self) -> ee_base::fs::FileHandle {
        crate::screens::fs_direct::spec_new()
    }

    fn spec_directory(&mut self, spec: ee_base::fs::FileHandle) {
        crate::screens::fs_direct::set_directory_startup(spec, b"data\\Scenarios\\Elevation Maps\\");
    }

    fn set_file(&mut self, spec: ee_base::fs::FileHandle, file: &[u8]) {
        crate::screens::fs_direct::spec_set_file(spec, crate::screens::game_cpp::EeScreensShimText::of(file));
    }

    fn open_spec(&mut self, spec: ee_base::fs::FileHandle) -> ee_base::fs::Result<()> {
        crate::screens::fs_direct::spec_open_read(spec)
    }

    fn read_file(&mut self, spec: ee_base::fs::FileHandle, buf: &mut [u8]) -> usize {
        spec.with(|f| f.as_file_mut().read(buf)).unwrap_or_default()
    }

    fn close_spec(&mut self, spec: ee_base::fs::FileHandle) {
        crate::screens::fs_direct::spec_close(spec);
    }

    fn delete_spec(&mut self, spec: ee_base::fs::FileHandle) {
        crate::screens::fs_direct::spec_delete(spec);
    }

    fn x(&mut self, op: u32, a: &mut SeaxArgs, sim_world: &mut ee_sim::World) -> isize {
        use ee_sim::app::ghosts;

        match op {
            #[cfg(not(test))]
            EE_SCREENS_SEAX_BUILD_GATE => {
                let owner = self.0.expect("queued gate placement");
                ee_sim::units::ucb_gate::game::build(owner, [a.i[0], a.i[1]], a.i[2], a.i[3], a.i[4], sim_world);
                return 0;
            }
            #[cfg(not(test))]
            EE_SCREENS_SEAX_WORLD_RESET => {
                let owner = self.0.expect("queued editor reset");
                crate::gamecpp::world::ee_gamecpp_world_reset(
                    owner,
                    crate::gamecpp::records::world_handle(&sim_world.shared) as *mut c_void,
                    sim_world,
                );
                return 0;
            }
            EE_SCREENS_SEAX_GHOST_COUNT => return self.0.map_or(0, |_p| ghosts::count_in(sim_world) as u32 as isize),
            EE_SCREENS_SEAX_GHOST => {
                return self
                    .0
                    .and_then(|_p| {
                        let w = &*sim_world;
                        ghosts::at_in(w, a.i[0] as usize)
                    })
                    .map_or(0, |id| id.to_raw() as isize)
            }
            EE_SCREENS_SEAX_GHOST_TYPE
            | EE_SCREENS_SEAX_GHOST_CLASS_TILE_SIZE
            | EE_SCREENS_SEAX_GHOST_TILE_X
            | EE_SCREENS_SEAX_GHOST_TILE_Y
            | EE_SCREENS_SEAX_GHOST_ANIMATION
            | EE_SCREENS_SEAX_GHOST_CAN_PLACE
            | EE_SCREENS_SEAX_GHOST_TRANSFORMATION => {
                let Some(ghost) = self.0.and_then(|_p| {
                    let w = &*sim_world;
                    ee_sim::units::obj_fields::GhostKey::Handle(a.p as u64).snapshot_in(w)
                }) else {
                    return 0;
                };
                return match op {
                    EE_SCREENS_SEAX_GHOST_TYPE => ghost.class.kind as u32 as isize,
                    EE_SCREENS_SEAX_GHOST_CLASS_TILE_SIZE => ghost.class.size as isize,
                    EE_SCREENS_SEAX_GHOST_TILE_X => ghost.fields.mTileX as isize,
                    EE_SCREENS_SEAX_GHOST_TILE_Y => ghost.fields.mTileY as isize,
                    EE_SCREENS_SEAX_GHOST_ANIMATION => ghost.fields.mAnimation as i32 as isize,
                    EE_SCREENS_SEAX_GHOST_CAN_PLACE => ghost.fields.mCanPlace as isize,
                    _ => {
                        a.t = ghost.transformation;
                        0
                    }
                };
            }
            _ => {}
        }
        host(self.0, op, a.p, a.q, Some(&mut a.t), &a.i, &mut a.f, sim_world)
    }
}
