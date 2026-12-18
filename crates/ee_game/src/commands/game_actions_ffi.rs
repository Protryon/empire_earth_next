//! Game and editor entry points for the actions in `game_actions.rs`. Each call borrows the action
//! record through dispatch. The remaining native host cases use the original object and argument layout.

use crate::gamecpp::camera_io::CameraIoHost;
use core::ffi::c_void;
use ee_base::fs::FileHandle;
use ee_sim::world::game_hooks::SharedWorld;

use crate::commands::game_actions::{EeScreensGaFields, EeScreensGaValue, Ga, GaEditorCall, GaHost, ViewCommand};
use crate::commands::game_actions_host::{ee_screens_gah_run, GaCpp};

mod sys {
    pub(crate) use crate::gamecpp::game_actions_cpp_host::ga as ee_screenscpp_ga;
    pub(crate) use crate::gamecpp::session_objs::ee_gamecpp_client_reset_fast;
    pub(crate) use crate::gamecpp::session_objs::{boot, reconnect_wait_timed_out};
    pub(crate) use crate::gamecpp::utilities::first_selected_unit;
    pub(crate) use crate::gamecpp::utilities::order_at_cursor;
}

/// A synchronous command can outlive the UI screen that created it. Resolve
/// the dispatch world once per entry and use the current queue session.
pub(crate) struct CommandContext<'a> {
    owner: Option<&'static crate::sim_world::WorldCell>,
    live: Option<ee_sim::world::WorldView<'a>>,
    queued_session: Option<&'a SharedWorld>,
}

impl<'a> CommandContext<'a> {
    pub(crate) fn new(scope: &'a crate::sim_world::WorldScope<'_>) -> Self {
        Self { owner: scope.owner, live: scope.view(), queued_session: None }
    }
}

fn dispatch<R>(
    owner: Option<&'static crate::sim_world::WorldCell>,
    mut scope: crate::sim_world::WorldScope<'static>,
    run: impl FnOnce(&mut CommandContext<'_>) -> R,
) -> R {
    scope.owner = owner;
    run(&mut CommandContext::new(&scope))
}

impl CommandContext<'_> {
    fn action_owner(&self) -> &'static crate::sim_world::WorldCell {
        self.owner.expect("game action without a session owner")
    }

    fn action_session(&self) -> &SharedWorld {
        self.queued_session.expect("camera operation outside the UI action queue")
    }

    fn action_camera(&self, sim_world: &ee_sim::World) -> CameraIoHost<'_> {
        CameraIoHost::new(sim_world.shared.clone(), self.action_owner(), &self.action_session().camera)
    }
}

impl GaCpp for CommandContext<'_> {
    fn cpp(
        &mut self,
        key: u32,
        r: &mut EeScreensGaFields,
        p: usize,
        i: &mut [i64; 8],
        f: &mut [f32; 8],
        sim_world: &mut ee_sim::World,
    ) -> i64 {
        if let Some(answer) = record_case(self, key, p, i, f, sim_world) {
            return answer;
        }
        #[cfg(not(test))]
        if let Some(v) = direct_case(self, key, r, p, i, f, sim_world) {
            return v;
        }
        sys::ee_screenscpp_ga(self.owner, key, r, p, i, f, sim_world)
    }
    fn file(
        &mut self,
        key: u32,
        r: &mut EeScreensGaFields,
        file: FileHandle,
        other: FileHandle,
        sim_world: &mut ee_sim::World,
    ) -> i64 {
        use crate::commands::game_actions_host::*;
        match key {
            EE_SCREENS_GAH_E_DELETE_SPEC => crate::gamecpp::file_spec_delete(file),
            EE_SCREENS_GAH_E_SPEC_VOLUME => crate::gamecpp::set_volume_startup(file),
            EE_SCREENS_GAH_E_SPEC_DIRECTORY => {
                crate::ui_host::fs_direct::set_directory_startup(file, b"data\\Scenarios\\")
            }
            EE_SCREENS_GAH_E_CREATE => {
                let _ = file.create();
            }
            EE_SCREENS_GAH_E_LOAD => {
                return i64::from(
                    crate::gamecpp::persist_save::ee_gamecpp_ps_load_saved_game_file(
                        file,
                        true,
                        true,
                        true,
                        sim_world,
                        self.owner.expect("game action session"),
                    ) != 0,
                )
            }
            EE_SCREENS_GAH_E_OPEN => return i64::from(file.open(2).is_ok()),
            EE_SCREENS_GAH_E_CLOSE => {
                let _ = file.close();
            }
            _ => return crate::gamecpp::game_actions_cpp_host::ga_file(key, r, file, other, sim_world),
        }
        0
    }
    fn new_file(&mut self, key: u32) -> FileHandle {
        use crate::commands::game_actions_host::{EE_SCREENS_GAH_E_NEW_MEMORY, EE_SCREENS_GAH_E_NEW_SPEC};
        match key {
            EE_SCREENS_GAH_E_NEW_SPEC => crate::gamecpp::file_spec_new(),
            EE_SCREENS_GAH_E_NEW_MEMORY => crate::gamecpp::persistent::MemFile::new(0x400, 1000).into_handle(),
            _ => FileHandle::NULL,
        }
    }
}

