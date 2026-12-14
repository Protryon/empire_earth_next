//! The unit stream binds independent save and load sequences to the arena.
//! Release the arena before every file transfer or goal callback.

#![cfg(not(test))]

use crate::units::cu_body::game::Game;
use crate::units::dop_load::Restore;
use crate::units::dop_records::UnitEdit;
use crate::units::dop_save::*;
use crate::units::rec::{with_unit, with_unit_mut};
use crate::units::save_prim::SaveIo;
use crate::units::unit_load::*;
use crate::units::unit_save::*;
use ee_base::fs::{CppFile, FsFile, FsWrite};
use ee_base::math::types::{GeTransformation, U2DPointLong};
use std::ffi::{c_int, c_void};

/// The save's or load's context (the original's `EEUnitSaveContext`): the unit (its `RTSUnit*`), the file, the
/// version and the complex unit's stand-in goal queue (a load's queues past its own).
struct Context {
    unit: u64,
    file: *mut c_void,
    major: u32,
    minor: u32,
    spare: Option<crate::units::goals::EeUnitsGoalQueue>,
    goal_tile: U2DPointLong,
    loading_scenario: bool,
}

/// `RTSUnit::Load`/`Save` (`depth` 0), `EEUnit`'s (1) and `EEComplexUnit`'s (2) on `unit`: the result.
/// cbindgen:ignore
#[allow(clippy::unnecessary_cast)] // c_ulong is u32 on Windows, u64 on LP64
pub(super) fn ee_units_unit_file(load: bool, u: u64, depth: c_int, major: u32, minor: u32, file: *mut c_void) -> i32 {
    let is_complex = depth >= 2;
    let spare = (load && is_complex).then(|| crate::units::goals::EeUnitsGoalQueue { unit: u, ..Default::default() });
    let mut ctx = Context {
        unit: u,
        file,
        major,
        minor,
        spare,
        goal_tile: U2DPointLong { x: 0, y: 0 },
        loading_scenario: load && crate::scenario::store::with(crate::scenario::store::ScenarioStore::loading_scenario),
    };
    let input = EeUnitsUnitSaveIn {
        major: major as u32,
        minor: minor as u32,
        live_state: u8::from(is_complex && crate::save_versions::EESaveHasLiveState(major, minor)),
        running_state: u8::from(is_complex && crate::save_versions::EESaveHasRunningState(major, minor)),
    };
    let r = if load {
        load_with(&mut ctx, u, depth, &input)
    } else {
        let file = crate::units::player_save::SaveCtx::from_ptr(ctx.file);
        ee_units_unit_save(file, &mut |op, index, io| statement(&mut ctx, op, index, io), u, depth, &input)
    };
    if let Some(mut spare) = ctx.spare {
        spare.clear_owned(&mut crate::units::goals::Goals);
    }
    r as i32
}

