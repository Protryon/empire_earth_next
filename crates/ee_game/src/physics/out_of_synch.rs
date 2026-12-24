//! The files written when the players' checksums differ.

use super::*;

/// One line of the out-of-synch dump.
fn put(file: &mut FileSpec, line: &str) {
    file.write_stream(ee_base::ustring::until_nul(line.as_bytes()));
}

/// `GetOutOfSynchChecksum`'s dump to "OOS <date>.log".
fn dump_out_of_synch(p: &EePhysicsObject, flags: u32, frame: PhysicsFrame<'_>, sim_world: &mut ee_sim::World) {
    let t = time_of_day();
    let name = format!(
        "OOS {:4}.{:02}.{:02} - {:02}h.{:02}m.{:02}s.log",
        t.year as i32,
        (t.month as i32).wrapping_add(1),
        t.day as i32,
        t.hour as i32,
        t.minute as i32,
        t.second as i32
    );
    // TempSpec starts with an empty directory, preserving the working-directory path.
    // Its destructor also closes the shared dump stream on early return.
    let mut dump = ee_base::fs::spec::TempSpec::new();
    dump.0.file.assign_bytes(name.as_bytes());
    let opened = dump.0.fopen(c"w") == Ok(());
    crate::gamecpp::gameops_direct::verify(opened, 544);
    if !opened {
        return;
    }
    write_out_of_synch(p, flags, frame, &mut dump.0, sim_world);
}

/// The out-of-synch dump's lines, to `file`'s stream.
fn write_out_of_synch(
    p: &EePhysicsObject,
    flags: u32,
    frame: PhysicsFrame<'_>,
    file: &mut FileSpec,
    sim_world: &mut ee_sim::World,
) {
    for i in 0..frame.view(sim_world).num_players() as usize {
        let pl = frame.view(sim_world).in_arena(sim_world).player(i).expect("installed player");
        let (player, id) = (pl.key(), pl.id());
        put(file, "\n");
        put(file, &format!("OUT OF SYNCH DUMP:  **************  Player Number: {}  *************\n", id as i32));
        let (dump, traffic) = {
            let world = &*sim_world;
            let groups = PlayerGroups::in_world(world, player).expect("live player in synchronization dump").dump();
            (groups, ee_sim::units::atc::dump_player(world, player))
        };
        if let Some(ids) = dump.selected {
            put(file, "\n");
            let count = ids.len();
            put(
                file,
                &format!("OUT OF SYNCH DUMP:  **************  Selected Group Count: {}  *************\n", count as i32),
            );
            for (j, id) in ids.into_iter().enumerate() {
                put(file, &format!("OUT OF SYNCH DUMP: Unit #{} has an id of {}({:08x})\n", j as i32, id as i32, id));
            }
        }
        put(file, "\n");
        let running = dump.running.len() as u32;
        put(
            file,
            &format!("OUT OF SYNCH DUMP:  **************  Active Group Count: {}  *************\n", running as i32),
        );
        for (j, ids) in dump.running.into_iter().enumerate() {
            put(file, "\n");
            let count = ids.len();
            put(
                file,
                &format!("OUT OF SYNCH DUMP:  Active Group #{} has a unit count of {}\n", j as i32, count as i32),
            );
            for (m, id) in ids.into_iter().enumerate() {
                put(file, &format!("OUT OF SYNCH DUMP: Unit #{} has an id of {}({:08x})\n", m as i32, id as i32, id));
            }
        }
        for line in traffic {
            put(file, &line);
        }
    }
    for line in sim_world.mods.dump() {
        put(file, &format!("{line}\n"));
    }
    let pm_dump = ee_sim::astar::pm::dump_out_of_synch(sim_world).into_text();
    if !pm_dump.is_empty() {
        put(file, &pm_dump);
    }
    if flags & 4 != 0 {
        crate::gamecpp::map::map_dump(p.owner, sim_world.rts_record.map.expect("installed map"), file, sim_world);
    }
    if flags & 0x10 != 0 {
        let (casts, contagions) = {
            let world = &*sim_world;
            (crate::gamecpp::calamity_objects::calamity_dump_all(world), world.contagions.archive(world.units()))
        };
        put(file, &casts);
        put(file, &contagions.dump(&mut crate::gamecpp::calamity_io::GameContagion, sim_world));
    }
    use crate::gamecpp::records::{read_unit_in, UnitKey};
    use ee_sim::units::cu_dump::UnitDump;
    let owner = p.owner;
    let mut next = read_unit_in(UnitKey::FirstPlaced, UnitDump::first, sim_world);
    while let Some(report) = next {
        let id = report.id();
        let text = report.render_in(
            owner,
            |goal, world| crate::gamecpp::unit_ai_host::goal_dump(goal, world, owner),
            sim_world,
        );
        put(file, &text);
        next = read_unit_in(UnitKey::Id(id), UnitDump::following, sim_world);
    }
    let (timing, continents) = {
        let world = &*sim_world;
        (world.saved_physics(), ee_sim::astar::world_view::continent_checksum(world))
    };
    put(file, &format!("OUT OF SYNCH DUMP: ******* Dumped on PT {} *******\n", timing.num_ticks_done as i32));
    put(file, &format!("OUT OF SYNCH DUMP: ******* Current PT {} *******\n", timing.current_tick as i32));
    put(file, &format!("OUT OF SYNCH DUMP: ******* Continent Manager Checksum: {} *******\n", continents as i32));
    put(file, &format!("OUT OF SYNCH DUMP: ******* Overall Checksum: {} *******\n", 0));
    put(
        file,
        &format!(
            "OUT OF SYNCH DUMP: ******* this->mRandomNumberGenerator.GetSeed(): {} *******\n",
            sim_world.gameplay_seed() as i32
        ),
    );
    put(
        file,
        &format!(
            "OUT OF SYNCH DUMP: ******* Number of user-input messages processed: {} *******\n",
            p.members.input_messages_processed.get()
        ),
    );
    put(
        file,
        &format!(
            "OUT OF SYNCH DUMP: ******* Number of Messages in Server Queue: {} *******\n",
            crate::rts::physics::server_queue_len(p)
        ),
    );
    put(
        file,
        &format!(
            "OUT OF SYNCH DUMP: ******* Number of CT Physics Ticks To Process: {} *******\n",
            timing.ticks_to_process as i32
        ),
    );
}

/// `GetOutOfSynchChecksum`: the world's out-of-synch checksum (`flags` picks the parts: map, calamities, air traffic,
/// continents, selections); `dump` also writes everything to "OOS <date>.log". The units' flags 1 and 2 are the unit
/// store's sums (R5b.4); the sums wrap and commute as the C++'s `unsigned long`.
pub(super) fn out_of_synch_checksum(
    p: &EePhysicsObject,
    dump: bool,
    flags: u32,
    frame: PhysicsFrame<'_>,
    sim_world: &mut ee_sim::World,
) -> u32 {
    if dump {
        dump_out_of_synch(p, flags, frame, sim_world);
    }
    let processed = p.members.input_messages_processed.get() as u32;
    let sum = ee_sim::units::sync_checksum::compute(sim_world, flags, processed);
    p.members.last_out_of_synch_checksum.set(sum);
    sum
}