/// The cases the world's records and Rust's objects answer (were `ee_screenscpp_ga`'s one-statement reads and
/// writes of the units', classes', groups', players', tiles' and world's plain members, the group calls and Rust's
/// globals): None for the others, which the C++ cases run. `p` is the case's object (a unit: an `EEUnit*` or, with
/// i1 set, an `EEComplexUnit*`, the same address; a tile; a class), the current player's selection the groups'.
fn record_case(
    screen: &CommandContext<'_>,
    key: u32,
    p: usize,
    i: &mut [i64; 8],
    f: &mut [f32; 8],
    sim_world: &mut ee_sim::World,
) -> Option<i64> {
    use crate::commands::game_actions::*;
    use crate::commands::game_actions_host::*;
    use crate::gamecpp::globals::{get, have};
    use crate::gamecpp::message::group;
    use crate::gamecpp::{h, O};
    use ee_net::net::ffi_comms::EeNetCommsField;
    use ee_sim::units::{group_host::GameGroups, group_obj};
    use ee_sim::world::view::{ClassView, TileView};

    // the globals' records (gMouse, gWorld.mLobbyOptions, gPhysics), answered before the world's views
    match key {
        EE_SCREENS_GA_OP_MOUSE_FROZEN => return Some(crate::rts::mouse::with(|m| m.frozen()).unwrap_or(false) as i64),
        EE_SCREENS_GAH_N_OPT_MULTI => {
            crate::gamecpp::records::edit_lobby_options(&sim_world.shared, |r| r.mIsMultiplayer = true);
            return Some(0);
        }
        EE_SCREENS_GAH_N_OPT_NO_CHEATS => {
            crate::gamecpp::records::edit_lobby_options(&sim_world.shared, |r| r.mCheatCodes = false);
            return Some(0);
        }
        EE_SCREENS_GAH_E_NO_OWED => {
            crate::gamecpp::records::with_g_physics(|o| o.rts.clear_ticks_owed());
            return Some(0);
        }
        _ => {}
    }
    let world = ee_sim::world::WorldView::from_world(sim_world)?;
    if let Some(value) = tech(key, i, sim_world) {
        return Some(value);
    }
    let unit = || ee_sim::world::UnitView::from_world_handle(sim_world, p as u64);
    // AsComplex: the object itself (i1 set) or its unit's complex unit
    let complex = || if i[1] != 0 { unit() } else { unit().and_then(|u| u.complex_unit()) };
    let class = || unit().and_then(|u| u.class());
    let current = || world.current_player();
    let comms = crate::gamecpp::net::global;
    let comms_ptr = || get!(gCommunications) as usize;
    let (op, field) = (key >> 8, (key & 0xff) as i64);
    Some(match (op, field) {
        // the units (GetUnitID, GetPlayer()->GetPlayerID(), GetPlayer(), GetComplexUnit(), GetTileNode() != NULL, ...)
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_ID) => unit()?.id() as i64,
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_PLAYER_ID) => unit()?.player()?.id() as i64,
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_PLAYER) => unit()?.player().map_or(0, |pl| pl.handle() as i64),
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_COMPLEX) => unit()?.complex_unit_handle() as i64,
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_TILE_NODE) => unit()?.has_tile_node() as i64,
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_TILE_X) => unit()?.tile_xy().0,
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_TILE_Y) => unit()?.tile_xy().1,
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_HIT_POINTS) => unit()?.hit_points(),
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_MAX_HIT_POINTS) => unit()?.stats()?.max_hit_points(),
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_RESOURCE_TYPE) => unit()?.resource_type() as u32 as i64,
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_RESOURCE_AMOUNT) => unit()?.resource_amount(),
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_DISABLED) => {
            let disabled: bool = complex()?.complex_fields().mIsDisabled;
            disabled as i64
        }
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_BUILT) => complex()?.is_built() as i64,
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_TILE) => unit()?.tile().map_or(0, |t| t.handle() as i64),
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_CLASS_PTR) => class().map_or(0, |c| c.handle() as i64),
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_CONTAINER) => complex()?.container_handle() as i64,
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_TILE_HEIGHT) => {
            f[0] = unit()?.tile()?.height();
            0
        }
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_LOCATION) => {
            f[..2].copy_from_slice(&complex()?.location()[..2]);
            0
        }
        (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_POSITION) => {
            f[..3].copy_from_slice(&complex()?.location());
            0
        }
        // the unit classes (of the unit p): the getters' members
        (EE_SCREENS_GA_OP_CLASS, EE_SCREENS_GA_C_TYPE) => class()?.unit_type() as u32 as i32 as i64,
        (EE_SCREENS_GA_OP_CLASS, EE_SCREENS_GA_C_LAND_BUILDING) => {
            i64::from(ee_sim::units::cls_dispatch::is_land_building(class()?.category() as usize))
        }
        (EE_SCREENS_GA_OP_CLASS, EE_SCREENS_GA_C_CATEGORY) => class()?.category() as u32 as i64,
        (EE_SCREENS_GA_OP_CLASS, EE_SCREENS_GA_C_FAMILY) => class()?.family() as u32 as i64,
        (EE_SCREENS_GA_OP_CLASS, EE_SCREENS_GA_C_ANIMAL_ID) => {
            let id: i32 = class()?.unit_class().fields.mAnimalID;
            id as i64
        }
        (EE_SCREENS_GA_OP_CLASS, EE_SCREENS_GA_C_AIR_TRAFFIC) => {
            let kind: i32 = class()?.unit_class().fields.mAirTrafficType;
            kind as i64
        }
        (EE_SCREENS_GA_OP_CLASS, EE_SCREENS_GA_C_CAN_RALLY) => {
            let b: bool = class()?.unit_class().fields.mCanSetRallyPoint;
            b as i64
        }
        (EE_SCREENS_GA_OP_CLASS, EE_SCREENS_GA_C_TOWER) => {
            let b: bool = class()?.unit_class().fields.mIsTower;
            b as i64
        }
        (EE_SCREENS_GA_OP_CLASS, EE_SCREENS_GA_C_TREE) => class()?.tree() as i64,
        (EE_SCREENS_GA_OP_CLASS, EE_SCREENS_GA_C_MEDIC) => {
            let b: bool = class()?.unit_class().fields.mIsMedic;
            b as i64
        }
        (EE_SCREENS_GA_OP_CLASS, EE_SCREENS_GA_C_DROP_SITE) => i64::from(class()?.unit_class().fields.is_drop_site()),
        (EE_SCREENS_GA_OP_CLASS, EE_SCREENS_GA_C_TRANSPORT) => i64::from(class()?.unit_class().fields.is_transport()),
        (EE_SCREENS_GA_OP_CLASS, EE_SCREENS_GA_C_AIR_BASE) => i64::from(class()?.unit_class().fields.is_air_base()),
        _ if key == EE_SCREENS_GAH_K_CLASS_TILE_SIZE => {
            // SAFETY: the case's object is a live class
            { ClassView::from_world_handle(sim_world, p as u64) }?.tile_size()
        }
        // Resolve the player, group and member from the same arena. No
        // group operation below invokes a callback.
        (EE_SCREENS_GA_OP_GROUP, _) => {
            return (|arena: &ee_sim::World| {
                let player = world.current_player();
                let selected = group(player.map_or(0, |pl| pl.selected_group_handle() as usize));
                let active = || player.map(|pl| group(pl.active_group_handle() as usize));
                let index = i[1] as i32;
                Some(match field {
                    EE_SCREENS_GA_G_COUNT => i64::from(group_obj::len(arena, selected) as u32),
                    EE_SCREENS_GA_G_KIND_FLAGS => i64::from(group_obj::kind_flags_of(arena, selected as u64) as u32),
                    EE_SCREENS_GA_G_COUNT_KIND => {
                        i64::from(group_obj::count_units_of_kind(arena, selected, i64::from(index)))
                    }
                    EE_SCREENS_GA_G_UNIT => group_obj::unit_at(arena, selected, index as usize) as i64,
                    EE_SCREENS_GA_G_TYPE_COUNT => {
                        i64::from(group_obj::unit_type_count(arena, selected, i64::from(index)) as i32)
                    }
                    EE_SCREENS_GA_G_FIND_CATEGORY => {
                        group_obj::find_unit_of_category(arena, selected, i64::from(index)) as i64
                    }
                    EE_SCREENS_GA_G_FIND_FLAGS => group_obj::find_unit_with_flags(arena, selected, i[1] as u32) as i64,
                    EE_SCREENS_GA_G_CONTAINS => i64::from(group_obj::contains(arena, selected, p as u64)),
                    EE_SCREENS_GA_G_FOREST => i64::from(group_obj::flags(arena, selected)[4] != 0),
                    EE_SCREENS_GA_G_FIRST_ID => {
                        let first = group_obj::first_unit(arena, selected);
                        arena.units().get_by_handle(first).map_or(0, |unit| i64::from(unit.rts.mUnitID))
                    }
                    EE_SCREENS_GA_G_ACTIVE_COUNT => i64::from(group_obj::len(arena, active()?) as u32),
                    EE_SCREENS_GA_G_ACTIVE_UNIT => group_obj::unit_at(arena, active()?, index as usize) as i64,
                    _ if key == EE_SCREENS_GAH_G_BOUNDS => {
                        let mut bounds = [0.; 4];
                        group_obj::selected_bounds(arena, player.map_or(0, |pl| pl.handle()), &mut bounds);
                        f[..4].copy_from_slice(&bounds);
                        0
                    }
                    _ => return None,
                })
            })(sim_world);
        }
        // the current player
        (EE_SCREENS_GA_OP_PLAYER, EE_SCREENS_GA_P_PTR) => current().map_or(0, |pl| pl.handle() as i64),
        (EE_SCREENS_GA_OP_PLAYER, EE_SCREENS_GA_P_ID | EE_SCREENS_GA_P_CURRENT_ID) => current()?.id() as i64,
        (EE_SCREENS_GA_OP_PLAYER, EE_SCREENS_GA_P_ENEMY) => {
            // GetEnemy: mEnemies[i1] as a long
            let enemies: [u32; 17] = current()?.player().saved.mEnemies;
            *enemies.get(i[1] as u32 as usize)? as i32 as i64
        }
        // the tile p: IsVisibleTo(the current player); its unit at a given index
        (EE_SCREENS_GA_OP_TILE, EE_SCREENS_GA_T_VISIBLE) => {
            let pl = current()?;
            // SAFETY: the case's object is a live tile
            let tile = { TileView::from_world_handle(sim_world, p as u64) }?;
            (tile.visibility(pl.id() as usize) > 0 || pl.sees_all()) as i64
        }
        (EE_SCREENS_GA_OP_TILE, EE_SCREENS_GA_T_UNIT_AT) => {
            let index = i[1].max(0) as usize;
            TileView::from_world_handle(sim_world, p as u64)
                .and_then(|tile| tile.as_tile().units().get(index).copied())
                .unwrap_or_default() as i64
        }
        // the map: its presence, tile (i1, i2) (0 off the map), the tile p's height
        (EE_SCREENS_GA_OP_MAP, EE_SCREENS_GA_M_EXISTS) => world.map().is_some() as i64,
        (EE_SCREENS_GA_OP_MAP, EE_SCREENS_GA_M_TILE) => {
            let Some(tile) = world.map()?.tile(i[1] as u32 as i64, i[2] as u32 as i64) else { return Some(0) };
            f[0] = tile.height();
            1
        }
        (EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_NUM_PLAYERS) => world.num_players() as u32 as i64,
        (EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_LOADING_SAVED) => world.loading_saved_game() as i64,
        (EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_USER_PAUSED) => world.user_paused() as i64,
        (EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_PLAYER) => {
            let player = world.player(i[1] as usize);
            let me = current().map(|p| p.handle());
            i[..4].copy_from_slice(&migration_fields(player, me));
            0
        }
        _ if key == EE_SCREENS_GAH_N_ACTIVE_CLEAR => {
            ee_sim::units::group_obj::clear(
                &mut GameGroups::for_owner(screen.owner?),
                crate::gamecpp::message::group(world.player(i[1] as usize)?.active_group_handle() as usize),
                sim_world,
            );
            0
        }
        _ if key == EE_SCREENS_GAH_N_COPY_SELECTION => {
            let pl = current()?;
            group_obj::copy_selection(
                &mut GameGroups::for_owner(screen.owner?),
                group(pl.selected_group_handle() as usize),
                group(pl.active_group_handle() as usize),
                sim_world,
            );
            0
        }
        _ if key == EE_SCREENS_GAH_N_CURRENT_TICK => i64::from(world.physics()?.mCurrentTick),
        // mUserPaused = i1; a player's mSlot = i2, the current player's 0xfe (their records written in place)
        _ if key == EE_SCREENS_GAH_N_SET_USER_PAUSED => {
            crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mUserPaused = i[1] != 0);
            0
        }
        (EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_LAG_CLEAR) => {
            crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| r.mLagStatus = 0);
            0
        }
        (EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_SET_SLOT) => {
            let player = world.player(i[1] as usize)?;
            crate::gamecpp::records::with_player_mut(player.handle() as usize, |p| p.rts.mSlot = i[2] as u8, sim_world);
            0
        }
        _ if key == EE_SCREENS_GAH_N_SLOT_FE => {
            crate::gamecpp::records::with_player_mut(current()?.handle() as usize, |p| p.rts.mSlot = 0xfe, sim_world);
            0
        }
        // Recorded EE1 calls have no connected service in AoC.
        _ if matches!(key, EE_SCREENS_GAH_N_LOBBY | EE_SCREENS_GAH_N_LOBBY_CLEAR | EE_SCREENS_GAH_N_LOBBY_REJOIN) => 0,
        (EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_COMMS) => have!(gCommunications) as i64,
        _ if key == EE_SCREENS_GAH_N_CLEAR => {
            crate::gamecpp::session_objs::clear_communications();
            0
        }
        // the communications' state (the network engine's) and the client's and server's plain tails (only a LAN
        // game reaches these)
        (EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_IS_SERVER) => crate::gamecpp::net::global().is_server() as i64,
        (EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_CTS_PROCESSED) => {
            (comms().get(EeNetCommsField::CtsProcessed) > 0) as i64
        }
        _ if key == EE_SCREENS_GAH_N_CTS => comms().get(EeNetCommsField::CtsProcessed) as i64,
        (EE_SCREENS_GA_OP_EDITOR, EE_SCREENS_GA_E_PAUSED) => (comms().get(EeNetCommsField::IsGamePaused) != 0) as i64,
        _ if key == EE_SCREENS_GAH_N_LAST_TICK => {
            comms().set(EeNetCommsField::LastTickReceived, -2i32 as u32);
            0
        }
        _ if key == EE_SCREENS_GAH_N_MULTI_SESSION => {
            comms().set(EeNetCommsField::IsMultiplayerSession, 1);
            0
        }
        (EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_HAS_LEFT) => {
            crate::gamecpp::session_objs::with_client_tail(comms_ptr(), |c| c.mHasLeftGame) as i64
        }
        _ if key == EE_SCREENS_GAH_N_FAST_ID => {
            crate::gamecpp::session_objs::with_client_tail(comms_ptr(), |c| c.mFastSelectionID) as i64
        }
        _ if key == EE_SCREENS_GAH_N_CLIENT_MIGRATING => {
            crate::gamecpp::session_objs::with_client_tail(comms_ptr(), |c| c.mIsMigrating = true);
            0
        }
        _ if key == EE_SCREENS_GAH_N_SERVER_FAST_ID => {
            crate::gamecpp::session_objs::with_server_tail(comms_ptr(), |s| s.mFastSelectionID = i[1] as u8);
            0
        }
        _ if key == EE_SCREENS_GAH_N_SERVER_MIGRATING => {
            crate::gamecpp::session_objs::with_server_tail(comms_ptr(), |s| s.mIsMigrating = true);
            0
        }
        // the edge scroll's speed (the preferences' settings record: GetSideScrollSpeed)
        (EE_SCREENS_GA_OP_SCROLL, EE_SCREENS_GA_S_SPEED) => {
            f[0] = crate::gamecpp::global_objects::with_settings(|prefs| prefs.mSideScrollSpeed);
            0
        }
        // The world's unit i0, references and releases.
        _ if key == EE_SCREENS_GA_OP_WORLD_UNIT => {
            crate::gamecpp::gameops_direct::world_unit(0, &[i[0] as u32 as i64], &[], sim_world)
        }
        _ if key == EE_SCREENS_GA_OP_UNIT_REFERENCE => {
            crate::gamecpp::unit_reference(screen.action_owner(), p, sim_world);
            0
        }
        _ if key == EE_SCREENS_GA_OP_UNIT_RELEASE => {
            crate::gamecpp::unit_dereference(screen.action_owner(), p, sim_world);
            0
        }
        // the network's and the editor's statements the game's cases already make word for word
        _ if key == EE_SCREENS_GAH_N_DELETE => h(O::EntryDeleteCommunicationsKeep, 0, &[]),
        _ if key == EE_SCREENS_GAH_N_NEW_CLIENT => {
            crate::gamecpp::entry_new_client(screen.action_owner());
            0
        }
        _ if key == EE_SCREENS_GAH_N_OPT_LOCK => {
            crate::gamecpp::entry_options_write_lock(true, &sim_world.shared);
            0
        }
        _ if key == EE_SCREENS_GAH_N_OPT_UNLOCK => {
            crate::gamecpp::entry_options_write_lock(false, &sim_world.shared);
            0
        }
        (EE_SCREENS_GA_OP_EDITOR, EE_SCREENS_GA_E_JIT) => {
            crate::gamecpp::msg_direct::ui_update_jit();
            0
        }
        (EE_SCREENS_GA_OP_EDITOR, EE_SCREENS_GA_E_CLOSE_FORM) => {
            crate::gamecpp::msg_direct::ui_close_form();
            0
        }
        (EE_SCREENS_GA_OP_EDITOR, EE_SCREENS_GA_E_SAVE_ERROR) => {
            crate::gamecpp::msg_direct::ui_show_load_save_error();
            0
        }
        _ if key == EE_SCREENS_GAH_E_MASTER => {
            f[0] = crate::gamecpp::persist_save::volume(false);
            0
        }
        _ if key == EE_SCREENS_GAH_E_MUSIC => {
            f[0] = crate::gamecpp::persist_save::volume(true);
            0
        }
        _ if key == EE_SCREENS_GAH_E_SET_MASTER => crate::gamecpp::persist_save::set_volume(false, f[0]),
        _ if key == EE_SCREENS_GAH_E_SET_MUSIC => crate::gamecpp::persist_save::set_volume(true, f[0]),
        _ => return None,
    })
}

