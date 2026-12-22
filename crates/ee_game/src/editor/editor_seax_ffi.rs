//! The statements' host for `editor_seax.rs`: `ee_screenscpp_seax` (`Scenario Editor Actions/EESEARust.cpp`).
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use core::ffi::c_void;

use crate::editor::editor_seax::*;
use crate::editor::editor_whole::{
    EE_SCREENS_SEW_OP_IN_EDITOR, EE_SCREENS_SEW_OP_MAP_SIZE, EE_SCREENS_SEW_OP_MAX_PLAYERS,
    EE_SCREENS_SEW_OP_SET_MAX_PLAYERS,
};

/// cbindgen:ignore
mod sys {

    pub(crate) use crate::gamecpp::editor_actions_host::seax as ee_screenscpp_seax;
}

/// Dispatch a remaining action, placement or selection statement.
#[allow(clippy::too_many_arguments)]
pub(crate) fn host(
    owner: Option<&crate::sim_world::WorldCell>,
    op: u32,
    p: usize,
    q: usize,
    i: &[i32],
    f: &mut [f32],
    sim_world: &mut ee_sim::World,
) -> isize {
    #[cfg(not(test))]
    let owner = owner.or_else(|| crate::editor::editor_form_ffi::editor_owner(0));
    if let Some(r) = record(op, p, i[0], sim_world) {
        return r;
    }
    #[cfg(not(test))]
    if let Some(r) = crate::editor::editor_seax_native::native(owner, op, p, i, f, sim_world) {
        return r;
    }
    if let Some(r) = crate::editor::editor_tech::seax(owner, op, p, sim_world) {
        return r;
    }
    sys::ee_screenscpp_seax(owner, op, p as *mut c_void, q as *mut c_void, i, f, sim_world)
}

/// Record statements use unit handles and do not keep borrows across callbacks.
fn record(op: u32, p: usize, i0: i32, sim_world: &mut ee_sim::World) -> Option<isize> {
    const IN_EDITOR: u32 = EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_IN_EDITOR;
    const MAP_SIZE: u32 = EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_MAP_SIZE;
    const MAX_PLAYERS: u32 = EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_MAX_PLAYERS;
    const SET_MAX_PLAYERS: u32 = EE_SCREENS_SEAX_SEW + EE_SCREENS_SEW_OP_SET_MAX_PLAYERS;
    #[cfg(not(test))]
    const REFERENCE: u32 = EE_SCREENS_SEAX_SEW + crate::editor::editor_whole::EE_SCREENS_SEW_OP_REFERENCE;
    #[cfg(not(test))]
    const DEREFERENCE: u32 = EE_SCREENS_SEAX_SEW + crate::editor::editor_whole::EE_SCREENS_SEW_OP_DEREFERENCE;

    Some(match op {
        // the actions' and events' references (UReferenceCounter's: Rust's)
        #[cfg(not(test))]
        REFERENCE => {
            crate::gamecpp::game_actions_cpp_host::retain(p);
            0
        }
        #[cfg(not(test))]
        EE_SCREENS_SEAX_EVENT_DEREFERENCE => {
            crate::ui_runtime::game_event::release(p);
            0
        }
        #[cfg(not(test))]
        DEREFERENCE | EE_SCREENS_SEAX_DEREFERENCE_ACTION => {
            crate::gamecpp::game_actions_cpp_host::release(p, sim_world);
            0
        }
        IN_EDITOR => crate::ui_runtime::ui_objects::in_scenario_editor() as isize,
        MAP_SIZE => crate::ui_runtime::uit_direct::map_dimensions(sim_world).size as isize,
        MAX_PLAYERS => crate::gamecpp::records::world_fields(&sim_world.shared).mMaxPlayers as i32 as isize,
        SET_MAX_PLAYERS => {
            crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mMaxPlayers = i0 as i32);
            0
        }
        #[cfg(not(test))]
        EE_SCREENS_SEAX_GRAPHICS_PAUSED => crate::rts::graphics::is_paused() as isize,
        EE_SCREENS_SEAX_PLAYER_OBSERVER => crate::ui_runtime::uit_direct::mg_player_observer(p, sim_world) as isize,
        EE_SCREENS_SEAX_RTS_UNIT_PLAYER_ID => crate::editor::editor_tech::owner_id(p, sim_world) as isize,
        _ => return None,
    })
}

/// The C++ statements.
pub(crate) struct Seax<'a>(pub Option<&'a crate::sim_world::WorldCell>);

impl SeaxHost for Seax<'_> {
    fn pending_unit(&mut self, player: usize, index: usize, sim_world: &ee_sim::World) -> Option<usize> {
        ({
            let world = sim_world;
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
    fn new_spec(&mut self) -> ee_base::fs::FileHandle {
        crate::ui_host::fs_direct::spec_new()
    }

    fn spec_directory(&mut self, spec: ee_base::fs::FileHandle) {
        crate::ui_host::fs_direct::set_directory_startup(spec, b"data\\Scenarios\\Elevation Maps\\");
    }

    fn set_file(&mut self, spec: ee_base::fs::FileHandle, file: &[u8]) {
        crate::ui_host::fs_direct::spec_set_file(spec, crate::ui_host::game_cpp::EeScreensShimText::of(file));
    }

    fn open_spec(&mut self, spec: ee_base::fs::FileHandle) -> ee_base::fs::Result<()> {
        crate::ui_host::fs_direct::spec_open_read(spec)
    }

    fn read_file(&mut self, spec: ee_base::fs::FileHandle, buf: &mut [u8]) -> usize {
        spec.with(|f| f.as_file_mut().read(buf)).unwrap_or_default()
    }

    fn close_spec(&mut self, spec: ee_base::fs::FileHandle) {
        crate::ui_host::fs_direct::spec_close(spec);
    }

    fn delete_spec(&mut self, spec: ee_base::fs::FileHandle) {
        crate::ui_host::fs_direct::spec_delete(spec);
    }

    fn x(&mut self, op: u32, a: &mut SeaxArgs, sim_world: &mut ee_sim::World) -> isize {
        match op {
            #[cfg(not(test))]
            EE_SCREENS_SEAX_BUILD_GATE => {
                let owner = self.0.expect("queued gate placement");
                ee_sim::units::ucb_gate::GateOrder {
                    tile: [a.i[0], a.i[1]],
                    player: a.i[2],
                    technology: a.i[3],
                    direction: a.i[4],
                }
                .apply(owner, sim_world);
                return 0;
            }
            #[cfg(not(test))]
            EE_SCREENS_SEAX_WORLD_RESET => {
                let owner = self.0.expect("queued editor reset");
                crate::gamecpp::world::reset(owner, sim_world);
                return 0;
            }
            _ => {}
        }
        host(self.0, op, a.p, a.q, &a.i, &mut a.f, sim_world)
    }
}
