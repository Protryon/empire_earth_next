//! TEST ONLY: the driver's reads of the whole state (was EESim.cpp's): the per-CT checksum line's fields
//! (--checksum-trace) and the state dump (--dump-at, --dump-load, --dump-tick), item by item, so two dumps name the
//! units and players that differ. Reads only. The C runtime's `%a`, `%lu` (a 32-bit
//! `unsigned long`), `%ld` and `%08lx` are written as the C++ wrote them ([`hexf`], [`lu`], [`ld`], [`x8`]).

use crate::gamecpp as gc;
use ee_sim::game_ids::ResourceType;
use ee_sim::ids::{ClassId, GoalId, PlayerHandle, TechnologyId, UnitHandle};

/// The out-of-synch checksum's parts read for the per-CT line: unit hit points and tiles (1), positions, heights,
/// commands and update counts (2), calamities (0x10), air traffic (0x40), the continent manager's checksum (0x100).
/// Left out because reading them is not free of effects: 4, the map's window checksum, advances the map's checksum
/// cursor (EEMap::ComputeChecksum); and 0x20, the goals, copies each goal queue and dereferences goal members the
/// multiplayer game (flag 1 only) never reads. The game's own OOS check uses flag 1.
const CHECKSUM_FLAGS: u32 = ee_sim::units::sync_checksum::TRACE_FLAGS;

/// `%lu` of a 32-bit `unsigned long`.
fn lu(v: i64) -> u32 {
    v as u32
}

/// `%ld` of a 32-bit `long`.
fn ld(v: i64) -> i32 {
    v as i32
}

/// `%08lx` of a 32-bit value.
fn x8(v: i64) -> String {
    format!("{:08x}", v as u32)
}

/// The C runtime's (UCRT's) `%a` of a double: `[-]0x1.<13 hex digits>p<+|-><exponent>`, subnormals
/// `0x0.<13>p-1022`, zero `0x0.0000000000000p+0`; `inf`, `nan`, `-nan(ind)` (the default quiet NaN).
pub fn hexf(v: f64) -> String {
    let bits = v.to_bits();
    let sign = if bits >> 63 != 0 { "-" } else { "" };
    let exp = ((bits >> 52) & 0x7ff) as i64;
    let man = bits & 0x000f_ffff_ffff_ffff;
    if exp == 0x7ff {
        if man == 0 {
            return format!("{sign}inf");
        }
        if sign == "-" && man == 0x0008_0000_0000_0000 {
            return "-nan(ind)".to_string();
        }
        return format!("{sign}nan");
    }
    if exp == 0 {
        if man == 0 {
            return format!("{sign}0x0.0000000000000p+0");
        }
        return format!("{sign}0x0.{man:013x}p-1022");
    }
    let e = exp - 1023;
    let es = if e < 0 { "-" } else { "+" };
    format!("{sign}0x1.{man:013x}p{es}{}", e.abs())
}

pub(crate) struct Checksum {
    pub text: String,
    game_clock: f32,
    tick_random: i32,
    ticks_to_process: u32,
}

/// --checksum-trace's fields (the driver writes "CT <n> " or "LOADED " before them; the physics thread, under the
/// world's write lock, after the CT's last physics tick; the UI fixture's EE_TEST_CHECKSUMS after every tick). Only
/// reads: no random draws, no caches filled:
///   pt=<ticks done> tick=<current tick> ms=<game ms> rng=<physics random seed>
///   oos=<GetOutOfSynchChecksum(kChecksumFlags)> units=<count>/<sum of GetChecksum(3)> ai=<EECPOutOfSynchChecksum>
///   inputs=<user inputs executed> (each also counts in oos: a comparison of two dumps subtracts inputs from it)
pub(crate) fn checksum(owner: &crate::sim_world::WorldCell, world: &ee_sim::World) -> Option<Checksum> {
    use ee_sim::units::sync_checksum::{placed_units, ChecksumParts};
    let receiver = owner.try_physics()?;
    let inputs = receiver.worker().members.input_messages_processed.get();
    // Without the map's part, which would move the map's cursor.
    let checksum = ChecksumParts::read(world, CHECKSUM_FLAGS, inputs as u32).finish_in(world, 0);
    let (count, units) = placed_units(world);
    let (physics, ai, seed) = (world.saved_physics(), ee_sim::ai::checksum(world), world.gameplay_seed());
    let text = format!(
        "pt={} tick={} ms={} rng={} oos={} units={}/{} ai={} inputs={}\n",
        lu(physics.num_ticks_done as i64),
        lu(physics.current_tick as i64),
        ld(physics.game_time as i64),
        x8(i64::from(seed)),
        x8(i64::from(checksum)),
        count,
        x8(i64::from(units)),
        x8(i64::from(ai)),
        inputs,
    );
    Some(Checksum {
        text,
        game_clock: physics.game_clock,
        tick_random: physics.tick_random,
        ticks_to_process: physics.ticks_to_process,
    })
}