/// The current player's technologies (the tree is Rust's: tech_tree objects.rs): `gUnitClassTable[the node i1's
/// mData->mUnitClass]`, the node i1's `Contains(i2)`. None for the other keys.
fn tech(key: u32, i: &[i64; 8], sim_world: &ee_sim::World) -> Option<i64> {
    use crate::commands::game_actions::{EE_SCREENS_GA_K_NODE_CONTAINS, EE_SCREENS_GA_OP_TECH};
    use crate::commands::game_actions_host::EE_SCREENS_GAH_K_CLASS;
    if key != EE_SCREENS_GAH_K_CLASS && key != (EE_SCREENS_GA_OP_TECH << 8 | EE_SCREENS_GA_K_NODE_CONTAINS as u32) {
        return None;
    }
    let player = ee_sim::world::WorldView::from_world(sim_world)?.current_player()?;
    let tree = player.player().objects.mTechnologies.expect("a live tech tree");
    Some((|world: &ee_sim::World| {
        let node = world.tech().tree_get(tree, i[1] as i32).expect("the tree's tech node");
        let data = world.tech().node_data(node).expect("a loaded tech node's data");
        if key == EE_SCREENS_GAH_K_CLASS {
            return usize::try_from(data.fields.mUnitClass)
                .ok()
                .and_then(ee_sim::units::rec::ClassRef::at)
                .and_then(|key| key.resolve(world))
                .map_or(0, |class| class.as_handle() as i64);
        }
        i64::from(data.contains_class(i[2] as i32))
    })(sim_world))
}

