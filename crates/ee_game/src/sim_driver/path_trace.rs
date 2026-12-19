//! Optional read-only observation of live orders for tools/path_bench.py.
use ee_sim::units::{
    group::{EE_MOVEMENT_LAND, EE_MOVEMENT_SEA, EE_MOVEMENT_SPACE},
    location::{get_in, GOAL_LOCATION},
};
use ee_sim::world::PlayerView;
use std::{
    collections::BTreeSet,
    fs::File,
    io::{self, BufWriter, Write},
};

pub(super) struct Trace {
    file: BufWriter<File>,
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
        let file = File::create(path).map_err(|e| format!("path trace: {e}"))?;
        Ok(Some(Self { file: BufWriter::new(file), next: 0, tracked: BTreeSet::new(), error: None }))
    }

    pub fn flush(&mut self) -> io::Result<()> {
        if let Some(error) = self.error.take() {
            return Err(error);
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
                let alive = u.hit_points() > 0 && u.container_handle() == 0;
                // Active goal skips temporary formation waypoints.
                let goal = u
                    .active_goal_in(world)
                    .filter(|g| g.0 == GOAL_LOCATION)
                    .map(|_| u.active_goal_handle())
                    .or_else(|| u.goal_in(world).filter(|g| g.0 == GOAL_LOCATION).map(|_| u.goal_handle()));
                let [x, y, _] = u.location_in(world);
                if let Some(handle) = goal.filter(|_| alive) {
                    let Some(class) = u.class_in(world) else { continue };
                    let domain = match class.domains() {
                        EE_MOVEMENT_LAND => "land",
                        EE_MOVEMENT_SEA => "sea",
                        EE_MOVEMENT_SPACE => "space",
                        _ => continue,
                    };
                    let order = get_in(world, handle);
                    if !order.auto_waypoint {
                        let [tx, ty, _] = order.location;
                        let cx = u.complex_fields();
                        let terrain = world
                            .map()
                            .and_then(|m| m.tile(tx.floor() as i64, ty.floor() as i64))
                            .map_or(-1, |tile| tile.terrain_type());
                        let stats = u.stats();
                        let fields = &class.unit_class().fields;
                        let passable = if (0..32).contains(&terrain) && (terrain as usize) < fields.mTerrainTypes.len()
                        {
                            i32::from(ee_sim::units::cls_answers::can_move_on_terrain(
                                fields,
                                stats.as_ref().map(|s| &s.upgrade().fields),
                                terrain,
                            ))
                        } else {
                            -1
                        };
                        let path = world.units().get_by_handle(u.handle()).and_then(|v| v.waypoints.as_deref());
                        let [wx, wy, _] = path.and_then(|p| p.path_start()).map_or([0.; 3], |p| p.0);
                        writeln!(
                            self.file,
                            "{id},{x},{y},{handle},{tx},{ty},{domain},{},{},{},{},{},{},{terrain},{passable},{wx},{wy},{},{},{},{}",
                            player.id(),
                            class.unit_type(),
                            u.active_group_handle(),
                            cx.mCollisionState,
                            cx.mNumPathRequests,
                            cx.mVelocity,
                            path.map_or(0, |p| p.len()),
                            cx.mCollisionResolutionCount,
                            cx.mCurrentPhysicsAction,
                            cx.mBlockingUnit.map_or(0, |id| id.to_raw())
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
                        u.goal_in(world).map_or(0, |g| g.0),
                        u.active_goal_in(world).map_or(0, |g| g.0),
                        u.command_type(),
                        u.complex_fields().mCurrentPhysicsAction,
                        u.active_group_handle()
                    )?;
                }
            }
        }
        self.tracked = next;
        Ok(())
    }
}
