//! The unit stream binds independent save and load sequences to the arena.
//! Primitive GameFile I/O has no simulation callbacks. Goal archives and path
//! manager calls run outside the record borrow, as do all load callbacks.

#![cfg(not(test))]

use crate::ids::UnitHandle;
use crate::save_versions::{SaveFeature, SaveVersion};
use crate::units::cu_body::game::Game;
use crate::units::dop_load::Restore;
use crate::units::dop_records::{RecordEdit, RecordUpdate, UnitEdit};
use crate::units::dop_save;
use crate::units::eu_more::OwnedGame;
use crate::units::goal_obj::{GoalCall, GoalRecord};
use crate::units::goals::{QueueSave, QueueWriter};
use crate::units::player_save::SaveFile;
use crate::units::rec;
use crate::units::save_prim::SaveIo;
use crate::units::unit_load::*;
use crate::units::unit_save::*;
use crate::units::unit_save_views::{self as views, Collection, RetainedLink};
use crate::world::game_hooks::GameWorld;
use crate::world::unit_fields::EeUnitsIgnoredTarget;
use crate::world::view::UnitView;
use ee_base::fs::{GameFile, ResultCode as _};
use ee_base::math::types::{Ge3DPoint, GeColor, GeOrientation, U2DPointFloat};

/// The save's or load's context (the original's `EEUnitSaveContext`): the unit (its `RTSUnit*`), the file, the
/// version and the complex unit's stand-in goal queue (a load's queues past its own).
struct Context<'a> {
    owner: &'a dyn GameWorld,
    unit: UnitHandle,
    file: &'a mut GameFile,
    major: u32,
    minor: u32,
    spare: Option<crate::units::goals::EeUnitsGoalQueue>,
    source: crate::save_versions::LoadSource,
}

fn input(archive: &SaveFile<'_>) -> EeUnitsUnitSaveIn {
    let (major, minor) = (archive.major, archive.minor);
    // Only complex records consume these versioned sections.
    EeUnitsUnitSaveIn {
        major,
        minor,
        live_state: u8::from(SaveVersion::new(major, minor).has(SaveFeature::LiveState)),
        running_state: u8::from(SaveVersion::new(major, minor).has(SaveFeature::RunningState)),
    }
}

impl<'a> Context<'a> {
    fn new(owner: &'a dyn GameWorld, unit: UnitHandle, archive: SaveFile<'a>) -> Self {
        Self {
            owner,
            unit,
            file: archive.file,
            major: archive.major,
            minor: archive.minor,
            spare: None,
            source: archive.source,
        }
    }
}

pub(super) fn load_unit(
    owner: &dyn GameWorld,
    unit: UnitHandle,
    archive: SaveFile<'_>,
    sim_world: &mut crate::World,
) -> i32 {
    let input = input(&archive);
    let mut ctx = Context::new(owner, unit, archive);
    let status = load_with(&mut ctx, &mut OwnedGame { owner }, unit, &input, sim_world);
    if let Some(mut spare) = ctx.spare {
        spare.clear_owned(&mut crate::units::goals::ScopedGoals(owner), sim_world);
    }
    status
}

impl SaveIo for Context<'_> {
    fn remaining_bytes(&self) -> Option<usize> {
        self.file.remaining_bytes()
    }

    fn transfer(&mut self, field: crate::units::save_prim::Primitive<'_>) -> ee_base::fs::Result<()> {
        self.file.transfer(field)
    }
}

/// A single section of the stream. Recreate this view after every goal or
/// path-manager callback, even if the original handle no longer resolves.
struct SaveRecords<'w> {
    world: &'w crate::World,
    record: Option<&'w crate::world::Unit>,
    view: Option<UnitView<'w>>,
    file: &'w mut GameFile,
}

impl SaveIo for SaveRecords<'_> {
    fn remaining_bytes(&self) -> Option<usize> {
        self.file.remaining_bytes()
    }

    fn transfer(&mut self, field: crate::units::save_prim::Primitive<'_>) -> ee_base::fs::Result<()> {
        self.file.transfer(field)
    }
}

impl SaveRecords<'_> {
    fn collection(&mut self, collection: Collection) -> i32 {
        let section = self.view.as_ref().and_then(|u| views::section(self.world, u, collection));
        section.map_or(0, |s| s.write(self).code())
    }
}