/// Preserve the C text stream's platform line endings while writing records in order.
struct Out<W = std::fs::File>(std::io::BufWriter<W>)
where
    W: std::io::Write;

impl<W: std::io::Write> Out<W> {
    fn push(&mut self, text: &str) {
        use std::io::Write;
        #[cfg(windows)]
        let text = text.replace('\n', "\r\n");
        let _ = self.0.write_all(text.as_bytes());
    }
}

/// Hex in the diagnostic `rawu` and `raw` lines. A unit is a Rust arena object, so its
/// memory image includes padding, inactive enum payloads and private allocator state.
/// Write little-endian fields in declaration order, with zero for absent handles and
/// collection lengths in place of allocator metadata. Preserve floating-point bits.
fn unit_hex(u: &ee_sim::world::unit::Unit, complex: bool) -> String {
    let mut bytes = Vec::with_capacity(if complex { 1024 } else { 128 });
    macro_rules! put {
        ($($value:expr),+ $(,)?) => { $(bytes.extend_from_slice(&$value.to_le_bytes());)+ };
    }
    let r = &u.rts;
    let tile = r.tile.unwrap_or_default();
    let link = u.tile_node.unwrap_or_default();
    put!(
        u.reference_count,
        r.tile_node.map_or(0, |id| id.to_raw()),
        r.next.map_or(0, |id| id.to_raw()),
        r.previous.map_or(0, |id| id.to_raw()),
        u8::from(r.tile.is_some()),
        tile.x,
        tile.y,
        r.player.map_or(u8::MAX, |id| id.raw()),
        r.tile_x,
        r.tile_y,
        r.unit_id,
        u8::from(r.is_queued_for_delete),
        u8::from(r.is_editor_selected),
        u8::from(r.is_node_freed),
        u8::from(r.is_valid),
        r.object_kind as u8,
        u8::from(r.in_unit_store),
        u8::from(u.tile_node.is_some()),
        ee_sim::ids::UnitHandle::opt_raw(link.next),
        // The chain's head has the number 1 here.
        link.prev.map_or(0, |before| before.unit().map_or(1, ee_sim::ids::UnitHandle::raw))
    );
    let unit = &u.unit;
    put!(
        unit.resource_type.saved(),
        unit.hit_points,
        unit.resource_amount,
        unit.unit_class.map_or(0, |id| u32::from(id.raw()) + 1),
        unit.complex_unit.map_or(0, |id| id.to_raw()),
        unit.stats.map_or(0, |h| h.raw()),
        u.hidden_flags.get().bits()
    );
    if complex {
        let c = &u.complex;
        put!(c.height, c.initial_contact_heading, c.opacity, c.f21c, c.f220, c.launch_yaw);
        put!(
            c.open_fraction,
            c.heal_search_timer,
            c.push_velocity_x,
            c.push_velocity_y,
            c.velocity,
            c.animation_fraction
        );
        put!(c.growth, c.collision_radius, c.collision_resolution_count, c.f24c, c.sight, c.calamity_flags);
        put!(
            c.next_trigger_time,
            TechnologyId::to_record(c.current_research),
            c.animation,
            c.current_physics_action,
            c.current_physics_order,
            c.facing
        );
        put!(
            c.gate_direction,
            c.num_builders,
            c.crew_hit_points,
            c.production_time,
            c.trail_effect_timer,
            c.garrison_count
        );
        put!(
            c.garrison_population,
            c.flight_time,
            c.regeneration_timer,
            c.exiting_unit_id,
            c.formation_slot,
            c.last_hit_points
        );
        put!(
            c.reload_timer,
            c.cargo_room,
            c.rotting_away_time,
            c.target_search_timer,
            c.num_area_effects,
            c.wake_timer
        );
        put!(c.work_timer, c.positive_morale, c.negative_morale, c.power_regen_timer, c.power, c.num_path_requests);
        put!(c.is_collidable, c.formation_rank, c.water_state, c.ammunition, c.weapon_tag_point, c.num_orbitals);
        put!(c.num_wheels, c.num_turret_angles, c.u2fc, c.animation_time, c.conversion_start_time, c.times_updated);
        put!(c.next_frame, c.graze_time, c.grow_time, c.num_attackers, c.cloaked, c.push_immune_until);
        put!(c.camouflage_timer, c.u32c, c.ai_state, c.l334, c.l338, c.collision_state);
        put!(
            c.experience,
            u8::from(c.is_deletable),
            u8::from(c.is_commandable),
            u8::from(c.is_clearance_granted),
            u8::from(c.is_animation_paused),
            u8::from(c.is_paid_for)
        );
        put!(
            u8::from(c.is_cloakable),
            u8::from(c.is_cloaked),
            u8::from(c.is_disabled),
            u8::from(c.is_locked),
            u8::from(c.is_tinted),
            u8::from(c.is_path_done)
        );
        put!(
            u8::from(c.has_arrived),
            u8::from(c.is_built),
            u8::from(c.is_detached_from_ai),
            u8::from(c.is_firing_high),
            u8::from(c.b34f),
            u8::from(c.is_regrowing)
        );
        put!(
            u8::from(c.is_foundation),
            u8::from(c.can_be_hidden),
            u8::from(c.is_citizen),
            u8::from(c.is_packed),
            u8::from(c.is_special_attack),
            c.u356
        );
        put!(
            u32::from(ee_sim::ids::CalamityId::to_record(c.disabled_reason)),
            c.planet_id,
            c.u35e,
            c.roll,
            u8::from(c.has_shift_queued_build),
            c.orbitals.len()
        );
        put!(
            c.wheels.len(),
            c.launcher_class.map_or(0, |id| u32::from(id.raw()) + 1),
            c.active_group.map_or(0, |id| id.to_raw()),
            c.previous_part.map_or(0, |id| id.to_raw()),
            c.next_part.map_or(0, |id| id.to_raw()),
            c.home_base.map_or(0, |id| id.to_raw())
        );
        put!(
            c.container.map_or(0, |id| id.to_raw()),
            c.last_attacker.map_or(0, |id| id.to_raw()),
            c.owner.map_or(0, |id| id.to_raw()),
            c.holder.map_or(0, |id| id.to_raw()),
            c.command.map_or(0, |h| h.raw()),
            c.active_goal.map_or(0, |id| id.to_raw())
        );
        put!(
            c.goal_state.map_or(0, |id| id.to_raw()),
            c.last_resource.map_or(0, |id| id.to_raw()),
            c.gathered_resource.map_or(0, |id| id.to_raw()),
            c.mine.map_or(0, |id| id.to_raw()),
            c.herd.map_or(0, |h| h.raw()),
            c.turret_angles.len()
        );
        put!(
            c.behavior.map_or(0, |id| u32::from(id.raw()) + 1),
            c.blocking_unit.map_or(0, |id| id.to_raw()),
            c.sound.map_or(0, |h| h.raw()),
            c.collision_tile.x,
            c.collision_tile.y,
            c.conversion_effect.value,
            c.heal_effect.value
        );
        put!(
            c.fire_effect.value,
            c.u0dc.x,
            c.u0dc.y,
            c.projectile_start.x,
            c.projectile_start.y,
            c.projectile_start.z,
            c.initial_contact_location.x,
            c.initial_contact_location.y,
            c.initial_contact_location.z,
            c.last_map_position.x,
            c.last_map_position.y,
            c.last_map_position.z,
            c.angular_velocity.yaw,
            c.angular_velocity.pitch,
            c.angular_velocity.roll
        );
        put!(
            c.orientation.yaw,
            c.orientation.pitch,
            c.orientation.roll,
            c.color.red,
            c.color.green,
            c.color.blue,
            c.patrol_group.map_or(0, |id| id.to_raw()),
            c.cargo.len(),
            c.build_queue.len(),
            c.held_units.len()
        );
        put!(
            c.unit_variables.len(),
            c.bounded_path_tiles.len(),
            c.citizen_build_queue.len(),
            c.ignored_targets.len(),
            c.area_effects.items.len(),
            c.affecting_area_effects.items.len()
        );
        let model = &u.physical_model;
        put!(u8::from(u.waypoints.is_some()), u.waypoints.as_ref().map_or(0, |wp| wp.len()));
        for row in model.location.m {
            for component in row {
                put!(component);
            }
        }
        put!(model.model.map_or(0, |h| h.to_raw()), model.scale, model.frame, u8::from(model.built.is_some()));
        if let Some(v) = model.built_volumes() {
            for point in [v.center, v.bbox.bottom_left_front, v.bbox.top_right_back] {
                put!(point.x, point.y, point.z);
            }
            put!(v.radius, v.bbox.width, v.bbox.height, v.bbox.depth);
        }
    }
    const HEX: &[u8] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(HEX[usize::from(byte >> 4)]));
        text.push(char::from(HEX[usize::from(byte & 15)]));
    }
    text
}

