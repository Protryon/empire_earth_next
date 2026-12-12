//! `extern "C"` for the scenario editor's player tab whole in Rust (`editor_players.rs`): the object
//! `EESEPlayerScreen` holds, made, called and freed by it. The host is `ee_screenscpp_sepl`
//! (`Scenario Editor/EESERBUnitTypes.cpp`).

use core::ffi::c_void;

use crate::screens::editor_players::{Players, SeplHost};

struct Host;

fn civ_step(op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> i32 {
    use crate::screens::{editor_more_direct, editor_sefmx_direct, editor_seunx_direct};
    editor_sefmx_direct::sepx(op, p, i)
        .or_else(|| editor_seunx_direct::sepx(op, p, i, f))
        .or_else(|| editor_more_direct::sepx(op, p, i))
        .unwrap_or_default()
}

impl SeplHost for Host {
    fn civilizations(&mut self) -> crate::screens::editor_players::civs::Catalog {
        crate::screens::editor_seplx::civ_catalog(&mut civ_step)
    }

    fn civilization(&mut self, player: u32) -> Vec<u8> {
        let mut file = Vec::new();
        crate::screens::editor_world::host(
            crate::screens::editor_players::EE_SCREENS_SEPL_OP_CIV_SELECT,
            &mut [player as i32, 0, 0, 0],
            &mut [0.0; 4],
            |_, _| {
                file = crate::screens::editor_seplx::civ_file(&mut civ_step, player as i32);
                0
            },
        );
        file
    }

    fn apply_civilization(&mut self, player: u32, file: Option<&[u8]>) -> bool {
        crate::screens::editor_world::host(
            crate::screens::editor_players::EE_SCREENS_SEPL_OP_CIV_APPLY,
            &mut [player as i32, 0, 0, 0],
            &mut [0.0; 4],
            |_, _| i32::from(crate::screens::editor_seplx::civ_apply(&mut civ_step, player as i32, file)),
        ) != 0
    }

    fn technology_lists(
        &mut self,
        request: crate::screens::editor_players::tech::Request,
    ) -> crate::screens::editor_players::tech::Lists {
        request.run()
    }

    fn player_changed(&mut self) {
        crate::screens::editor_form_ffi::player_changed();
    }

    fn player_name(&mut self, player: u32) -> Vec<u8> {
        let mut name = Vec::new();
        crate::screens::editor_world::host(
            crate::screens::editor_players::EE_SCREENS_SEPL_OP_NAME_TO_EDIT,
            &mut [player as i32, 0, 0, 0],
            &mut [0.0; 4],
            |_, _| {
                let player = crate::gamecpp::records::g_player(player as usize);
                name = ee_sim::units::player_objects::player_name(player as u64);
                0
            },
        );
        name
    }

    fn set_player_name(&mut self, player: u32, name: &[u8]) {
        crate::screens::editor_world::host(
            crate::screens::editor_players::EE_SCREENS_SEPL_OP_NAME_FROM_EDIT,
            &mut [player as i32, 0, 0, 0],
            &mut [0.0; 4],
            |_, _| {
                let player = crate::gamecpp::records::g_player(player as usize);
                ee_sim::units::player_objects::set_player_name(player as u64, name);
                0
            },
        );
    }

    fn diplomacy_name(&mut self, player: u32) -> String {
        let mut name = String::new();
        crate::screens::editor_world::host(
            crate::screens::editor_players::EE_SCREENS_SEPL_OP_DIPLOMACY_NAME,
            &mut [player as i32, 0, 0, 0],
            &mut [0.0; 4],
            |_, _| {
                let player = crate::gamecpp::records::g_player(player as usize);
                name = String::from_utf8_lossy(&ee_sim::units::player_objects::player_name(player as u64)).into_owned();
                0
            },
        );
        name
    }

    fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> i32 {
        let p = p.map(|x| x as *mut c_void);
        unsafe {
            crate::screens::editor_world::host(op, i, f, |i, f| {
                crate::screens::editor_direct::sepl(op, p.as_ptr(), i, f)
            })
        }
    }
}

/// The player tab (opaque to C++).
pub struct EeScreensSePlayers(Players);

/// `Leave`, `Load`, `Enter`, `Store`, `Refresh`, `SetPlayerCount(a)`, `SelectPage(a)`, `FillTechLists`,
/// `RebuildTechLists`, `CopyFirstPlayerToAll`, `GetPlayerCount` (answered), `MarkPlayerChanged(a, b)`.
pub const EE_SCREENS_SEPL_LEAVE: u32 = 1;
pub const EE_SCREENS_SEPL_LOAD: u32 = 2;
pub const EE_SCREENS_SEPL_ENTER: u32 = 3;
pub const EE_SCREENS_SEPL_STORE: u32 = 4;
pub const EE_SCREENS_SEPL_REFRESH: u32 = 5;
pub const EE_SCREENS_SEPL_SET_PLAYER_COUNT: u32 = 6;
pub const EE_SCREENS_SEPL_SELECT_PAGE: u32 = 7;
pub const EE_SCREENS_SEPL_FILL_TECH_LISTS: u32 = 8;
pub const EE_SCREENS_SEPL_REBUILD_TECH_LISTS: u32 = 9;
pub const EE_SCREENS_SEPL_COPY_FIRST_TO_ALL: u32 = 10;
pub const EE_SCREENS_SEPL_PLAYER_COUNT: u32 = 11;
pub const EE_SCREENS_SEPL_MARK_CHANGED: u32 = 12;

/// Reserve the player tab's logical slots on the editor form.
/// Freed by `ee_screens_sepl_free`.
///
/// # Safety
/// `index` points at the form's next control index.
pub unsafe fn ee_screens_sepl_new(form: *mut c_void, index: *mut u32) -> *mut EeScreensSePlayers {
    let mut next = unsafe { *index };
    let players = Players::new(
        &mut Host,
        form as usize,
        &mut next,
        crate::screens::editor_form_ffi::building_model(form as usize),
    );
    unsafe { *index = next };
    Box::into_raw(Box::new(EeScreensSePlayers(players)))
}

/// Release the tab's model reference.
///
/// # Safety
/// `screen` comes from `ee_screens_sepl_new` (or is NULL) and is not used again.
pub unsafe fn ee_screens_sepl_free(screen: *mut EeScreensSePlayers) {
    if screen.is_null() {
        return;
    }
    drop(unsafe { Box::from_raw(screen) });
}

/// One of the tab's members (`EE_SCREENS_SEPL_LEAVE` ...) with its arguments; `GetPlayerCount`'s answer.
///
/// # Safety
/// `screen` comes from `ee_screens_sepl_new` (or is NULL).
pub unsafe fn ee_screens_sepl_call(screen: *const EeScreensSePlayers, what: u32, a: u32, b: u32) -> u32 {
    if screen.is_null() {
        return 0;
    }
    // Keep a shared borrow across host callbacks.
    let p = unsafe { &(*screen).0 };
    let h = &mut Host;
    match what {
        EE_SCREENS_SEPL_LEAVE => p.leave(h),
        EE_SCREENS_SEPL_LOAD => p.load(h),
        EE_SCREENS_SEPL_ENTER => p.enter(h),
        EE_SCREENS_SEPL_STORE => p.store(h),
        EE_SCREENS_SEPL_REFRESH => p.refresh(h),
        EE_SCREENS_SEPL_SET_PLAYER_COUNT => p.choose_count(h, a),
        EE_SCREENS_SEPL_SELECT_PAGE => {
            if let Some(&page) = crate::screens::editor_players::PlayerPage::ALL.get(a as usize) {
                p.select_page(h, page);
            }
        }
        EE_SCREENS_SEPL_FILL_TECH_LISTS => p.fill_tech_lists(h),
        EE_SCREENS_SEPL_REBUILD_TECH_LISTS => p.rebuild_tech_lists(h),
        EE_SCREENS_SEPL_COPY_FIRST_TO_ALL => p.copy_first_to_all(h),
        EE_SCREENS_SEPL_PLAYER_COUNT => return p.player_count(),
        EE_SCREENS_SEPL_MARK_CHANGED => p.mark_changed(a, b != 0),
        _ => {}
    }
    0
}
