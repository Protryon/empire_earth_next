//! Cheat text, camera and transport for the simulation's cheat decoder.
use std::ffi::CString;

use crate::app::cheat_capture::{capture_cheat_sweep, CheatCall, CheatSweepHost};
use ee_base::math::types::Ge3DPoint;
use ee_sim::app::capture::Recording;
use ee_sim::app::cheats::{CheatHost, CheatOutput, CheatPlan, EeAppCheats};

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
fn camera_to(owner: &dyn ee_sim::world::game_hooks::GameWorld, x: f32, y: f32, sim_world: &mut ee_sim::World) {
    let mut location = super::camera_io::location(sim_world);
    location.x = x;
    location.y = y;
    super::camera_io::set_location(&location, true, true, sim_world, owner);
}

/// List output records each localized line when capture is active.
struct Host<'a>(Option<&'a Recording>, Option<&'a dyn ee_sim::world::game_hooks::GameWorld>);

impl CheatHost for Host<'_> {
    fn string(&mut self, id: u32) -> Vec<u8> {
        let s = super::OwnedPtr::new(super::str_new(), super::str_free);
        super::wstr::resource(s.0, id as i32 as i64);
        super::wstr::bytes(s.0).to_vec()
    }
    fn multiplayer(&mut self) -> bool {
        multiplayer_session()
    }
    fn chat(&mut self, line: &[u8]) {
        let line = c_line(line);
        super::wstr::add_chat_text(line.as_bytes());
        if let Some(recording) = self.0 {
            crate::app::world_capture::ee_app_capture_cheat_list(recording, &line);
        }
    }
    fn goto(&mut self, x: f32, y: f32, sim_world: &mut ee_sim::World) {
        // the camera to the map's closest tile of the point
        let point = Ge3DPoint::new(x, y, 0.0);
        let map = super::map::map_in(sim_world);
        let (tx, ty) = if map != 0 {
            crate::rts::map::read_terrain(map, |t| t.closest_tile_to_point(point), sim_world)
        } else {
            (0, 0)
        };
        if map != 0 && { super::map::map_tile(map, tx as i64, ty as i64, sim_world) != 0 } {
            camera_to(self.1.expect("cheat session"), tx as f32, ty as f32, sim_world);
        }
    }
    fn find(&mut self, id: u32, sim_world: &mut ee_sim::World) {
        // the camera to the unit's tile
        let u = crate::rts::world::g_world_unit(id, sim_world);
        if u != 0 {
            let r = super::records::with_unit(u, |rec| rec.rts, sim_world);
            camera_to(self.1.expect("cheat session"), r.mTileX as f32, r.mTileY as f32, sim_world);
        }
    }
}

pub(super) fn apply(
    owner: &crate::sim_world::WorldCell,
    mut plan: CheatPlan,
    recording: &Recording,
    sim_world: &mut ee_sim::World,
) {
    while let Some(output) = plan.advance(owner, sim_world) {
        match output {
            CheatOutput::List => owner.cheats.expect().list(&mut Host(Some(recording), Some(owner))),
            CheatOutput::MakeVisible { slot } => {
                let message =
                    super::mrecord::new_record(ee_sim::message_ids::EEMessageID::kMessageMakeWorldVisible as u8, &[]);
                crate::lle::nemsg::set_originating_slot(message, slot);
                super::net::global().local_input(message, 0xff).ok();
            }
            CheatOutput::EndGame { victory } => {
                owner.physics().end_game(victory, sim_world);
            }
        }
    }
}

/// The session's cheat codes, from the game objects' creation to their deletion. The UI parses chat lines and the
/// physics applies the cheats, so a call holds its own reference and never the lock.
#[derive(Default)]
pub(crate) struct CheatCodes(std::sync::Mutex<Option<std::sync::Arc<EeAppCheats>>>);

impl CheatCodes {
    pub(super) fn initialize(&self) {
        let codes = std::sync::Arc::new(EeAppCheats::new(&mut Host(None, None)));
        *self.0.lock().unwrap() = Some(codes);
    }

    pub(super) fn shutdown(&self) {
        *self.0.lock().unwrap() = None;
    }

    fn get(&self) -> Option<std::sync::Arc<EeAppCheats>> {
        self.0.lock().unwrap().clone()
    }

    fn expect(&self) -> std::sync::Arc<EeAppCheats> {
        self.get().expect("cheats initialized")
    }
}

/// Parse the screen text up to the first terminator, preserving the original
/// parameter when the line does not provide a number.
pub(crate) fn parse(
    owner: &crate::sim_world::WorldCell,
    text: &[u8],
    code: &mut i32,
    parameter: &mut i32,
    sim_world: &mut ee_sim::World,
) {
    let text = ee_base::ustring::until_nul(text);
    owner.cheats.expect().parse(&mut Host(None, Some(owner)), text, code, parameter, sim_world);
}

// ---- the app profile's cheat sweep's C++ calls (TEST ONLY: ee_game app cheat_capture.rs)

struct SweepHost<'a>(&'a Recording, &'a crate::sim_world::WorldCell);

impl CheatSweepHost for SweepHost<'_> {
    fn append_players(
        &self,
        roster: ee_sim::world::WorldView<'_>,
        out: &mut ee_sim::app::capture_record::Payload,
        sim_world: &ee_sim::World,
    ) {
        crate::app::cheat_capture::append_players(sim_world, roster, out);
    }

    fn recording_active(&self) -> bool {
        self.0.active()
    }

    fn record(&mut self, tag: u32, bytes: &[u8]) {
        self.0.commit(tag, bytes);
    }

    fn parse(&mut self, line: &str, sim_world: &mut ee_sim::World) -> (i32, i32) {
        let (mut code, mut parameter) = (0i32, 0i32);
        parse(self.1, line.as_bytes(), &mut code, &mut parameter, sim_world);
        (code, parameter)
    }

    fn apply(&mut self, cheat: CheatCall, sim_world: &mut ee_sim::World) {
        if let Some(plan) = CheatPlan::decode(
            cheat.code,
            cheat.player as u32,
            cheat.parameter,
            crate::gamecpp::records::world_fields(&sim_world.shared).mCheatsEnabled,
            crate::gamecpp::records::world_rts(&sim_world.shared).mNumPlayers,
        ) {
            apply(self.1, plan, self.0, sim_world);
        }
    }

    fn set_enabled(&mut self, on: bool, sim_world: &ee_sim::World) -> bool {
        super::records::with_world_fields_mut(&sim_world.shared, |f| std::mem::replace(&mut f.mCheatsEnabled, on))
    }

    fn camera(&mut self, sim_world: &ee_sim::World) -> [f32; 3] {
        let location = super::camera_io::location(sim_world);
        [location.x, location.y, location.z]
    }
}

/// EE-SIM --app-sweep's cheats (TEST ONLY: CHET, CHEF), when there are cheat codes.
pub fn ee_gamecpp_capture_cheat_sweep(
    owner: &crate::sim_world::WorldCell,
    world: Option<ee_sim::world::WorldView<'_>>,
    recording: &Recording,
    sim_world: &mut ee_sim::World,
) {
    if !recording.active() || owner.cheats.get().is_none() {
        return;
    }
    capture_cheat_sweep(&mut SweepHost(recording, owner), world, sim_world);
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
        assert!(!Host(None, None).string(1).is_empty());
    }

    #[test]
    fn no_communications_is_no_multiplayer_session() {
        assert!(!Host(None, None).multiplayer());
    }
}