/// The units on the map, in the order of the world's sorted chain.
pub(super) fn placed_units(world: &ee_sim::World) -> impl Iterator<Item = UnitHandle> + '_ {
    let first = gc::records::read_unit_in(gc::records::UnitKey::FirstPlaced, |_, unit| unit.key(), world);
    std::iter::successors(first, |&unit| gc::records::next_placed(unit, world))
}

/// The goals of each of the unit's queues, empty entries among them.
fn queued_goals(unit: &ee_sim::world::unit::Unit) -> Vec<Vec<Option<GoalId>>> {
    (0..unit.goal_queue_count())
        .map(|queue| unit.owned_goal_queue(queue).map_or_else(Vec::new, |queue| queue.goals.clone()))
        .collect()
}

/// --dump-at / --dump-load (TEST ONLY, the save/load fidelity hunt): the state the checksum line sums, item by item.
/// Reads only (the goals' own out-of-synch checksums are read, as the checksum's flag 0x20 would).
/// A path ending in `.world` gets every field of the World instead, as its Debug text (`xtask world-diff` compares two).
pub fn dump_state(owner: &crate::sim_world::WorldCell, path: &str, sim_world: &mut ee_sim::World) {
    let Ok(file) = std::fs::File::create(path) else { return };
    if path.ends_with(".world") {
        use std::io::Write;
        let mut file = std::io::BufWriter::with_capacity(1 << 20, file);
        let _ = write!(file, "{sim_world:?}").and_then(|()| file.flush());
        return;
    }
    let mut o = Out(std::io::BufWriter::with_capacity(1 << 16, file));
    let Some(Checksum { text, game_clock, tick_random, ticks_to_process }) = checksum(owner, sim_world) else { return };
    o.push("STATE ");
    o.push(&text);
    o.push(&format!(
        "physics clock={} tickrandom={} tickstoprocess={}\n",
        hexf(f64::from(game_clock)),
        ld(i64::from(tick_random)),
        ticks_to_process as i32
    ));
    let roster = gc::records::PublishedWorld::from_world(sim_world);
    let slots: Vec<_> = (0..roster.count).map(|i| roster.at(i64::from(i))).collect();
    let (players, searches, casts) = {
        let world = &*sim_world;
        (roster_dump(world, &slots), ee_sim::astar::pm::dump_sim(world), dump_calamities(world))
    };
    o.push(&players);
    o.push(&searches);
    for unit in placed_units(sim_world).collect::<Vec<_>>() {
        dump_unit(&mut o, owner, unit, sim_world);
    }
    o.push(&casts);
    dump_regions(&mut o, owner, sim_world);
}