fn minimap_matrix() -> [f32; 6] {
    let m = crate::gamecpp::global_objects::minimap_transformation().m;
    [m[0][0], m[0][1], m[0][3], m[1][0], m[1][1], m[1][3]]
}

impl GaHost for CommandContext<'_> {
    fn change_view(&mut self, command: ViewCommand, world: &mut ee_sim::World) {
        use super::game_actions_host::{follow_steps, FollowStep};
        match command {
            ViewCommand::SetLocation([x, y, z]) => {
                let at = ee_base::math::types::Ge3DPoint::new(x, y, z);
                self.action_camera(world).set_location(at, false, true, world);
            }
            ViewCommand::PreserveZoom => {
                let zoom = self.action_session().camera.zoom();
                self.action_camera(world).set_zoom(zoom, world);
            }
            ViewCommand::MarkChanged => self.action_camera(world).set_changed(),
            ViewCommand::Follow(unit) => {
                for step in follow_steps(unit) {
                    match step {
                        FollowStep::SetZoom(zoom) => self.action_camera(world).set_zoom(zoom, world),
                        FollowStep::SetMode(mode) => self.action_camera(world).set_mode(mode, world),
                        FollowStep::Focus(unit) => {
                            let target = crate::gamecpp::records::complex_of(unit.get(), world);
                            self.action_camera(world).focus_unit(target, world);
                        }
                        FollowStep::MarkChanged => self.action_camera(world).set_changed(),
                        FollowStep::Update(dt) => {
                            crate::gamecpp::camera_host::update(self.action_owner(), self.action_session(), dt, world);
                        }
                    }
                }
            }
            ViewCommand::Scroll { dx, dy } => self.action_camera(world).scroll(dx, dy, world),
            ViewCommand::StopFollowing => self.action_session().camera.set_following(false),
            ViewCommand::RefreshMinimap => {
                crate::gamecpp::minimap::ee_gamecpp_minimap_refresh(world);
            }
        }
    }

    fn camera_zoom(&mut self, _: &mut ee_sim::World) -> f32 {
        self.action_session().camera.zoom()
    }

    fn minimap_point(&mut self, action: &mut EeScreensGaFields, _: &mut ee_sim::World) -> (f32, f32) {
        let p = action.data.point;
        let [x, y] = crate::hud::mini_map::apply(&minimap_matrix(), [p.x, p.y]);
        (x, y)
    }

    fn select_units(
        &mut self,
        _: &mut EeScreensGaFields,
        rect: ee_base::math::types::GeRectangle,
        ty: i32,
        kind: u8,
        sim_world: &mut ee_sim::World,
    ) -> usize {
        crate::gamecpp::msg_objs::ee_gamecpp_msg_select_units(self.action_owner(), rect, ty, kind, sim_world)
    }

    fn op(
        &mut self,
        op: u32,
        r: &mut EeScreensGaFields,
        p: usize,
        i: &mut [i64; 8],
        f: &mut [f32; 8],
        sim_world: &mut ee_sim::World,
    ) -> i64 {
        ee_screens_gah_run(self, op, r, p, i, f, sim_world)
    }
    fn record(&mut self, kind: u32, values: &[EeScreensGaValue]) -> usize {
        crate::gamecpp::mrecord::action_record(kind, values)
    }
    fn editor_call(&mut self, call: GaEditorCall, sim_world: &mut ee_sim::World) -> i64 {
        use crate::editor::editor_actions_ffi as sea;
        use crate::editor::editor_whole_ffi as sew;
        match call {
            GaEditorCall::Click(message) => {
                sea::ee_screens_seu_click(self.action_owner(), message as *mut c_void, sim_world)
            }
            GaEditorCall::ClickExecute { rotating } => {
                return sea::ee_screens_seu_click_execute(self.action_owner(), rotating, sim_world) as i64
            }
            GaEditorCall::Lasso(message) => {
                sea::ee_screens_seu_lasso_message(self.action_owner(), message as *mut c_void, sim_world)
            }
            GaEditorCall::LassoInRectangle { action, rectangle } => {
                sea::ee_screens_seu_lasso_in_rectangle(self.action_owner(), action, rectangle, sim_world)
            }
            GaEditorCall::PaintRun(paint) => {
                sea::ee_screens_sea_paint_run(self.action_owner(), &paint, &self.action_session().camera, sim_world)
            }
            GaEditorCall::PaintSetArea(paint, [l, t, r, b]) => {
                return i64::from(sea::ee_screens_sea_paint_set_area(&paint, l, t, r, b, sim_world))
            }
            GaEditorCall::PaintFree(paint) => sea::ee_screens_sea_paint_free(&paint),
            GaEditorCall::WholeRun(action) => {
                sew::ee_screens_sew_run(&action, self.owner.expect("editor action world"), sim_world)
            }
            GaEditorCall::WholeFree(action) => sew::ee_screens_sew_free(&action, sim_world),
            GaEditorCall::DeleteFile(file) => file.free(),
            GaEditorCall::UndoRedo(undo) => {
                use crate::commands::runtime as actions;
                return (if undo {
                    actions::undo(sim_world)
                } else {
                    actions::redo(self.action_owner(), self.action_session(), sim_world)
                }) as i64;
            }
        }
        0
    }
}

