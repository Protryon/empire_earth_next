//! The unit stream binds independent save and load sequences to the arena.
//! Primitive GameFile I/O has no simulation callbacks. Goal archives and path
//! manager calls run outside the record borrow, as do all load callbacks.

#![cfg(not(test))]

use crate::units::cu_body::game::Game;
use crate::units::cu_records::RecordQuery;
use crate::units::dop_load::Restore;
use crate::units::dop_records::{RecordEdit, RecordUpdate, UnitEdit};
use crate::units::dop_save;
use crate::units::eu_more::OwnedGame;
use crate::units::player_save::{SaveCtx, SaveFile};
use crate::units::rec;
use crate::units::save_prim::SaveIo;
use crate::units::unit_load::*;
use crate::units::unit_save::*;
use crate::units::unit_save_views::{self as views, Collection, RetainedLink};
use crate::world::game_hooks::GameWorld;
use crate::world::unit_fields::EeUnitsIgnoredTarget;
use crate::world::view::UnitView;
use ee_base::math::types::GeTransformation;
use ee_base::math::types::{Ge3DPoint, GeColor, GeOrientation, U2DPointFloat};

/// The save's or load's context (the original's `EEUnitSaveContext`): the unit (its `RTSUnit*`), the file, the
/// version and the complex unit's stand-in goal queue (a load's queues past its own).
struct Context<'a> {
    owner: &'a dyn GameWorld,
    unit: u64,
    file: SaveCtx,
    major: u32,
    minor: u32,
    spare: Option<crate::units::goals::EeUnitsGoalQueue>,
    source: crate::save_versions::LoadSource,
}

/// `RTSUnit::Load`/`Save` (`kind` 0), `EEUnit`'s (1) and `EEComplexUnit`'s (2) on `unit`: the result.
pub(super) fn transfer_unit(owner: &dyn GameWorld, u: u64, archive: SaveFile, snapshot: Option<&UnitSnapshot>) -> i32 {
    let (major, minor, file) = (archive.major, archive.minor, SaveCtx(archive.file));
    let mut ctx = Context { owner, unit: u, file, major, minor, spare: None, source: archive.source };
    // Only complex records consume these versioned sections.
    let input = EeUnitsUnitSaveIn {
        major,
        minor,
        live_state: u8::from(crate::save_versions::EESaveHasLiveState(major, minor)),
        running_state: u8::from(crate::save_versions::EESaveHasRunningState(major, minor)),
    };
    let r = if let Some(snapshot) = snapshot {
        ctx.write_snapshot(snapshot, &input)
    } else {
        let (status, pending) = load_with(&mut ctx, &mut OwnedGame { owner }, u, &input);
        if let Some(loaded) = pending {
            loaded.queue();
        }
        status
    };
    if let Some(mut spare) = ctx.spare {
        spare.clear_owned(&mut crate::units::goals::ScopedGoals(owner));
    }
    r
}

impl SaveIo for Context<'_> {
    fn transfer(&mut self, field: crate::units::save_prim::Primitive<'_>) -> i32 {
        self.file.transfer(field)
    }
}

/// A single section of the stream. Recreate this view after every goal or
/// path-manager callback, even if the original handle no longer resolves.
struct SaveRecords<'w> {
    world: &'w crate::World,
    record: Option<&'w crate::world::Unit>,
    view: Option<UnitView<'w>>,
    file: SaveCtx,
}

impl SaveIo for SaveRecords<'_> {
    fn transfer(&mut self, field: crate::units::save_prim::Primitive<'_>) -> i32 {
        self.file.transfer(field)
    }
}

impl SaveRecords<'_> {
    fn collection(&mut self, collection: Collection) -> i32 {
        let section = self.view.as_ref().and_then(|u| views::section(self.world, u, collection));
        section.map_or(0, |s| s.write(self))
    }
}

#[derive(Clone, Copy)]
struct ResumeAction(u32);
impl RecordQuery for ResumeAction {
    type Value = Option<i64>;
    fn resolve(self, world: &crate::World, unit: u64) -> Self::Value {
        let u = UnitView::from_world_handle(world, unit)?;
        let class = u.class_in(world)?;
        saved_action(self.0, |id| crate::units::script::class_action(world, class.unit_class(), id as i32) != 0)
    }
}
impl RecordQuery for RetainedLink {
    type Value = Option<u64>;
    fn resolve(self, world: &crate::World, unit: u64) -> Self::Value {
        self.retained_in(world, unit)
    }
}