/// Sample active queues, player chains and AI synchronization data from
/// the same generation. File writes occur after the read ends.
fn roster_dump(world: &ee_sim::World, slots: &[Option<PlayerHandle>]) -> String {
    use std::fmt::Write;
    let mut text = String::new();
    for (list, name) in ee_sim::app::active::StepList::SAVE_ORDER.into_iter().zip(["UPDATE", "ACTIVATE", "DEACTIVATE"])
    {
        let ids = ee_sim::app::active_ffi::active_record_ids_in(world, list);
        write!(text, "{name} {}:", ids.len()).unwrap();
        for id in ids {
            write!(text, " {id}").unwrap();
        }
        text.push('\n');
    }
    text.push_str(&player_dump(world, slots));
    text.push_str(&String::from_utf8_lossy(&ee_sim::ai::next_game::trace::out_of_synch_dump(world)));
    text
}

/// Keep the published order for both sections. During loading the saved
/// fields belong to the published allocation, but the epoch comes from
/// the player installed at its slot.
fn player_dump(world: &ee_sim::World, slots: &[Option<PlayerHandle>]) -> String {
    use ee_sim::world::PlayerView;
    let mut s = String::new();
    let mut chains = String::new();
    for (i, &handle) in slots.iter().enumerate() {
        let Some(handle) = handle else { continue };
        let p = world.player_by_handle(handle).expect("published dump player");
        let epoch = PlayerView::from_world_handle(world, handle)
            .and_then(|view| view.player().objects.technologies)
            .map_or(-1, |tree| world.tech().tree_fields(tree).current_epoch);
        let saved = &p.saved;
        s.push_str(&format!("P {i} pop={} eog={} epoch={epoch} res=", saved.population_count, saved.end_of_game_count));
        for (index, &amount) in ResourceType::STOCKED.map(|r| saved.resource_caps[r.index()]).iter().enumerate() {
            if index != 0 {
                s.push(',');
            }
            s.push_str(&hexf(f64::from(amount)));
        }
        s.push('\n');
        let snapshot = ee_sim::units::player_lists::player_area_snapshot(world, p.handle());
        for town in snapshot.towns {
            s.push_str(&format!(
                "TOWN {i} {} units={} patrol={} hull=",
                town.id,
                town.units,
                town.patrol.map_or(-1, |id| id as i32)
            ));
            for point in town.hull {
                s.push_str(&format!("{},{} ", ld(point.x as i64), ld(point.y as i64)));
            }
            s.push('\n');
        }
        for group in snapshot.patrols {
            s.push_str(&format!(
                "PATROL {i} {} town={} loop={} points=",
                group.id,
                u8::from(group.town),
                u8::from(group.is_loop)
            ));
            for (id, x, y) in group.points {
                s.push_str(&format!("{id}@{x},{y} "));
            }
            s.push('\n');
        }
        chains.push_str(&format!("PLAYERUNITS {i}:"));
        for unit in PlayerView::from_player(p).units_in(world) {
            chains.push_str(&format!(" {}", unit.id()));
        }
        chains.push('\n');
    }
    s.push_str(&chains);
    s
}