impl QueueWriter for SaveRecords<'_> {
    type Entry = GoalCall;
    fn write_u32(&mut self, value: u32) -> i32 {
        ee_base::fs::FsWrite::write_u32(self.file, value).code()
    }
    fn write_u8(&mut self, value: u8) -> i32 {
        ee_base::fs::FsWrite::write_u8(self.file, value).code()
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        self.write_u8(u8::from(value))
    }
    fn prepare_entry(&self, goal: Option<crate::ids::GoalId>) -> (u8, Self::Entry) {
        let (kind, _, call) = GoalRecord::in_world(self.world, goal).prepare(goal, super::rust_goal::GoalAction::Save);
        (kind.map_or(0, |kind| kind as u8), call)
    }
}

pub(super) enum SavePause {
    Goal(QueueSave, Box<GoalCall>),
    Path,
}
pub(super) enum Resume {
    Goal(QueueSave, i32),
    Path(i32),
}

/// The unit snapshot stays with the roster. Only the live records are
/// reacquired after a goal archive or the path manager has run.
pub(super) fn write_section(
    world: &crate::World,
    archive: SaveFile<'_>,
    unit: &super::player_save::SavedUnit,
    resume: Option<Resume>,
) -> Result<Option<SavePause>, i32> {
    let complex = || unit.snapshot.complex.as_ref().expect("only complex units suspend");
    let input = input(&archive);
    let mut writer = SaveRecords {
        world,
        record: rec::unit_in(world, unit.handle),
        view: UnitView::from_world_handle(world, unit.handle),
        file: archive.file,
    };
    let queues = match resume {
        None => match SavePhase::Begin(&unit.snapshot).advance(&mut writer, &input) {
            SaveAction::Goals(count) => dop_save::queues(&mut writer, count).map_err(ee_base::fs::Error::code),
            SaveAction::Done(0) => return Ok(None),
            SaveAction::Done(status) => return Err(status),
            SaveAction::Path => unreachable!("path follows goal queues"),
        },
        Some(Resume::Goal(queues, 0)) => Ok(queues),
        Some(Resume::Goal(_, status)) => Err(status),
        Some(Resume::Path(status)) => {
            return finish_section(SavePhase::AfterPath(complex(), status).advance(&mut writer, &input));
        }
    };
    let record = writer.record;
    let status = match queues {
        Ok(mut stream) => match stream
            .advance(&mut writer, |index| record.and_then(|u| u.owned_goal_queue(index)).cloned().unwrap_or_default())
        {
            Ok(Some(call)) => return Ok(Some(SavePause::Goal(stream, Box::new(call)))),
            Ok(None) => 0,
            Err(status) => status,
        },
        Err(status) => status,
    };
    finish_section(SavePhase::AfterGoals(complex(), status).advance(&mut writer, &input))
}

fn finish_section(action: SaveAction) -> Result<Option<SavePause>, i32> {
    match action {
        SaveAction::Goals(_) => unreachable!("already past goal queues"),
        SaveAction::Path => Ok(Some(SavePause::Path)),
        SaveAction::Done(0) => Ok(None),
        SaveAction::Done(status) => Err(status),
    }
}

impl SavePause {
    pub(super) fn run(
        self,
        owner: &dyn GameWorld,
        unit: UnitHandle,
        archive: SaveFile<'_>,
        sim_world: &mut crate::World,
    ) -> Resume {
        match self {
            Self::Goal(queues, call) => {
                Resume::Goal(queues, call.archive_in(owner, archive.file, (archive.major, archive.minor), sim_world))
            }
            Self::Path => Resume::Path(Context::new(owner, unit, archive).save_path(sim_world)),
        }
    }
}

impl Context<'_> {
    fn save_path(&mut self, sim_world: &mut crate::World) -> i32 {
        let goal = match crate::astar::pm::call(
            self.owner,
            crate::astar::pm::PathCall::PathGoal { unit: Some(self.unit) },
            sim_world,
        ) {
            crate::astar::pm::PathReply::Goal(goal) => goal,
            _ => None,
        };
        let r = self.write_bool(goal.is_none()).code();
        if r != 0 {
            return r;
        }
        let (x, y) = goal.unwrap_or_default();
        ee_base::math::u2d::point_io_long(self.file, &mut [x, y], true).code()
    }
    fn release_link(&mut self, link: RetainedLink, sim_world: &mut crate::World) {
        if let Some(last) = link.commit_in(self.owner, self.unit, sim_world) {
            last.finish(self.owner, sim_world);
            self.edit(link.clear(), sim_world);
        }
    }
}