impl Context<'_> {
    fn write_snapshot(&mut self, snapshot: &UnitSnapshot, input: &EeUnitsUnitSaveIn) -> i32 {
        let mut phase = SavePhase::Begin(snapshot);
        loop {
            let action = self.owner.inspect(|world| {
                let mut writer = SaveRecords {
                    world,
                    record: rec::unit_in(world, self.unit),
                    view: UnitView::from_world_handle(world, self.unit),
                    file: self.file,
                };
                phase.advance(&mut writer, input)
            });
            phase = match action {
                SaveAction::Goals(cx, count) => SavePhase::AfterGoals(cx, self.save_goal_queues(count)),
                SaveAction::Path(cx) => SavePhase::AfterPath(cx, self.save_path()),
                SaveAction::Done(status) => return status,
            };
        }
    }
    fn save_goal_queues(&mut self, count: usize) -> i32 {
        let unit = self.unit;
        dop_save::queues(self, count, |ctx, i| {
            let q = rec::with_unit_in(ctx.owner, ctx.unit, |u| u.owned_goal_queue(i).cloned())
                .flatten()
                .unwrap_or_else(|| crate::units::goals::EeUnitsGoalQueue { unit, ..Default::default() });
            crate::units::goals::save_queue_in(ctx.owner, &q, ctx.file.file(), (ctx.major, ctx.minor))
        })
    }
    fn save_path(&mut self) -> i32 {
        let goal = match crate::astar::pm::call(self.owner, crate::astar::pm::PathCall::PathGoal { unit: self.unit }) {
            crate::astar::pm::PathReply::Goal(goal) => goal,
            _ => None,
        };
        let r = self.write_bool(goal.is_none());
        if r != 0 {
            return r;
        }
        let (x, y) = goal.unwrap_or_default();
        ee_base::math::u2d::point_io_long(&mut self.file.file(), &mut [x, y], true)
    }
    fn release_link(&mut self, link: RetainedLink) {
        if let Some(handle) = link.live_in(self.owner, self.unit) {
            crate::units::cu_fwd_view::release_unit_ref_in(self.owner, handle);
            self.edit(match link {
                RetainedLink::LastAttacker => UnitEdit::ClearLastAttacker,
                RetainedLink::Owner => UnitEdit::ClearOwner,
            });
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
        let queue = self.record.map_or(&[][..], |u| u.complex.mCitizenBuildQueue.as_slice());
        let counts = dop_save::citizen_count(self.world, queue);
        dop_save::citizens(self, counts, |ctx, slot| dop_save::citizen_id(ctx.world, queue[slot]))
    }
    fn save_waypoints(&mut self) -> i32 {
        let waypoints = self.record.and_then(|u| u.waypoints.as_deref());
        dop_save::waypoints(self, waypoints.map_or(0, |v| v.len()), |ctx, i| {
            let p = waypoints.expect("bounded waypoint")[i];
            let [x, y, z] = p.location;
            let pt = ee_base::math::types::Ge3DPoint { x, y, z };
            (ee_data::value_codecs::point_3d_save(&pt, &mut ctx.file.file()), p)
        })
    }
    fn save_turret_angles(&mut self) -> i32 {
        // The linked graphic can have fewer parts than the allocated angles.
        let model = crate::units::host_fwd::UnitModel::linked(self.world, self.record);
        let count = model.assets.graphics.turret_count(model.handle) as i32;
        let record = self.record;
        dop_save::turrets(self, count, |i| record.map_or(0., |u| u.complex.mTurretAngles[i]))
    }
    fn queue_count(&self) -> usize {
        self.record.map_or(0, |u| u.goal_queues().len())
    }
    fn save_ignored_targets(&mut self, targets: &[EeUnitsIgnoredTarget]) -> i32 {
        dop_save::ignored(self, targets.len(), |i| targets[i])
    }
    fn save_projectile_start(&mut self, pt: Ge3DPoint) -> i32 {
        ee_data::value_codecs::point_3d_save(&pt, &mut self.file.file())
    }
    fn save_location(&mut self) -> i32 {
        let loc = self.record.map(|u| u.physical_model.location).unwrap_or_default();
        ee_data::value_codecs::transform_save(&loc, &mut self.file.file())
    }
    fn save_angular_velocity(&mut self, v: GeOrientation) -> i32 {
        ee_data::value_codecs::orientation_save(&v, &mut self.file.file())
    }
    fn save_orientation(&mut self, v: GeOrientation) -> i32 {
        ee_data::value_codecs::orientation_save(&v, &mut self.file.file())
    }
    fn save_pair(&mut self, p: U2DPointFloat) -> i32 {
        let mut pair = [p.x, p.y];
        ee_base::math::u2d::point_io_float(&mut self.file.file(), &mut pair, true)
    }
    fn save_color(&mut self, c: GeColor) -> i32 {
        ee_data::value_codecs::color_save(&[c.red, c.green, c.blue], &mut self.file.file())
    }
    fn save_fire_effect(&mut self, v: u32) -> i32 {
        self.write_ulong(v)
    }
    fn save_last_map_position(&mut self, pt: Ge3DPoint) -> i32 {
        ee_data::value_codecs::point_3d_save(&pt, &mut self.file.file())
    }
}
impl Restore for Context<'_> {
    fn edit(&mut self, edit: UnitEdit) {
        RecordEdit::Unit(edit).commit_in(self.owner, self.unit);
    }
}