/// `(long)unit->mUnitClass->mUnitType`
pub(super) fn unit_type(u: UnitHandle, sim_world: &ee_sim::World) -> ClassId {
    gc::records::try_with_unit_class_in(u, |rec| rec.fields.unit_type, sim_world).expect("live unit class")
}

/// Resolve contacts in prepend order under the same arena borrow as the other unit references.
fn append_contacts(s: &mut String, units: &ee_sim::world::unit::Units, unit: &ee_sim::world::unit::Unit) {
    use std::fmt::Write;
    for &handle in unit.contacts() {
        let id = units.get_by_handle(handle).map_or(0, |other| other.rts.unit_id);
        write!(s, "{id},").unwrap();
    }
}

fn dump_unit(o: &mut Out, owner: &crate::sim_world::WorldCell, u: UnitHandle, sim_world: &mut ee_sim::World) {
    let player = gc::records::owner_of(u, sim_world)
        .map_or(-1, |player| i64::from(gc::records::player_rts(player, sim_world).player_id));
    let mut s = format!(
        "U {} type={} player={} hp={} tile={},{}",
        lu(gc::unit_id(u, sim_world)),
        ld(unit_type(u, sim_world).raw().into()),
        ld(player),
        hexf(gc::records::with_unit_in(u, |un| un.unit.hit_points, sim_world) as f64),
        ld(crate::gamecpp::records::with_unit(u, |rec| rec.rts.tile_x, sim_world) as i64),
        ld(crate::gamecpp::records::with_unit(u, |rec| rec.rts.tile_y, sim_world) as i64)
    );
    let c = gc::complex_cast(u, sim_world);
    let Some(x) = crate::gamecpp::records::complex_unit(c, sim_world) else {
        s.push_str("\n  rawu ");
        s.push_str(&gc::records::with_unit_in(u, |unit| unit_hex(unit, false), sim_world));
        s.push('\n');
        o.push(&s);
        return;
    };
    let [tile_sum, physics_sum] = {
        let world = &*sim_world;
        ee_sim::units::cu_life::tile_physics_parts(world, c)
    };
    let (r, location, frame) = gc::records::with_unit(
        x,
        |unit| (unit.complex.clone(), unit.physical_model.location.m, unit.physical_model.frame as i64),
        sim_world,
    );
    let command = ee_sim::units::script::registered_command(sim_world, r.command);
    let waypoints = gc::records::with_unit(x, |unit| unit.waypoints.as_deref().cloned(), sim_world).unwrap_or_default();
    let queues = gc::records::with_unit(x, queued_goals, sim_world);
    s.push_str(&format!(
        " upd={} cmd={} grp={} loc={},{},{} h={} c1={} c2={} wp={} pathdone={} arrived={} vel={} blocked={}",
        lu(r.times_updated as i64),
        command.map_or(-1, |kind| kind as i32),
        i64::from(r.active_group.is_some()),
        hexf(f64::from(location[0][3])),
        hexf(f64::from(location[1][3])),
        hexf(f64::from(location[2][3])),
        hexf(f64::from(r.height)),
        x8(i64::from(tile_sum)),
        x8(i64::from(physics_sum)),
        waypoints.len(),
        i64::from(r.is_path_done),
        i64::from(r.has_arrived),
        hexf(f64::from(r.velocity)),
        r.blocking_unit
            .and_then(|id| {
                gc::records::read_unit_in(gc::records::UnitKey::Id(id), |_, unit| Some(unit.rts.unit_id), sim_world)
            })
            .unwrap_or(0)
    ));
    s.push_str(&format!(
        " anim={}/{}/{}/{} reload={}",
        lu(r.animation as i64),
        lu(frame),
        lu(r.animation_time as i64),
        i64::from(r.is_animation_paused),
        ld(i64::from(r.reload_timer))
    ));
    s.push_str(" wps="); // the path's points (location, distance, start distance)
    for w in (0..waypoints.len()).filter_map(|i| waypoints.get(i)) {
        let [x, y, z] = w.location;
        let [x, y, z, distance, start] = [x, y, z, w.distance, w.start_distance].map(|v| hexf(f64::from(v)));
        s.push_str(&format!("{x},{y},{z}/{distance}/{start};"));
    }
    (|world: &ee_sim::World| {
        let Some(unit) = world.units().get_by_handle(x) else { return };
        for q in 0..unit.goal_queue_count() {
            let Some(queue) = unit.owned_goal_queue(q) else { continue };
            for &goal in &queue.goals {
                let (kind, sum) = ee_sim::units::goal_obj::checksum_entry(world, goal);
                let attempts = ee_sim::units::goal_obj::goal_path_attempts_in(world, goal);
                s.push_str(&format!(" g{q}:k{kind}:{}:a{attempts}", x8(i64::from(sum))));
            }
        }
        // the current goal decides when the unit gives up on its path
        let current = unit.complex.goal_state;
        let attempts = ee_sim::units::goal_obj::goal_path_attempts_in(world, current);
        let kind = world.goals().get(current).map_or(-1, |goal| goal.kind as i32);
        s.push_str(&format!(" current:k{kind}:a{attempts}"));
    })(sim_world);
    // what the raw bytes hold only as pointers: the contacts, the last attacker, the area effects
    s.push_str("\n  refs contacts=");
    let effects = |items: &[ee_sim::ids::AreaEffectHandle]| {
        items.iter().map(|&item| sim_world.area_effects.fields(item)).collect::<Vec<_>>()
    };
    let (own, affecting) = (effects(r.area_effects.items()), effects(r.affecting_area_effects.items()));
    let [attacker, unit_owner, holder] = gc::records::read_unit_in(
        gc::records::UnitKey::of(x),
        |world, unit| {
            let units = world.units();
            append_contacts(&mut s, units, unit);
            let cx = &unit.complex;
            Some(
                [cx.last_attacker, cx.owner, cx.holder]
                    .map(|id| id.and_then(|id| units.get(id)).map_or(0, |other| other.rts.unit_id)),
            )
        },
        sim_world,
    )
    .unwrap_or_default();
    s.push_str(&format!(
        " attacker={attacker} owner={unit_owner} holder={holder} ae={}/{}",
        own.len(),
        affecting.len()
    ));
    for effect in affecting {
        let id = gc::records::try_with_unit_in(effect.unit, |unit| unit.rts.unit_id, sim_world).unwrap_or(0);
        s.push_str(&format!(" {id}"));
    }
    for effect in own {
        let at = effect.location;
        s.push_str(&format!(" own@{},{}", hexf(f64::from(at.x)), hexf(f64::from(at.y))));
    }
    s.push_str("\n  raw ");
    s.push_str(&gc::records::with_unit_in(c, |unit| unit_hex(unit, true), sim_world));
    s.push('\n');
    let id = lu(gc::unit_id(u, sim_world));
    o.push(&s);
    for (q, goals) in queues.into_iter().enumerate() {
        // each goal's own out-of-synch dump
        for (g, goal) in goals.into_iter().enumerate() {
            o.push(&format!("  unit {id} goal {q}.{g}\n"));
            o.push(&gc::unit_ai_host::goal_dump(goal, sim_world, owner));
        }
    }
}

