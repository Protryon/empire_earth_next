//! `EEPlayer` as a Rust allocation (player/tech round 12): a player is a `PlayerHead` (a computer player a
//! `ComputerPlayerHead`) Rust allocates zeroed, its records made as the C++ constructors made them (the strings, the
//! civilization, the statistics, the event list), then the original constructor's body (`RTSPlayer::Reset`, the name
//! and id, `ee_units_player_body` construct). There is no C++ constructor or destructor: [`delete`] runs the
//! destructor's body and the members' in reverse, then frees the memory. Was EEPlayer.cpp's `NewHuman`,
//! `NewComputer`, `Delete` and the constructors of `EEPlayer`, `EECivilization`, `EEPlayerStatistics` and
//! `EEPPlayerEventList`.

use super::P;

/// The kind a new player is made as (`EEPlayer::NewHuman` / `NewComputer`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NewKind {
    Human,
    Computer,
}

#[cfg(not(test))]
mod game {
    use super::{NewKind, P};
    use ee_base::ustring::{ee_ustring_delete, ee_ustring_new, ee_uwstring_assign, ee_uwstring_assign_text};
    use ee_base::ustring::{ee_uwstring_delete, ee_uwstring_new, EeUWideString};
    use ee_sim::units::player_events::EeUnitsPlayerEventList;
    use ee_sim::units::player_kind::{EeUnitsPlayerKind, EeUnitsPlayerKindTag};
    use ee_sim::units::player_objects::{civilization_of, names_of, objects_of, statistics_of};
    use ee_sim::world::heads::{ComputerPlayerHead, PlayerHead};
    use std::alloc::Layout;
    use std::ffi::c_void;

    #[allow(improper_ctypes)] // (the event list's events: opaque to the C++)
    extern "C" {
        // EEPlayer.cpp: the player's C++ host (ee_units_player_set_host's) and the event list's
        fn ee_plcpp_host(player: *mut c_void, op: i32, io: *mut ee_sim::units::player::EeUnitsPlayerIo) -> i64;
        fn ee_plcpp_events_host(
            list: *mut EeUnitsPlayerEventList,
            player: *mut c_void,
            op: i32,
            event: *const ee_sim::units::player_events::EeUnitsPlayerEvent,
        ) -> i32;
    }

    fn layout(kind: NewKind) -> Layout {
        match kind {
            NewKind::Human => Layout::new::<PlayerHead>(),
            NewKind::Computer => Layout::new::<ComputerPlayerHead>(),
        }
    }

    fn kind_of(p: P) -> *mut EeUnitsPlayerKind {
        p as *mut EeUnitsPlayerKind
    }

    fn events_of(p: P) -> *mut EeUnitsPlayerEventList {
        (p + std::mem::offset_of!(PlayerHead, events)) as *mut EeUnitsPlayerEventList
    }

    /// A new player: `name` (a `UWideString*`, 0 for the unnamed constructor) and `id`.
    pub fn new(kind: NewKind, name: P, id: u32) -> P {
        let l = layout(kind);
        // SAFETY: a non-zero size
        let p = unsafe { std::alloc::alloc_zeroed(l) } as P;
        if p == 0 {
            std::alloc::handle_alloc_error(l);
        }
        let pu = p as u64;
        // SAFETY: the fresh, zeroed block of a player's layout: the members' constructors in declaration order
        unsafe {
            // the pointer members null, the colours' GEColor() white (EeUnitsPlayerObjects() as the constructors had it)
            objects_of(pu).write(Default::default());
            let n = names_of(pu);
            (*n).mName.rec = ee_uwstring_new();
            (*n).mCivilizationFile.rec = ee_ustring_new();
            (*n).mHumanName.rec = ee_uwstring_new();
            let civ = civilization_of(pu);
            (*civ).mName.rec = ee_uwstring_new();
            crate::civilization::ee_gamecpp_civ_init(civ.cast());
            let st = statistics_of(pu);
            (*st).mStats = ee_sim::units::player_stats::ee_units_stats_new();
            (*st).mName.rec = ee_uwstring_new();
            ee_sim::units::player_events::ee_units_events_init(events_of(p), ee_plcpp_events_host);
            // the constructor's body
            ee_sim::units::player::ee_units_player_set_host(ee_plcpp_host);
            crate::rts::units::ffi::ee_rts_player_reset(p as *mut c_void);
            if name != 0 {
                ee_uwstring_assign((*n).mName.rec, *(name as *const *const EeUWideString));
                let rts = ee_sim::world::player_fields::rts_of(pu);
                (*rts).mPlayerID = id as _;
                (*rts).mSaveVisMap = id != 0;
            }
            ee_sim::units::player_body::game::ee_units_player_body(
                p as *mut c_void,
                ee_sim::units::player_body::EE_UNITS_PLAYER_DO_CONSTRUCT,
                0,
                (name != 0) as i64,
                if name != 0 { id as i64 } else { 0 },
                0.0,
            );
            match kind {
                NewKind::Human => {
                    (*kind_of(p)).mKind = EeUnitsPlayerKindTag::Human;
                    ee_uwstring_assign_text((*n).mHumanName.rec, c"".as_ptr());
                    (*objects_of(pu)).mHumanPlayer = p as *mut _;
                }
                NewKind::Computer => ee_sim::cp::player_game::ee_cp_pl_construct(pu),
            }
        }
        p
    }

    /// `EEPlayer::Delete` (the original's virtual destructor): a computer player's part, the destructor's body, the
    /// members' destructors in reverse order, the memory.
    pub fn delete(p: P) {
        if p == 0 {
            return;
        }
        let pu = p as u64;
        // SAFETY: a live player made by `new`, not used after
        unsafe {
            let kind = if (*kind_of(p)).mKind == EeUnitsPlayerKindTag::Computer {
                ee_sim::cp::player_game::ee_cp_pl_destroy(pu);
                NewKind::Computer
            } else {
                NewKind::Human
            };
            (*kind_of(p)).mKind = EeUnitsPlayerKindTag::Plain;
            ee_sim::units::player_body::game::ee_units_player_body(
                p as *mut c_void,
                ee_sim::units::player_body::EE_UNITS_PLAYER_DO_DESTROY,
                0,
                0,
                0,
                0.0,
            );
            ee_sim::units::us_fill::game::ee_units_store_clear_player_object(pu);
            ee_sim::units::player_events::ee_units_events_destroy(events_of(p), ee_plcpp_events_host);
            let st = statistics_of(pu);
            ee_uwstring_delete((*st).mName.rec);
            ee_sim::units::player_stats::ee_units_stats_free((*st).mStats);
            let civ = civilization_of(pu);
            ee_uwstring_delete((*civ).mName.rec);
            ee_sim::units::player_civ::ee_civ_free(civ);
            let n = names_of(pu);
            ee_uwstring_delete((*n).mHumanName.rec);
            ee_ustring_delete((*n).mCivilizationFile.rec);
            ee_uwstring_delete((*n).mName.rec);
            std::alloc::dealloc(p as *mut u8, layout(kind));
        }
    }
}

#[cfg(not(test))]
pub use game::{delete, new};

/// The tests run no C++: a call is a bug of the test.
#[cfg(test)]
pub fn new(kind: NewKind, _: P, _: u32) -> P {
    panic!("no players in the tests ({kind:?})")
}
#[cfg(test)]
pub fn delete(_: P) {
    panic!("no players in the tests")
}