/// One statement of [`operation`] (its switch).
#[allow(clippy::unnecessary_cast)] // c_long/c_ulong are 32-bit on Windows, 64-bit on LP64
fn statement(ctx: &mut Context, op: i32, index: u32, io: &mut EeUnitsUnitSaveIo) -> i32 {
    let file = ctx.file;
    let mut f = CppFile(file);
    let unit = ctx.unit;
    let r: i32 = match op {
        EE_UNITS_UNIT_SAVE_PART => match index {
            EE_UNITS_UNIT_SAVE_PART_PROJECTILE_START => {
                let pt = with_unit(unit, |u| u.complex.mProjectileStart).unwrap_or_default();
                ee_data::value_codecs::point_3d_save(&pt, CppFile(file))
            }
            EE_UNITS_UNIT_SAVE_PART_LOCATION => {
                let loc = with_unit(unit, |u| u.physical_model.location).unwrap_or_default();
                ee_data::value_codecs::transform_save(&loc, CppFile(file))
            }
            EE_UNITS_UNIT_SAVE_PART_ANGULAR_VELOCITY => {
                let v = with_unit(unit, |u| u.complex.mAngularVelocity).unwrap_or_default();
                ee_data::value_codecs::orientation_save(&v, CppFile(file))
            }
            EE_UNITS_UNIT_SAVE_PART_ORIENTATION => {
                let v = with_unit(unit, |u| u.complex.mOrientation).unwrap_or_default();
                ee_data::value_codecs::orientation_save(&v, CppFile(file))
            }
            EE_UNITS_UNIT_SAVE_PART_U0DC => {
                let p = with_unit(unit, |u| u.complex.mU0DC).unwrap_or_default();
                let mut pair = [p.x, p.y];
                ee_base::math::u2d::point_io_float(&mut f, &mut pair, true)
            }
            EE_UNITS_UNIT_SAVE_PART_COLOR => {
                let c = with_unit(unit, |u| u.complex.mColor).unwrap_or_default();
                ee_data::value_codecs::color_save(&[c.red, c.green, c.blue], CppFile(file))
            }
            EE_UNITS_UNIT_SAVE_PART_FIRE_EFFECT => {
                let v = with_unit(unit, |u| u.complex.mFireEffect.mValue).unwrap_or(0);
                f.write_u32(v) as i32
            }
            EE_UNITS_UNIT_SAVE_PART_LAST_MAP_POSITION => {
                let pt = with_unit(unit, |u| u.complex.mLastMapPosition).unwrap_or_default();
                ee_data::value_codecs::point_3d_save(&pt, CppFile(file))
            }
            _ => 0,
        },
        // ---- dop_save.rs's statements
        EE_UNITS_DOPS_WAYPOINT_COUNT => {
            io.i = with_unit(unit, |u| u.waypoints.as_deref().map_or(0, |w| w.len() as i64)).unwrap_or(0);
            0
        }
        EE_UNITS_DOPS_WAYPOINT_SAVE_LOCATION => {
            let loc = with_unit(unit, |u| u.waypoints.as_deref().map_or([0.0; 3], |ws| ws[index as usize].location))
                .unwrap_or([0.0; 3]);
            let pt = ee_base::math::types::Ge3DPoint { x: loc[0], y: loc[1], z: loc[2] };
            ee_data::value_codecs::point_3d_save(&pt, CppFile(file))
        }
        EE_UNITS_DOPS_WAYPOINT_DISTANCE => {
            io.f = with_unit(unit, |u| u.waypoints.as_deref().map_or(0.0, |ws| ws[index as usize].distance))
                .unwrap_or(0.0);
            0
        }
        EE_UNITS_DOPS_WAYPOINT_START_DISTANCE => {
            io.f = with_unit(unit, |u| u.waypoints.as_deref().map_or(0.0, |ws| ws[index as usize].start_distance))
                .unwrap_or(0.0);
            0
        }
        EE_UNITS_DOPS_MODEL_PARTS => {
            // the unit's model's turret parts (the repair host's statement: a C++ vector)
            io.i = crate::units::dop_repair::game::model_parts(unit);
            0
        }
        EE_UNITS_DOPS_GOAL_QUEUE_SAVE => {
            let q = crate::units::goals::with_queue(unit, index as usize, |q| q.clone())
                .unwrap_or_else(|| crate::units::goals::EeUnitsGoalQueue { unit, ..Default::default() });
            crate::units::goals::ee_units_gq_save_file(&q, file, ctx.major, ctx.minor)
        }
        EE_UNITS_DOPS_PATH_GOAL => {
            let goal = match crate::astar::pm::call(crate::astar::pm::PathCall::PathGoal { unit }) {
                crate::astar::pm::PathReply::Goal(goal) => goal,
                _ => None,
            };
            let (x, y) = goal.unwrap_or((0, 0));
            ctx.goal_tile = U2DPointLong { x: x as i32, y: y as i32 };
            io.b = u8::from(goal.is_none());
            0
        }
        EE_UNITS_DOPS_TILE_SAVE => {
            let tile = ctx.goal_tile;
            let mut pair = [tile.x, tile.y];
            ee_base::math::u2d::point_io_long(&mut f, &mut pair, true)
        }
        EE_UNITS_DOPS_TILE_RESET => {
            ctx.goal_tile = U2DPointLong { x: 0, y: 0 };
            0
        }
        // `mHerd->HasUnit(this)`: a read whose answer the original dropped
        EE_UNITS_DOPS_HERD_HAS_UNIT => 0,
        _ => 0,
    };
    r
}