/// the active calamities, in order: their checksum's fields (EECalamity::GetOutOfSynchChecksum) and their units
fn dump_calamities(world: &ee_sim::World) -> String {
    let db = &world.calamity_classes;
    let mut text = String::new();
    if !db.loaded() {
        return text;
    }
    let unit_id = |unit: Option<ee_sim::ids::UnitHandle>| {
        world.units().get_by_handle(unit).map_or(0, |unit| i64::from(unit.rts.unit_id))
    };
    for (i, cast) in world.active_casts.iter().enumerate() {
        let c = cast.fields;
        let links = cast.links;
        let target = links.target_location;
        let saved = cast.tail.tile_place_holder1;
        let tile = [saved.x, saved.y];
        let class = db.class(ee_sim::tech::calamity_class::ClassKey::Handle(links.class));
        let sum = ee_sim::tech::calamity_record::checksum(&c, [target.x, target.y, target.z], tile);
        let line = format!(
            "CAL {i} class={} sum={} target={},{},{} tile={},{} int={},{} ids={},{} units={},{} player={} \
             bools={}{}{}{}{} floats={},{},{} epi={} alive={} discrete={} elapsed={}\n",
            class.map_or(-1, |row| ee_sim::tech::calamity_class::kind_number(row.kind)),
            x8(i64::from(sum as u32)),
            hexf(target.x as f64),
            hexf(target.y as f64),
            hexf(target.z as f64),
            tile[0],
            tile[1],
            ld(c.int_place_holder1 as i64),
            ld(c.int_place_holder2 as i64),
            lu(c.target_unit_id as i64),
            lu(c.originating_unit_id as i64),
            lu(unit_id(links.target_unit)),
            lu(unit_id(links.caster_unit)),
            lu(c.player_number as i64),
            c.bool_place_holder1 as i32,
            c.bool_place_holder2 as i32,
            c.initialized as i32,
            c.has_target_location as i32,
            c.has_target_unit as i32,
            hexf(c.float_place_holder1 as f64),
            hexf(c.float_place_holder2 as f64),
            hexf(c.height as f64),
            hexf(c.epicenter_factor as f64),
            hexf(c.time_alive as f64),
            hexf(c.discrete_update_time as f64),
            hexf(c.time_elapsed_since_last_update as f64)
        );
        text.push_str(&line);
    }
    text
}

