//! Optional live movement trace and explicit single-player order fixture.
use ee_sim::unit_ids::Domains;
use ee_sim::unit_ids::EEUnitGoalKind;
use ee_sim::units::location::get_in;
use ee_sim::world::PlayerView;
use std::{
    collections::BTreeSet,
    fs::File,
    io::{self, BufWriter, Write},
};

pub(super) struct Trace {
    file: BufWriter<File>,
    searches: BufWriter<File>,
    fixture: Option<Fixture>,
    next: i32,
    tracked: BTreeSet<u32>,
    error: Option<io::Error>,
}

impl Trace {
    pub fn open(batch: bool) -> Result<Option<Self>, String> {
        let Some(path) = std::env::var_os("EE_PATH_TRACE") else { return Ok(None) };
        if batch {
            return Err("EE_PATH_TRACE needs one game per process".into());
        }
        let path = std::path::PathBuf::from(path);
        let fixture = Fixture::open(&path)?;
        let searches = BufWriter::new(File::create(path.with_extension("search")).map_err(|e| e.to_string())?);
        let file = File::create(path).map_err(|e| format!("path trace: {e}"))?;
        Ok(Some(Self { searches, fixture, file: BufWriter::new(file), next: 0, tracked: BTreeSet::new(), error: None }))
    }

    pub fn flush(&mut self) -> io::Result<()> {
        if let Some(error) = self.error.take() {
            return Err(error);
        }
        self.searches.flush()?;
        if let Some(f) = &mut self.fixture {
            f.positions.flush()?;
        }
        self.file.flush()
    }

    pub fn sample(&mut self, ms: i32, world: &ee_sim::World) {
        if ms >= self.next && self.error.is_none() {
            self.next = ms + 250;
            self.error = self.write_frame(ms, world).err();
        }
    }

    fn write_frame(&mut self, ms: i32, world: &ee_sim::World) -> io::Result<()> {
        for s in ee_sim::astar::path_search::take_search_samples(world, std::time::Instant::now) {
            writeln!(
                self.searches,
                "{ms},{},{},{},{},{},{},{},{},{},{}",
                s.id,
                s.bounded as u8,
                s.fresh as u8,
                s.from.x,
                s.from.y,
                s.to.x,
                s.to.y,
                s.steps,
                s.nanos,
                s.nearest as u8
            )?;
        }
        if let Some(f) = &mut self.fixture {
            f.tick(ms, world)?;
        }
        writeln!(self.file, "@,{ms}")?;
        let mut next = BTreeSet::new();
        for (_, player) in world.players() {
            let player = PlayerView::from_player(player);
            if player.id() == 0 {
                continue;
            }
            for u in player.units_in(world) {
                if !u.is_complex() {
                    continue;
                }
                let id = u.id();
                let alive = u.hit_points() > 0 && u.container_key().is_none();
                // Active goal skips temporary formation waypoints.
                let goal = u
                    .active_goal_in(world)
                    .filter(|g| g.0 == Some(EEUnitGoalKind::kGoalLocation))
                    .and_then(|_| u.active_goal_id())
                    .or_else(|| {
                        u.goal_in(world)
                            .filter(|g| g.0 == Some(EEUnitGoalKind::kGoalLocation))
                            .and_then(|_| u.goal_id())
                    });
                let [x, y, _] = u.location_in(world);
                if let Some(handle) = goal.filter(|_| alive) {
                    let Some(class) = u.class_in(world) else { continue };
                    let domain = match class.domains() {
                        Domains::LAND => "land",
                        Domains::SEA => "sea",
                        Domains::SPACE => "space",
                        _ => continue,
                    };
                    let order = get_in(world, handle);
                    let handle = handle.to_raw();
                    if !order.auto_waypoint {
                        let [tx, ty, _] = order.location;
                        let cx = u.complex_fields();
                        let terrain = world
                            .map()
                            .and_then(|m| m.tile(tx.floor() as i64, ty.floor() as i64))
                            .map(|tile| tile.terrain_type());
                        let stats = u.stats();
                        let fields = &class.unit_class().fields;
                        let passable = if let Some(terrain) = terrain.filter(|t| t.index() < fields.terrain_types.len())
                        {
                            i32::from(ee_sim::units::cls_answers::can_move_on_terrain(
                                fields,
                                stats.as_ref().map(|s| &s.upgrade().fields),
                                terrain,
                            ))
                        } else {
                            -1
                        };
                        let terrain = terrain.map_or(-1, |t| t.raw());
                        let path = world.units().get_by_handle(u.key()).and_then(|v| v.waypoints.as_deref());
                        let [wx, wy, _] = path.and_then(|p| p.path_start()).map_or([0.; 3], |p| p.0);
                        writeln!(
                            self.file,
                            "{id},{x},{y},{handle},{tx},{ty},{domain},{},{},{},{},{},{},{terrain},{passable},{wx},{wy},{},{},{},{}",
                            player.id(),
                            class.unit_type().raw(),
                            u.active_group_id().map_or(0, |id| id.to_raw()),
                            cx.collision_state,
                            cx.num_path_requests,
                            cx.velocity,
                            path.map_or(0, |p| p.len()),
                            cx.collision_resolution_count,
                            cx.current_physics_action,
                            cx.blocking_unit.map_or(0, |id| id.to_raw())
                        )?;
                        next.insert(id);
                        continue;
                    }
                }
                if self.tracked.contains(&id) {
                    // The successor at the first sample without the location order.
                    // The command and both goal slots can change independently.
                    writeln!(
                        self.file,
                        "{id},{x},{y},{},{},{},{},{},{}",
                        if alive { "ended" } else { "removed" },
                        u.goal_in(world).and_then(|g| g.0).map_or(0, |kind| kind as u8),
                        u.active_goal_in(world).and_then(|g| g.0).map_or(0, |kind| kind as u8),
                        u.command_type() as u32,
                        u.complex_fields().current_physics_action,
                        u.active_group_id().map_or(0, |id| id.to_raw())
                    )?;
                }
            }
        }
        self.tracked = next;
        Ok(())
    }
}