fn dispatch_queued(
    owner: &'static crate::sim_world::WorldCell,
    scope: crate::sim_world::WorldScope,
    session: &SharedWorld,
    run: impl FnOnce(&mut CommandContext<'_>),
) {
    {
        let mut h = CommandContext::new(&scope);
        h.owner = Some(owner);
        h.queued_session = Some(session);
        run(&mut h);
    }
}

/// The minimap matrix belongs to the current world. Sample it when processing the queue.
pub(crate) fn run_minimap(
    owner: &'static crate::sim_world::WorldCell,
    action: crate::commands::queue::MinimapAction,
    session: &SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    let matrix = minimap_matrix();
    dispatch_queued(owner, crate::sim_world::WorldScope::outputs(sim_world), session, |h| {
        Ga::hud_minimap(h, action, matrix, sim_world)
    });
}

/// The constructor's members (the record value-initialised): its kind set, then the kind's defaults.
pub fn init(r: &mut EeScreensGaFields, kind: crate::commands::game_actions::ActionKind) {
    r.mKind = kind;
    Ga::new(r, &mut CommandContext::new(&crate::sim_world::WorldScope::empty())).init()
}

/// The destructor's releases.
pub fn free(r: &mut EeScreensGaFields, sim_world: &mut ee_sim::World) {
    dispatch(r.data.upgrade_owner.as_ref().map(|o| o.0), crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).free(sim_world)
    })
}