impl Writer for SaveRecords<'_> {
    fn id(&mut self, key: SavedId) -> i64 {
        self.view.as_ref().and_then(|u| views::saved_id(self.world, u, key)).unwrap_or_default()
    }
    fn maximum(&mut self, key: Maximum) -> i64 {
        self.view.as_ref().and_then(|u| views::maximum(self.world, u, key)).unwrap_or_default()
    }
    fn scale(&mut self) -> f32 {
        self.view.as_ref().filter(|u| u.is_complex()).map_or(0., |u| u.model_scale_in(self.world))
    }
    fn save_build_queue(&mut self) -> i32 {
        self.collection(Collection::BuildQueue)
    }
    fn save_cargo(&mut self) -> i32 {
        self.collection(Collection::Cargo)
    }
    fn save_held_units(&mut self) -> i32 {
        self.collection(Collection::HeldUnits)
    }
    fn save_unit_variables(&mut self) -> i32 {
        self.collection(Collection::UnitVariables)
    }
    fn save_bounded_path_tiles(&mut self) -> i32 {
        self.collection(Collection::BoundedPathTiles)
    }
    fn save_contacts(&mut self) -> i32 {
        self.collection(Collection::Contacts)
    }

    fn save_citizen_queue(&mut self) -> i32 {
        let queue = self.record.map_or(&[][..], |u| u.complex.citizen_build_queue.as_slice());
        let counts = dop_save::citizen_count(self.world, queue);
        dop_save::citizens(self, counts, |ctx, slot| dop_save::citizen_id(ctx.world, queue[slot])).code()
    }
    fn save_waypoints(&mut self) -> i32 {
        let waypoints = self.record.and_then(|u| u.waypoints.as_deref());
        dop_save::waypoints(self, waypoints.map_or(0, |v| v.len()), |ctx, i| {
            let p = waypoints.expect("bounded waypoint")[i];
            let [x, y, z] = p.location;
            let pt = ee_base::math::types::Ge3DPoint { x, y, z };
            ee_data::value_codecs::point_3d_save(&pt, ctx.file)?;
            Ok(p)
        })
        .code()
    }
    fn save_turret_angles(&mut self) -> i32 {
        // The linked graphic can have fewer parts than the allocated angles.
        let model = crate::units::host_fwd::UnitModel::linked(self.world, self.record);
        let count = model.graphics.turret_count(model.handle) as i32;
        let record = self.record;
        dop_save::turrets(self, count, |i| record.map_or(0., |u| u.complex.turret_angles[i])).code()
    }
    fn queue_count(&self) -> usize {
        self.record.map_or(0, |u| u.goal_queue_count())
    }
    fn save_ignored_targets(&mut self, targets: &[EeUnitsIgnoredTarget]) -> i32 {
        dop_save::ignored(self, targets.len(), |i| targets[i]).code()
    }
    fn save_projectile_start(&mut self, pt: Ge3DPoint) -> i32 {
        ee_data::value_codecs::point_3d_save(&pt, self.file).code()
    }
    fn save_location(&mut self) -> i32 {
        let loc = self.record.map(|u| u.physical_model.location).unwrap_or_default();
        ee_data::value_codecs::transform_save(&loc, self.file).code()
    }
    fn save_angular_velocity(&mut self, v: GeOrientation) -> i32 {
        ee_data::value_codecs::orientation_save(&v, self.file).code()
    }
    fn save_orientation(&mut self, v: GeOrientation) -> i32 {
        ee_data::value_codecs::orientation_save(&v, self.file).code()
    }
    fn save_pair(&mut self, p: U2DPointFloat) -> i32 {
        let mut pair = [p.x, p.y];
        ee_base::math::u2d::point_io_float(self.file, &mut pair, true).code()
    }
    fn save_color(&mut self, c: GeColor) -> i32 {
        ee_data::value_codecs::color_save(&c, self.file).code()
    }
    fn save_fire_effect(&mut self, v: u32) -> i32 {
        self.write_ulong(v).code()
    }
    fn save_last_map_position(&mut self, pt: Ge3DPoint) -> i32 {
        ee_data::value_codecs::point_3d_save(&pt, self.file).code()
    }
}
impl Restore for Context<'_> {
    fn edit(&mut self, edit: UnitEdit, sim_world: &mut crate::World) {
        RecordEdit::Unit(edit).commit_in(self.owner, self.unit, sim_world);
    }
}