impl SaveIo for Context {
    fn transfer(&mut self, field: crate::units::save_prim::Primitive<'_>) -> i32 {
        crate::units::player_save::SaveCtx::from_ptr(self.file).transfer(field)
    }
}
impl Restore for Context {
    fn edit(&mut self, edit: UnitEdit) {
        self.update(|u| edit.apply(u))
    }
    fn turrets(&self) -> Vec<f32> {
        with_unit(self.unit, |u| {
            let x = &u.complex;
            x.mTurretAngles.iter().take(x.mNumTurretAngles.max(0) as usize).copied().collect()
        })
        .unwrap_or_default()
    }
    fn defer(&mut self, state: crate::units::dop_load::EeUnitsLiveState) {
        crate::units::dop_contacts::register_live_state(self.unit, state);
    }
}

impl Loader for Context {
    fn update(&mut self, f: impl FnOnce(&mut crate::world::Unit)) {
        with_unit_mut(self.unit, f);
    }
    fn launcher_class(&mut self, index: u32) {
        crate::world::game_hooks::with_world_mut(|w| {
            if let Some(id) = w.units().id_of_handle(self.unit) {
                restore_launcher_class(w, id, index);
            }
        });
    }
    fn scale(&mut self, saved: f32) {
        let scale = saved_scale(saved, self.loading_scenario, || {
            crate::units::rec::with_unit_class(self.unit, |_, c| c.fields.mScale)
        });
        self.edit(UnitEdit::Scale(scale));
    }
    fn start_action(&mut self, action: u32) {
        let unit = self.unit;
        if let Some(value) = saved_action(action, |id| {
            with_unit(unit, |u| u.unit.mUnitClass.is_some()).unwrap_or(false)
                && crate::units::goal_fwd_view::find_action(crate::units::uai_fwd_view::class_of(unit), i64::from(id))
                    != 0
        }) {
            crate::units::cu_body::start_action(&mut Game::default(), unit, value);
        }
    }
    fn release_attacker(&mut self) {
        if let Some(id) = with_unit(self.unit, |u| u.complex.mLastAttacker).flatten() {
            crate::units::cu_fwd_view::unit_dereference(crate::units::rec::unit_handle(Some(id)));
        }
        self.edit(UnitEdit::ClearLastAttacker);
    }
    fn release_owner(&mut self) {
        if let Some(id) = with_unit(self.unit, |u| u.complex.mOwner).flatten() {
            crate::units::cu_fwd_view::unit_dereference(crate::units::rec::unit_handle(Some(id)));
        }
        self.edit(UnitEdit::ClearOwner);
    }
    fn allocate_turrets(&mut self, count: u32) {
        crate::units::cu_more::resize_turret_angles(&mut Game::default(), self.unit, count);
    }
    fn path(&mut self) -> i32 {
        let mut f = CppFile(self.file);
        let (r, pending) = pending_path(self, || {
            let mut pair = [0, 0];
            let r = ee_base::math::u2d::point_io_long(&mut f, &mut pair, false);
            (r, pair)
        });
        if let Some([x, y]) = pending {
            let id = with_unit(self.unit, |u| u.rts.mUnitID).unwrap_or_default();
            crate::astar::pm::call(crate::astar::pm::PathCall::AddPending { unit: id, tile: (x, y) });
        }
        r
    }
    fn location(&mut self) -> i32 {
        let mut t = GeTransformation::IDENTITY;
        let r = ee_data::value_codecs::transform_load(&mut t, CppFile(self.file));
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
            r = ee_data::value_codecs::point_3d_load(&mut point, CppFile(self.file));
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
        let mut r = load_queues(self, |ctx, index| {
            let unit = ctx.unit;
            let file = ctx.file;
            if index as usize >= crate::units::goals::unit_queues(unit).len() {
                let q = ctx.spare.as_mut().expect("spare goal queue for complex load");
                return crate::units::goals::ee_units_gq_load_file(q, file, ctx.major, ctx.minor);
            }

            let mut q = crate::units::goals::with_queue(unit, index as usize, |q| {
                let taken = std::mem::take(q);
                q.unit = unit;
                taken
            })
            .unwrap_or_else(|| crate::units::goals::EeUnitsGoalQueue { unit, ..Default::default() });
            let r = crate::units::goals::ee_units_gq_load_file(&mut q, file, ctx.major, ctx.minor);
            crate::units::goals::with_queue(unit, index as usize, |slot| *slot = q);
            r
        });
        if r == 0 {
            let mut v = with_unit(self.unit, |u| u.complex.mConversionEffect.mValue).unwrap_or(0);
            r = self.read_ulong(&mut v);
            self.edit(UnitEdit::ConversionEffect(v));
        }
        if r == 0 {
            let mut v = with_unit(self.unit, |u| u.complex.mHealEffect.mValue).unwrap_or(0);
            r = self.read_ulong(&mut v);
            self.edit(UnitEdit::HealEffect(v));
        }
        r
    }
    fn turret(&mut self, index: usize) -> i32 {
        let mut v = with_unit(self.unit, |u| u.complex.mTurretAngles[index]).unwrap_or(0.0);
        let r = CppFile(self.file).read_f32(&mut v) as i32;
        self.edit(UnitEdit::TurretAngle(index, v));
        r
    }
    fn projectile_start(&mut self) -> i32 {
        let mut pt = with_unit(self.unit, |u| u.complex.mProjectileStart).unwrap_or_default();
        let r = ee_data::value_codecs::point_3d_load(&mut pt, CppFile(self.file));
        self.edit(UnitEdit::ProjectileStart(pt));
        r
    }
    fn angular_velocity(&mut self) -> i32 {
        let mut v = with_unit(self.unit, |u| u.complex.mAngularVelocity).unwrap_or_default();
        let r = ee_data::value_codecs::orientation_load(&mut v, CppFile(self.file));
        self.edit(UnitEdit::AngularVelocity(v));
        r
    }
    fn orientation(&mut self) -> i32 {
        let mut v = with_unit(self.unit, |u| u.complex.mOrientation).unwrap_or_default();
        let r = ee_data::value_codecs::orientation_load(&mut v, CppFile(self.file));
        self.edit(UnitEdit::Orientation(v));
        r
    }
    fn pair(&mut self) -> i32 {
        let p = with_unit(self.unit, |u| u.complex.mU0DC).unwrap_or_default();
        let mut pair = [p.x, p.y];
        let r = ee_base::math::u2d::point_io_float(&mut CppFile(self.file), &mut pair, false);
        self.edit(UnitEdit::Pair(pair));
        r
    }
    fn color(&mut self) -> i32 {
        let c = with_unit(self.unit, |u| u.complex.mColor).unwrap_or_default();
        let mut rgb = [c.red, c.green, c.blue];
        let r = ee_data::value_codecs::color_load(&mut rgb, CppFile(self.file));
        self.edit(UnitEdit::Color(rgb));
        r
    }
    fn fire_effect(&mut self) -> i32 {
        let mut v = with_unit(self.unit, |u| u.complex.mFireEffect.mValue).unwrap_or(0);
        let r = CppFile(self.file).read_u32(&mut v) as i32;
        self.edit(UnitEdit::FireEffect(v));
        r
    }
    fn last_map_position(&mut self) -> i32 {
        let mut pt = with_unit(self.unit, |u| u.complex.mLastMapPosition).unwrap_or_default();
        let r = ee_data::value_codecs::point_3d_load(&mut pt, CppFile(self.file));
        self.edit(UnitEdit::LastMapPosition(pt));
        r
    }
    fn contact_x(&mut self) -> i32 {
        let mut v = with_unit(self.unit, |u| u.complex.mInitialContactLocation.x).unwrap_or(0.0);
        let r = CppFile(self.file).read_f32(&mut v) as i32;
        self.edit(UnitEdit::ContactX(v));
        r
    }
    fn contact_y(&mut self) -> i32 {
        let mut v = with_unit(self.unit, |u| u.complex.mInitialContactLocation.y).unwrap_or(0.0);
        let r = CppFile(self.file).read_f32(&mut v) as i32;
        self.edit(UnitEdit::ContactY(v));
        r
    }
    fn contact_z(&mut self) -> i32 {
        let mut v = with_unit(self.unit, |u| u.complex.mInitialContactLocation.z).unwrap_or(0.0);
        let r = CppFile(self.file).read_f32(&mut v) as i32;
        self.edit(UnitEdit::ContactZ(v));
        r
    }
}