/// `Virtual4`.
pub fn run(
    owner: &'static crate::sim_world::WorldCell,
    r: &mut EeScreensGaFields,
    session: &SharedWorld,
    sim_world: &mut ee_sim::World,
) {
    dispatch_queued(owner, crate::sim_world::WorldScope::outputs(sim_world), session, |h| Ga::new(r, h).run(sim_world))
}

/// The mouse click's `Execute`.
#[allow(clippy::too_many_arguments)]
pub fn click_execute(
    owner: &'static crate::sim_world::WorldCell,
    r: &mut EeScreensGaFields,
    x: f32,
    y: f32,
    mv: bool,
    modifiers: u32,
    rotating: bool,
    facing: f32,
    force: bool,
    sim_world: &mut ee_sim::World,
) {
    dispatch(Some(owner), crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).click_execute(x, y, mv, modifiers, rotating, facing, force, sim_world)
    })
}

/// The mouse click's `SelectAtMouse`.
pub fn select_at_mouse(
    owner: &'static crate::sim_world::WorldCell,
    r: &mut EeScreensGaFields,
    modifiers: u32,
    sim_world: &mut ee_sim::World,
) {
    dispatch(Some(owner), crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).select_at_mouse(modifiers, sim_world)
    })
}

/// Select units in a rectangle. The selection message copies the bounds during this call.
pub fn select_units(
    owner: &'static crate::sim_world::WorldCell,
    r: &mut EeScreensGaFields,
    rect: &ee_base::math::types::GeRectangle,
    flags: i32,
    unit_type: Option<u32>,
    patrol_group: i32,
    sim_world: &mut ee_sim::World,
) {
    dispatch(Some(owner), crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).lasso_select(*rect, flags, unit_type, patrol_group, sim_world)
    })
}

/// The build's `BuildGate`.
pub fn build_gate(
    owner: &'static crate::sim_world::WorldCell,
    r: &mut EeScreensGaFields,
    x: f32,
    y: f32,
    side: i32,
    sim_world: &mut ee_sim::World,
) {
    dispatch(Some(owner), crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).build_gate(x, y, side, sim_world)
    })
}

