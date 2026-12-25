//! The players' messages carried out at a tick, and the statistics sent to the others.

use super::*;
use ee_sim::units::player_stats::Statistic;

/// `DrainInput`: runs the queued physics tick messages (one while the timer runs): the world checksummed or dumped
/// when asked, the owed ticks and the speed taken, the tick's player inputs executed.
pub(super) fn drain_input(p: &EePhysicsObject, frame: PhysicsFrame<'_>, sim_world: &mut ee_sim::World) {
    use ee_sim::netmsg::batch::{Framing, Removal, Step, TickAdvance, TickHeader};
    let shared = frame.owner.shared();
    if !std::ptr::eq(p.owner, frame.owner) || !Arc::ptr_eq(&p.shared, &shared) {
        return;
    }
    loop {
        if p.saved(sim_world).ticks_to_process != 0 && p.rts.timer_running() {
            break;
        }
        let Some(TickBatch { tick: message, inputs: queued }) = crate::rts::physics::server_queue_pop(p) else { break };
        if ne_get(&message, 2, 1) != 0
            && (crate::gamecpp::net::global().is_server() || (gc::net::global().is_client() && !client_has_left()))
        {
            let dump = ne_get(&message, 3, 1) != 0;
            let checksum = out_of_synch_checksum(p, dump, 1, frame, sim_world);
            if !dump {
                let tick = i64::from(crate::gamecpp::net::global().cts_processed());
                let slot = frame.current_slot(sim_world);
                if gc::net::global().is_client() {
                    // new NEMRecord(MSG_WORLD_DATABASE_CHECKSUM_RESPONSE, {tick, checksum})
                    let mut response = nemsg::make_fixed(
                        ee_sim::message_ids::EngineMessageKind::WorldDatabaseChecksumResponse,
                        &[tick as u32, checksum as u32],
                    );
                    nemsg::set_originating_slot(&mut response, slot);
                    gc::net::global().local_input(response, None).ok();
                } else if let (Some(s), Some(slot)) = (gc::net::global().server, slot) {
                    // SERVER->LogChecksumResponse(response): its tick, its checksum, its slot
                    s.log_checksum_response(tick as u32, checksum as u32, slot).ok();
                }
            }
        }
        gc::net::global().increment_cts();
        let ticks = ne_get(&message, 1, 1) as u8;
        let advance = {
            let world = &mut *sim_world;
            world.admit_live_batch(ticks)
        };
        let net = gc::net::global();
        net.set_average_physics_update(advance.average_update_ms);
        let divisor = ne_get(&message, 4, 1) as u8;
        set_frame_rate(p, frame.owner, &shared, TickAdvance::speed(divisor), sim_world);
        let inputs = ne_get(&message, 0, 4) as u32;
        let batch = advance.batch(divisor, inputs);
        let mut capture = crate::sim_driver::input_tape::current().map(|tape| {
            tape.begin(
                p.saved(sim_world).num_ticks_done,
                TickHeader { inputs, ticks, speed_divisor: divisor },
                p.rts.ticks_per_second.get(),
                frame.view(sim_world),
            )
        });
        for (position, input) in batch.zip(queued) {
            let destination = NetSlot::to_wire(nemsg::for_specific_slot(&input));
            let mut processed = p.members.input_messages_processed.get();
            position.record(destination, &mut processed);
            p.members.input_messages_processed.set(processed);
            // TEST ONLY: the simulation capture's NMEX record; the unit store before the message; the UI fixture
            crate::gamecpp::msg_capture::capture_executed_message(&shared.recording, &input);
            if shared.recording.active() {
                sys::check_store(frame.owner, u64::from(nemsg::message_type(&input).byte()), None, sim_world);
            }
            if let Some(hook) = frame.owner.message_hook() {
                hook(frame.owner, &input, 0, sim_world);
            }
            let kind = nemsg::message_type(&input);
            if let Some(capture) = &mut capture {
                capture.push(&input, destination, kind, sim_world);
            }
            let game_time = p.saved(sim_world).game_time;
            for step in position.steps(kind) {
                match step {
                    Step::RemovePlayer => {
                        let removal = Removal::from(std::array::from_fn(|i| ne_get(&input, i as u32, 1) as u8));
                        if let Some(leaver) = Leaver::from_wire(removal.player) {
                            crate::gamecpp::session_objs::remove_player(
                                leaver,
                                removal.booted,
                                removal.out_of_sync,
                                removal.exiting,
                                sim_world,
                            );
                        }
                    }
                    Step::Log(framing) => {
                        physics_log(
                            &shared.log,
                            frame,
                            &input,
                            game_time,
                            u8::from(framing == Framing::Selection),
                            sim_world,
                        );
                    }
                    Step::Execute(Framing::Command) if !nemsg::is_game(&input) => {
                        nemsg::execute(frame.owner, &input, &shared, sim_world);
                    }
                    Step::Execute(framing) => {
                        crate::gamecpp::mrecord::execute(frame.owner, &input, framing, &shared, sim_world);
                    }
                }
            }
            if let Some(hook) = frame.owner.message_hook() {
                hook(frame.owner, &input, 1, sim_world);
            }
        }
        if let Some(capture) = capture {
            capture.finish();
        }
    }
}

/// The two statistics this physics session last sent and its report clock.
pub(super) struct Report {
    last: u32,
    pub(super) period: u32,
    previous: [u32; 2],
}

impl Report {
    pub(super) fn new(start: u32, seed: u32) -> Self {
        let mut rng =
            ee_base::random::LcgRandom { seed, multiplier: 0x343fd, modulus: 0x8000_0000, increment: 0x269ec3 };
        Self { last: start, period: rng.generate_int(2500, 4999) as u32, previous: [0; 2] }
    }

    pub(super) fn due(&mut self, now: u32) -> bool {
        if now.wrapping_sub(self.last) <= self.period {
            return false;
        }
        self.last = now;
        true
    }

    pub(super) fn changed(&mut self, values: [u32; 2]) -> bool {
        std::mem::replace(&mut self.previous, values) != values
    }
}

/// Sample the wall clock twice on first use before checking the deadline.
/// Keep the player borrow and the worker's history out of input callbacks.
pub(super) fn report_statistics(p: &EePhysicsObject, frame: PhysicsFrame<'_>, sim_world: &ee_sim::World) {
    // The report's lock is held for one step at a time, never across the world read or the input call.
    let with_report = |f: &mut dyn FnMut(&mut Report) -> bool| {
        let mut report = p.members.report.lock().unwrap_or_else(|e| e.into_inner());
        f(report.get_or_insert_with(|| Report::new(time(), time())))
    };
    if !with_report(&mut |report| report.due(time())) {
        return;
    }
    let player = frame.view(sim_world).current_player_key();
    let values =
        gc::world_stats::player_last(frame.owner, player, [Statistic::HotKeys, Statistic::MouseClicks], sim_world);
    if !with_report(&mut |report| report.changed(values)) {
        return;
    }
    let [first, second] = values;
    let message = int_record(
        ee_sim::message_ids::GameMessageKind::ReportStatistics,
        &[first as u32 as i64, second as u32 as i64],
    );
    gc::net::global().local_input(message, None).ok();
}