impl Loader for Context<'_> {
    fn restore_pose(&mut self, pose: SavedPose, sim_world: &mut crate::World) {
        let target = PoseTarget { unit: self.unit, source: self.source, version: (self.major, self.minor) };
        if let Some(value) = pose.commit_in(self.owner, target, sim_world) {
            crate::units::cu_body::start_action(&mut Game::for_owner(self.owner), Some(self.unit), value, sim_world);
        }
    }
    fn release_attacker(&mut self, sim_world: &mut crate::World) {
        self.release_link(RetainedLink::LastAttacker, sim_world);
    }
    fn release_owner(&mut self, sim_world: &mut crate::World) {
        self.release_link(RetainedLink::Owner, sim_world);
    }
    fn path(&mut self, sim_world: &mut crate::World) -> i32 {
        let (r, pending) = pending_path(self, |ctx| {
            let mut pair = [0, 0];
            let r = ee_base::math::u2d::point_io_long(ctx.file, &mut pair, false);
            (r.code(), pair)
        });
        if let Some([x, y]) = pending {
            crate::astar::pm::restore_pending(self.owner, Some(self.unit), (x, y), sim_world);
        }
        r
    }
    fn location(&mut self, sim_world: &mut crate::World) -> i32 {
        ee_data::value_codecs::transform_load(self.file).map(|t| self.edit(UnitEdit::Location(t), sim_world)).code()
    }
    fn waypoints(&mut self, points: &mut super::waypoints::EeUnitsWaypoints) -> i32 {
        let mut n = 0;
        let mut r = self.read_long(&mut n).code();
        for _ in 0..n {
            if r != 0 {
                break;
            }
            let point = match ee_data::value_codecs::point_3d_load(self.file) {
                Ok(point) => point,
                Err(e) => {
                    r = e.code();
                    break;
                }
            };
            let mut waypoint = crate::units::waypoints::EeUnitsWaypoint {
                location: [point.x, point.y, point.z],
                ..Default::default()
            };
            r = self.read_float(&mut waypoint.distance).code();
            if r == 0 {
                r = self.read_float(&mut waypoint.start_distance).code();
            }
            if r == 0 {
                points.push_back(waypoint);
            }
        }
        r
    }
    fn goal_queues(&mut self, sim_world: &mut crate::World) -> i32 {
        load_queues(
            self,
            sim_world,
            |ctx, step, sim_world| step.commit_in(ctx.owner, ctx.unit, sim_world),
            |ctx, queue, sim_world| {
                let q = match queue {
                    Some(queue) => queue,
                    None => ctx.spare.get_or_insert_with(|| crate::units::goals::EeUnitsGoalQueue {
                        unit: Some(ctx.unit),
                        ..Default::default()
                    }),
                };
                crate::units::goals::load_queue_in(ctx.owner, q, ctx.file, (ctx.major, ctx.minor), sim_world)
            },
        )
    }
    fn projectile_start(&mut self, pt: &mut Ge3DPoint) -> ee_base::fs::Result<()> {
        ee_data::value_codecs::point_3d_load(self.file).map(|v| *pt = v)
    }
    fn orientation(&mut self, v: &mut GeOrientation) -> i32 {
        ee_data::value_codecs::orientation_load(self.file).map(|o| *v = o).code()
    }
    fn pair(&mut self, p: &mut U2DPointFloat) -> i32 {
        let mut pair = [p.x, p.y];
        let r = ee_base::math::u2d::point_io_float(self.file, &mut pair, false);
        [p.x, p.y] = pair;
        r.code()
    }
    fn color(&mut self, c: &mut GeColor) -> i32 {
        ee_data::value_codecs::color_load(self.file).map(|v| *c = v).code()
    }
    fn last_map_position(&mut self, pt: &mut Ge3DPoint) -> ee_base::fs::Result<()> {
        ee_data::value_codecs::point_3d_load(self.file).map(|v| *pt = v)
    }
}