/// Only enabled by the controlled EE-SIM benchmark. Send the same selection
/// and ground order records as the local player's ordinary input.
struct Fixture {
    kind: u64,
    count: usize,
    target: [f32; 2],
    formation: bool,
    sent: bool,
    positions: BufWriter<File>,
}

impl Fixture {
    fn open(path: &std::path::Path) -> Result<Option<Self>, String> {
        let Ok(config) = std::env::var("EE_PATH_ORDER") else { return Ok(None) };
        let values =
            config.split(',').map(str::parse::<u32>).collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
        let [kind, count, x, y, formation] = values[..] else { return Err("expected kind,count,x,y,formation".into()) };
        if count as usize > crate::gamecpp::msg_objs::BOX_LIMIT || formation > 1 {
            return Err("invalid fixture size or formation".into());
        }
        let positions = BufWriter::new(File::create(path.with_extension("units")).map_err(|e| e.to_string())?);
        Ok(Some(Self {
            kind: kind.into(),
            count: count as usize,
            target: [x as f32 + 0.5, y as f32 + 0.5],
            formation: formation != 0,
            sent: false,
            positions,
        }))
    }

    fn tick(&mut self, ms: i32, world: &ee_sim::World) -> io::Result<()> {
        use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue as V};
        use ee_sim::message_ids::EEMessageID as M;
        if self.count == 0 {
            if !self.sent {
                let Some(map) = world.map() else { return Ok(()) };
                for y in 0..map.size() {
                    for x in 0..map.size() {
                        if let Some(tile) = map.tile(x, y) {
                            writeln!(self.positions, "{x},{y},{},{}", tile.terrain_type().raw(), tile.units().len())?;
                        }
                    }
                }
                self.sent = true;
            }
            return Ok(());
        }
        let mut ids = Vec::new();
        for (_, p) in world.players() {
            let player = PlayerView::from_player(p);
            if player.id() != 1 {
                continue;
            }
            for u in player.units_in(world) {
                if !u.is_complex()
                    || u.hit_points() <= 0
                    || u.class_in(world).is_none_or(|c| c.unit_type() != self.kind)
                {
                    continue;
                }
                ids.push(u.id());
                let [x, y, _] = u.location_in(world);
                writeln!(self.positions, "{ms},{},{x},{y},{}", u.id(), u.command_type() as u32)?;
            }
        }
        if !self.sent && ms >= 15000 && ids.len() == self.count {
            let send = |msg| {
                crate::gamecpp::net::global()
                    .local_input(msg, None)
                    .map_err(|_| io::Error::other("local input rejected"))
            };
            ids.sort_unstable();
            let class = u16::try_from(self.kind).ok().map(ee_sim::ids::ClassId::new);
            let packets = crate::gamecpp::msg_objs::selection_packets(&ids, 1, M::kMessageSelectUnits as u8);
            for (kind, data) in packets {
                send(crate::gamecpp::msg_objs::selection_record(kind, &data, class))?;
            }
            send(new_record(
                M::kMessagePathTo as u8,
                &[
                    V::float(0.),
                    V::float(self.target[0]),
                    V::float(self.target[1]),
                    V::integer(1),
                    V::integer(0),
                    V::integer(0),
                    V::integer(self.formation as i64),
                ],
            ))?;
            writeln!(self.positions, "order,{ms}")?;
            self.sent = true;
        }
        Ok(())
    }
}