/// The build's `BuildWall`.
pub fn build_wall(
    owner: &'static crate::sim_world::WorldCell,
    r: &mut EeScreensGaFields,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    sim_world: &mut ee_sim::World,
) {
    dispatch(Some(owner), crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).build_wall(x0, y0, x1, y1, sim_world)
    })
}

/// The camera's `SetLocation`.
pub fn set_location(r: &mut EeScreensGaFields, x: i32, y: i32, sim_world: &mut ee_sim::World) {
    dispatch(None, crate::sim_world::WorldScope::outputs(sim_world), |h| Ga::new(r, h).set_location(x, y, sim_world))
}

/// Resolve the selection by id at dispatch. An expired unit is a no-op.
pub(crate) fn set_camera_unit(r: &mut EeScreensGaFields, id: u32, sim_world: &mut ee_sim::World) {
    dispatch(None, crate::sim_world::WorldScope::outputs(sim_world), |h| {
        let unit = ee_sim::units::ffi::UnitLookup::Live.resolve_in(sim_world, id);
        Ga::new(r, h).set_unit(unit, sim_world)
    })
}

/// The edge scroll's `Update`.
pub fn scroll_update(r: &mut EeScreensGaFields, x: f32, y: f32, sim_world: &mut ee_sim::World) -> bool {
    dispatch(None, crate::sim_world::WorldScope::outputs(sim_world), |h| Ga::new(r, h).scroll_update((x, y), sim_world))
}

/// Apply the editor selection tool to the borrowed rectangle.
pub fn select_in_rectangle(
    owner: &'static crate::sim_world::WorldCell,
    r: &mut EeScreensGaFields,
    rect: &ee_base::math::types::GeRectangle,
    sim_world: &mut ee_sim::World,
) {
    dispatch(Some(owner), crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).select_in_rectangle(*rect, sim_world)
    })
}

/// The editor paint's `SetArea` (left, top, right, bottom, in tiles): whether it queued the area.
pub fn paint_set_area(
    r: &mut EeScreensGaFields,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    sim_world: &mut ee_sim::World,
) -> bool {
    dispatch(None, crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).paint_set_area([left, top, right, bottom], sim_world)
    })
}

/// The improvement's constructor: the improvement, raise (else lower) and in-game (else the scenario editor's)
/// flags set, the unit (an `EEUnit*`) referenced and held, the action posted.
///
pub(crate) fn upgrade_begin(
    owner: &'static crate::sim_world::WorldCell,
    r: &mut EeScreensGaFields,
    unit: usize,
    improvement: i32,
    raise: bool,
    in_game: bool,
    sim_world: &mut ee_sim::World,
) {
    r.data.upgrade_owner = Some(crate::gamecpp::game_actions_cpp_host::UpgradeOwner(owner));
    r.mImprovement = improvement;
    r.mRaise = raise;
    r.mIsInGame = in_game;
    dispatch(Some(owner), crate::sim_world::WorldScope::outputs(sim_world), |h| {
        Ga::new(r, h).upgrade_begin(unit, sim_world)
    })
}

