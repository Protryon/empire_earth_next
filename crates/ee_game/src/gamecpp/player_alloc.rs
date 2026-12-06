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
    use ee_sim::units::player_kind::EeUnitsPlayerKindTag;
    use ee_sim::world::player::Player;
    use std::ffi::c_void;

    /// A new player: `name` (a `UWideString*`, 0 for the unnamed constructor) and `id`.
    pub fn new(kind: NewKind, name: P, id: u32) -> P {
        let player = Box::new(Player::new());
        let p = Box::into_raw(player) as P;
        let pu = p as u64;
        // SAFETY: the fresh `Player` box, initialized in declaration order
        unsafe {
            let pl = &mut *(p as *mut Player);
            pl.names.mName.rec = ee_uwstring_new();
            pl.names.mCivilizationFile.rec = ee_ustring_new();
            pl.names.mHumanName.rec = ee_uwstring_new();
            pl.civilization.mName.rec = ee_uwstring_new();
            crate::civilization::ee_gamecpp_civ_init(&mut pl.civilization as *mut _ as *mut c_void);
            pl.statistics.mStats = ee_sim::units::player_stats::ee_units_stats_new();
            pl.statistics.mName.rec = ee_uwstring_new();
            ee_sim::units::player_events::ee_units_events_init(
                &mut pl.events,
                crate::gamecpp::player_hosts::ee_plcpp_events_host,
            );
            // the constructor's body
            ee_sim::units::player::ee_units_player_set_host(crate::gamecpp::player_hosts::ee_plcpp_host);
            crate::rts::units::ffi::ee_rts_player_reset(p as *mut c_void);
            if name != 0 {
                let pl = &mut *(p as *mut Player);
                ee_uwstring_assign(pl.names.mName.rec, *(name as *const *const EeUWideString));
                pl.rts.mPlayerID = id as _;
                pl.rts.mSaveVisMap = id != 0;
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
                    let pl = &mut *(p as *mut Player);
                    pl.kind.mKind = EeUnitsPlayerKindTag::Human;
                    ee_uwstring_assign_text(pl.names.mHumanName.rec, c"".as_ptr());
                    pl.objects.mHumanPlayer = p as *mut _;
                }
                NewKind::Computer => ee_sim::cp::player_game::ee_cp_pl_construct(pu),
            }
        }
        p
    }

    /// `EEPlayer::Delete`: tears down computer-player state (if any), runs the destructor body, frees owned member
    /// resources in reverse order, detaches from `World` if installed, and drops the `Box<Player>`.
    pub fn delete(p: P) {
        if p == 0 {
            return;
        }
        let pu = p as u64;
        // SAFETY: a live `Player` made by `new`, not used after
        unsafe {
            let is_computer = (*(p as *const Player)).kind.mKind == EeUnitsPlayerKindTag::Computer;
            if is_computer {
                ee_sim::cp::player_game::ee_cp_pl_destroy(pu);
            }
            (*(p as *mut Player)).kind.mKind = EeUnitsPlayerKindTag::Plain;
            ee_sim::units::player_body::game::ee_units_player_body(
                p as *mut c_void,
                ee_sim::units::player_body::EE_UNITS_PLAYER_DO_DESTROY,
                0,
                0,
                0,
                0.0,
            );
            ee_sim::units::us_fill::game::ee_units_store_clear_player_object(pu);
            let pl = &mut *(p as *mut Player);
            ee_sim::units::player_events::ee_units_events_destroy(
                &mut pl.events,
                crate::gamecpp::player_hosts::ee_plcpp_events_host,
            );
            ee_uwstring_delete(pl.statistics.mName.rec);
            ee_sim::units::player_stats::ee_units_stats_free(pl.statistics.mStats);
            ee_uwstring_delete(pl.civilization.mName.rec);
            ee_sim::units::player_civ::ee_civ_free(&mut pl.civilization);
            ee_uwstring_delete(pl.names.mHumanName.rec);
            ee_ustring_delete(pl.names.mCivilizationFile.rec);
            ee_uwstring_delete(pl.names.mName.rec);
            // If installed in `World::players`, take ownership out of `World` and drop it; otherwise drop directly.
            let owned = crate::sim_world::with_world_mut(|w| w.take_player_by_addr(p));
            match owned {
                Some(boxed) => drop(boxed),
                None => drop(Box::from_raw(p as *mut Player)),
            }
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