impl Loader for Context<'_> {
    fn launcher_class(&mut self, index: u32) {
        RecordEdit::LauncherClass(index).commit_in(self.owner, self.unit);
    }
    fn scale(&mut self, saved: f32) {
        RecordEdit::Scale { saved, source: self.source }.commit_in(self.owner, self.unit);
    }
    fn start_action(&mut self, action: u32) {
        if let Some(value) = ResumeAction(action).live_in(self.owner, self.unit) {
            crate::units::cu_body::start_action(&mut Game::for_owner(self.owner), self.unit, value);
        }
    }
    fn release_attacker(&mut self) {
        self.release_link(RetainedLink::LastAttacker);
    }
    fn release_owner(&mut self) {
        self.release_link(RetainedLink::Owner);
    }
    fn path(&mut self) -> i32 {
        let mut f = self.file.file();
        let (r, pending) = pending_path(self, || {
            let mut pair = [0, 0];
            let r = ee_base::math::u2d::point_io_long(&mut f, &mut pair, false);
            (r, pair)
        });
        if let Some([x, y]) = pending {
            crate::astar::pm::restore_pending(self.owner, self.unit, (x, y));
        }
        r
    }
    fn location(&mut self) -> i32 {
        let mut t = GeTransformation::IDENTITY;
        let r = ee_data::value_codecs::transform_load(&mut t, &mut self.file.file());
        if r == 0 {
            self.edit(UnitEdit::Location(t));
        }
        r
    }
    fn waypoints(&mut self) -> i32 {
        self.edit(UnitEdit::ClearWaypoints);
        let mut n = 0;
        let mut r = self.read_long(&mut n);
        for _ in 0..n {
            if r != 0 {
                break;
            }
            let mut point = ee_base::math::types::Ge3DPoint::default();
            r = ee_data::value_codecs::point_3d_load(&mut point, &mut self.file.file());
            if r != 0 {
                break;
            }
            let mut waypoint = crate::units::waypoints::EeUnitsWaypoint {
                location: [point.x, point.y, point.z],
                ..Default::default()
            };
            r = self.read_float(&mut waypoint.distance);
            if r == 0 {
                r = self.read_float(&mut waypoint.start_distance);
            }
            if r == 0 {
                self.edit(UnitEdit::PushWaypoint(waypoint));
            }
        }
        r
    }
    fn goal_queues(&mut self) -> i32 {
        load_queues(self, |ctx, index| {
            let file = ctx.file.file();
            let Some(mut q) = TakeSavedQueue(index as usize).commit_in(ctx.owner, ctx.unit) else {
                let q = ctx.spare.get_or_insert_with(|| crate::units::goals::EeUnitsGoalQueue {
                    unit: ctx.unit,
                    ..Default::default()
                });
                return crate::units::goals::load_queue_in(ctx.owner, q, file, (ctx.major, ctx.minor));
            };
            let r = crate::units::goals::load_queue_in(ctx.owner, &mut q, file, (ctx.major, ctx.minor));
            crate::units::goals::QueueChange::Restore(index as usize, q).commit_in(ctx.owner, ctx.unit);
            r
        })
    }
    fn projectile_start(&mut self, pt: &mut Ge3DPoint) -> i32 {
        ee_data::value_codecs::point_3d_load(pt, &mut self.file.file())
    }
    fn orientation(&mut self, v: &mut GeOrientation) -> i32 {
        ee_data::value_codecs::orientation_load(v, &mut self.file.file())
    }
    fn pair(&mut self, p: &mut U2DPointFloat) -> i32 {
        let mut pair = [p.x, p.y];
        let r = ee_base::math::u2d::point_io_float(&mut self.file.file(), &mut pair, false);
        [p.x, p.y] = pair;
        r
    }
    fn color(&mut self, c: &mut GeColor) -> i32 {
        let mut rgb = [c.red, c.green, c.blue];
        let r = ee_data::value_codecs::color_load(&mut rgb, &mut self.file.file());
        [c.red, c.green, c.blue] = rgb;
        r
    }
    fn last_map_position(&mut self, pt: &mut Ge3DPoint) -> i32 {
        ee_data::value_codecs::point_3d_load(pt, &mut self.file.file())
    }
}