/// Additional `ee_screenscpp_ga` cases answered directly in Rust (sim round 2).
#[cfg(not(test))]
#[allow(clippy::unnecessary_cast)]
fn direct_case(
    screen: &CommandContext<'_>,
    key: u32,
    r: &EeScreensGaFields,
    p: usize,
    i: &mut [i64; 8],
    f: &mut [f32; 8],
    sim_world: &mut ee_sim::World,
) -> Option<i64> {
    use crate::commands::game_actions::*;
    use crate::commands::game_actions_host::*;
    use crate::gamecpp::calamity_objects as cal;
    use crate::gamecpp::globals::get;
    use crate::gamecpp::records::rts;

    let (op, field) = (key >> 8, (key & 0xff) as i64);
    let terrain = || crate::gamecpp::map::terrain_in(sim_world);
    let cur_pl = || screen.live.and_then(|w| w.current_player()).map_or(0, |p| p.handle());
    Some(match key {
        EE_SCREENS_GA_OP_MOUSE => {
            let position = crate::gamecpp::msg_direct::mouse_position();
            f[..2].copy_from_slice(&[position.x, position.y]);
            0
        }
        EE_SCREENS_GAH_FS_CALL => {
            let first = sys::first_selected_unit(screen.owner?, sim_world);
            if let Some(first) = first {
                i[1] = first as i64;
            }
            i64::from(first.is_some())
        }
        EE_SCREENS_GAH_M_PLANE => {
            let ee_base::math::types::Ge3DPlane { point, normal } = terrain().planes()[i[1] as usize];
            f[..6].copy_from_slice(&[point.x, point.y, point.z, normal.x, normal.y, normal.z]);
            0
        }
        EE_SCREENS_GAH_A_SCREEN_TO_WORLD => {
            let dst = crate::gamecpp::world::screen_to_world(&crate::gamecpp::rast::game_viewport(), [f[0], f[1]]);
            f[3..6].copy_from_slice(&dst);
            0
        }
        EE_SCREENS_GAH_A_TRANSFORM => {
            let pt = ee_base::math::types::Ge3DPoint { x: f[3], y: f[4], z: f[5] };
            let out = screen.live?.rts().get().mTransformation.apply_point(pt);
            f[0] = out.x;
            f[1] = out.y;
            f[2] = out.z;
            0
        }
        EE_SCREENS_GAH_N_POST_PAUSE => {
            crate::ui_runtime::ui_objects::UiSignal::PauseInformation(i[1] != 0).post();
            0
        }
        EE_SCREENS_GAH_N_SLEEP => {
            ee_base::plat_core::time::sleep(i[1] as u32);
            0
        }
        EE_SCREENS_GAH_N_RUN_OWED => {
            crate::physics::ee_physics_run_owed_ticks(get!(gPhysics));
            0
        }
        EE_SCREENS_GAH_N_RESET_FAST => {
            sys::ee_gamecpp_client_reset_fast(get!(gCommunications) as usize);
            0
        }
        EE_SCREENS_GAH_N_CLEAR_SERVER_MESSAGES => {
            crate::physics::ee_physics_clear_server_messages(get!(gPhysics));
            0
        }
        EE_SCREENS_GAH_N_WAIT_TIMED_OUT => {
            sys::reconnect_wait_timed_out(get!(gCommunications) as usize, sim_world);
            0
        }
        _ => match (op, field) {
            (EE_SCREENS_GA_OP_UNIT, EE_SCREENS_GA_U_HANDLE) => crate::rts::units::unit_handle_id(rts(p)) as i64,
            (
                EE_SCREENS_GA_OP_UNIT,
                EE_SCREENS_GA_U_ANIMAL_ON_MAP | EE_SCREENS_GA_U_FOOTPRINT_VISIBLE | EE_SCREENS_GA_U_RESOLVE,
            ) => screen.owner.map_or(0, |_owner| {
                let player = (field == EE_SCREENS_GA_U_FOOTPRINT_VISIBLE).then(cur_pl);
                {
                    let world = &*sim_world;
                    if let Some(player) = player {
                        i64::from(ee_sim::units::uu_ffi::footprint_visible_in(world, p as u64, player))
                    } else if field == EE_SCREENS_GA_U_RESOLVE {
                        ee_sim::units::ffi::UnitLookup::Live.resolve_in(world, i[2] as u32) as i64
                    } else {
                        i64::from(ee_sim::cp::herd_world::game::is_animal_on_map_in(world, p as u64, i[1] != 0))
                    }
                }
            }),
            (EE_SCREENS_GA_OP_CLASS, EE_SCREENS_GA_C_TARGETABLE) => i64::from(
                screen
                    .owner
                    .and_then(|_owner| {
                        crate::gamecpp::records::try_with_unit_class_in(
                            p,
                            ee_sim::units::uu_reads::targetable_class,
                            sim_world,
                        )
                    })
                    .unwrap_or(false),
            ),
            (EE_SCREENS_GA_OP_MAP, EE_SCREENS_GA_M_VALID_TILE) => {
                terrain().is_valid_tile(i[1] as i32 as u32, i[2] as i32 as u32) as i64
            }
            (EE_SCREENS_GA_OP_MAP, EE_SCREENS_GA_M_MESH_Z) => {
                f[0] = terrain().mesh_z(f[0], f[1]);
                0
            }
            (EE_SCREENS_GA_OP_TECH, EE_SCREENS_GA_K_CAN_PRODUCE) => ee_sim::units::player_kind::can_produce(
                screen.action_owner(),
                cur_pl(),
                (i[1] as i32, 0x20, 1),
                true,
                3,
                None,
                sim_world,
            ) as i64,
            (EE_SCREENS_GA_OP_CALAMITY, EE_SCREENS_GA_A_DEFAULT_TARGET) => {
                cal::ee_gamecpp_calamity_class_default_target(screen.action_owner(), p as *mut c_void, sim_world) as i64
            }
            (EE_SCREENS_GA_OP_CALAMITY, EE_SCREENS_GA_A_ORDER_AT_CURSOR) => {
                let pt = ee_base::math::types::Ge2DPoint { x: f[0], y: f[1] };
                let owner = screen.action_owner();
                let owned_session;
                let session = match screen.queued_session {
                    Some(session) => session,
                    None => {
                        owned_session = owner.shared();
                        &owned_session
                    }
                };
                sys::order_at_cursor(owner, session, &pt, i[1] as usize, sim_world);
                0
            }
            (EE_SCREENS_GA_OP_CALAMITY, EE_SCREENS_GA_A_CAN_CAST) => {
                let pt = [f[0], f[1], f[2]];
                use crate::gamecpp::records::{read_unit_in, UnitKey};
                use ee_sim::tech::calamity_cast_world::Cast;
                let result = screen.owner.and_then(|_owner| {
                    read_unit_in(
                        UnitKey::Handle(i[1] as usize),
                        |world, caster| {
                            let cast = Cast::prepare(world, [p as u64, caster.as_handle(), i[5] as u64])?;
                            Some(cast.check(&pt, [i[2] as u32, i[3] as u32], i[4] != 0))
                        },
                        sim_world,
                    )
                });
                i64::from(result.unwrap_or(1))
            }
            (EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_POP) => {
                if !crate::iced_ui::nav_pop(sim_world) {
                    crate::ui_runtime::world_stack::pop(sim_world);
                }
                0
            }
            (EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_BOOT_PLAYER) => {
                sys::boot(get!(gCommunications) as usize, r.mPlayer as i64, r.mB0D, r.mIsExiting);
                0
            }
            // The retired EE1 WonNet dispatcher in AoC always returned zero.
            (EE_SCREENS_GA_OP_NET, EE_SCREENS_GA_N_FIREWALL) => 0,
            (EE_SCREENS_GA_OP_EDITOR, EE_SCREENS_GA_E_SOUND) => {
                let sid = if i[1] == 1 {
                    ee_sim::game_ids::EESoundID::kSoundButton1 as u32
                } else {
                    ee_sim::game_ids::EESoundID::kSoundButton2 as u32
                };
                let snd = crate::preload_media::sound_get(sid);
                let sample = crate::preload_media::sound_sample_id(snd);
                if let Some(m) = crate::gamecpp::globals::sound_manager() {
                    m.play(sample as u32, 1.0, 0.0, 1.0, false);
                }
                0
            }
            _ => return None,
        },
    })
}
