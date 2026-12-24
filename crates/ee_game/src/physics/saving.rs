//! The saves the simulation makes at a tick's end: the auto save, the asked ones, and the loaded clock and counters.

use super::*;

/// The host's auto-save request to every client and itself (`SendToAllAndWait(new EEMRecord(kMessageLoadOrSaveGame,
/// {0, 1, CTs processed, TMGetTime(), 1, 0, name}), 15000, 12)`; the record's string a UWideString of `name`, a C
/// string).
fn send_auto_save(name: &[u8]) {
    use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue as V};
    let net = gc::net::global();
    let cts = net.cts_processed() as i64;
    let values = [
        V::integer(0),
        V::integer(1),
        V::integer(cts),
        V::integer(current_time() as i64),
        V::integer(1),
        V::integer(0),
        V::string(name),
    ];
    let record = new_record(ee_sim::message_ids::EEMessageID::kMessageLoadOrSaveGame as u8, &values);
    if let Some(s) = net.server {
        s.send_to_all_and_wait(record, 15000, 12).ok();
    }
}

/// The physics base and primitive stream share one file for the whole save or load.
struct SaveFile<'w> {
    world: &'w mut ee_sim::World,
    physics: &'w EePhysicsObject,
    file: &'w mut ee_base::fs::GameFile,
}

impl ee_sim::units::save_prim::SaveIo for SaveFile<'_> {
    fn remaining_bytes(&self) -> Option<usize> {
        ee_sim::units::save_prim::SaveIo::remaining_bytes(&*self.file)
    }

    fn transfer(&mut self, field: ee_sim::units::save_prim::Primitive<'_>) -> i32 {
        self.file.transfer(field)
    }
}

impl ee_sim::units::physics_save::PhysicsSave for SaveFile<'_> {
    fn load_rts(&mut self) -> i32 {
        sys::physics_load(self.physics, self.file, self.world)
    }
    fn save_rts(&mut self) -> i32 {
        sys::physics_save(self.physics, self.file, self.world.gameplay_seed())
    }
}

pub(super) fn begin_load(
    physics: &EePhysicsObject,
    destination: &mut ee_sim::World,
) -> Result<EeUnitsPhysicsSaved, i32> {
    let saved = physics.timing_snapshot_in(destination)?;
    destination.set_loaded_seed(None);
    Ok(saved)
}

/// Read the trailing network counters before committing the pending seed.
/// The clock and RTS fields retain their legacy partial-read behavior.
pub(super) fn network_counters(file: &mut impl ee_sim::units::save_prim::SaveIo) -> Result<[u32; 8], i32> {
    let mut counters = [0; 8];
    for counter in &mut counters {
        let status = file.read_ulong(counter);
        if status != 0 {
            return Err(status);
        }
    }
    Ok(counters)
}

pub(crate) fn load_multiplayer(
    p: &EePhysicsObject,
    file: &mut ee_base::fs::GameFile,
    version: (u32, u32),
    destination: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    sim_world: &mut ee_sim::World,
) -> Result<[u32; 8], i32> {
    let owner = p.owner;
    if !std::sync::Arc::ptr_eq(&owner.shared(), destination) {
        return Err(ee_base::fs::Error::Failed.code());
    }
    // Copy the physics fields before reading the RTS block into this world.
    let mut saved = begin_load(p, sim_world)?;
    let mut c = SaveFile { world: sim_world, physics: p, file };
    // the record loaded into a copy: no `&mut` into the physics object is held across the RTS part's host call
    // (it loads RTSPhysics' record, never these members)
    let result = ee_sim::units::physics_save::load(&mut c, &mut saved, version.0, version.1);
    p.install_loaded_clock(c.world, saved)?;

    if result != 0 {
        return Err(result);
    }
    let counters = network_counters(&mut c)?;
    sim_world.set_loaded_seed(Some(sim_world.gameplay_seed()));
    Ok(counters)
}

/// `EEPhysics::Save`: the physics record preceding the network counters.
pub fn physics_save(p: &EePhysicsObject, file: &mut ee_base::fs::GameFile, sim_world: &mut ee_sim::World) -> i32 {
    let mut c = SaveFile { world: sim_world, physics: p, file };
    let saved = match p.timing_snapshot(c.world) {
        Ok(saved) => saved,
        Err(status) => return status,
    };
    ee_sim::units::physics_save::save(&mut c, &saved)
}

/// `AutoSave`: with autosaves on, names the file "AutoSave <date - time>", records it in the preferences and sends
/// every player the save request.
pub(super) fn auto_save() {
    if settings().number_of_auto_saves > 0 {
        let t = time_of_day();
        let mut ext = [0u8; 64];
        {
            // `gSavedGameExtension` into the buffer (as the C++'s snprintf: at most 63 bytes)
            let e = crate::gamecpp::global_objects::gSavedGameExtension.to_vec();
            let n = e.len().min(ext.len() - 1);
            ext[..n].copy_from_slice(&e[..n]);
        }
        let ext_len = ext.iter().position(|&c| c == 0).unwrap_or(ext.len());
        let name = format!(
            "{} {:4}.{:02}.{:02} - {:02}h.{:02}m.{:02}s{}",
            "AutoSave",
            t.year as i32,
            (t.month as i32).wrapping_add(1),
            t.day as i32,
            t.hour as i32,
            t.minute as i32,
            t.second as i32,
            String::from_utf8_lossy(&ext[..ext_len])
        );
        gc::global_objects::set_settings_text(|texts| &mut texts.last_auto_save, name.as_bytes());
        let name = cstr(&name);
        crate::gamecpp::preferences::save_g_prefs();
        send_auto_save(&name);
    }
}

/// `ServeLoadSaveRequests`: between ticks every queued load/save request runs and one
/// response carries the last result (logged on a server); with ticks owed it waits.
pub(super) fn serve_load_save_requests(p: &EePhysicsObject, frame: PhysicsFrame<'_>, sim_world: &mut ee_sim::World) {
    if with_requests(p, |requests| requests.waiting.is_empty()) {
        return;
    }
    if p.saved(sim_world).ticks_to_process != 0 {
        gc::net::global().current_ct();
        return;
    }
    let Some(tick) = drain_requests(p, |request| gc::message::execute_save_request(frame.owner, request, sim_world))
    else {
        return;
    };
    let mut response = int_record(ee_sim::message_ids::EEMessageID::kMessageLoadOrSaveGameResponse, &[i64::from(tick)]);
    nemsg::set_originating_slot(&mut response, frame.current_slot(sim_world));
    let net = gc::net::global();
    if let Some(server) = net.server {
        server.log_response(&response).ok();
    } else {
        net.local_input(response, Some(NetSlot::Host)).ok();
    }
}