/// the units of each map region in order (RTSRegionTable: FindImpactUnit and the target searches walk them)
/// (ee_combat regions.rs's saved order: the count, then each region's index, size and ids, -1 for none)
fn dump_regions(o: &mut Out, _owner: &crate::sim_world::WorldCell, sim_world: &ee_sim::World) {
    let order = {
        let world = sim_world;
        ee_sim::combat::regions::regions_order_in(world, world.map().and_then(|map| map.unit_regions_ref()))
    };
    let mut k = 1;
    while k < order.len() {
        let count = order[k + 1] as usize;
        let mut s = format!("REGION {}:", order[k]);
        for v in &order[k + 2..k + 2 + count] {
            s.push_str(&format!(" {}", if *v != u32::MAX { *v } else { 0 }));
        }
        s.push('\n');
        o.push(&s);
        k += 2 + count;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_dump_preserves_slot_gaps_and_separates_unit_chains() {
        let mut world = ee_sim::World::new();
        let mut p = Box::new(ee_sim::world::Player::new());
        let tree = world.tech_mut().new_tree();
        world.tech_mut().tree_fields_mut(tree).current_epoch = 4;
        p.objects.technologies = Some(tree);
        p.saved.resource_caps[2] = 1;
        p.saved.population_count = 2;
        p.saved.end_of_game_count = 3;
        let mut u = Box::new(ee_sim::world::Unit::new(false));
        u.rts.unit_id = u32::MAX;
        let head = world.units_mut().insert(u, false).1;
        p.objects.first_unit = Some(head);
        let first = world.register_unplaced_player(p);
        world.install_player_from_handle(ee_sim::ids::PlayerId::new(1).unwrap(), first);
        let last = world.register_unplaced_player(Box::new(ee_sim::world::Player::new()));
        let text = player_dump(&world, &[None, Some(first), None, Some(last)]);
        assert!(text.starts_with("P 1 pop=2 eog=3 epoch=4 res=0x1.0000000000000p+0,"));
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), 4);
        assert!(lines[1].starts_with("P 3 pop=0 eog=0 epoch=-1 res="));
        assert_eq!(lines[2..], ["PLAYERUNITS 1: 4294967295", "PLAYERUNITS 3:"]);
        let snapshot = roster_dump(&world, &[None, Some(first), None, Some(last)]);
        assert_eq!(snapshot, format!("UPDATE 0:\nACTIVATE 0:\nDEACTIVATE 0:\n{text}\n"));
    }

    #[test]
    fn checksum_without_a_live_physics_worker_reads_nothing() {
        let sim_world = &mut ee_sim::World::new();
        let owner = crate::sim_world::WorldCell::isolated();
        assert!(checksum(&owner, sim_world).is_none());
    }

    #[test]
    fn contact_dump_keeps_order_unsigned_ids_and_missing_references() {
        use ee_sim::world::unit::{Unit, Units};
        let mut units = Units::new();
        let mut target = Box::new(Unit::new(true));
        target.rts.unit_id = u32::MAX;
        let (_, handle) = units.insert(target, false);
        let [gone, other] = [1, 2].map(|n| ee_sim::ids::UnitHandle::from_raw(handle.raw() + n).unwrap());
        let mut source = Unit::new(true);
        let mut line = String::new();
        append_contacts(&mut line, &units, &source);
        assert!(line.is_empty());
        for contact in [gone, handle, other, handle] {
            source.add_contact_head(contact);
        }
        append_contacts(&mut line, &units, &source);
        assert_eq!(line, "4294967295,0,4294967295,0,");
    }

    #[test]
    fn a_dump_lists_the_empty_entries_of_a_goal_queue() {
        let mut world = ee_sim::World::new();
        let [first, last] =
            [22, 44].map(|time| world.goals_mut().alloc(ee_sim::unit_ids::EEUnitGoalKind::kGoalLocation, false, time));
        let mut unit = ee_sim::world::unit::Unit::new(true);
        assert!(super::queued_goals(&unit).is_empty());
        unit.push_owned_goal_queue(Box::new(ee_sim::units::goals::EeUnitsGoalQueue {
            goals: vec![Some(first), None, Some(last)],
            ..Default::default()
        }));
        assert_eq!(super::queued_goals(&unit), [vec![Some(first), None, Some(last)]]);
    }

    #[test]
    fn hexf_is_the_ucrt_form() {
        assert_eq!(hexf(1.0), "0x1.0000000000000p+0");
        assert_eq!(hexf(1.5), "0x1.8000000000000p+0");
        assert_eq!(hexf(-2.0), "-0x1.0000000000000p+1");
        assert_eq!(hexf(0.1), "0x1.999999999999ap-4");
        assert_eq!(hexf(f64::from(0.1f32)), "0x1.99999a0000000p-4");
        assert_eq!(hexf(0.0), "0x0.0000000000000p+0");
        assert_eq!(hexf(-0.0), "-0x0.0000000000000p+0");
        assert_eq!(hexf(f64::from_bits(1)), "0x0.0000000000001p-1022");
        assert_eq!(hexf(f64::INFINITY), "inf");
        assert_eq!(hexf(1024.0), "0x1.0000000000000p+10");
    }

    #[test]
    fn longs_are_32_bit() {
        assert_eq!(lu(-1), 4_294_967_295);
        assert_eq!(ld(0xffff_ffff), -1);
        assert_eq!(x8(0x1_0000_00ab), "000000ab");
    }

    #[test]
    fn dump_keeps_goal_and_path_text_in_order() {
        let mut out = Out(std::io::BufWriter::new(Vec::new()));
        for part in ["STATE ", "path\n", "unit\n", "goal α\n"] {
            out.push(part);
        }
        let eol = if cfg!(windows) { "\r\n" } else { "\n" };
        assert_eq!(out.0.into_inner().unwrap(), format!("STATE path{eol}unit{eol}goal α{eol}").as_bytes());
    }

    #[test]
    fn unit_hex_reads_fields_without_layout_or_capacity_dependencies() {
        use ee_sim::world::unit::Unit;
        let mut unit = Unit::new(true);
        let simple = unit_hex(&unit, false);
        let full = unit_hex(&unit, true);
        assert!(simple.starts_with("01000000"));
        assert!(full.starts_with(&simple));
        assert!(full.len() > simple.len());
        assert!(full.bytes().all(|b| b.is_ascii_hexdigit()));
        unit.complex.cargo.reserve(10);
        assert_eq!(unit_hex(&unit, true), full);
        unit.complex.height = -0.0;
        assert_eq!(&unit_hex(&unit, true)[simple.len()..simple.len() + 8], "00000080");
        assert_eq!(unit_hex(&unit, false), simple);
        unit.unit.hit_points = -27;
        assert_ne!(unit_hex(&unit, false), simple);
    }
}
