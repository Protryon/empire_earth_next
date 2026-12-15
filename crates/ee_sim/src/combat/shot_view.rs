//! Live shot operations. World reads produce owned values before any call that can
//! change the current order, class, physics model or visibility.
#![cfg(not(test))]

use super::shots::{AttackTarget, Flight, IgnitionRoll, Impact};
use crate::combat::world_views::{read_world, stats_in, write_unit, write_world};
use crate::units::{
    audio::{self, Playback},
    cu_body,
    rust_goal::GoalAction,
    uc_body::{self, UnitEdit},
};
use crate::world::{
    effects::{EffectPlace, EffectRequest, Provider},
    goal::GoalKind,
    view::{UnitView, WorldView},
};

pub(super) struct Shot {
    pub capture: crate::combat::cg_query::CaptureScope,
    pub unit: u64,
    pub class: u64,
}

fn attack_target(world: &crate::World, goal: u64) -> u64 {
    match world.goals().kind_state(goal) {
        Some(GoalKind::AttackUnit(a)) => a.target,
        _ => 0,
    }
}

impl Shot {
    pub(super) fn flight(&self) -> Flight {
        read_world(|w| Flight::read(w, self.unit))
    }
    pub(super) fn impact(&self) -> Impact {
        read_world(|w| {
            let u = UnitView::from_world_handle(w, self.unit);
            let links = w.unit_classes().by_handle(self.class).map(|c| &c.links);
            Impact {
                effects: w.shared.effects,
                tile_height: u.as_ref().and_then(|u| u.tile_in(w)).map_or(0., |tile| tile.height()),
                position: u.filter(|u| u.is_complex()).map_or([0.; 3], |u| u.location_in(w)),
                splash: links.map_or(0, |l| l.mSplashEffect.raw() as u64),
                death: links.map_or(0, |l| l.mDeathEffect.raw() as u64),
            }
        })
    }
    pub(super) fn splash(&self, effects: Provider, effect: u64, [x, y, z]: [f32; 3]) {
        let place = EffectPlace::Placed { at: ee_base::math::types::Ge3DPoint { x, y, z } };
        effects.create(&EffectRequest { graphic_effect: effect, place });
    }
    pub(super) fn place_for_death(&self, [x, y, z]: [f32; 3], ground: bool) {
        use ee_base::math::types::Ge3DPoint;
        write_world(|w| {
            // Project against the published map, which can differ from the map
            // under construction. No callback separates projection from placement.
            let height = if ground {
                let map = WorldView::from_world(w)
                    .and_then(|world| w.map_by_handle(world.rts().get().mMap as usize as u64))
                    .expect("terrain map");
                crate::terrain::ground::ground_point(&map.terrain, &Ge3DPoint::new(x, y, z)).z
            } else {
                z
            };
            UnitEdit::Position(x, y, Some(height)).apply_in(w, self.unit);
        });
    }
    pub(super) fn death_effect(&self, effects: Provider, effect: u64) {
        crate::units::host_fwd::create_unit_effect(effects, self.unit, effect, false);
    }
    pub(super) fn death_sound(&self) {
        let Some(cue) = read_world(|w| {
            let sound = stats_in(w, &UnitView::from_world_handle(w, self.unit)?)?.links().mDeathSound.raw() as u64;
            (sound != 0).then(|| audio::Cue::new(w, sound))
        }) else {
            return;
        };
        let sound = cue.handle;
        let mut at = [0.; 3];
        let [volume, pan, pitch] = &mut at;
        crate::units::uck_dispatch::game::sound_params(
            [self.class, self.unit, sound],
            &mut crate::units::uc_rest::SoundOuts { volume, pan, pitch },
        );
        cue.play(Playback::Spatial(at));
    }
    pub(super) fn physics_action(&self, action: u32) {
        write_unit(self.unit, |u| u.complex.mCurrentPhysicsAction = action);
    }
    pub(super) fn set_animation(&self, index: i32) {
        cu_body::set_animation(&mut cu_body::game::Game::default(), self.unit, i64::from(index), -1, false);
    }
    pub(super) fn drop_path(&self) {
        crate::units::waypoints::ee_units_waypoints_drop(self.unit);
    }
    pub(super) fn begin_rotting(&self) {
        write_world(|w| {
            let time = w.unit_classes().by_handle(self.class).map_or(0, |c| c.fields.mRottingTime);
            if let Some(id) = super::world_views::unit_id_in(w, self.unit) {
                if let Some(u) = w.units_mut().get_mut(id) {
                    u.complex.mRottingAwayTime = time;
                }
            }
        });
    }
    pub(super) fn unload(&self, x: i32, y: i32) {
        crate::units::cu_cargo::unload_cargo_at_tile(
            &mut cu_body::game::Game::default(),
            self.unit,
            i64::from(x),
            i64::from(y),
            false,
        );
    }
    pub(super) fn has_cargo(&self) -> bool {
        read_world(|w| UnitView::from_world_handle(w, self.unit).is_some_and(|u| u.cargo_len() != 0))
    }
    pub(super) fn kill_cargo(&self) {
        crate::units::cu_cargo::kill_cargo(&mut cu_body::game::Game::default(), self.unit);
    }
    pub(super) fn fire(&self) {
        crate::units::ucn_noted::ee_units_ucn_fire_shot(self.class, self.unit);
    }
    pub(super) fn untint(&self) {
        write_world(|w| {
            let target = attack_target(w, UnitView::from_world_handle(w, self.unit)?.goal_handle());
            if UnitView::from_world_handle(w, target)?.is_complex() {
                UnitEdit::Tinted(false).apply_in(w, target)?;
            }
            Some(())
        });
    }
    pub(super) fn sight(&self) -> f32 {
        read_world(|w| {
            let u = UnitView::from_world_handle(w, self.unit)?;
            Some(stats_in(w, &u)?.upgrade().fields.mLineOfSight + u.sight())
        })
        .unwrap_or_default()
    }
    pub(super) fn sight_here(&self, add: bool) {
        crate::units::unit_calls::game::sight_here(self.unit, add);
    }
    pub(super) fn clear_health(&self) {
        crate::units::eu_body::game::set_hit_points(self.unit, 0);
    }
    pub(super) fn ignition_roll(&self) -> Option<IgnitionRoll> {
        read_world(|w| {
            let set = w
                .shared
                .environment
                .calamities
                .class(crate::tech::calamity_class::ClassKey::Index(0x17))
                .map_or(0, |c| c.unit_set as usize);
            let cx = UnitView::from_world_handle(w, self.unit)?.complex_unit_in(w)?;
            let goal = cx.goal_id()?;
            if i32::from(w.goals().get(goal)?.kind) != super::shots::GOAL_ATTACK_UNIT {
                return None;
            }
            let target = attack_target(w, cx.goal_handle());
            let target_type = UnitView::from_world_handle(w, target)
                .and_then(|t| t.class_in(w))
                .map_or(0, |class| class.unit_type() as u32);
            crate::app::unit_sets::contains_in(w, set, target_type).then(|| w.shared.random.clone())
        })
        // The trace callback may inspect the simulation. Release the arena first.
        .map(|stream| IgnitionRoll::from_draw(stream.generate()))
    }
    pub(super) fn try_fire(&self, roll: IgnitionRoll) {
        use crate::tech::calamity_record::{CastOrder, CastTarget};
        let pending = read_world(|w| {
            CastOrder::prepare_from(w, || {
                let power = crate::tech_consts::EECivPowerID::kCivPowerFlamingArrows as i32;
                let chance = w.tech().civ.power(power).map_or(0., |p| p.mChance as f32);
                if !roll.succeeds(chance) {
                    return None;
                }
                let source = crate::units::rec::unit_in(w, self.unit);
                let player = source.and_then(|s| s.rts.mPlayer).and_then(|id| w.player(id)).map_or(0, |p| p.raw_id());
                let goal = source
                    .and_then(|u| u.unit.mComplexUnit)
                    .and_then(|id| w.units().get(id))
                    .and_then(|cx| cx.complex.mGoalState);
                let target = attack_target(w, goal.map_or(0, crate::ids::GoalId::to_raw));
                let tid = crate::units::rec::unit_in(w, target).map_or(0, |t| t.rts.mUnitID);
                Some(CastOrder { class: 0x18, caster: u32::MAX, player, target: CastTarget::Unit(tid) })
            })
        });
        if let Some(order) = pending {
            order.execute();
        }
    }
    pub(super) fn start_action(&self, action: i32) {
        cu_body::start_action(&mut cu_body::game::Game::default(), self.unit, i64::from(action));
    }
    pub(super) fn action_changed(&self) {
        crate::units::uck_kinds::game::action_in_scope(self.capture, self.class, self.unit);
    }
    pub(super) fn leaves_remains(&self) -> bool {
        read_world(|w| {
            w.unit_classes()
                .by_handle(self.class)
                .is_some_and(|c| c.links.mRemainsClass.is_some() && c.fields.mIsProjectile)
                && !WorldView::from_world(w).is_some_and(|world| world.clearing())
                && !w.shared.camera.free()
        })
    }
    pub(super) fn create_remains(&self) {
        crate::units::uc_create::create_remains_unit(&mut uc_body::game::Game::default(), self.class, self.unit);
    }
    pub(super) fn target(&self) -> AttackTarget {
        read_world(|w| {
            let goal = UnitView::from_world_handle(w, self.unit).map_or(0, |u| u.goal_handle());
            let target = UnitView::from_world_handle(w, attack_target(w, goal));
            let health = target.as_ref().map_or(0, |u| u.hit_points() as i32);
            let mut out = AttackTarget { goal, health, ..Default::default() };
            if health < 1 {
                let (x, y) = target.map_or((0, 0), |u| u.tile_xy());
                let z = w.map().and_then(|m| m.tile(x, y)).map_or(0., |t| t.height());
                out.tile = [x as f32, y as f32, z];
            } else {
                out.container = target
                    .and_then(|u| u.complex_unit_in(w))
                    .and_then(|u| u.container_id())
                    .and_then(|id| w.units().handle_of(id))
                    .unwrap_or(0);
            }
            out
        })
    }
    pub(super) fn retarget(&self, goal: u64, target: u64) {
        crate::units::goal_obj::invoke(goal, GoalAction::SetTarget, (target, 0));
    }
    pub(super) fn goal_location(&self) -> ([f32; 3], bool) {
        let goal = read_world(|w| UnitView::from_world_handle(w, self.unit).map_or(0, |u| u.goal_handle()));
        let mut at = [0.; 3];
        crate::units::goal_calls::ee_units_goal_point(GoalAction::Location, goal, 0, &mut at, true);
        (at, crate::units::goal_obj::goal_b1c(goal))
    }
    pub(super) fn attack_ground(&self, point: [f32; 3], flag: bool) {
        let goal = crate::units::goal_calls::attack_ground(flag, point);
        crate::units::goals::ee_units_unit_set_goal(self.unit, goal, false, 0);
    }
    pub(super) fn base_action(&self) {
        crate::units::upd_entry::UpdateTarget::action_changed(
            None,
            self.unit,
            self.class,
            crate::units::actions::ActionSequence::Base,
        );
    }
    pub(super) fn release_population(&self) {
        write_world(|w| {
            let Some(u) = crate::units::rec::unit_in(w, self.unit) else { return };
            let cost = u.unit.mUnitClass.and_then(|id| w.class(id)).map_or(0, |c| c.fields.mWeight);
            if cost > 0 {
                let Some(id) = u.rts.mPlayer else { return };
                if let Some(pl) = w.player_mut(id) {
                    pl.saved.mPopulationCount -= cost;
                }
            }
        })
    }
    pub(super) fn hide_minimap(&self) {
        use crate::app::minimap::live::{move_unit, Movement};
        move_unit(self.unit, Movement::Hide);
    }
    pub(super) fn step_physics(&self) {
        crate::units::pm::step_of_class(self.class, self.unit);
    }
    pub(super) fn orbitals(&self) {
        crate::units::uc_rest::update_orbitals(&mut uc_body::game::Game::default(), self.unit);
    }
    pub(super) fn effects(&self) {
        crate::units::uck_kinds::game::update_effects(self.class, self.unit);
    }
    pub(super) fn refresh_sound(&self) {
        uc_body::refresh_sound(&mut uc_body::game::Game::default(), self.class, self.unit);
    }
    pub(super) fn update_rotting(&self) {
        crate::units::ucp_people::game::rotting_time(self.unit);
    }
    pub(super) fn elapsed(&self) -> i32 {
        match read_world(|w| WorldView::from_world(w).map_or(0, |world| world.tick_ms() as i32)) {
            0 => 1,
            t => t,
        }
    }
    pub(super) fn position_z(&self) -> f32 {
        crate::units::unit_geom::position_of(self.unit)[2]
    }
    pub(super) fn opacity(&self, opacity: f32) {
        crate::units::player_rest::game::CloakChange::Opacity(opacity).apply(self.unit);
    }
    pub(super) fn set_flight(&self, time: i32) {
        write_unit(self.unit, |u| u.complex.mFlightTime = time);
    }
    pub(super) fn set_cloak(&self, time: i32) {
        write_unit(self.unit, |u| u.complex.mCloaked = time as u32);
    }
    pub(super) fn water_plane(&self) {
        let mut m = crate::combat::cg_view::cg_location(self.unit);
        m[2][3] = 0.;
        crate::combat::cg_view::cg_set_transformation(self.unit, &ee_base::math::types::GeTransformation { m });
    }
}
