//! Cheat text, camera and transport for the simulation's cheat decoder.
use std::ffi::CString;

use crate::app::cheat_capture::{capture_cheat_sweep, CheatCall, CheatSweepHost};
use ee_base::math::types::Ge3DPoint;
use ee_sim::app::capture::Recording;
use ee_sim::app::cheats::{CheatAction, CheatHost, CheatOutput, EeAppCheats};

/// `gCommunications->GetIsMultiplayerSession()`.
pub(crate) fn multiplayer_session() -> bool {
    super::net::present()
        && super::net::global().get(ee_net::net::ffi_comms::EeNetCommsField::IsMultiplayerSession) != 0
}

/// A C string of the bytes up to the first NUL (what the C++'s `std::string(...).c_str()` passed on).
fn c_line(line: &[u8]) -> CString {
    let end = line.iter().position(|&b| b == 0).unwrap_or(line.len());
    CString::new(&line[..end]).unwrap_or_default()
}

/// The camera's location moved to (x, y) at once, following the terrain.
fn camera_to(x: f32, y: f32) {
    let mut location = super::camera_io::location();
    location.x = x;
    location.y = y;
    super::camera_io::set_location(&location, true, true);
}

/// Parsing needs only the game's strings. Applying a code also needs a session.
struct Host<'a>(Option<(&'a dyn ee_sim::world::game_hooks::GameWorld, &'a Recording)>);

impl CheatHost for Host<'_> {
    fn string(&mut self, id: u32) -> Vec<u8> {
        let s = super::OwnedPtr::new(super::str_new(), super::str_free);
        super::wstr::resource(s.0, id as i32 as i64);
        super::wstr::bytes(s.0).to_vec()
    }
    fn multiplayer(&mut self) -> bool {
        multiplayer_session()
    }
    fn cheats_enabled(&mut self) -> bool {
        super::records::g_fields().mCheatsEnabled
    }
    fn players(&mut self) -> u32 {
        super::records::g_rts().mNumPlayers
    }
    fn chat(&mut self, line: &[u8]) {
        let line = c_line(line);
        super::wstr::add_chat_text(line.as_bytes());
        if let Some((_, recording)) = self.0 {
            crate::app::world_capture::ee_app_capture_cheat_list(recording, &line);
        }
    }
    fn goto(&mut self, x: f32, y: f32) {
        // the camera to the map's closest tile of the point
        let point = Ge3DPoint::new(x, y, 0.0);
        let map = super::map::world_map();
        let (tx, ty) = if map != 0 { crate::rts::map::terrain(map).closest_tile_to_point(point) } else { (0, 0) };
        if map != 0 && { super::map::map_tile(map, tx as i64, ty as i64) != 0 } {
            camera_to(tx as f32, ty as f32);
        }
    }
    fn find(&mut self, id: u32) {
        // the camera to the unit's tile
        let u = crate::rts::world::g_world_unit(id);
        if u != 0 {
            // SAFETY: the live unit's RTS record (at its head's offset)
            let r = &*super::records::un_rts_mut(u);
            camera_to(r.mTileX as f32, r.mTileY as f32);
        }
    }
    fn action(&mut self, action: CheatAction, player: u32) {
        let (owner, _) = self.0.expect("applying a cheat requires the active session");
        match action.apply(owner, player) {
            Some(CheatOutput::MakeVisible { slot }) => {
                let message =
                    super::mrecord::new_record(ee_sim::message_ids::EEMessageID::kMessageMakeWorldVisible as u8, &[]);
                crate::lle::nemsg::set_originating_slot(message, slot);
                super::net::global().local_input(message, 0xff).ok();
            }
            Some(CheatOutput::EndGame { victory }) => {
                crate::physics::ee_physics_end_game(super::globals::get!(gPhysics), victory);
            }
            None => {}
        }
    }
}

/// `EECheatCodes()`: the table from the string resources.
pub fn ee_gamecpp_cheats_new() -> *mut EeAppCheats {
    Box::into_raw(Box::new(EeAppCheats::new(&mut Host(None))))
}

/// `ApplyCheatCode(code, player, parameter)`.
///
/// # Safety
/// `cheats` came from [`ee_gamecpp_cheats_new`] and is live.
pub fn ee_gamecpp_cheats_apply(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    cheats: &EeAppCheats,
    code: i32,
    player: i32,
    parameter: i32,
    recording: &Recording,
) {
    cheats.apply(&mut Host(Some((owner, recording))), code, player, parameter);
}

/// Parse the screen text up to the first terminator, preserving the original
/// parameter when the line does not provide a number.
pub(crate) fn parse(text: &[u8], code: &mut i32, parameter: &mut i32) {
    let text = text.split(|&byte| byte == 0).next().unwrap_or_default();
    super::records::ref_of(game_cheats()).parse(&mut Host(None), text, code, parameter);
}

// ---- the app profile's cheat sweep's C++ calls (TEST ONLY: ee_game app cheat_capture.rs)

/// `gCheatCodes->mRust` (EECheatCodes has no vtable: its first member).
pub(crate) fn game_cheats() -> *const EeAppCheats {
    // SAFETY: the cheat codes global (made at start-up) and its first member
    *super::records::at_head_mut::<*const EeAppCheats>(super::globals::get!(gCheatCodes) as usize, 0)
}

struct SweepHost<'a>(&'a Recording, &'a dyn ee_sim::world::game_hooks::GameWorld);

impl CheatSweepHost for SweepHost<'_> {
    fn append_players(&self, roster: ee_sim::world::WorldView<'_>, out: &mut ee_sim::app::capture_record::Payload) {
        self.1.inspect(|world| crate::app::cheat_capture::append_players(world, roster, out));
    }

    fn recording_active(&self) -> bool {
        self.0.active()
    }

    fn record(&mut self, tag: u32, bytes: &[u8]) {
        self.0.commit(tag, bytes);
    }

    fn parse(&mut self, line: &str) -> (i32, i32) {
        let (mut code, mut parameter) = (0i32, 0i32);
        parse(line.as_bytes(), &mut code, &mut parameter);
        (code, parameter)
    }

    fn apply(&mut self, cheat: CheatCall) {
        ee_gamecpp_cheats_apply(
            self.1,
            super::records::ref_of(game_cheats()),
            cheat.code,
            cheat.player,
            cheat.parameter,
            self.0,
        );
    }

    fn set_enabled(&mut self, on: bool) -> bool {
        std::mem::replace(&mut super::records::g_fields().mCheatsEnabled, on)
    }

    fn camera(&mut self) -> [f32; 3] {
        let location = super::camera_io::location();
        [location.x, location.y, location.z]
    }
}

/// EE-SIM --app-sweep's cheats (TEST ONLY: CHET, CHEF), when there are cheat codes.
pub fn ee_gamecpp_capture_cheat_sweep(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    world: Option<ee_sim::world::WorldView<'_>>,
    recording: &Recording,
) {
    if !recording.active() || !crate::gamecpp::globals::have!(gCheatCodes) {
        return;
    }
    capture_cheat_sweep(&mut SweepHost(recording, owner), world);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chat_line_stops_at_its_first_nul() {
        assert_eq!(c_line(b"bam 3").as_bytes(), b"bam 3");
        assert_eq!(c_line(b"ab\0cd").as_bytes(), b"ab");
        assert_eq!(c_line(b"").as_bytes(), b"");
    }

    #[test]
    fn host_string_reads_rust_resource_table() {
        assert!(!Host(None).string(1).is_empty());
    }

    #[test]
    fn no_communications_is_no_multiplayer_session() {
        assert!(!Host(None).multiplayer());
    }
}
